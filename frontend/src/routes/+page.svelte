<script lang="ts">
  import { onMount, onDestroy } from 'svelte';
  import { getMesh } from '$lib/stores/context';
  import Panel from '$lib/components/hud/Panel.svelte';
  import SignalChart from '$lib/components/hud/SignalChart.svelte';
  import OnlineRing from '$lib/components/hud/OnlineRing.svelte';
  import Sparkline from '$lib/components/hud/Sparkline.svelte';
  import NodeCalendar from '$lib/components/hud/NodeCalendar.svelte';
  import { formatNodeId } from '$lib/utils/format';

  const mesh = getMesh();

  // Online counts from the backend's /nodes/online endpoint (30m window).
  let counts = $state({ all: 0, mesh: 0, mqtt: 0 });
  let packetActivity = $state({ packets_last_hour: 0 });

  async function loadCounts() {
    try {
      const res = await fetch('/api/nodes/online?window_secs=1800');
      if (res.ok) counts = (await res.json()).data;
    } catch {}
  }
  async function loadPackets() {
    try {
      const res = await fetch('/api/packets/activity');
      if (res.ok) packetActivity = (await res.json()).data;
    } catch {}
  }

  let pollId: ReturnType<typeof setInterval> | null = null;
  onMount(() => {
    loadCounts();
    loadPackets();
    pollId = setInterval(() => {
      loadCounts();
      loadPackets();
    }, 30_000);
  });
  onDestroy(() => {
    if (pollId != null) clearInterval(pollId);
  });

  // --- Signal history: stitch a thin SNR/RSSI series from recent traffic. ---
  const signalSeries = $derived.by(() => {
    const pts = mesh.recentTraffic
      .slice()
      .reverse()
      .filter((t) => t.snr !== 0 || t.rssi !== 0)
      .map((t) => ({ snr: t.snr || -10, rssi: t.rssi || -95, t: Date.parse(t.time) }))
      .slice(-60);
    return pts;
  });

  // --- Ops metrics: pull latest values per kind across all nodes. ---
  function latestTelemetry(kind: string): number {
    for (const points of mesh.telemetry.values()) {
      const filtered = points.filter((p) => p.kind === kind);
      if (filtered.length > 0) return filtered[filtered.length - 1].value;
    }
    return 0;
  }

  const battery = $derived(latestTelemetry('battery_level'));
  const chUtil = $derived(latestTelemetry('channel_utilization'));
  const airTx = $derived(latestTelemetry('air_util_tx'));

  const avgSnr = $derived.by(() => {
    const snrs = [...mesh.nodes.values()].map((n) => n.snr).filter((s): s is number => s != null && s !== 0);
    return snrs.length > 0 ? snrs.reduce((a, b) => a + b, 0) / snrs.length : 0;
  });

  const avgHops = $derived.by(() => {
    const hops = [...mesh.nodes.values()].map((n) => n.hop_count).filter((h): h is number => h != null);
    return hops.length > 0 ? hops.reduce((a, b) => a + b, 0) / hops.length : 0;
  });

  const msgRx = $derived(mesh.messages.length > 0 ? 100 : 0);

  // Six-tile ops metrics row
  const opsTiles = $derived([
    { k: 'BAT',    v: Math.round(battery).toString(), u: '%',   tone: 'accent' },
    { k: 'CHUTIL', v: Math.round(chUtil).toString(),  u: '%',   tone: chUtil > 10 ? 'alert' : 'accent' },
    { k: 'AIR.TX', v: airTx.toFixed(1),               u: '%',   tone: 'accent' },
    { k: 'MSG.RX', v: msgRx.toString(),               u: '%',   tone: 'accent' },
    { k: 'SNR.AV', v: avgSnr.toFixed(1),              u: 'dB',  tone: 'default' },
    { k: 'HOPS',   v: avgHops.toFixed(1),             u: 'avg', tone: 'default' },
  ] as const);

  // Alerts — derived from current node state: offline, low battery, low SNR.
  type AlertTone = 'alert' | 'accent2' | 'critical';
  interface AlertRow {
    lv: string;
    nodeNum: number;
    name: string;
    prefix: string;
    suffix: string;
    ts: string;
    tone: AlertTone;
  }
  const alerts = $derived.by(() => {
    const out: AlertRow[] = [];
    const now = Date.now();
    for (const n of mesh.nodes.values()) {
      if (!n.last_heard) continue;
      const age = now - Date.parse(n.last_heard);
      const name = n.short_name ?? formatNodeId(n.node_num);
      if (age > 30 * 60 * 1000 && age < 6 * 60 * 60 * 1000) {
        out.push({
          lv: 'WARN',
          nodeNum: n.node_num,
          name,
          prefix: '',
          suffix: ` offline ${Math.floor(age / 60_000)}m`,
          ts: hhmm(n.last_heard),
          tone: 'alert',
        });
      }
      if (n.snr != null && n.snr < -5) {
        out.push({
          lv: 'WARN',
          nodeNum: n.node_num,
          name,
          prefix: '',
          suffix: ` SNR ${n.snr.toFixed(1)} dB`,
          ts: hhmm(n.last_heard),
          tone: 'alert',
        });
      }
    }
    // Low battery alerts — scan latest battery telemetry per node.
    for (const [nodeNum, points] of mesh.telemetry) {
      const bat = points.filter((p) => p.kind === 'battery_level');
      if (bat.length > 0) {
        const last = bat[bat.length - 1];
        if (last.value < 30) {
          const node = mesh.nodes.get(nodeNum);
          out.push({
            lv: 'CRIT',
            nodeNum,
            name: node?.short_name ?? formatNodeId(nodeNum),
            prefix: 'Battery low: ',
            suffix: ` ${Math.round(last.value)}%`,
            ts: hhmm(last.server_time),
            tone: 'critical',
          });
        }
      }
    }
    return out.slice(0, 6);
  });

  let openTraffic = $state<import('$lib/stores/mesh.svelte').TrafficEntry | null>(null);
  function openTrafficModal(e: import('$lib/stores/mesh.svelte').TrafficEntry) { openTraffic = e; }
  function closeTrafficModal() { openTraffic = null; }
  function handleTrafficKey(ev: KeyboardEvent) {
    if (openTraffic && ev.key === 'Escape') closeTrafficModal();
  }
  async function copyTrafficJson() {
    if (!openTraffic) return;
    try { await navigator.clipboard.writeText(JSON.stringify(openTraffic.raw, null, 2)); } catch {}
  }

  function hhmm(iso: string | null): string {
    if (!iso) return '—';
    const d = new Date(iso);
    return `${String(d.getHours()).padStart(2, '0')}:${String(d.getMinutes()).padStart(2, '0')}`;
  }

  function nameFor(nodeNum: number): string {
    const n = mesh.nodes.get(nodeNum);
    return n?.short_name ?? n?.long_name ?? formatNodeId(nodeNum);
  }

  // Random-ish sparkline for each tile — re-derived from the telemetry kind.
  function sparkPoints(kind: string): number[] {
    for (const points of mesh.telemetry.values()) {
      const filtered = points.filter((p) => p.kind === kind).slice(-12);
      if (filtered.length >= 2) return filtered.map((p) => p.value);
    }
    return [];
  }
