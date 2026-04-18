<script lang="ts">
  import { page } from '$app/state';
  import { getMesh } from '$lib/stores/context';
  import { formatNodeId, formatTimestamp, formatDate } from '$lib/utils/format';
  import type { Node, Position, TelemetryPoint } from '$lib/types/mesh';
  import NodeTraceroutes from '$lib/components/network/NodeTraceroutes.svelte';
  import TracerouteGeoMap from '$lib/components/network/TracerouteGeoMap.svelte';
  import NodeMiniMap from '$lib/components/network/NodeMiniMap.svelte';
  import NodeEventLog from '$lib/components/network/NodeEventLog.svelte';
  import TelemetryChart from '$lib/components/telemetry/TelemetryChart.svelte';
  import NodeLink from '$lib/components/shared/NodeLink.svelte';
  import Panel from '$lib/components/hud/Panel.svelte';
  import KV from '$lib/components/hud/KV.svelte';

  const mesh = getMesh();

  const nodeNum = $derived(Number(page.params.node_num));

  let node = $state<Node | null>(null);
  let nodeLoading = $state(true);
  let nodeError = $state<string | null>(null);

  let telemetryHistory = $state<TelemetryPoint[]>([]);
  let links = $state<LinkEntry[]>([]);
  let traceroutes = $state<Traceroute[]>([]);
  let selectedTraceroute = $state<Traceroute | null>(null);
  let topologyView = $state<'graph' | 'geo'>('graph');
  let latestPosition = $state<Position | null>(null);
  let transport = $state<TransportStats | null>(null);

  interface TransportStats {
    node_num: number;
    mqtt_count: number;
    mesh_count: number;
    last_mqtt: string | null;
    last_mesh: string | null;
  }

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

    const cached = mesh.nodes.get(n);
    if (cached) {
      node = cached;
      nodeLoading = false;
    }

    Promise.all([
      fetchJson<Node>(`/api/nodes/${n}`),
      fetchJson<TelemetryPoint[]>(`/api/telemetry?node_num=${n}&limit=2000`),
      fetchJson<LinkEntry[]>(`/api/nodes/${n}/links`),
      fetchJson<Traceroute[]>(`/api/nodes/${n}/traceroutes`),
      fetchJson<Position[]>(`/api/map/positions?node_num=${n}&limit=1`),
      fetchJson<TransportStats>(`/api/nodes/${n}/transport`),
    ]).then(([n0, t, l, tr, pos, tp]) => {
      if (n0) {
        node = n0;
        nodeError = null;
      } else if (!cached) {
        nodeError = 'Node not found';
      }
      telemetryHistory = t ?? [];
      links = l ?? [];
      traceroutes = tr ?? [];
      selectedTraceroute = null;
      latestPosition = pos && pos.length > 0 ? pos[0] : null;
      transport = tp ?? null;
      nodeLoading = false;
    });
  });

  let selectedChartKinds = $state<Set<string>>(new Set());

  $effect(() => {
    nodeNum;
    selectedChartKinds = new Set();
  });

  function toggleChartKind(kind: string) {
    const next = new Set(selectedChartKinds);
    if (next.has(kind)) next.delete(kind);
    else next.add(kind);
    selectedChartKinds = next;
  }

  const availableKinds = $derived.by(() => {
    const s = new Set<string>();
    for (const p of telemetryHistory) s.add(p.kind);
    return [...s].sort();
  });

  const seriesByKind = $derived.by(() => {
    const map = new Map<string, TelemetryPoint[]>();
    for (const p of telemetryHistory) {
      if (!map.has(p.kind)) map.set(p.kind, []);
      map.get(p.kind)!.push(p);
    }
    return map;
  });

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

  const isOnline = $derived.by(() => {
    if (!node?.last_heard) return false;
    return Date.now() - Date.parse(node.last_heard) < 30 * 60 * 1000;
  });

  type TransportBadge = 'mqtt-only' | 'mqtt-mostly' | 'mixed' | 'mesh-mostly' | 'mesh-only' | null;
  const transportBadge = $derived.by<TransportBadge>(() => {
    if (!transport) return null;
    const { mqtt_count, mesh_count } = transport;
    const total = mqtt_count + mesh_count;
    if (total === 0) return null;
    if (mesh_count === 0) return 'mqtt-only';
    if (mqtt_count === 0) return 'mesh-only';
    const mqttRatio = mqtt_count / total;
    if (mqttRatio >= 0.8) return 'mqtt-mostly';
    if (mqttRatio <= 0.2) return 'mesh-mostly';
    return 'mixed';
  });

  const mqttPercent = $derived.by(() => {
    if (!transport) return 0;
    const total = transport.mqtt_count + transport.mesh_count;
    return total === 0 ? 0 : Math.round((transport.mqtt_count / total) * 100);
  });

  const batteryPct = $derived.by(() => {
    for (const [k, p] of latestMetrics) {
      if (k === 'battery_level') return Math.round(p.value);
    }
    return null;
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

<section class="node-page">
  {#if nodeLoading && !node}
    <div class="state-msg">// LOADING NODE...</div>
  {:else if nodeError && !node}
    <div class="state-msg error">// {nodeError.toUpperCase()}</div>
  {:else if node}
    <div class="grid">
      <div class="cell identity">
        <Panel title="NODE.IDENTITY" idx="01" sub={formatNodeId(node.node_num)}>
          {#snippet right()}
            <div class="id-right">
              {#if transportBadge}
                <span
                  class="transport-badge {transportBadge}"
                  title={`${transport?.mqtt_count ?? 0} via MQTT · ${transport?.mesh_count ?? 0} via mesh${transport?.last_mqtt ? ` · last MQTT ${formatTimestamp(transport.last_mqtt)}` : ''}`}
                >
                  {#if transportBadge === 'mqtt-only'}MQTT
                  {:else if transportBadge === 'mesh-only'}MESH
                  {:else}MQTT {mqttPercent}%
                  {/if}
                </span>
              {/if}
              <span class="status-dot" class:online={isOnline}>● {isOnline ? 'ONLINE' : 'OFFLINE'}</span>
            </div>
          {/snippet}
          <div class="id-body">
            <div class="id-head">
              <div class="short-chip">{node.short_name ?? '—'}</div>
              <div class="names">
                <div class="long-name">{node.long_name ?? 'Unnamed node'}</div>
                <div class="node-id">{formatNodeId(node.node_num)}</div>
              </div>
            </div>
            <div class="kpi-grid">
              <KV k="HW" value={node.hw_model ?? '—'} />
              <KV k="ROLE" value={node.role ?? '—'} />
              <KV k="FW" value={node.firmware_version ?? '—'} />
              <KV k="HOPS" value={node.hop_count ?? '—'} />
              <KV k="SNR" value={node.snr != null ? `${node.snr.toFixed(1)} dB` : '—'} tone="accent" />
              <KV k="RSSI" value={node.rssi != null ? `${node.rssi} dBm` : '—'} tone="accent2" />
              <KV k="BAT" value={batteryPct != null ? `${batteryPct}%` : '—'}
                  tone={batteryPct != null && batteryPct < 30 ? 'critical' : batteryPct != null && batteryPct < 50 ? 'alert' : 'accent'} />
              <KV k="LAST HEARD" value={formatLastHeard(node.last_heard)} />
              {#if transport && transport.mqtt_count + transport.mesh_count > 0}
                <KV
                  k="TRANSPORT"
                  value={`${transport.mesh_count} mesh / ${transport.mqtt_count} mqtt`}
                  tone={transportBadge === 'mqtt-only' || transportBadge === 'mqtt-mostly' ? 'alert' : 'accent'}
                />
              {/if}
            </div>
            {#if latestPosition}
              <NodeMiniMap
                latitude={latestPosition.latitude}
                longitude={latestPosition.longitude}
                altitude={latestPosition.altitude}
                serverTime={latestPosition.server_time}
                label={node.short_name ?? formatNodeId(node.node_num)}
              />
            {/if}
          </div>
        </Panel>
      </div>

      <div class="cell metrics">
        <Panel title="LATEST.METRICS" idx="02" sub="{latestMetrics.length} KINDS">
          {#if latestMetrics.length === 0}
            <div class="empty">// NO TELEMETRY RECORDED FOR THIS NODE</div>
          {:else}
            <div class="metric-grid">
              {#each latestMetrics as [kind, point] (kind)}
                <div class="metric">
                  <div class="metric-kind">{kind.replace(/_/g, '.').toUpperCase()}</div>
                  <div class="metric-value">{formatValue(kind, point.value)}</div>
                  <div class="metric-time">{formatTimestamp(point.timestamp)}</div>
                </div>
              {/each}
            </div>
          {/if}
        </Panel>
      </div>

      <div class="cell plots">
        <Panel title="METRIC.PLOTS" idx="03" sub="SELECT KINDS TO CHART">
          {#if availableKinds.length === 0}
            <div class="empty">// NO TELEMETRY DATA YET</div>
          {:else}
            <div class="kind-chips">
              {#each availableKinds as kind (kind)}
                <button
                  class="chip"
                  class:active={selectedChartKinds.has(kind)}
                  onclick={() => toggleChartKind(kind)}
                >
                  {kind.replace(/_/g, '.').toUpperCase()}
                </button>
              {/each}
            </div>
            {#if selectedChartKinds.size === 0}
              <div class="empty">// SELECT ONE OR MORE METRICS ABOVE TO PLOT</div>
            {:else}
              <div class="chart-stack">
                {#each [...selectedChartKinds] as kind (kind)}
                  {@const points = seriesByKind.get(kind) ?? []}
                  <div class="chart-block">
                    <div class="chart-title">{kind.replace(/_/g, '.').toUpperCase()}</div>
                    <TelemetryChart
                      {kind}
                      series={[{ nodeNum, name: node.short_name ?? node.long_name ?? formatNodeId(nodeNum), points }]}
                    />
                  </div>
                {/each}
              </div>
            {/if}
          {/if}
        </Panel>
      </div>

      <div class="cell topo">
        <Panel title="TRACEROUTE.TOPOLOGY" idx="04" sub={selectedTraceroute ? 'SELECTED ROUTE' : 'LATEST ROUTE'}>
          {#snippet right()}
            <div class="topo-ctl">
              <button
                class="view-btn"
                class:active={topologyView === 'graph'}
                onclick={() => (topologyView = 'graph')}
              >GRAPH</button>
              <button
                class="view-btn"
                class:active={topologyView === 'geo'}
                onclick={() => (topologyView = 'geo')}
              >GEO</button>
              {#if selectedTraceroute}
                <button class="reset-btn" onclick={() => (selectedTraceroute = null)}>LATEST ×</button>
              {/if}
            </div>
          {/snippet}
          {#if topologyView === 'graph'}
            <div class="topo-host">
              <NodeTraceroutes {nodeNum} override={selectedTraceroute} />
            </div>
          {:else}
            <div class="geo-wrap">
              <TracerouteGeoMap traceroute={selectedTraceroute ?? traceroutes[0] ?? null} />
            </div>
            <div class="caveat">
              // POSITIONS APPROXIMATE — EACH NODE PLACED AT NEAREST-IN-TIME POSITION REPORT.
              UNKNOWN NODES PLACED BETWEEN NEIGHBOURS (◌).
            </div>
          {/if}
        </Panel>
      </div>

      <div class="cell tr-list">
        <Panel title="TRACEROUTE.RELATIONS" idx="05" sub="{traceroutes.length} ROUTES">
          {#if traceroutes.length === 0}
            <div class="empty">// NO TRACEROUTES INVOLVING THIS NODE</div>
          {:else}
            <div class="table-scroll">
              <table class="tbl">
                <thead>
                  <tr><th>WHEN</th><th>FROM → TO</th><th>HOPS</th></tr>
                </thead>
                <tbody>
                  {#each traceroutes as tr (tr.id)}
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
        </Panel>
      </div>

      <div class="cell links">
        <Panel title="LINK.OBSERVATIONS" idx="06" sub="{links.length} LINKS">
          {#if links.length === 0}
            <div class="empty">// NO LINK DATA</div>
          {:else}
            <div class="table-scroll">
              <table class="tbl">
                <thead>
                  <tr><th>FROM</th><th>TO</th><th>SNR</th><th>RSSI</th><th>HOPS</th><th>SRC</th></tr>
                </thead>
                <tbody>
                  {#each links.slice(0, 50) as link, i (i)}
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
            </div>
          {/if}
        </Panel>
      </div>

      <div class="cell packets">
        <Panel title="PACKET.STREAM" idx="07" sub="RECENT PACKETS FROM THIS NODE">
          <NodeEventLog {nodeNum} />
        </Panel>
      </div>
    </div>
  {/if}
</section>

<style>
  .node-page {
    flex: 1;
    min-height: 0;
    min-width: 0;
    overflow-y: auto;
    padding: 12px;
    background: var(--bg);
  }

  .state-msg {
    font-family: var(--font-mono);
    font-size: 12px;
    color: var(--text-mute);
    letter-spacing: 1px;
    padding: 20px;
  }
  .state-msg.error { color: var(--critical); }

  .grid {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(0, 1fr);
    gap: 10px;
  }

  .cell { min-width: 0; display: flex; }
  .cell :global(.panel) { flex: 1; }
  .identity { grid-column: 1 / -1; }
  .metrics { grid-column: 1 / -1; }
  .plots { grid-column: 1 / -1; }
  .topo { grid-column: 1; }
  .tr-list { grid-column: 2; }
  .links { grid-column: 1 / -1; }
  .packets { grid-column: 1 / -1; }

  @media (max-width: 960px) {
    .topo, .tr-list { grid-column: 1 / -1; }
  }

  .id-body {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  .id-head {
    display: flex;
    align-items: center;
    gap: 12px;
  }

  .short-chip {
    font-family: var(--font-mono);
    font-size: 16px;
    font-weight: 700;
    letter-spacing: 1.5px;
    color: var(--accent);
    background: var(--panel-hi);
    border: 1px solid var(--accent);
    padding: 8px 12px;
    text-transform: uppercase;
  }

  .names {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }

  .long-name {
    font-family: var(--font-body);
    font-size: 16px;
    font-weight: 600;
    color: var(--text);
    letter-spacing: 0.3px;
  }

  .node-id {
    font-family: var(--font-mono);
    font-size: 11px;
    color: var(--text-mute);
    letter-spacing: 1px;
  }

  .status-dot {
    font-family: var(--font-mono);
    font-size: 10px;
    letter-spacing: 1.5px;
    color: var(--critical);
  }
  .status-dot.online { color: var(--accent); }

  .id-right {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .transport-badge {
    font-family: var(--font-mono);
    font-size: 9px;
    font-weight: 700;
    letter-spacing: 1.5px;
    padding: 3px 6px;
    border: 1px solid currentColor;
    white-space: nowrap;
    cursor: help;
  }
  .transport-badge.mqtt-only { color: var(--alert, #FFB800); }
  .transport-badge.mqtt-mostly { color: var(--alert, #FFB800); }
  .transport-badge.mixed { color: var(--accent-2, #00D2FD); }
  .transport-badge.mesh-mostly { color: var(--accent); }
  .transport-badge.mesh-only { color: var(--accent); }

  .kpi-grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(130px, 1fr));
    gap: 1px;
    background: var(--border);
  }

  .empty {
    font-family: var(--font-mono);
    font-size: 11px;
    color: var(--text-mute);
    letter-spacing: 1px;
    padding: 8px 0;
  }

  .metric-grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(150px, 1fr));
    gap: 1px;
    background: var(--border);
  }

  .metric {
    background: var(--panel);
    padding: 8px 10px;
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }

  .metric-kind {
    font-family: var(--font-mono);
    font-size: 9px;
    color: var(--text-mute);
    letter-spacing: 1.5px;
  }

  .metric-value {
    font-family: var(--font-mono);
    font-size: 16px;
    font-weight: 600;
    color: var(--text);
  }

  .metric-time {
    font-family: var(--font-mono);
    font-size: 9px;
    color: var(--text-mute);
    letter-spacing: 1px;
  }

  .kind-chips {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
    margin-bottom: 10px;
  }

  .chip {
    font-family: var(--font-mono);
    font-size: 10px;
    letter-spacing: 1.5px;
    padding: 4px 8px;
    background: var(--panel-hi);
    color: var(--text-dim);
    border: 1px solid var(--border);
    cursor: pointer;
    transition: color 0.1s, border-color 0.1s, background 0.1s;
  }
  .chip:hover { color: var(--text); border-color: var(--border-hi); }
  .chip.active {
    color: var(--bg);
    background: var(--accent);
    border-color: var(--accent);
  }

  .chart-stack {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }

  .chart-block {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .chart-title {
    font-family: var(--font-mono);
    font-size: 10px;
    letter-spacing: 1.5px;
    color: var(--accent);
  }

  .topo-ctl {
    display: flex;
    align-items: center;
    gap: 4px;
  }

  .view-btn,
  .reset-btn {
    font-family: var(--font-mono);
    font-size: 9px;
    letter-spacing: 1.5px;
    padding: 3px 8px;
    background: transparent;
    color: var(--text-dim);
    border: 1px solid var(--border);
    cursor: pointer;
    transition: color 0.1s, border-color 0.1s;
  }
  .view-btn:hover,
  .reset-btn:hover { color: var(--text); border-color: var(--border-hi); }
  .view-btn.active {
    color: var(--accent);
    border-color: var(--accent);
  }

  .topo-host {
    flex: 1;
    min-height: 420px;
  }

  .geo-wrap {
    width: 100%;
    height: 420px;
    background: var(--panel-hi);
    border: 1px solid var(--border);
  }

  .caveat {
    margin-top: 8px;
    font-family: var(--font-mono);
    font-size: 10px;
    line-height: 1.5;
    color: var(--text-mute);
    letter-spacing: 0.5px;
  }

  .table-scroll {
    max-height: 420px;
    overflow-y: auto;
  }

  .tbl {
    width: 100%;
    border-collapse: collapse;
    font-family: var(--font-mono);
    font-size: 11px;
  }

  .tbl th {
    position: sticky;
    top: 0;
    background: var(--panel);
    text-align: left;
    font-size: 9px;
    letter-spacing: 1.5px;
    color: var(--text-mute);
    padding: 6px 8px;
    border-bottom: 1px solid var(--border);
    font-weight: 600;
  }

  .tbl td {
    padding: 4px 8px;
    color: var(--text);
    vertical-align: top;
    border-bottom: 1px dashed var(--border);
  }

  .tbl tr.clickable { cursor: pointer; }
  .tbl tr.clickable:hover td { background: var(--panel-hi); }
  .tbl tr.selected td {
    background: var(--panel-hi);
    color: var(--accent);
    border-bottom-color: var(--accent);
  }

  .endpoints {
    display: flex;
    gap: 6px;
    align-items: baseline;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .arrow {
    color: var(--text-mute);
  }
</style>
