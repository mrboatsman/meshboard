<script lang="ts">
  import { getMesh, getTelemetry } from '$lib/stores/context';
  import type { TelemetryPoint } from '$lib/types/mesh';
  import Panel from '$lib/components/hud/Panel.svelte';
  import TelemetryChart from '$lib/components/telemetry/TelemetryChart.svelte';
  import { formatNodeId } from '$lib/utils/format';

  const mesh = getMesh();
  const telemetry = getTelemetry();

  // Seed selected kind lazily once telemetry data arrives.
  $effect(() => {
    if (telemetry.selectedKind === null && telemetry.availableKinds.length > 0) {
      telemetry.selectKind(telemetry.availableKinds[0]);
    }
  });

  // On-demand fetch for node-specific series as the user picks them.
  let loadedNodes = new Set<number>();
  $effect(() => {
    for (const nodeNum of telemetry.selectedNodes) {
      if (!loadedNodes.has(nodeNum)) {
        loadedNodes.add(nodeNum);
        loadNodeTelemetry(nodeNum);
      }
    }
  });

  async function loadNodeTelemetry(nodeNum: number) {
    try {
      const res = await fetch(`/api/telemetry?node_num=${nodeNum}&limit=5000`);
      if (res.ok) {
        const { data } = await res.json();
        const points = data as TelemetryPoint[];
        if (points.length > 0) {
          mesh.telemetry.set(nodeNum, points);
          mesh.telemetry = new Map(mesh.telemetry);
        }
      }
    } catch (e) {
      console.error('Failed to load node telemetry:', e);
    }
  }

  function filterByTime(points: TelemetryPoint[]): TelemetryPoint[] {
    if (telemetry.timeRange === 'live') return points;
    if (telemetry.timeRange === 'custom') {
      const from = telemetry.customFrom;
      const to = telemetry.customTo;
      return points.filter((p) => {
        const t = new Date(p.server_time).getTime();
        if (from != null && t < from) return false;
        if (to != null && t > to) return false;
        return true;
      });
    }
    const hours: Record<string, number> = { '1h': 1, '6h': 6, '12h': 12, '24h': 24, '7d': 168 };
    const h = hours[telemetry.timeRange] ?? 24;
    const cutoff = Date.now() - h * 60 * 60 * 1000;
    return points.filter((p) => new Date(p.server_time).getTime() >= cutoff);
  }

  // datetime-local inputs use "YYYY-MM-DDTHH:MM" (no timezone suffix, local).
  function toInputValue(ms: number | null): string {
    if (ms == null) return '';
    const d = new Date(ms);
    const pad = (n: number) => String(n).padStart(2, '0');
    return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}T${pad(d.getHours())}:${pad(d.getMinutes())}`;
  }
  function fromInputValue(v: string): number | null {
    if (!v) return null;
    const t = Date.parse(v);
    return Number.isNaN(t) ? null : t;
  }

  function onPickCustom() {
    // Seed sensible defaults on first click so the picker isn't empty.
    if (telemetry.customFrom == null && telemetry.customTo == null) {
      const now = Date.now();
      telemetry.setCustomRange(now - 24 * 60 * 60 * 1000, now);
    } else {
      telemetry.setTimeRange('custom');
    }
  }

  const chartSeries = $derived.by(() => {
    if (!telemetry.selectedKind || telemetry.selectedNodes.size === 0) return [];
    const kind = telemetry.selectedKind;
    const result: Array<{ nodeNum: number; name: string; points: TelemetryPoint[] }> = [];
    for (const nodeNum of telemetry.selectedNodes) {
      const allPoints = mesh.telemetry.get(nodeNum) ?? [];
      const kindPoints = filterByTime(allPoints.filter((p) => p.kind === kind));
      if (kindPoints.length > 0) {
        const node = mesh.nodes.get(nodeNum);
        result.push({
          nodeNum,
          name: node?.short_name ?? node?.long_name ?? formatNodeId(nodeNum),
          points: kindPoints,
        });
      }
    }
    return result;
  });

  // --- Summary KPIs across visible series ---
  const summary = $derived.by(() => {
    const allVals: number[] = [];
    for (const s of chartSeries) for (const p of s.points) allVals.push(p.value);
    if (allVals.length === 0) return { peak: 0, avg: 0, low: 0, active: 0 };
    const sum = allVals.reduce((a, b) => a + b, 0);
    return {
      peak: Math.max(...allVals),
      avg: sum / allVals.length,
      low: Math.min(...allVals),
      active: chartSeries.length,
    };
  });

  // Top emitters — count telemetry points per node for the selected kind.
  const topEmitters = $derived.by(() => {
    if (!telemetry.selectedKind) return [];
    const out: Array<{ nodeNum: number; name: string; count: number }> = [];
    for (const [nodeNum, points] of mesh.telemetry) {
      const count = points.filter((p) => p.kind === telemetry.selectedKind).length;
      if (count > 0) {
        const node = mesh.nodes.get(nodeNum);
        out.push({
          nodeNum,
          name: node?.short_name ?? formatNodeId(nodeNum),
          count,
        });
      }
    }
    return out.sort((a, b) => b.count - a.count).slice(0, 8);
  });
  const topMax = $derived(topEmitters[0]?.count ?? 1);

  // Anomalies: snapshot of low-battery + weak-SNR nodes.
  const anomalies = $derived.by(() => {
    const out: Array<{ name: string; msg: string; tone: 'alert' | 'critical' }> = [];
    for (const n of mesh.nodes.values()) {
      if (n.snr != null && n.snr < -5) {
        out.push({
          name: n.short_name ?? formatNodeId(n.node_num),
          msg: `SNR ${n.snr.toFixed(1)}`,
          tone: n.snr < -10 ? 'critical' : 'alert',
        });
      }
    }
    for (const [nodeNum, points] of mesh.telemetry) {
      const bat = points.filter((p) => p.kind === 'battery_level');
      if (bat.length > 0) {
        const v = bat[bat.length - 1].value;
        if (v < 50) {
          const n = mesh.nodes.get(nodeNum);
          out.push({
            name: n?.short_name ?? formatNodeId(nodeNum),
            msg: `BAT ↓ ${Math.round(v)}%`,
            tone: v < 20 ? 'critical' : 'alert',
          });
        }
      }
    }
    return out.slice(0, 8);
  });

  function formatKindLabel(kind: string): string {
    return kind.replace(/_/g, '.').toUpperCase();
  }
</script>

<div class="page">
  <div class="main">
    <div class="col-chart">
      <Panel title="METRIC.DISTRIBUTION" idx="01" sub={telemetry.selectedKind ? formatKindLabel(telemetry.selectedKind) : '— NONE —'}>
        {#snippet right()}
          <div class="time-seg">
            {#each ['1h', '6h', '12h', '24h', '7d'] as r (r)}
              <button class="seg" class:on={telemetry.timeRange === r} onclick={() => telemetry.setTimeRange(r as any)}>{r.toUpperCase()}</button>
            {/each}
            <button class="seg" class:on={telemetry.timeRange === 'custom'} onclick={onPickCustom}>CUSTOM</button>
          </div>
        {/snippet}
        {#if telemetry.timeRange === 'custom'}
          <div class="custom-range">
            <label>
              <span class="rlabel">FROM</span>
              <input
                type="datetime-local"
                value={toInputValue(telemetry.customFrom)}
                oninput={(e) =>
                  telemetry.setCustomRange(fromInputValue((e.currentTarget as HTMLInputElement).value), telemetry.customTo)}
              />
            </label>
            <label>
              <span class="rlabel">TO</span>
              <input
                type="datetime-local"
                value={toInputValue(telemetry.customTo)}
                oninput={(e) =>
                  telemetry.setCustomRange(telemetry.customFrom, fromInputValue((e.currentTarget as HTMLInputElement).value))}
              />
            </label>
          </div>
        {/if}
        {#if telemetry.selectedKind && chartSeries.length > 0}
          <div class="chart-host">
            <TelemetryChart series={chartSeries} kind={telemetry.selectedKind} />
          </div>
        {:else}
          <div class="empty">// SELECT A METRIC AND NODES TO PLOT</div>
        {/if}
      </Panel>
    </div>

    <div class="col-focus">
      <Panel title="METRIC.FOCUS" idx="02" sub={`${telemetry.availableKinds.length} METRICS`}>
        {#if telemetry.availableKinds.length === 0}
          <div class="empty">// NO TELEMETRY YET</div>
        {:else}
          <div class="chips">
            {#each telemetry.availableKinds as kind (kind)}
              <button
                class="chip"
                class:on={telemetry.selectedKind === kind}
                onclick={() => telemetry.selectKind(kind)}
              >{formatKindLabel(kind)}</button>
            {/each}
          </div>
          <div class="subhead">
            NODES WITH {telemetry.selectedKind ? formatKindLabel(telemetry.selectedKind) : ''} · {telemetry.nodesForKind.length}
          </div>
          <div class="node-chips">
            {#each telemetry.nodesForKind as node (node.num)}
              <button
                class="node-chip"
                class:on={telemetry.selectedNodes.has(node.num)}
                onclick={() => telemetry.toggleNode(node.num)}
              >
                <span class="node-chip-name">{node.name}</span>
                <span class="node-chip-val">{node.lastValue.toFixed(1)}</span>
              </button>
            {/each}
          </div>
        {/if}
      </Panel>
    </div>
  </div>

  <aside class="side">
    <Panel title="LIVE.SUMMARY" idx="S1">
      <div class="kv-grid">
        <div class="kv-cell"><div class="kv-k">PEAK</div><div class="kv-v accent">{summary.peak.toFixed(1)}</div></div>
        <div class="kv-cell"><div class="kv-k">AVG</div><div class="kv-v">{summary.avg.toFixed(1)}</div></div>
        <div class="kv-cell"><div class="kv-k">LOW</div><div class="kv-v text-dim">{summary.low.toFixed(1)}</div></div>
        <div class="kv-cell"><div class="kv-k">ACTIVE</div><div class="kv-v accent2">{summary.active}</div></div>
      </div>
    </Panel>

    <Panel title="ANOMALIES" idx="S2">
      {#if anomalies.length === 0}
        <div class="empty">// ALL GREEN</div>
      {:else}
        <div class="anomaly-list">
          {#each anomalies as a, i (i)}
            <div class="anomaly-row">
              <span class="anomaly-dot" class:critical={a.tone === 'critical'}></span>
              <span class="anomaly-name">{a.name}</span>
              <span class="anomaly-msg" class:critical={a.tone === 'critical'}>{a.msg}</span>
            </div>
          {/each}
        </div>
      {/if}
    </Panel>

    <Panel title="TOP.EMITTERS" idx="S3" sub="BY VOLUME">
      {#if topEmitters.length === 0}
        <div class="empty">// NO DATA</div>
      {:else}
        <div class="top-list">
          {#each topEmitters as e, i (e.nodeNum)}
            {@const pct = (e.count / topMax) * 100}
            <button class="top-row" onclick={() => mesh.selectNode(e.nodeNum)}>
              <div class="top-head">
                <span class="top-name">{e.name}</span>
                <span class="top-count">{e.count}</span>
              </div>
              <div class="top-bar">
                <div class="top-fill" class:accent={i < 2} class:accent2={i >= 2 && i < 4} style:width={`${pct}%`}></div>
              </div>
            </button>
          {/each}
        </div>
      {/if}
    </Panel>
  </aside>
</div>

<style>
  .page {
    flex: 1;
    min-height: 0;
    display: grid;
    grid-template-columns: 1fr 320px;
    gap: 10px;
    padding: 12px;
  }

  .main {
    display: grid;
    grid-template-rows: 1.4fr 1fr;
    gap: 10px;
    min-height: 0;
  }
  .col-chart, .col-focus { min-height: 0; display: flex; }
  .col-chart :global(.panel), .col-focus :global(.panel) { flex: 1; }
  .chart-host { flex: 1; min-height: 0; display: flex; }
  .chart-host :global(> div) { flex: 1; min-width: 0; }

  .side {
    display: grid;
    grid-template-rows: auto auto 1fr;
    gap: 10px;
    min-height: 0;
  }
  .side > :global(.panel) { min-height: 0; }

  .time-seg {
    display: flex;
    gap: 1px;
    background: var(--border);
  }
  .seg {
    padding: 3px 8px;
    font-family: var(--font-mono);
    font-size: 10px;
    letter-spacing: 1px;
    font-weight: 600;
    background: var(--panel);
    color: var(--text-dim);
    cursor: pointer;
    transition: color 0.1s, background-color 0.1s;
  }
  .seg.on {
    background: var(--panel-hi);
    color: var(--accent);
  }

  .custom-range {
    display: flex;
    gap: 10px;
    margin-bottom: 8px;
  }
  .custom-range label {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .rlabel {
    font-family: var(--font-mono);
    font-size: 9px;
    color: var(--text-mute);
    letter-spacing: 1.5px;
  }
  .custom-range input[type='datetime-local'] {
    background: var(--panel-hi);
    border: 1px solid var(--border);
    color: var(--text);
    font-family: var(--font-mono);
    font-size: 11px;
    padding: 3px 6px;
    color-scheme: dark;
  }
  .custom-range input[type='datetime-local']:focus {
    outline: none;
    border-color: var(--accent);
  }

  .chips, .node-chips {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
  }
  .chip {
    padding: 4px 8px;
    font-family: var(--font-mono);
    font-size: 10px;
    letter-spacing: 1px;
    border: 1px solid var(--border);
    color: var(--text-dim);
    background: transparent;
    cursor: pointer;
  }
  .chip:hover { color: var(--text); }
  .chip.on {
    border-color: var(--accent);
    color: var(--accent);
    background: color-mix(in srgb, var(--accent) 8%, transparent);
  }

  .subhead {
    font-family: var(--font-mono);
    font-size: 9px;
    color: var(--text-mute);
    letter-spacing: 1.5px;
    margin: 10px 0 6px;
  }

  .node-chip {
    display: flex;
    gap: 6px;
    align-items: center;
    padding: 4px 8px;
    font-family: var(--font-mono);
    font-size: 10px;
    border: 1px solid var(--border);
    background: var(--panel-hi);
    color: var(--text);
    cursor: pointer;
  }
  .node-chip:hover { border-color: var(--accent); }
  .node-chip.on {
    border-color: var(--accent);
    color: var(--accent);
  }
  .node-chip-name { color: inherit; }
  .node-chip-val { color: var(--accent); }

  .empty {
    font-family: var(--font-mono);
    font-size: 11px;
    color: var(--text-mute);
    padding: 12px 0;
  }

  .kv-grid {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 1px;
    background: var(--border);
  }
  .kv-cell {
    background: var(--panel);
    padding: 10px;
  }
  .kv-k {
    font-family: var(--font-mono);
    font-size: 9px;
    color: var(--text-mute);
    letter-spacing: 1.5px;
  }
  .kv-v {
    font-family: var(--font-mono);
    font-size: 18px;
    font-weight: 600;
    color: var(--text);
    margin-top: 2px;
  }
  .kv-v.accent { color: var(--accent); }
  .kv-v.accent2 { color: var(--accent-2); }
  .kv-v.text-dim { color: var(--text-dim); }

  .anomaly-list {
    display: flex;
    flex-direction: column;
    font-family: var(--font-mono);
    font-size: 10px;
  }
  .anomaly-row {
    display: flex;
    gap: 6px;
    align-items: center;
    padding: 3px 0;
    border-bottom: 1px dashed var(--border);
  }
  .anomaly-dot {
    width: 4px;
    height: 4px;
    background: var(--alert);
    border-radius: 2px;
  }
  .anomaly-dot.critical { background: var(--critical); }
  .anomaly-name { color: var(--text); flex: 1; }
  .anomaly-msg { color: var(--alert); }
  .anomaly-msg.critical { color: var(--critical); }

  .top-list {
    display: flex;
    flex-direction: column;
    gap: 4px;
    overflow-y: auto;
  }
  .top-row {
    padding: 4px 0;
    font-family: var(--font-mono);
    cursor: pointer;
    text-align: left;
  }
  .top-row:hover { background: var(--panel-hi); }
  .top-head {
    display: flex;
    justify-content: space-between;
    margin-bottom: 2px;
    font-size: 10px;
  }
  .top-name { color: var(--accent); }
  .top-count { color: var(--text-dim); }
  .top-bar {
    height: 2px;
    background: var(--panel-hi);
  }
  .top-fill {
    height: 100%;
    background: var(--text-dim);
  }
  .top-fill.accent { background: var(--accent); }
  .top-fill.accent2 { background: var(--accent-2); }

  @media (max-width: 768px) {
    .page {
      flex: none;
      min-height: auto;
      width: 100%;
      min-width: 0;
      box-sizing: border-box;
      grid-template-columns: minmax(0, 1fr);
    }
    .main {
      min-height: auto;
      min-width: 0;
      grid-template-columns: minmax(0, 1fr);
      grid-template-rows: minmax(320px, auto) minmax(260px, auto);
    }
    .side {
      min-height: auto;
      min-width: 0;
      grid-template-columns: minmax(0, 1fr);
      grid-template-rows: auto auto auto;
    }
    .col-chart, .col-focus {
      min-width: 0;
    }
    .chart-host {
      min-width: 0;
      overflow: hidden;
    }
    .kv-grid {
      grid-template-columns: 1fr;
    }
  }
</style>
