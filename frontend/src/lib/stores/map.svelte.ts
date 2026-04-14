import type { Position } from '$lib/types/mesh';
import type { TracerouteEvent } from '$lib/types/websocket';

const API_BASE = '';

export interface LinkEntry {
  from_node: number;
  to_node: number;
  snr: number | null;
  rssi: number | null;
  avg_snr: number | null;
  hop_count: number | null;
  source: string | null;
  count: number;
}

export type TimeWindow = '1h' | '6h' | '24h' | '7d' | 'all';

function windowCutoff(window: TimeWindow): Date | null {
  const now = Date.now();
  switch (window) {
    case '1h': return new Date(now - 3600_000);
    case '6h': return new Date(now - 6 * 3600_000);
    case '24h': return new Date(now - 24 * 3600_000);
    case '7d': return new Date(now - 7 * 24 * 3600_000);
    case 'all': return null;
  }
}

export class MapState {
  /** Latest known position per node_num. */
  latestPositions = $state<Map<number, Position>>(new Map());
  links = $state<LinkEntry[]>([]);
  traceroutes = $state<TracerouteEvent[]>([]);
  timeWindow = $state<TimeWindow>('24h');
  /** Source filters — both on means show everything. */
  showMesh = $state(true);
  showMqtt = $state(true);
  showRoutes = $state(true);
  loaded = $state(false);

  /** Incrementing tick + last-active node_num so consumers (MapView) can
   *  react to live activity without us having to own the MapLibre handle. */
  activityTick = $state(0);
  lastActiveNode = $state<number | null>(null);

  /** Mark a node as having just sent data. */
  pulse(nodeNum: number): void {
    this.lastActiveNode = nodeNum;
    this.activityTick += 1;
  }

  positionsList = $derived(
    [...this.latestPositions.values()].filter((p) =>
      p.via_mqtt ? this.showMqtt : this.showMesh,
    ),
  );

  traceroutesInWindow = $derived.by(() => {
    const cutoff = windowCutoff(this.timeWindow);
    if (!cutoff) return this.traceroutes;
    const ts = cutoff.getTime();
    return this.traceroutes.filter((t) => new Date(t.server_time).getTime() >= ts);
  });

  async loadLatest(): Promise<void> {
    try {
      const [posRes, linksRes, trRes] = await Promise.all([
        fetch(`${API_BASE}/api/map/positions/latest`),
        fetch(`${API_BASE}/api/links`),
        fetch(`${API_BASE}/api/traceroutes?limit=300`),
      ]);

      if (posRes.ok) {
        const { data } = (await posRes.json()) as { data: Position[] };
        const next = new Map<number, Position>();
        for (const p of data) next.set(p.node_num, p);
        this.latestPositions = next;
      }
      if (linksRes.ok) {
        const { data } = (await linksRes.json()) as { data: LinkEntry[] };
        this.links = data;
      }
      if (trRes.ok) {
        const { data } = (await trRes.json()) as { data: TracerouteEvent[] };
        this.traceroutes = data;
      }
      this.loaded = true;
    } catch (e) {
      console.error('Failed to load map data:', e);
    }
  }

  handleNewTraceroute(tr: TracerouteEvent): void {
    this.traceroutes = [tr, ...this.traceroutes].slice(0, 500);
  }

  handlePositionUpdate(p: Position): void {
    const existing = this.latestPositions.get(p.node_num);
    if (!existing || new Date(p.server_time) >= new Date(existing.server_time)) {
      this.latestPositions.set(p.node_num, p);
      this.latestPositions = new Map(this.latestPositions);
    }
  }

  async fetchHistory(
    nodeNum: number,
    opts: { from?: string; to?: string; limit?: number } = {},
  ): Promise<Position[]> {
    const params = new URLSearchParams({ node_num: String(nodeNum) });
    if (opts.from) params.set('from', opts.from);
    if (opts.to) params.set('to', opts.to);
    if (opts.limit) params.set('limit', String(opts.limit));
    const res = await fetch(`${API_BASE}/api/map/positions?${params.toString()}`);
    if (!res.ok) return [];
    const { data } = (await res.json()) as { data: Position[] };
    return data;
  }
}
