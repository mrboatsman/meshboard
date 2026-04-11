import type { Node, Message, TelemetryPoint, DeviceStatus } from './mesh';

export type WsEvent =
  | { type: 'new_message'; data: Message }
  | { type: 'telemetry'; data: TelemetryPoint }
  | { type: 'node_update'; data: Node }
  | { type: 'connection_status'; data: DeviceStatus };
