import { getContext } from 'svelte';
import type { WebSocketManager } from './websocket.svelte';
import type { MeshState } from './mesh.svelte';
import type { ChatState } from './chat.svelte';
import type { TelemetryState } from './telemetry.svelte';
import type { ConnectionStore } from './connection.svelte';

export function getWs() {
  return getContext<WebSocketManager>('ws');
}

export function getMesh() {
  return getContext<MeshState>('mesh');
}

export function getChat() {
  return getContext<ChatState>('chat');
}

export function getTelemetry() {
  return getContext<TelemetryState>('telemetry');
}

export function getConnection() {
  return getContext<ConnectionStore>('connection');
}
