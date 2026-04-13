<script lang="ts">
  import { getTelemetry, getMesh } from '$lib/stores/context';
  import type { TelemetryPoint } from '$lib/types/mesh';
  import TelemetryCard from '$lib/components/telemetry/TelemetryCard.svelte';
  import TimeRangeSelector from '$lib/components/telemetry/TimeRangeSelector.svelte';
  import TelemetryChart from '$lib/components/telemetry/TelemetryChart.svelte';
  import TelemetryTable from '$lib/components/telemetry/TelemetryTable.svelte';
  import ActivityTimeline from '$lib/components/telemetry/ActivityTimeline.svelte';
  import MetricDistribution from '$lib/components/telemetry/MetricDistribution.svelte';
  import Button from '$lib/components/shared/Button.svelte';

  const telemetry = getTelemetry();
  const mesh = getMesh();

  // Auto-select first kind if none selected
  $effect(() => {
    if (telemetry.selectedKind === null && telemetry.availableKinds.length > 0) {
      telemetry.selectKind(telemetry.availableKinds[0]);
    }
  });

  // Fetch telemetry for nodes when they're selected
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

  // Time filter
  function filterByTime(points: TelemetryPoint[]): TelemetryPoint[] {
    if (telemetry.timeRange === 'live') return points;
    const hours: Record<string, number> = { '1h': 1, '6h': 6, '12h': 12, '24h': 24 };
    const h = hours[telemetry.timeRange] ?? 24;
    const cutoff = Date.now() - h * 60 * 60 * 1000;
    return points.filter(p => new Date(p.server_time).getTime() >= cutoff);
  }

  // Build chart series: one series per selected node, filtered to the selected kind
  const chartSeries = $derived.by(() => {
    if (!telemetry.selectedKind || telemetry.selectedNodes.size === 0) return [];
    const kind = telemetry.selectedKind;
    const result: Array<{ nodeNum: number; name: string; points: TelemetryPoint[] }> = [];
    for (const nodeNum of telemetry.selectedNodes) {
      const allPoints = mesh.telemetry.get(nodeNum) ?? [];
      const kindPoints = filterByTime(allPoints.filter(p => p.kind === kind));
      if (kindPoints.length > 0) {
        const node = mesh.nodes.get(nodeNum);
        result.push({
          nodeNum,
          name: node?.long_name ?? `!${nodeNum.toString(16).padStart(8, '0')}`,
          points: kindPoints,
        });
      }
    }
    return result;
  });

  // All points for the table (selected kind, selected nodes)
  const tablePoints = $derived.by(() => {
    if (!telemetry.selectedKind) return [];
    const kind = telemetry.selectedKind;
    const points: TelemetryPoint[] = [];
    for (const nodeNum of telemetry.selectedNodes) {
      const allPoints = mesh.telemetry.get(nodeNum) ?? [];
      points.push(...filterByTime(allPoints.filter(p => p.kind === kind)));
    }
    return points.sort((a, b) => b.server_time.localeCompare(a.server_time)).slice(0, 100);
  });

  function formatKindLabel(kind: string): string {
    return kind.replace(/_/g, ' ');
  }
</script>

