import type { TelemetryPoint } from '$lib/types/mesh';
import type { MeshState } from './mesh.svelte';

export class TelemetryState {
  private mesh: MeshState;

  /** The single metric kind being viewed (e.g., "temperature"). */
  selectedKind = $state<string | null>(null);
  /** Which nodes are selected for plotting (multiple). */
  selectedNodes = $state<Set<number>>(new Set());
  timeRange = $state<'1h' | '6h' | '12h' | '24h' | 'live'>('24h');

  constructor(mesh: MeshState) {
    this.mesh = mesh;
  }

  /** All metric kinds seen across all nodes. */
  availableKinds = $derived.by(() => {
    const kinds = new Set<string>();
    for (const [, points] of this.mesh.telemetry) {
      for (const p of points) kinds.add(p.kind);
    }
    return [...kinds].sort();
  });

  /** Nodes that have reported the currently selected metric kind. */
  nodesForKind = $derived.by(() => {
    if (!this.selectedKind) return [];
    const result: Array<{ num: number; name: string; lastValue: number }> = [];
    for (const [nodeNum, points] of this.mesh.telemetry) {
      const matching = points.filter(p => p.kind === this.selectedKind);
      if (matching.length > 0) {
        const node = this.mesh.nodes.get(nodeNum);
        const name = node?.long_name ?? `!${nodeNum.toString(16).padStart(8, '0')}`;
        result.push({
          num: nodeNum,
          name,
          lastValue: matching[matching.length - 1].value,
        });
      }
    }
    return result.sort((a, b) => a.name.localeCompare(b.name));
  });

  /** All nodes with any telemetry data (for the kind selector to know what's available). */
  nodesWithTelemetry = $derived.by(() => [...this.mesh.telemetry.keys()]);

  selectKind(kind: string): void {
    this.selectedKind = kind;
    // Reset node selection — user picks new nodes for this metric
    this.selectedNodes = new Set();
  }

  toggleNode(nodeNum: number): void {
    const next = new Set(this.selectedNodes);
    if (next.has(nodeNum)) next.delete(nodeNum);
    else next.add(nodeNum);
    this.selectedNodes = next;
  }

  selectAllNodes(): void {
    this.selectedNodes = new Set(this.nodesForKind.map(n => n.num));
  }

  deselectAllNodes(): void {
    this.selectedNodes = new Set();
  }

  setTimeRange(range: '1h' | '6h' | '12h' | '24h' | 'live'): void {
    this.timeRange = range;
  }
}
