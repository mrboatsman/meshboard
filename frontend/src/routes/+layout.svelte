<script lang="ts">
  import '../app.css';
  import { setContext, onMount, onDestroy } from 'svelte';
  import Shell from '$lib/components/layout/Shell.svelte';
  import { WebSocketManager } from '$lib/stores/websocket.svelte';
  import { MeshState } from '$lib/stores/mesh.svelte';
  import { ChatState } from '$lib/stores/chat.svelte';
  import { TelemetryState } from '$lib/stores/telemetry.svelte';
  import { ConnectionStore } from '$lib/stores/connection.svelte';

  let { children } = $props();

  const ws = new WebSocketManager('ws://localhost:3000/api/ws');
  const mesh = new MeshState();
  const chat = new ChatState(mesh);
  const telemetry = new TelemetryState(mesh);
  const connection = new ConnectionStore();

  ws.on('new_message', (data) => mesh.handleMessage(data as any));
  ws.on('node_update', (data) => mesh.handleNodeUpdate(data as any));
  ws.on('telemetry', (data) => mesh.handleTelemetry(data as any));
  ws.on('connection_status', (data) => connection.update(data as any));

  setContext('ws', ws);
  setContext('mesh', mesh);
  setContext('chat', chat);
  setContext('telemetry', telemetry);
  setContext('connection', connection);

  onMount(() => {
    ws.connect();
    mesh.loadInitialData();
    connection.fetchStatus();
  });
  onDestroy(() => ws.destroy());
</script>

<Shell connectionState={connection.state}>
  {@render children()}
</Shell>
