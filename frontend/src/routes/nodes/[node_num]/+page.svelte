<script lang="ts">
  import { page } from '$app/state';
  import { getMesh } from '$lib/stores/context';
  import { formatNodeId, formatTimestamp, formatDate } from '$lib/utils/format';
  import type { Node, Message, TelemetryPoint } from '$lib/types/mesh';
  import NodeTraceroutes from '$lib/components/network/NodeTraceroutes.svelte';
  import TracerouteGeoMap from '$lib/components/network/TracerouteGeoMap.svelte';
  import TelemetryChart from '$lib/components/telemetry/TelemetryChart.svelte';
  import NodeLink from '$lib/components/shared/NodeLink.svelte';

  const mesh = getMesh();

  // Node number comes from the URL — parse as int. SvelteKit gives us a string.
  const nodeNum = $derived(Number(page.params.node_num));

  let node = $state<Node | null>(null);
  let nodeLoading = $state(true);
  let nodeError = $state<string | null>(null);

  let messages = $state<Message[]>([]);
  let telemetryHistory = $state<TelemetryPoint[]>([]);
  let links = $state<LinkEntry[]>([]);
  let traceroutes = $state<Traceroute[]>([]);
  let selectedTraceroute = $state<Traceroute | null>(null);
  let topologyView = $state<'graph' | 'geo'>('graph');


  interface LinkEntry {
    from_node: number;
    to_node: number;
    snr: number | null;
    rssi: number | null;
    hop_count: number | null;
    source: string | null;
  }

  interface Traceroute {
    id: number;
    from_node: number;
    to_node: number;
    route: number[];
    snr_towards: number[];
    route_back: number[];
    snr_back: number[];
    server_time: string;
  }

  async function fetchJson<T>(url: string): Promise<T | null> {
    try {
      const res = await fetch(url);
      if (!res.ok) return null;
      const body = await res.json();
      return (body?.data ?? body) as T;
    } catch {
      return null;
    }
  }

  $effect(() => {
    const n = nodeNum;
    if (!Number.isFinite(n)) {
      nodeError = 'Invalid node id';
      nodeLoading = false;
      return;
    }

    // Prefer in-memory mesh state so navigation feels instant; backfill from
    // the API for anything the client hasn't seen (telemetry history, links,
    // traceroutes).
    const cached = mesh.nodes.get(n);
    if (cached) {
      node = cached;
      nodeLoading = false;
    }

    Promise.all([
      fetchJson<Node>(`/api/nodes/${n}`),
      fetchJson<Message[]>(`/api/messages?from_node=${n}&limit=50`),
      fetchJson<TelemetryPoint[]>(`/api/telemetry?node_num=${n}&limit=2000`),
      fetchJson<LinkEntry[]>(`/api/nodes/${n}/links`),
      fetchJson<Traceroute[]>(`/api/nodes/${n}/traceroutes`),
    ]).then(([n0, m, t, l, tr]) => {
      if (n0) {
        node = n0;
        nodeError = null;
      } else if (!cached) {
        nodeError = 'Node not found';
      }
      messages = m ?? [];
      telemetryHistory = t ?? [];
      links = l ?? [];
      traceroutes = tr ?? [];
      selectedTraceroute = null; // reset on node change
      nodeLoading = false;
    });
  });

  // Chart state — which telemetry kinds the user has chosen to plot. Starts
  // empty; user clicks a kind chip to toggle plotting. Persists across a given
  // page view but resets when switching to a different node.
  let selectedChartKinds = $state<Set<string>>(new Set());

  $effect(() => {
    // Reset chart selection whenever the viewed node changes.
    nodeNum;
    selectedChartKinds = new Set();
  });

  function toggleChartKind(kind: string) {
    const next = new Set(selectedChartKinds);
    if (next.has(kind)) next.delete(kind);
    else next.add(kind);
    selectedChartKinds = next;
  }

  // All telemetry kinds this node has reported, sorted.
  const availableKinds = $derived.by(() => {
    const s = new Set<string>();
    for (const p of telemetryHistory) s.add(p.kind);
    return [...s].sort();
  });

  // Memoize one series per kind so each chart only sees its own points.
  const seriesByKind = $derived.by(() => {
    const map = new Map<string, TelemetryPoint[]>();
    for (const p of telemetryHistory) {
      if (!map.has(p.kind)) map.set(p.kind, []);
      map.get(p.kind)!.push(p);
    }
    return map;
  });

  // Latest value per telemetry kind.
  const latestMetrics = $derived.by(() => {
    const map = new Map<string, TelemetryPoint>();
    for (const p of telemetryHistory) {
      const prev = map.get(p.kind);
      if (!prev || new Date(p.timestamp) > new Date(prev.timestamp)) {
        map.set(p.kind, p);
      }
    }
    return [...map.entries()].sort(([a], [b]) => a.localeCompare(b));
  });

  function nodeName(nodeId: number): string {
    const n = mesh.nodes.get(nodeId);
    if (n?.long_name) return n.long_name;
    if (n?.short_name) return n.short_name;
    return formatNodeId(nodeId);
  }

  function formatLastHeard(iso: string | null): string {
    if (!iso) return '—';
    return `${formatDate(iso)} ${formatTimestamp(iso)}`;
  }

  function formatValue(kind: string, value: number): string {
    switch (kind) {
      case 'temperature':
        return `${value.toFixed(1)} °C`;
      case 'relative_humidity':
        return `${value.toFixed(1)} %`;
      case 'barometric_pressure':
        return `${value.toFixed(1)} hPa`;
      case 'battery_level':
        return `${value.toFixed(0)} %`;
      case 'voltage':
      case 'env_voltage':
      case 'ch1_voltage':
      case 'ch2_voltage':
      case 'ch3_voltage':
        return `${value.toFixed(2)} V`;
      case 'env_current':
      case 'ch1_current':
      case 'ch2_current':
      case 'ch3_current':
        return `${value.toFixed(2)} A`;
      case 'channel_utilization':
      case 'air_util_tx':
        return `${value.toFixed(2)} %`;
      case 'uptime_seconds':
        return `${Math.floor(value / 3600)} h ${Math.floor((value % 3600) / 60)} m`;
      case 'latitude':
      case 'longitude':
        return value.toFixed(6);
      case 'altitude':
        return `${value.toFixed(0)} m`;
      default:
        return value.toString();
    }
  }
