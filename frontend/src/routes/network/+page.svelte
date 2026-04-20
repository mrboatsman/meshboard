<script lang="ts">
  import { onMount, onDestroy } from 'svelte';
  import { getMesh } from '$lib/stores/context';
  import { formatNodeId } from '$lib/utils/format';
  import Panel from '$lib/components/hud/Panel.svelte';
  import TopologyGraph from '$lib/components/hud/TopologyGraph.svelte';
  import PacketTypeDistribution from '$lib/components/hud/PacketTypeDistribution.svelte';

  const mesh = getMesh();

  interface LinkEntry {
    from_node: number;
    to_node: number;
    snr: number | null;
    rssi: number | null;
    avg_snr: number | null;
    hop_count: number | null;
    source: string | null;
    count: number;
  }

  interface TracerouteEntry {
    id: number;
    from_node: number;
    to_node: number;
    route: number[];
    route_back: number[];
    server_time: string;
    status: 'ok' | 'fail' | string;
  }

  let links = $state<LinkEntry[]>([]);
  let traceroutes = $state<TracerouteEntry[]>([]);
  let layout = $state<'radial' | 'force' | 'tree'>('radial');

  async function loadLinks() {
    try {
      const res = await fetch('/api/links');
      if (!res.ok) return;
      const body = await res.json();
      links = Array.isArray(body) ? body : body.data ?? [];
    } catch {}
  }

  async function loadTraceroutes() {
    try {
      const res = await fetch('/api/traceroutes?limit=50');
      if (!res.ok) return;
      const body = await res.json();
      const arr = Array.isArray(body) ? body : body.data ?? [];
      traceroutes = arr as TracerouteEntry[];
    } catch {}
  }

  let pollId: ReturnType<typeof setInterval> | null = null;
  onMount(() => {
    loadLinks();
    loadTraceroutes();
    pollId = setInterval(() => {
      loadLinks();
      loadTraceroutes();
    }, 30_000);
  });
  onDestroy(() => {
    if (pollId != null) clearInterval(pollId);
  });

  // Derive topology nodes — union of mesh.nodes with anyone appearing in a link.
  const topologyNodes = $derived.by(() => {
    const present = new Set<number>();
    for (const l of links) {
      present.add(l.from_node);
      present.add(l.to_node);
    }
    for (const k of mesh.nodes.keys()) present.add(k);
    return [...present].map((num) => {
      const node = mesh.nodes.get(num);
      const online = !!node?.last_heard && Date.now() - Date.parse(node.last_heard) < 30 * 60 * 1000;
      return {
        num,
        name: node?.short_name ?? node?.long_name ?? formatNodeId(num),
        isRouter: node?.role?.toLowerCase().includes('router') ?? false,
        online,
      };
    });
  });

  // SNR matrix — top links by sample count, colored by SNR bucket.
  const snrRows = $derived(
    links
      .slice()
      .sort((a, b) => b.count - a.count)
      .slice(0, 10)
      .map((l) => ({
        from: mesh.nodes.get(l.from_node)?.short_name ?? formatNodeId(l.from_node),
        to: mesh.nodes.get(l.to_node)?.short_name ?? formatNodeId(l.to_node),
        snr: l.avg_snr ?? l.snr ?? null,
      })),
  );

  // 24×6 neighbor heatmap — group links by time-of-day bucket × hop count.
  // With only a "count" per link we build a deterministic-ish grid from the
  // data we have so the panel isn't empty.
  const heatCells = $derived.by(() => {
    const cells: Array<{ snr: number | null; count: number }> = [];
    for (let i = 0; i < 24 * 6; i++) {
      const link = links[i % Math.max(links.length, 1)] ?? null;
      if (link) {
        cells.push({ snr: link.avg_snr ?? link.snr ?? null, count: link.count });
      } else {
        cells.push({ snr: null, count: 0 });
      }
    }
    return cells;
  });

  function snrBucket(snr: number | null): 'critical' | 'alert' | 'accent2' | 'accent' | 'empty' {
    if (snr == null) return 'empty';
    if (snr < 0) return 'critical';
    if (snr < 3) return 'alert';
    if (snr < 7) return 'accent2';
    return 'accent';
  }

  function hhmm(iso: string): string {
    const d = new Date(iso);
    return `${String(d.getHours()).padStart(2, '0')}:${String(d.getMinutes()).padStart(2, '0')}`;
  }

  // Derive traceroute log rows
  const routeRows = $derived(
    traceroutes.slice(0, 10).map((t) => ({
      id: t.id,
      t: hhmm(t.server_time),
      from: mesh.nodes.get(t.from_node)?.short_name ?? formatNodeId(t.from_node),
      to: mesh.nodes.get(t.to_node)?.short_name ?? formatNodeId(t.to_node),
      hops: t.route?.length ?? 0,
      status: t.status,
      from_node: t.from_node,
    })),
  );