<div class="page">
  <header class="header">
    <h1 class="text-headline-lg title">TELEMETRY_LOG_DETAIL</h1>
    <TimeRangeSelector
      selected={telemetry.timeRange}
      onSelect={(r) => telemetry.setTimeRange(r as '1h' | '6h' | '12h' | '24h' | 'live')}
    />
  </header>

  <!-- Node activity timeline -->
  <section class="timeline-section">
    <ActivityTimeline />
  </section>

  <!-- Metric type distribution -->
  <section class="timeline-section">
    <MetricDistribution />
  </section>

  <div class="section-divider"></div>

  <!-- Step 1: Select a metric kind -->
  <section class="metric-picker">
    <span class="text-label-md section-label">SELECT METRIC</span>
    <div class="kind-buttons">
      {#each telemetry.availableKinds as kind}
        <button
          class="kind-btn text-label-sm"
          class:active={telemetry.selectedKind === kind}
          onclick={() => telemetry.selectKind(kind)}
        >
          {formatKindLabel(kind)}
        </button>
      {/each}
    </div>
  </section>

  {#if telemetry.selectedKind}
    <!-- Step 2: Select nodes that have this metric -->
    <section class="node-picker">
      <div class="node-picker-header">
        <span class="text-label-md section-label">
          NODES WITH {formatKindLabel(telemetry.selectedKind).toUpperCase()}
          <span class="count">({telemetry.nodesForKind.length})</span>
        </span>
        <div class="bulk-actions">
          <button class="text-action text-label-sm" onclick={() => telemetry.selectAllNodes()}>SELECT ALL</button>
          <button class="text-action text-label-sm" onclick={() => telemetry.deselectAllNodes()}>CLEAR</button>
        </div>
      </div>
      <div class="node-grid">
        {#each telemetry.nodesForKind as node}
          <button
            class="node-chip"
            class:selected={telemetry.selectedNodes.has(node.num)}
            onclick={() => telemetry.toggleNode(node.num)}
          >
            <span class="node-name text-body-sm">{node.name}</span>
            <span class="node-value text-mono">
              <TelemetryCard kind={telemetry.selectedKind} value={node.lastValue} inline />
            </span>
          </button>
        {/each}
      </div>
    </section>

    <!-- Chart: each selected node as a separate legend/series -->
    <section class="chart-section">
      <TelemetryChart series={chartSeries} kind={telemetry.selectedKind} />
    </section>

    <!-- Selected node metric cards row -->
    {#if telemetry.selectedNodes.size > 0 && telemetry.selectedKind}
      <section class="cards-row">
        {#each chartSeries as s}
          <div class="card-with-label">
            <TelemetryCard kind={telemetry.selectedKind} value={s.points[s.points.length - 1]?.value ?? 0} />
            <span class="card-node-name text-label-sm">{s.name}</span>
          </div>
        {/each}
      </section>
    {/if}

    <!-- Telemetry log table -->
    {#if tablePoints.length > 0}
      <section class="table-section">
        <h2 class="text-label-lg section-title">TELEMETRY LOG</h2>
        <TelemetryTable points={tablePoints} nodeName={null} />
      </section>
    {/if}
  {:else}
    <div class="empty-state">
      <p class="text-mono">// SELECT A METRIC TO BEGIN</p>
    </div>
  {/if}
</div>

<style>
  .page {
    display: flex;
    flex-direction: column;
    gap: var(--space-5);
  }

  .header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    flex-wrap: wrap;
    gap: var(--space-4);
  }

  .title { color: var(--on-surface); }

  .timeline-section {
    background: var(--surface-container-highest);
    padding: var(--space-5);
  }

  .section-divider {
    height: 2px;
    background: var(--surface-container-highest);
    opacity: 0.3;
  }

  .section-label {
    color: var(--on-surface-variant);
  }

  .count {
    color: var(--on-surface-variant);
    opacity: 0.6;
  }

  .section-title {
    color: var(--on-surface-variant);
    margin-bottom: var(--space-3);
  }

  /* Metric kind picker */
  .metric-picker {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
  }

  .kind-buttons {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
  }

  .kind-btn {
    background: var(--surface-container-highest);
    color: var(--on-surface-variant);
    border: none;
    padding: var(--space-2) var(--space-4);
    cursor: pointer;
    transition: background 0.15s, color 0.15s;
  }

  .kind-btn:hover {
    background: var(--surface-bright);
  }

  .kind-btn.active {
    background: var(--primary-container);
    color: var(--on-primary-container);
  }

  /* Node picker */
  .node-picker {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
  }

  .node-picker-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }

  .bulk-actions {
    display: flex;
    gap: var(--space-3);
  }

  .text-action {
    background: none;
    border: none;
    color: var(--primary-fixed-dim);
    cursor: pointer;
    padding: var(--space-1) var(--space-2);
  }

  .text-action:hover {
    color: var(--primary-container);
  }

  .node-grid {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
  }

  .node-chip {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    background: var(--surface-container-highest);
    border: none;
    padding: var(--space-2) var(--space-4);
    cursor: pointer;
    transition: background 0.15s;
  }

  .node-chip:hover {
    background: var(--surface-bright);
  }

  .node-chip.selected {
    background: var(--surface-bright);
    outline: 1px solid var(--primary-fixed-dim);
    outline-offset: -1px;
  }

  .node-name {
    color: var(--on-surface);
  }

  .node-value {
    color: var(--primary-container);
    font-size: 12px;
  }

  /* Chart */
  .chart-section {
    width: 100%;
  }

  /* Cards */
  .cards-row {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-3);
  }

  .card-with-label {
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
  }

  .card-node-name {
    color: var(--on-surface-variant);
    text-align: center;
  }

  .table-section {
    display: flex;
    flex-direction: column;
  }

  .empty-state {
    display: flex;
    align-items: center;
    justify-content: center;
    min-height: 200px;
  }

  .empty-state p {
    color: var(--primary-container);
    opacity: 0.7;
  }
</style>
