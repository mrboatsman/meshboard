import type { Node, Message, TelemetryPoint, ChannelInfo, Position } from '$lib/types/mesh';
import type { TracerouteEvent } from '$lib/types/websocket';

const API_BASE = '';

export interface TrafficEntry {
  nodeNum: number;
  type: string;
  snr: number;
  rssi: number;
  time: string;
  /** The raw event payload for the detail modal. */
  raw: Record<string, unknown>;
}

export class MeshState {
  nodes = $state<Map<number, Node>>(new Map());
  messages = $state<Message[]>([]);
  telemetry = $state<Map<number, TelemetryPoint[]>>(new Map());
  recentTraffic = $state<TrafficEntry[]>([]);
  /** Device-configured channels (incl. empty ones). Fetched once on load. */
  configuredChannels = $state<ChannelInfo[]>([]);
  /** Our own connected-device node_num (from MyInfo, persisted server-side). */
  myNodeNum = $state<number | null>(null);
  loaded = $state(false);

  /** Persistent NodeDrawer state — follows the user across HUD screens. */
  selectedNodeId = $state<number | null>(null);
  drawerOpen = $state(false);

  selectNode(nodeNum: number): void {
    this.selectedNodeId = nodeNum;
    this.drawerOpen = true;
  }

  closeDrawer(): void {
    this.drawerOpen = false;
  }

  onlineNodes = $derived([...this.nodes.values()]);
  nodeCount = $derived(this.nodes.size);
  latestMessages = $derived(this.messages.slice(-100));

  /** Load initial data from the REST API (nodes, messages, telemetry already in DB). */
  async loadInitialData(): Promise<void> {
    try {
      const [nodesRes, messagesRes, telemetryRes, channelsRes, myNodeRes] = await Promise.all([
        fetch(`${API_BASE}/api/nodes`),
        fetch(`${API_BASE}/api/messages?limit=200`),
        fetch(`${API_BASE}/api/telemetry?limit=1000`),
        fetch(`${API_BASE}/api/channels`),
        fetch(`${API_BASE}/api/my-node`),
      ]);

      if (nodesRes.ok) {
        const { data } = await nodesRes.json();
        const nodeMap = new Map<number, Node>();
        for (const node of data) {
          nodeMap.set(node.node_num, node);
        }
        this.nodes = nodeMap;
      }

      if (messagesRes.ok) {
        const { data } = await messagesRes.json();
        // API returns newest first, we want chronological (oldest first) for chat
        this.messages = (data as Message[]).reverse();
      }

      if (telemetryRes.ok) {
        const { data } = await telemetryRes.json();
        const telMap = new Map<number, TelemetryPoint[]>();
        for (const point of data) {
          const existing = telMap.get(point.node_num) ?? [];
          existing.push(point);
          telMap.set(point.node_num, existing);
        }
        this.telemetry = telMap;
      }

      if (channelsRes.ok) {
        const { data } = await channelsRes.json();
        this.configuredChannels = data as ChannelInfo[];
      }

      if (myNodeRes.ok) {
        const { data } = await myNodeRes.json();
        this.myNodeNum = (data?.node_num as number | null) ?? null;
      }

      this.loaded = true;
    } catch (e) {
      console.error('Failed to load initial data:', e);
    }
  }

  handleNodeUpdate(node: Node): void {
    this.nodes.set(node.node_num, node);
    this.nodes = new Map(this.nodes);
    this.addTraffic({
      nodeNum: node.node_num,
      type: 'NODE_INFO',
      snr: node.snr ?? 0,
      rssi: node.rssi ?? 0,
      time: node.last_heard ?? new Date().toISOString(),
      raw: node as unknown as Record<string, unknown>,
    });
  }

  recordPosition(pos: Position): void {
    this.addTraffic({
      nodeNum: pos.node_num,
      type: 'POSITION',
      snr: 0,
      rssi: 0,
      time: pos.server_time ?? new Date().toISOString(),
      raw: pos as unknown as Record<string, unknown>,
    });
  }

  recordTraceroute(tr: TracerouteEvent): void {
    this.addTraffic({
      nodeNum: tr.from_node,
      type: 'TRACEROUTE',
      snr: 0,
      rssi: 0,
      time: tr.server_time ?? new Date().toISOString(),
      raw: tr as unknown as Record<string, unknown>,
    });
  }

  handleMessage(msg: Message): void {
    this.messages = [...this.messages, msg];
    if (this.messages.length > 5000) {
      this.messages = this.messages.slice(-5000);
    }
    this.addTraffic({
      nodeNum: msg.from_node,
      type: 'TEXT_MESSAGE',
      snr: msg.snr ?? 0,
      rssi: msg.rssi ?? 0,
      time: msg.server_time,
      raw: msg as unknown as Record<string, unknown>,
    });
  }

  handleTelemetry(point: TelemetryPoint): void {
    const existing = this.telemetry.get(point.node_num) ?? [];
    existing.push(point);
    this.telemetry.set(point.node_num, existing);
    this.telemetry = new Map(this.telemetry);

    const kindLabel = point.kind.includes('latitude') || point.kind.includes('longitude')
      ? 'POSITION_UPDATE'
      : `TELEMETRY_${point.kind.toUpperCase()}`;
    this.addTraffic({
      nodeNum: point.node_num,
      type: kindLabel,
      snr: 0,
      rssi: 0,
      time: point.server_time,
      raw: point as unknown as Record<string, unknown>,
    });
  }

  private addTraffic(entry: TrafficEntry): void {
    this.recentTraffic = [entry, ...this.recentTraffic].slice(0, 50);
  }
}
