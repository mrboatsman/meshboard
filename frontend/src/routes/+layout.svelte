<script lang="ts">
  import '../app.css';
  import { setContext, onMount, onDestroy } from 'svelte';
  import Shell from '$lib/components/layout/Shell.svelte';
  import { WebSocketManager } from '$lib/stores/websocket.svelte';
  import { MeshState } from '$lib/stores/mesh.svelte';
  import { ChatState } from '$lib/stores/chat.svelte';
  import { TelemetryState } from '$lib/stores/telemetry.svelte';
  import { ConnectionStore } from '$lib/stores/connection.svelte';
  import { MapState } from '$lib/stores/map.svelte';

  let { children } = $props();

  // Same-origin WebSocket: in dev this goes through vite's proxy on :5173,
  // in production it hits the Rust backend that's serving the frontend too.
  const wsUrl =
    typeof window !== 'undefined'
      ? `${window.location.protocol === 'https:' ? 'wss' : 'ws'}://${window.location.host}/api/ws`
      : '';
  const ws = new WebSocketManager(wsUrl);
  const mesh = new MeshState();
  const chat = new ChatState(mesh);
  const telemetry = new TelemetryState(mesh);
  const connection = new ConnectionStore();
  const mapState = new MapState();

  ws.on('new_message', (data) => {
    const m = data as any;
    mesh.handleMessage(m);
    mapState.pulse(m.from_node);
  });
  ws.on('node_update', (data) => {
    const n = data as any;
    mesh.handleNodeUpdate(n);
    mapState.pulse(n.node_num);
  });
  ws.on('telemetry', (data) => {
    const t = data as any;
    mesh.handleTelemetry(t);
    mapState.pulse(t.node_num);
  });
  ws.on('connection_status', (data) => connection.update(data as any));
  ws.on('position_update', (data) => {
    const p = data as any;
    mapState.handlePositionUpdate(p);
    mapState.pulse(p.node_num);
  });
  ws.on('new_traceroute', (data) => {
    const t = data as any;
    mapState.handleNewTraceroute(t);
    mapState.pulse(t.from_node);
  });

  setContext('ws', ws);
  setContext('mesh', mesh);
  setContext('chat', chat);
  setContext('telemetry', telemetry);
  setContext('connection', connection);
  setContext('map', mapState);

  onMount(() => {
    ws.connect();
    mesh.loadInitialData();
    mapState.loadLatest();
    connection.fetchStatus();
  });
  onDestroy(() => ws.destroy());
</script>

<Shell connectionState={connection.state}>
  {@render children()}
</Shell>
