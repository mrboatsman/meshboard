export interface Node {
  node_num: number;
  long_name: string | null;
  short_name: string | null;
  hw_model: string | null;
  firmware_version: string | null;
  role: string | null;
  hop_count: number | null;
  last_heard: string | null; // ISO 8601
  snr: number | null;
  rssi: number | null;
}

export interface Message {
  id: number;
  packet_id: number;
  from_node: number;
  to_node: number;
  from_long_name: string | null;
  from_short_name: string | null;
  channel: number;
  text: string;
  rx_time: string; // ISO 8601
  server_time: string; // ISO 8601
  snr: number | null;
  rssi: number | null;
  hop_limit: number | null;
  hop_start: number | null;
}

export interface TelemetryPoint {
  id: number;
  node_num: number;
  timestamp: string; // ISO 8601
  server_time: string; // ISO 8601
  kind: string;
  value: number;
}

export type ConnectionState = 'disconnected' | 'scanning' | 'connecting' | 'connected' | 'reconnecting';

export interface DeviceStatus {
  state: ConnectionState;
  device_id: string | null;
  device_name: string | null;
  connected_since: string | null; // ISO 8601
  reconnect_attempts: number;
}

export interface Position {
  id: number;
  node_num: number;
  timestamp: string; // ISO 8601
  server_time: string; // ISO 8601
  latitude: number;
  longitude: number;
  altitude: number | null;
  ground_speed: number | null;
  ground_track: number | null;
  precision_bits: number | null;
  via_mqtt: boolean;
}

/**
 * Event log entry for a node, produced by `/api/nodes/{n}/events`. `payload`
 * is a tagged union keyed by `type` — consumers switch on `payload.type` to
 * pick the right renderer. Unknown/encrypted packets still produce an entry
 * with portnum headers but a minimal payload.
 */
export interface NodeEvent {
  id: number;
  packet_id: number;
  portnum: number | null;
  portnum_label: string;
  from_node: number;
  to_node: number;
  server_time: string;
  rx_time: string | null;
  via_mqtt: boolean;
  snr: number | null;
  rssi: number | null;
  hop_limit: number | null;
  hop_start: number | null;
  payload: NodeEventPayload;
}

export type NodeEventPayload =
  | { type: 'text'; text: string; channel: number }
  | { type: 'telemetry'; time: number; metrics: TelemetryMetrics }
  | {
      type: 'position';
      latitude: number | null;
      longitude: number | null;
      altitude: number | null;
      ground_speed: number | null;
      ground_track: number | null;
      precision_bits: number | null;
      sats_in_view: number | null;
      time: number;
    }
  | {
      type: 'nodeinfo';
      long_name: string;
      short_name: string;
      hw_model: number;
      role: number;
      is_licensed: boolean;
    }
  | {
      type: 'neighborinfo';
      node_broadcast_interval_secs: number;
      neighbors: { node_id: number; snr: number }[];
    }
  | {
      type: 'traceroute';
      route: number[];
      snr_towards: number[];
      route_back: number[];
      snr_back: number[];
    }
  | { type: 'routing' }
  | { type: 'admin' }
  | { type: 'encrypted' }
  | { type: 'raw'; portnum: number; bytes_len: number }
  | { type: 'unknown' };

export type TelemetryMetrics =
  | {
      variant: 'device';
      battery_level: number | null;
      voltage: number | null;
      channel_utilization: number | null;
      air_util_tx: number | null;
      uptime_seconds: number | null;
    }
  | {
      variant: 'environment';
      temperature: number | null;
      relative_humidity: number | null;
      barometric_pressure: number | null;
      gas_resistance: number | null;
      voltage: number | null;
      current: number | null;
    }
  | {
      variant: 'power';
      ch1_voltage: number | null;
      ch1_current: number | null;
      ch2_voltage: number | null;
      ch2_current: number | null;
      ch3_voltage: number | null;
      ch3_current: number | null;
    }
  | {
      variant: 'air_quality';
      pm10_standard: number | null;
      pm25_standard: number | null;
      pm100_standard: number | null;
    }
  | { variant: 'other' };

export interface ChannelInfo {
  index: number;
  name: string;
  message_count: number;
  last_message_at: string | null; // ISO 8601
}