</script>

<div class="dashboard">
  <div class="grid">
    <div class="cell signal">
      <Panel title="RX.SIGNAL" idx="01" sub="SNR/RSSI · LIVE">
        {#snippet right()}
          <span class="cur-snr">
            {#if signalSeries.length > 0}
              {@const last = signalSeries[signalSeries.length - 1]}
              {last.snr.toFixed(1)}dB<span class="cur-rssi">/{Math.round(last.rssi)}dBm</span>
            {:else}
              —
            {/if}
          </span>
        {/snippet}
        <div class="chart-host">
          <SignalChart data={signalSeries} />
        </div>
      </Panel>
    </div>

    <div class="cell health">
      <Panel title="NET.HEALTH" idx="02" sub="NODES/TOPOLOGY">
        <div class="health-body">
          <OnlineRing count={counts.all} total={Math.max(counts.all + 2, mesh.nodeCount, 50)} size={120} />
          <dl class="health-stats">
            <div><dt>ONLINE</dt><dd class="accent">{String(counts.all).padStart(2, '0')}</dd></div>
            <div><dt>OFFLINE</dt><dd class="critical">{String(Math.max(0, mesh.nodeCount - counts.all)).padStart(2, '0')}</dd></div>
            <div><dt>MESH</dt><dd>{String(counts.mesh).padStart(2, '0')}</dd></div>
            <div><dt>MQTT</dt><dd class="accent2">{String(counts.mqtt).padStart(2, '0')}</dd></div>
            <div><dt>PKT/H</dt><dd>{packetActivity.packets_last_hour}</dd></div>
            <div><dt>HOPS</dt><dd>{avgHops.toFixed(1)}</dd></div>
          </dl>
        </div>
      </Panel>
    </div>

    <div class="cell alerts">
      <Panel title="ALERTS" idx="03" sub="LAST 4H">
        {#snippet right()}
          <a class="help-link" href="/help/alerts" title="What are alerts?">?</a>
          <span class="alert">{alerts.length}</span>
        {/snippet}
        {#if alerts.length === 0}
          <div class="empty">// NO ALERTS</div>
        {:else}
          <div class="alert-list">
            {#each alerts as a, i (i)}
              <div class="alert-row">
                <span class="lv" class:alert={a.tone === 'alert'} class:accent2={a.tone === 'accent2'} class:critical={a.tone === 'critical'}>{a.lv}</span>
                <span class="alert-msg">{a.prefix}<button
                    type="button"
                    class="alert-node"
                    onclick={() => mesh.selectNode(a.nodeNum)}
                  >{a.name}</button>{a.suffix}</span>
                <span class="alert-ts">{a.ts}</span>
              </div>
            {/each}
          </div>
        {/if}
      </Panel>
    </div>

    <div class="cell map">
      <Panel title="NODE.ACTIVITY" idx="04" sub="RECENT UPDATES" >
        {#snippet right()}<span class="accent">▲ LIVE</span>{/snippet}
        <div class="activity-grid">
          {#each [...mesh.nodes.values()].sort((a, b) => (Date.parse(b.last_heard ?? '') || 0) - (Date.parse(a.last_heard ?? '') || 0)).slice(0, 24) as node (node.node_num)}
            {@const online = node.last_heard && Date.now() - Date.parse(node.last_heard) < 30 * 60 * 1000}
            <button class="node-pill" class:online onclick={() => mesh.selectNode(node.node_num)}>
              <span class="node-dot" class:online></span>
              <span class="node-name">{node.short_name ?? formatNodeId(node.node_num)}</span>
              {#if node.snr != null && node.snr !== 0}
                <span class="node-snr">{node.snr.toFixed(1)}</span>
              {/if}
            </button>
          {/each}
        </div>
      </Panel>
    </div>

    <div class="cell traffic">
      <Panel title="TRAFFIC.STREAM" idx="05" sub="LIVE TAIL">
        {#if mesh.recentTraffic.length === 0}
          <div class="empty">// NO PACKETS YET</div>
        {:else}
          <div class="traffic-list">
            {#each mesh.recentTraffic.slice(0, 11) as entry, i (i)}
              <div class="traffic-row" style:opacity={1 - i * 0.06}>
                <span class="tr-t">{hhmm(entry.time)}</span>
                <button class="tr-node-btn" type="button" onclick={() => mesh.selectNode(entry.nodeNum)}>{nameFor(entry.nodeNum)}</button>
                <button class="tr-type-btn" type="button" onclick={() => openTrafficModal(entry)}>{entry.type}</button>
                {#if entry.snr !== 0}
                  <span class="tr-snr">{entry.snr.toFixed(1)}</span>
                {/if}
              </div>
            {/each}
          </div>
        {/if}
      </Panel>
    </div>

    <div class="cell calendar">
      <Panel title="NODES.SEEN" idx="06" sub="PER DAY · LAST 365D">
        <NodeCalendar />
      </Panel>
    </div>

    <div class="cell ops">
      <Panel title="OPS.METRICS" idx="07" dense>
        <div class="ops-grid">
          {#each opsTiles as tile (tile.k)}
            <div class="ops-tile">
              <div class="ops-k">{tile.k}</div>
              <div class="ops-v-row">
                <span class="ops-v" class:accent={tile.tone === 'accent'} class:alert={tile.tone === 'alert'}>{tile.v}</span>
                <span class="ops-u" class:accent={tile.tone === 'accent'} class:alert={tile.tone === 'alert'}>{tile.u}</span>
              </div>
              <Sparkline
                points={sparkPoints(tile.k === 'BAT' ? 'battery_level' : tile.k === 'CHUTIL' ? 'channel_utilization' : tile.k === 'AIR.TX' ? 'air_util_tx' : '')}
                color={tile.tone === 'alert' ? 'var(--alert)' : 'var(--accent)'}
              />
            </div>
          {/each}
        </div>
      </Panel>
    </div>
  </div>
</div>

<svelte:window onkeydown={handleTrafficKey} />

{#if openTraffic}
  <div
    class="tmodal-backdrop"
    role="button"
    tabindex="-1"
    aria-label="Close packet detail"
    onclick={closeTrafficModal}
    onkeydown={(e) => (e.key === 'Enter' || e.key === ' ') && closeTrafficModal()}
  >
    <div
      class="tmodal"
      role="dialog"
      tabindex="-1"
      aria-modal="true"
      aria-label="Packet detail"
      onclick={(e) => e.stopPropagation()}
      onkeydown={(e) => e.stopPropagation()}
    >
      <header class="tmodal-head">
        <div class="tmodal-title">
          <span class="tmodal-idx">[PKT]</span>
          <span>{openTraffic.type}</span>
          <span class="tmodal-sub">· {hhmm(openTraffic.time)} · {nameFor(openTraffic.nodeNum)}</span>
        </div>
        <div class="tmodal-actions">
          <button class="tmbtn" type="button" onclick={copyTrafficJson}>COPY</button>
          <button class="tmbtn" type="button" onclick={closeTrafficModal}>CLOSE ×</button>
        </div>
      </header>
      <div class="tmodal-meta">
        <div><span class="tmk">NODE</span><span class="tmv">{formatNodeId(openTraffic.nodeNum)}</span></div>
        <div><span class="tmk">SNR</span><span class="tmv">{openTraffic.snr !== 0 ? `${openTraffic.snr.toFixed(1)} dB` : '—'}</span></div>
        <div><span class="tmk">RSSI</span><span class="tmv">{openTraffic.rssi !== 0 ? `${openTraffic.rssi} dBm` : '—'}</span></div>
        <div><span class="tmk">TIME</span><span class="tmv">{openTraffic.time}</span></div>
      </div>
      <pre class="tmodal-json">{JSON.stringify(openTraffic.raw, null, 2)}</pre>
    </div>
  </div>
{/if}

<style>
  .dashboard {
    flex: 1;
    min-height: 0;
    display: flex;
    padding: 12px;
  }

  .grid {
    flex: 1;
    display: grid;
    grid-template-columns: 1.3fr 1fr 1fr;
    grid-template-rows: 230px 1fr 200px;
    gap: 10px;
    min-height: 0;
  }

  .cell { min-height: 0; min-width: 0; display: flex; }
  .cell :global(.panel) { flex: 1; }
  .chart-host { flex: 1; min-height: 0; }
  .signal { grid-column: 1; grid-row: 1; }
  .health { grid-column: 2; grid-row: 1; }
  .alerts { grid-column: 3; grid-row: 1; }
  .traffic { grid-column: 1 / span 2; grid-row: 2; }
  .map { grid-column: 3; grid-row: 2; }
  .calendar { grid-column: 1 / span 2; grid-row: 3; }
  .ops { grid-column: 3; grid-row: 3; }

  .cur-snr {
    font-family: var(--font-mono);
    color: var(--accent);
    font-size: 10px;
    letter-spacing: 1px;
  }
  .cur-rssi {
    color: var(--accent-2);
    margin-left: 2px;
  }

  .health-body {
    display: flex;
    align-items: center;
    gap: 16px;
    height: 100%;
  }
  .health-stats {
    display: grid;
    grid-template-columns: auto auto;
    gap: 2px 12px;
    font-family: var(--font-mono);
    font-size: 10px;
    line-height: 1.9;
    margin: 0;
  }
  .health-stats > div { display: contents; }
  .health-stats dt { color: var(--text-mute); }
  .health-stats dd { color: var(--text); margin: 0; }
  .health-stats dd.accent { color: var(--accent); }
  .health-stats dd.accent2 { color: var(--accent-2); }
  .health-stats dd.critical { color: var(--critical); }

  .alert-list {
    display: flex;
    flex-direction: column;
    font-family: var(--font-mono);
    font-size: 11px;
    overflow-y: auto;
  }
  .alert-row {
    display: flex;
    gap: 8px;
    align-items: center;
    padding: 4px 0;
    border-bottom: 1px dashed var(--border);
  }
  .lv {
    font-size: 9px;
    font-weight: 600;
    width: 36px;
    color: var(--text-dim);
  }
  .lv.alert { color: var(--alert); }
  .lv.accent2 { color: var(--accent-2); }
  .lv.critical { color: var(--critical); }
  .alert-msg { flex: 1; color: var(--text); font-size: 11px; }
  .alert-ts { color: var(--text-mute); font-size: 10px; }

  .alert-node {
    background: transparent;
    border: none;
    padding: 0;
    font: inherit;
    color: var(--accent);
    cursor: pointer;
    border-bottom: 1px dotted transparent;
    transition: color 0.15s, border-color 0.15s;
  }
  .alert-node:hover {
    color: var(--primary-fixed-dim, var(--accent));
    border-bottom-color: currentColor;
  }

  .help-link {
    display: inline-block;
    width: 14px;
    height: 14px;
    line-height: 13px;
    text-align: center;
    font-family: var(--font-mono);
    font-size: 10px;
    color: var(--text-dim);
    border: 1px solid var(--border);
    text-decoration: none;
    margin-right: 6px;
  }
  .help-link:hover { color: var(--accent); border-color: var(--accent); }

  .empty {
    font-family: var(--font-mono);
    font-size: 11px;
    color: var(--text-mute);
    padding: 10px 0;
  }

  .activity-grid {
    flex: 1;
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(130px, 1fr));
    gap: 4px;
    align-content: start;
    overflow-y: auto;
  }
  .node-pill {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 6px 8px;
    font-family: var(--font-mono);
    font-size: 10px;
    color: var(--text-dim);
    background: var(--panel-hi);
    border: 1px solid var(--border);
    cursor: pointer;
    text-align: left;
    transition: border-color 0.1s, color 0.1s;
  }
  .node-pill:hover { border-color: var(--accent); color: var(--text); }
  .node-pill.online { color: var(--text); }
  .node-dot {
    width: 6px;
    height: 6px;
    background: var(--offline);
    border-radius: 3px;
    flex-shrink: 0;
  }
  .node-dot.online {
    background: var(--accent);
    box-shadow: 0 0 4px var(--accent);
  }
  .node-name { flex: 1; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .node-snr { color: var(--accent); }

  .traffic-list {
    display: flex;
    flex-direction: column;
    font-family: var(--font-mono);
    font-size: 10px;
    line-height: 1.6;
    overflow: hidden;
  }
  .traffic-row {
    display: grid;
    grid-template-columns: 44px 70px 1fr auto;
    gap: 6px;
    padding: 2px 0;
    align-items: baseline;
    text-align: left;
  }
  .tr-t { color: var(--text-mute); }
  .tr-node-btn,
  .tr-type-btn {
    background: transparent;
    border: none;
    padding: 0;
    font: inherit;
    text-align: left;
    cursor: pointer;
    border-bottom: 1px dotted transparent;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .tr-node-btn { color: var(--accent); }
  .tr-type-btn { color: var(--accent-2); }
  .tr-node-btn:hover,
  .tr-type-btn:hover { border-bottom-color: currentColor; }
  .tr-snr { color: var(--text-dim); }

  .ops-grid {
    display: grid;
    grid-template-columns: repeat(2, 1fr);
    grid-auto-rows: 1fr;
    gap: 1px;
    background: var(--border);
    height: 100%;
  }
  .ops-tile {
    background: var(--panel);
    padding: 8px 10px;
    display: flex;
    flex-direction: column;
    justify-content: center;
    min-width: 0;
  }
  .ops-k {
    font-family: var(--font-mono);
    font-size: 9px;
    color: var(--text-mute);
    letter-spacing: 2px;
    margin-bottom: 4px;
  }
  .ops-v-row {
    display: flex;
    align-items: baseline;
    gap: 4px;
    font-family: var(--font-mono);
  }
  .ops-v {
    font-size: 18px;
    font-weight: 600;
    color: var(--text);
  }
  .ops-u {
    font-size: 10px;
    color: var(--text);
    opacity: 0.7;
  }
  .ops-v.accent, .ops-u.accent { color: var(--accent); }
  .ops-v.alert, .ops-u.alert { color: var(--alert); }

  .tmodal-backdrop {
    position: fixed;
    inset: 0;
    background: rgba(0, 0, 0, 0.6);
    backdrop-filter: blur(2px);
    display: flex;
    align-items: center;
    justify-content: center;
    z-index: 1000;
    padding: 20px;
  }
  .tmodal {
    background: var(--panel);
    border: 1px solid var(--accent-2);
    width: min(720px, 100%);
    max-height: 85vh;
    display: flex;
    flex-direction: column;
    min-height: 0;
  }
  .tmodal-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 10px 12px;
    border-bottom: 1px solid var(--border);
    gap: 10px;
  }
  .tmodal-title {
    display: flex;
    align-items: baseline;
    gap: 8px;
    font-family: var(--font-mono);
    font-size: 12px;
    letter-spacing: 1.5px;
    color: var(--accent-2);
    font-weight: 600;
    text-transform: uppercase;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .tmodal-idx { font-size: 9px; color: var(--text-mute); letter-spacing: 1.5px; }
  .tmodal-sub { font-size: 10px; color: var(--text-mute); letter-spacing: 1px; }
  .tmodal-actions { display: flex; gap: 4px; flex-shrink: 0; }
  .tmbtn {
    font-family: var(--font-mono);
    font-size: 10px;
    letter-spacing: 2px;
    color: var(--text-dim);
    background: transparent;
    border: 1px solid var(--border);
    padding: 4px 8px;
    cursor: pointer;
  }
  .tmbtn:hover { color: var(--text); border-color: var(--border-hi); }
  .tmodal-meta {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(120px, 1fr));
    gap: 1px;
    background: var(--border);
    padding: 1px;
  }
  .tmodal-meta > div {
    background: var(--panel);
    padding: 6px 10px;
    display: flex;
    flex-direction: column;
    gap: 2px;
    font-family: var(--font-mono);
  }
  .tmk { font-size: 9px; letter-spacing: 1.5px; color: var(--text-mute); }
  .tmv { font-size: 12px; color: var(--text); overflow: hidden; text-overflow: ellipsis; }
  .tmodal-json {
    margin: 0;
    padding: 12px;
    overflow: auto;
    font-family: var(--font-mono);
    font-size: 11px;
    line-height: 1.5;
    color: var(--accent-2);
    background: var(--bg);
    white-space: pre;
    flex: 1;
    min-height: 0;
  }

  @media (max-width: 768px) {
    .dashboard {
      flex: none;
      min-height: auto;
      width: 100%;
      box-sizing: border-box;
    }
    .grid {
      flex: none;
      grid-template-columns: minmax(0, 1fr);
      grid-template-rows: repeat(7, minmax(220px, auto));
      min-height: auto;
      width: 100%;
      min-width: 0;
    }
    .signal { grid-column: 1; grid-row: 1; }
    .health { grid-column: 1; grid-row: 2; }
    .alerts { grid-column: 1; grid-row: 3; }
    .traffic { grid-column: 1; grid-row: 4; }
    .map { grid-column: 1; grid-row: 5; }
    .calendar { grid-column: 1; grid-row: 6; }
    .ops { grid-column: 1; grid-row: 7; }
    .ops-grid { grid-template-columns: 1fr; }
  }
</style>