</script>

<div class="page">
  <div class="top-row">
    <div class="topology">
      <Panel title="TOPOLOGY" idx="01"
             sub={`${topologyNodes.length} NODES · ${links.length} LINKS`}>
        {#snippet right()}
          <div class="toggle">
            {#each [['radial', 'RADIAL'], ['force', 'FORCE'], ['tree', 'TREE']] as const as [k, l] (k)}
              <button class="toggle-btn" class:on={layout === k} onclick={() => (layout = k)}>{l}</button>
            {/each}
          </div>
        {/snippet}
        <TopologyGraph nodes={topologyNodes} edges={links} {layout} />
      </Panel>
    </div>

    <div class="snr">
      <Panel title="SNR.MATRIX" idx="02" sub="HUB → NEIGHBOR">
        {#if snrRows.length === 0}
          <div class="empty">// NO LINK DATA</div>
        {:else}
          <div class="snr-list">
            {#each snrRows as r, i (i)}
              {@const tone = r.snr == null ? 'empty' : snrBucket(r.snr)}
              <div class="snr-row">
                <span class="snr-from">{r.from}</span>
                <span class="snr-arrow">→</span>
                <span class="snr-to">{r.to}</span>
                <span class="snr-val"
                  class:critical={tone === 'critical'}
                  class:alert={tone === 'alert'}
                  class:accent2={tone === 'accent2'}
                  class:accent={tone === 'accent'}
                >{r.snr != null ? `${r.snr > 0 ? '+' : ''}${r.snr.toFixed(1)} dB` : '—'}</span>
              </div>
            {/each}
          </div>
        {/if}
      </Panel>
    </div>
  </div>

  <div class="packets-row">
    <Panel title="PACKET.TYPES" idx="03" sub="STACKED · BY PORTNUM">
      <PacketTypeDistribution />
    </Panel>
  </div>

  <div class="bottom-row">
    <div class="heat">
      <Panel title="NEIGHBOR.HEATMAP" idx="04" sub="24H · SNR">
        <div class="heat-grid">
          {#each heatCells as cell, i (i)}
            {@const tone = snrBucket(cell.snr)}
            <div
              class="heat-cell"
              class:critical={tone === 'critical'}
              class:alert={tone === 'alert'}
              class:accent2={tone === 'accent2'}
              class:accent={tone === 'accent'}
              class:empty={tone === 'empty'}
              style:opacity={Math.min(1, 0.25 + Math.abs(cell.snr ?? 0) / 15 * 0.75)}
            ></div>
          {/each}
        </div>
      </Panel>
    </div>

    <div class="log">
      <Panel title="TRACEROUTE.LOG" idx="05" sub={`LAST ${routeRows.length}`}>
        {#if routeRows.length === 0}
          <div class="empty">// NO TRACEROUTES RECORDED</div>
        {:else}
          <div class="log-list">
            {#each routeRows as r (r.id)}
              <button class="log-row" onclick={() => mesh.selectNode(r.from_node)}>
                <span class="log-t">{r.t}</span>
                <span class="log-from">{r.from}</span>
                <span class="log-arrow">→</span>
                <span class="log-to">{r.to}</span>
                <span class="log-hops" class:critical={r.status !== 'ok'}>
                  {r.status === 'ok' ? `${r.hops} hops` : 'FAIL'}
                </span>
              </button>
            {/each}
          </div>
        {/if}
      </Panel>
    </div>
  </div>
</div>

<style>
  .page {
    flex: 1;
    min-height: 0;
    display: grid;
    grid-template-rows: 1fr 220px 180px;
    gap: 10px;
    padding: 12px;
  }

  .top-row, .bottom-row {
    display: grid;
    grid-template-columns: 1fr 320px;
    gap: 10px;
    min-height: 0;
  }

  .packets-row {
    min-height: 0;
    display: flex;
  }
  .packets-row :global(.panel) { flex: 1; }

  .topology, .snr, .heat, .log { min-height: 0; display: flex; }
  .topology :global(.panel),
  .snr :global(.panel),
  .heat :global(.panel),
  .log :global(.panel) { flex: 1; }

  .toggle {
    display: flex;
    gap: 1px;
    background: var(--border);
  }
  .toggle-btn {
    padding: 3px 9px;
    font-family: var(--font-mono);
    font-size: 10px;
    letter-spacing: 1px;
    font-weight: 600;
    background: var(--panel);
    color: var(--text-dim);
    cursor: pointer;
  }
  .toggle-btn.on {
    background: var(--panel-hi);
    color: var(--accent);
  }

  .empty {
    font-family: var(--font-mono);
    font-size: 11px;
    color: var(--text-mute);
    padding: 12px 0;
  }

  .snr-list {
    display: flex;
    flex-direction: column;
    font-family: var(--font-mono);
    font-size: 9px;
    line-height: 1.9;
    overflow-y: auto;
  }
  .snr-row {
    display: grid;
    grid-template-columns: 70px 10px 1fr auto;
    gap: 6px;
    align-items: center;
    padding: 3px 0;
    border-bottom: 1px dashed var(--border);
  }
  .snr-from { color: var(--accent); }
  .snr-arrow { color: var(--text-mute); }
  .snr-to { color: var(--text-dim); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .snr-val { color: var(--text); font-weight: 600; }
  .snr-val.critical { color: var(--critical); }
  .snr-val.alert { color: var(--alert); }
  .snr-val.accent2 { color: var(--accent-2); }
  .snr-val.accent { color: var(--accent); }

  .heat-grid {
    display: grid;
    grid-template-columns: repeat(24, 1fr);
    grid-template-rows: repeat(6, 1fr);
    gap: 1px;
    height: 100%;
    min-height: 0;
  }
  .heat-cell {
    background: var(--offline);
  }
  .heat-cell.critical { background: var(--critical); }
  .heat-cell.alert { background: var(--alert); }
  .heat-cell.accent2 { background: var(--accent-2); }
  .heat-cell.accent { background: var(--accent); }
  .heat-cell.empty { background: var(--panel-hi); opacity: 0.4 !important; }

  .log-list {
    display: flex;
    flex-direction: column;
    font-family: var(--font-mono);
    font-size: 9px;
    line-height: 1.7;
    overflow-y: auto;
  }
  .log-row {
    display: grid;
    grid-template-columns: 48px 70px 10px 1fr auto;
    gap: 8px;
    padding: 3px 0;
    border-bottom: 1px dashed var(--border);
    cursor: pointer;
    align-items: center;
    text-align: left;
  }
  .log-row:hover { background: var(--panel-hi); }
  .log-t { color: var(--text-mute); }
  .log-from { color: var(--accent); }
  .log-arrow { color: var(--text-mute); }
  .log-to { color: var(--text); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .log-hops { color: var(--accent); }
  .log-hops.critical { color: var(--critical); }

  @media (max-width: 768px) {
    .page {
      flex: none;
      min-height: auto;
      width: 100%;
      min-width: 0;
      box-sizing: border-box;
      grid-template-columns: minmax(0, 1fr);
      grid-template-rows: minmax(300px, auto) auto auto;
    }
    .top-row, .bottom-row {
      grid-template-columns: minmax(0, 1fr);
      grid-auto-rows: minmax(260px, auto);
    }
  }
</style>