</script>

<section class="page">
  {#if nodeLoading && !node}
    <p class="text-mono">// LOADING NODE...</p>
  {:else if nodeError && !node}
    <p class="text-mono error">// {nodeError.toUpperCase()}</p>
  {:else if node}
    <header class="header">
      <div class="identity">
        <div class="short-chip">{node.short_name ?? '—'}</div>
        <div class="names">
          <h1 class="long-name">{node.long_name ?? 'Unnamed node'}</h1>
          <code class="node-id">{formatNodeId(node.node_num)}</code>
        </div>
      </div>
      <dl class="meta">
        <div><dt>HW</dt><dd>{node.hw_model ?? '—'}</dd></div>
        <div><dt>ROLE</dt><dd>{node.role ?? '—'}</dd></div>
        <div><dt>FIRMWARE</dt><dd>{node.firmware_version ?? '—'}</dd></div>
        <div><dt>HOPS</dt><dd>{node.hop_count ?? '—'}</dd></div>
        <div><dt>SNR</dt><dd>{node.snr != null ? `${node.snr.toFixed(1)} dB` : '—'}</dd></div>
        <div><dt>RSSI</dt><dd>{node.rssi != null ? `${node.rssi} dBm` : '—'}</dd></div>
        <div><dt>LAST HEARD</dt><dd>{formatLastHeard(node.last_heard)}</dd></div>
      </dl>
    </header>

    <!-- LATEST METRICS -->
    <section class="panel">
      <h2>LATEST METRICS</h2>
      {#if latestMetrics.length === 0}
        <p class="empty">// NO TELEMETRY RECORDED FOR THIS NODE</p>
      {:else}
        <div class="metric-grid">
          {#each latestMetrics as [kind, point]}
            <div class="metric">
              <div class="metric-kind">{kind.replace(/_/g, ' ').toUpperCase()}</div>
              <div class="metric-value">{formatValue(kind, point.value)}</div>
              <div class="metric-time">{formatTimestamp(point.timestamp)}</div>
            </div>
          {/each}
        </div>
      {/if}
    </section>

    <!-- METRIC PLOTS -->
    <section class="panel">
      <h2>METRIC PLOTS</h2>
      {#if availableKinds.length === 0}
        <p class="empty">// NO TELEMETRY DATA YET</p>
      {:else}
        <div class="kind-chips">
          {#each availableKinds as kind}
            <button
              class="chip"
              class:active={selectedChartKinds.has(kind)}
              onclick={() => toggleChartKind(kind)}
            >
              {kind.replace(/_/g, ' ').toUpperCase()}
            </button>
          {/each}
        </div>
        {#if selectedChartKinds.size === 0}
          <p class="empty">// SELECT ONE OR MORE METRICS ABOVE TO PLOT</p>
        {:else}
          <div class="chart-stack">
            {#each [...selectedChartKinds] as kind (kind)}
              {@const points = seriesByKind.get(kind) ?? []}
              <div class="chart-block">
                <h3 class="chart-title">{kind.replace(/_/g, ' ').toUpperCase()}</h3>
                <TelemetryChart
                  {kind}
                  series={[{ nodeNum, name: node.short_name ?? node.long_name ?? formatNodeId(nodeNum), points }]}
                />
              </div>
            {/each}
          </div>
        {/if}
      {/if}
    </section>

    <!-- LIVE TOPOLOGY + RELATIONS (side-by-side on wide screens) -->
    <section class="panel traceroute-split">
      <div class="split-pane split-graph">
        <div class="split-header">
          <h2>TRACEROUTE TOPOLOGY</h2>
          <div class="view-switch">
            <button
              class="view-btn"
              class:active={topologyView === 'graph'}
              onclick={() => (topologyView = 'graph')}
            >
              GRAPH
            </button>
            <button
              class="view-btn"
              class:active={topologyView === 'geo'}
              onclick={() => (topologyView = 'geo')}
            >
              GEO MAP
            </button>
            {#if selectedTraceroute}
              <button class="reset-btn" onclick={() => (selectedTraceroute = null)}>
                SHOW LATEST ×
              </button>
            {/if}
          </div>
        </div>
        {#if topologyView === 'graph'}
          <NodeTraceroutes {nodeNum} override={selectedTraceroute} />
        {:else}
          <div class="geo-wrap">
            <TracerouteGeoMap traceroute={selectedTraceroute ?? traceroutes[0] ?? null} />
          </div>
          <p class="geo-caveat">
            // POSITIONS ARE APPROXIMATE — EACH NODE IS PLACED AT ITS NEAREST-IN-TIME
            POSITION REPORT, WHICH MAY PREDATE THE TRACEROUTE BY HOURS OR DAYS.
            NODES WITHOUT ANY POSITION HISTORY ARE PLACED BETWEEN THEIR NEIGHBOURS
            IN THE ROUTE AND MARKED AS UNKNOWN (◌).
          </p>
        {/if}
      </div>
      <div class="split-pane split-table">
        <h2>TRACEROUTE RELATIONS</h2>
        {#if traceroutes.length === 0}
          <p class="empty">// NO TRACEROUTES INVOLVING THIS NODE</p>
        {:else}
          <div class="table-scroll">
            <table class="tbl">
              <thead>
                <tr>
                  <th>WHEN</th><th>FROM → TO</th><th>HOPS</th>
                </tr>
              </thead>
              <tbody>
                {#each traceroutes as tr}
                  <tr
                    class="clickable"
                    class:selected={selectedTraceroute?.id === tr.id}
                    onclick={() => (selectedTraceroute = tr)}
                  >
                    <td>{formatTimestamp(tr.server_time)}</td>
                    <td class="endpoints">
                      <NodeLink nodeNum={tr.from_node}>{nodeName(tr.from_node)}</NodeLink>
                      <span class="arrow">→</span>
                      <NodeLink nodeNum={tr.to_node}>{nodeName(tr.to_node)}</NodeLink>
                    </td>
                    <td>{tr.route.length + (tr.route_back?.length ?? 0)}</td>
                  </tr>
                {/each}
              </tbody>
            </table>
          </div>
        {/if}
      </div>
    </section>

    <!-- LINK QUALITY RELATIONS -->
    <section class="panel">
      <h2>LINK OBSERVATIONS</h2>
      {#if links.length === 0}
        <p class="empty">// NO LINK DATA</p>
      {:else}
        <table class="tbl">
          <thead>
            <tr>
              <th>FROM</th><th>TO</th><th>SNR</th><th>RSSI</th><th>HOPS</th><th>SOURCE</th>
            </tr>
          </thead>
          <tbody>
            {#each links.slice(0, 50) as link}
              <tr>
                <td><NodeLink nodeNum={link.from_node}>{nodeName(link.from_node)}</NodeLink></td>
                <td><NodeLink nodeNum={link.to_node}>{nodeName(link.to_node)}</NodeLink></td>
                <td>{link.snr != null ? link.snr.toFixed(1) : '—'}</td>
                <td>{link.rssi != null ? link.rssi : '—'}</td>
                <td>{link.hop_count ?? '—'}</td>
                <td>{link.source?.toUpperCase() ?? '—'}</td>
              </tr>
            {/each}
          </tbody>
        </table>
      {/if}
    </section>

    <!-- RECENT MESSAGES -->
    <section class="panel">
      <h2>RECENT MESSAGES FROM THIS NODE</h2>
      {#if messages.length === 0}
        <p class="empty">// NO MESSAGES RECORDED</p>
      {:else}
        <ul class="msg-list">
          {#each messages as msg}
            <li class="msg">
              <span class="msg-time">{formatTimestamp(msg.rx_time)}</span>
              <span class="msg-ch">#{msg.channel}</span>
              <span class="msg-text">{msg.text}</span>
            </li>
          {/each}
        </ul>
      {/if}
    </section>
  {/if}
</section>

<style>
  .page {
    padding: var(--space-5);
    display: flex;
    flex-direction: column;
    gap: var(--space-5);
    max-width: 1200px;
    margin: 0 auto;
  }

  .header {
    background: var(--surface-container);
    padding: var(--space-5);
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
  }

  .identity {
    display: flex;
    align-items: center;
    gap: var(--space-4);
  }

  .short-chip {
    font-family: var(--font-mono);
    font-size: 18px;
    font-weight: 600;
    background: var(--primary);
    color: var(--on-primary);
    padding: var(--space-3) var(--space-4);
    text-transform: uppercase;
    letter-spacing: 1px;
  }

  .long-name {
    font-family: var(--font-headline);
    font-size: 22px;
    font-weight: 600;
    letter-spacing: 0.5px;
    margin: 0;
    color: var(--on-surface);
  }

  .node-id {
    font-family: var(--font-mono);
    font-size: 12px;
    color: var(--on-surface-variant);
  }

  .meta {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(140px, 1fr));
    gap: var(--space-3);
    margin: 0;
  }

  .meta > div {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .meta dt {
    font-family: var(--font-headline);
    font-size: 10px;
    letter-spacing: 0.75px;
    color: var(--on-surface-variant);
    margin: 0;
  }

  .meta dd {
    font-family: var(--font-mono);
    font-size: 13px;
    color: var(--on-surface);
    margin: 0;
  }

  .panel {
    background: var(--surface-container);
    padding: var(--space-4) var(--space-5);
  }

  .panel h2 {
    font-family: var(--font-headline);
    font-size: 12px;
    font-weight: 600;
    letter-spacing: 1px;
    color: var(--primary-fixed-dim);
    margin: 0 0 var(--space-4) 0;
  }

  .empty {
    font-family: var(--font-mono);
    font-size: 11px;
    color: var(--on-surface-variant);
    opacity: 0.7;
    margin: 0;
  }

  .error {
    color: var(--error, #ff6b6b);
  }

  .metric-grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(160px, 1fr));
    gap: var(--space-3);
  }

  .metric {
    background: var(--surface-container-lowest);
    padding: var(--space-3);
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .metric-kind {
    font-family: var(--font-headline);
    font-size: 10px;
    letter-spacing: 0.75px;
    color: var(--on-surface-variant);
  }

  .metric-value {
    font-family: var(--font-mono);
    font-size: 18px;
    color: var(--on-surface);
  }

  .metric-time {
    font-family: var(--font-mono);
    font-size: 10px;
    color: var(--on-surface-variant);
    opacity: 0.7;
  }

  .tbl {
    width: 100%;
    border-collapse: collapse;
    font-family: var(--font-mono);
    font-size: 12px;
  }

  .tbl th {
    text-align: left;
    font-family: var(--font-headline);
    font-size: 10px;
    letter-spacing: 0.75px;
    color: var(--on-surface-variant);
    padding: var(--space-2) var(--space-3);
    border-bottom: 1px solid rgb(59 75 55 / 0.15);
  }

  .tbl td {
    padding: var(--space-2) var(--space-3);
    color: var(--on-surface);
    vertical-align: top;
  }

  .tbl tr:nth-child(even) td {
    background: var(--surface-container-lowest);
  }

  .msg-list {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    list-style: none;
    margin: 0;
    padding: 0;
  }

  .msg {
    display: grid;
    grid-template-columns: 80px 40px 1fr;
    gap: var(--space-3);
    padding: var(--space-2) 0;
    border-bottom: 1px solid rgb(59 75 55 / 0.08);
    font-size: 13px;
  }

  .msg-time,
  .msg-ch {
    font-family: var(--font-mono);
    font-size: 11px;
    color: var(--on-surface-variant);
  }

  .msg-text {
    color: var(--on-surface);
    word-break: break-word;
  }

  .kind-chips {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
    margin-bottom: var(--space-4);
  }

  .chip {
    font-family: var(--font-headline);
    font-size: 10px;
    letter-spacing: 0.75px;
    padding: var(--space-2) var(--space-3);
    background: var(--surface-container-lowest);
    color: var(--on-surface-variant);
    border: 1px solid transparent;
    cursor: pointer;
    transition: background-color 0.15s, color 0.15s;
  }

  .chip:hover {
    color: var(--on-surface);
  }

  .chip.active {
    background: var(--primary);
    color: var(--on-primary);
  }

  .chart-stack {
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
  }

  .chart-block {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
  }

  .chart-title {
    font-family: var(--font-headline);
    font-size: 11px;
    letter-spacing: 0.75px;
    color: var(--on-surface-variant);
    margin: 0;
  }

  .traceroute-split {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(0, 1fr);
    gap: var(--space-5);
    align-items: start;
  }

  @media (max-width: 960px) {
    .traceroute-split {
      grid-template-columns: 1fr;
    }
  }

  .split-pane {
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
  }

  .split-header {
    display: flex;
    justify-content: space-between;
    align-items: center;
  }

  .split-header h2 {
    margin: 0;
  }

  .reset-btn {
    font-family: var(--font-headline);
    font-size: 10px;
    letter-spacing: 0.75px;
    padding: var(--space-2) var(--space-3);
    background: var(--surface-container-lowest);
    color: var(--primary-fixed-dim);
    border: none;
    cursor: pointer;
  }

  .reset-btn:hover {
    background: var(--surface-container-highest);
  }

  .view-switch {
    display: flex;
    align-items: center;
    gap: var(--space-2);
  }
  .view-btn {
    font-family: var(--font-headline);
    font-size: 10px;
    letter-spacing: 0.75px;
    padding: var(--space-2) var(--space-3);
    background: transparent;
    color: var(--on-surface-variant);
    border: 1px solid color-mix(in srgb, var(--outline-variant) 25%, transparent);
    cursor: pointer;
    transition: color 0.15s, border-color 0.15s;
  }
  .view-btn:hover { color: var(--on-surface); }
  .view-btn.active {
    color: var(--primary-fixed-dim);
    border-color: var(--primary-fixed-dim);
  }

  .geo-wrap {
    width: 100%;
    height: 520px;
    background: var(--surface-container);
  }

  .geo-caveat {
    margin-top: var(--space-3);
    font-family: var(--font-mono);
    font-size: 11px;
    line-height: 1.5;
    color: var(--on-surface-variant);
    opacity: 0.75;
  }

  .table-scroll {
    max-height: 520px;
    overflow-y: auto;
  }

  .tbl tr.clickable {
    cursor: pointer;
    transition: background-color 0.1s;
  }

  .tbl tr.clickable:hover td {
    background: var(--surface-container-highest);
  }

  .tbl tr.selected td {
    background: var(--primary);
    color: var(--on-primary);
  }

  .endpoints {
    display: flex;
    gap: var(--space-2);
    align-items: baseline;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .arrow {
    color: var(--on-surface-variant);
    opacity: 0.6;
  }
</style>
