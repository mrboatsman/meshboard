<script lang="ts">
  import '../app.css';
  import { setContext, onMount, onDestroy } from 'svelte';
  import Shell from '$lib/components/hud/Shell.svelte';
  import NodeDrawer from '$lib/components/hud/NodeDrawer.svelte';
  import { WebSocketManager } from '$lib/stores/websocket.svelte';
  import { MeshState } from '$lib/stores/mesh.svelte';
  import { ChatState } from '$lib/stores/chat.svelte';
  import { TelemetryState } from '$lib/stores/telemetry.svelte';
  import { ConnectionStore } from '$lib/stores/connection.svelte';
  import { MapState } from '$lib/stores/map.svelte';

  let { children } = $props();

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
    mapState.emitPacketFlow(m.from_node, 'message', m.to_node);
  });
  ws.on('node_update', (data) => {
    const n = data as any;
    mesh.handleNodeUpdate(n);
    mapState.pulse(n.node_num);
    mapState.emitPacketFlow(n.node_num, 'node_update');
  });
  ws.on('telemetry', (data) => {
    const t = data as any;
    mesh.handleTelemetry(t);
    mapState.pulse(t.node_num);
    mapState.emitPacketFlow(t.node_num, 'telemetry');
  });
  ws.on('connection_status', (data) => connection.update(data as any));
  ws.on('position_update', (data) => {
    const p = data as any;
    mapState.handlePositionUpdate(p);
    mesh.recordPosition(p);
    mapState.pulse(p.node_num);
    mapState.emitPacketFlow(p.node_num, 'position');
  });
  ws.on('new_traceroute', (data) => {
    const t = data as any;
    mapState.handleNewTraceroute(t);
    mesh.recordTraceroute(t);
    mapState.pulse(t.from_node);
    // handleNewTraceroute already emits a full-path flow.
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

<Shell>
  <div class="stage">
    <div class="stage-main">
      {@render children()}
    </div>
    {#if mesh.drawerOpen}
      <NodeDrawer nodeNum={mesh.selectedNodeId} onClose={() => mesh.closeDrawer()} />
    {/if}
  </div>
</Shell>

<style>
  .stage {
    flex: 1;
    display: flex;
    min-height: 0;
    min-width: 0;
    overflow: hidden;
  }
  .stage-main {
    flex: 1;
    min-width: 0;
    min-height: 0;
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }

  @media (max-width: 768px) {
    .stage {
      overflow: visible;
      min-height: auto;
    }
    .stage-main {
      overflow: visible;
      min-height: auto;
    }
  }
</style>
