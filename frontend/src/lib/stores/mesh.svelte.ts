import type { Node, Message, TelemetryPoint, ChannelInfo } from '$lib/types/mesh';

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
  loaded = $state(false);

  /** Nodes heard within the last 30 minutes (2× default telemetry interval). */
  onlineNodes = $derived.by(() => {
    const cutoff = Date.now() - 30 * 60 * 1000;
    return [...this.nodes.values()].filter((n) => {
      if (!n.last_heard) return false;
      return new Date(n.last_heard).getTime() >= cutoff;
    });
  });
  onlineCount = $derived(this.onlineNodes.length);
  nodeCount = $derived(this.nodes.size);
  latestMessages = $derived(this.messages.slice(-100));

  /** Load initial data from the REST API (nodes, messages, telemetry already in DB). */
  async loadInitialData(): Promise<void> {
    try {
      const [nodesRes, messagesRes, telemetryRes, channelsRes] = await Promise.all([
        fetch(`${API_BASE}/api/nodes`),
        fetch(`${API_BASE}/api/messages?limit=200`),
        fetch(`${API_BASE}/api/telemetry?limit=1000`),
        fetch(`${API_BASE}/api/channels`),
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

      this.loaded = true;
    } catch (e) {
      console.error('Failed to load initial data:', e);
    }
  }

  handleNodeUpdate(node: Node): void {
    this.nodes.set(node.node_num, node);
    this.nodes = new Map(this.nodes);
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
