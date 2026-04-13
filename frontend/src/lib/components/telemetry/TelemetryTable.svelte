<script lang="ts">
  import type { TelemetryPoint, Node } from '$lib/types/mesh';
  import { formatTimestamp, formatNodeId } from '$lib/utils/format';
  import { getMesh } from '$lib/stores/context';
  import NodeLink from '$lib/components/shared/NodeLink.svelte';

  interface Props {
    points: TelemetryPoint[];
    nodeName?: string | null;
  }

  let { points, nodeName = null }: Props = $props();

  const mesh = getMesh();

  function getNodeName(nodeNum: number): string {
    if (nodeName) return nodeName;
    return mesh.nodes.get(nodeNum)?.long_name ?? formatNodeId(nodeNum);
  }

  function formatValue(kind: string, value: number): string {
    switch (kind) {
      case 'temperature': return `${value.toFixed(1)}\u00B0C`;
      case 'battery_level': return `${Math.round(value)}%`;
      case 'voltage': return `${value.toFixed(2)}V`;
      case 'barometric_pressure': return `${value.toFixed(1)} hPa`;
      case 'relative_humidity': return `${value.toFixed(1)}%`;
      case 'channel_utilization': return `${value.toFixed(1)}%`;
      case 'air_util_tx': return `${value.toFixed(1)}%`;
      case 'uptime_seconds': return `${Math.floor(value / 3600)}h ${Math.floor((value % 3600) / 60)}m`;
      case 'altitude': return `${value.toFixed(0)}m`;
      case 'speed': return `${value.toFixed(1)} km/h`;
      case 'heading': return `${value.toFixed(0)}\u00B0`;
      case 'latitude':
      case 'longitude': return value.toFixed(6);
      default: return value.toFixed(2);
    }
  }

  const sorted = $derived(
    [...points].sort((a, b) => new Date(b.server_time).getTime() - new Date(a.server_time).getTime()).slice(0, 50)
  );
</script>

<div class="table-container">
  <table>
    <thead>
      <tr>
        <th class="text-label-sm">TIMESTAMP</th>
        <th class="text-label-sm">METRIC</th>
        <th class="text-label-sm">VALUE</th>
        <th class="text-label-sm">NODE</th>
      </tr>
    </thead>
    <tbody>
      {#each sorted as point}
        <tr>
          <td class="text-mono">{formatTimestamp(point.server_time)}</td>
          <td class="text-label-sm kind">{point.kind.replace(/_/g, ' ')}</td>
          <td class="text-mono value">{formatValue(point.kind, point.value)}</td>
          <td class="text-mono"><NodeLink nodeNum={point.node_num}>{getNodeName(point.node_num)}</NodeLink></td>
        </tr>
      {/each}
      {#if sorted.length === 0}
        <tr>
          <td colspan="4" class="empty text-mono">// NO DATA</td>
        </tr>
      {/if}
    </tbody>
  </table>
</div>

<style>
  .table-container {
    overflow-x: auto;
  }

  table {
    width: 100%;
    border-collapse: collapse;
  }

  th {
    text-align: left;
    color: var(--on-surface-variant);
    padding: var(--space-2) var(--space-3);
    border-bottom: 1px solid var(--outline-variant);
  }

  td {
    padding: var(--space-2) var(--space-3);
    color: var(--on-surface);
    border-bottom: 1px solid var(--surface-container-high);
  }

  .kind {
    color: var(--on-surface-variant);
  }

  .value {
    color: var(--primary-container);
  }

  .empty {
    text-align: center;
    color: var(--on-surface-variant);
    opacity: 0.6;
    padding: var(--space-6);
  }
</style>
