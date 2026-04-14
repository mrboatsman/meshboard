import type { Node, Message, TelemetryPoint, DeviceStatus, Position } from './mesh';

export interface TracerouteEvent {
  id: number;
  from_node: number;
  to_node: number;
  route: number[];
  snr_towards: number[];
  route_back: number[];
  snr_back: number[];
  server_time: string;
}

export type WsEvent =
  | { type: 'new_message'; data: Message }
  | { type: 'telemetry'; data: TelemetryPoint }
  | { type: 'node_update'; data: Node }
  | { type: 'connection_status'; data: DeviceStatus }
  | { type: 'new_traceroute'; data: TracerouteEvent }
  | { type: 'position_update'; data: Position }
  | {
      type: 'tile_download_progress';
      data: { phase: string; done: number; total: number; message: string | null };
    };
