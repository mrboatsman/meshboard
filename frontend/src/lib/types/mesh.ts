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

export interface ChannelInfo {
  index: number;
  name: string;
  message_count: number;
  last_message_at: string | null; // ISO 8601
}
