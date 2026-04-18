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

/**
 * A directional "something just happened" event MapView turns into a moving
 * dot. `kind` lets the consumer tint dots differently per packet type, and
 * `path` is the ordered hop sequence (length >= 2) from source to destination.
 */
export interface FlowEvent {
  id: number;
  kind: 'message' | 'telemetry' | 'position' | 'node_update' | 'traceroute';
  path: number[];
  serverTime: string;
}

const PREFS_STORAGE_KEY = 'meshboard:map:prefs';

interface MapPrefs {
  timeWindow?: TimeWindow;
  showMesh?: boolean;
  showMqtt?: boolean;
  showRoutes?: boolean;
  showFlows?: boolean;
  showViewList?: boolean;
}

function loadPrefs(): MapPrefs {
  if (typeof localStorage === 'undefined') return {};
  try {
    const raw = localStorage.getItem(PREFS_STORAGE_KEY);
    if (!raw) return {};
    return JSON.parse(raw) as MapPrefs;
  } catch {
    return {};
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
  /** Turn the live flow-animation layer on/off. */
  showFlows = $state(true);
  /** Toggle the "nodes in current viewport" sidebar. */
  showViewList = $state(false);

  constructor() {
    const p = loadPrefs();
    if (p.timeWindow) this.timeWindow = p.timeWindow;
    if (typeof p.showMesh === 'boolean') this.showMesh = p.showMesh;
    if (typeof p.showMqtt === 'boolean') this.showMqtt = p.showMqtt;
    if (typeof p.showRoutes === 'boolean') this.showRoutes = p.showRoutes;
    if (typeof p.showFlows === 'boolean') this.showFlows = p.showFlows;
    if (typeof p.showViewList === 'boolean') this.showViewList = p.showViewList;

    // Persist any toggle change to localStorage. $effect.root gives us an
    // effect lifecycle outside a component — no destroy call needed since
    // the store lives for the app lifetime.
    $effect.root(() => {
      $effect(() => {
        const prefs: MapPrefs = {
          timeWindow: this.timeWindow,
          showMesh: this.showMesh,
          showMqtt: this.showMqtt,
          showRoutes: this.showRoutes,
          showFlows: this.showFlows,
          showViewList: this.showViewList,
        };
        try {
          localStorage.setItem(PREFS_STORAGE_KEY, JSON.stringify(prefs));
        } catch {
          /* quota / private mode */
        }
      });
    });
  }
  /** node_num of the node currently hovered — either on the map or in the
   *  viewport list. Shared so hovering one side highlights the other. */
  hoveredNode = $state<number | null>(null);
  /** node_nums whose latest position lies within the current map bounds.
   *  Populated by MapView on map movement. */
  visibleNodeIds = $state<Set<number>>(new Set());
  loaded = $state(false);

  /** Incrementing tick + last-active node_num so consumers (MapView) can
   *  react to live activity without us having to own the MapLibre handle. */
  activityTick = $state(0);
  lastActiveNode = $state<number | null>(null);

  /** The latest flow event — incremented whenever a new packet-direction
   *  animation should be dispatched. Consumers read via $effect on `flowTick`. */
  flowTick = $state(0);
  lastFlow = $state<FlowEvent | null>(null);
  private flowCounter = 0;

  /** Mark a node as having just sent data. */
  pulse(nodeNum: number): void {
    this.lastActiveNode = nodeNum;
    this.activityTick += 1;
  }

  /** Publish a directional flow. `path` must be [source, ..., destination].
   *  Lengths < 2 are dropped — nothing to animate. */
  emitFlow(event: Omit<FlowEvent, 'id'>): void {
    if (event.path.length < 2) return;
    this.flowCounter += 1;
    const full: FlowEvent = { ...event, id: this.flowCounter };
    this.lastFlow = full;
    this.flowTick += 1;
  }

  /** Emit animation(s) for a packet originating at `source`. When `target` is
   *  broadcast (or omitted) we fan out to all known neighbors that have a
   *  position on the map, so users see the packet radiating outward. */
  emitPacketFlow(
    source: number,
    kind: FlowEvent['kind'],
    target?: number | null,
  ): void {
    const BROADCAST = 0xffffffff;
    if (!this.latestPositions.has(source)) return;
    const now = new Date().toISOString();
    if (target != null && target !== BROADCAST && target !== 0) {
      if (!this.latestPositions.has(target)) return;
      this.emitFlow({ kind, path: [source, target], serverTime: now });
      return;
    }
    const neighbors = new Set<number>();
    for (const l of this.links) {
      if (l.from_node === source && this.latestPositions.has(l.to_node)) neighbors.add(l.to_node);
      if (l.to_node === source && this.latestPositions.has(l.from_node)) neighbors.add(l.from_node);
    }
    for (const n of neighbors) {
      this.emitFlow({ kind, path: [source, n], serverTime: now });
    }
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
    // Animate the forward path if we have any hops.
    this.emitFlow({
      kind: 'traceroute',
      path: [tr.from_node, ...tr.route, tr.to_node],
      serverTime: tr.server_time,
    });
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
