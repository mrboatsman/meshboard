<script lang="ts">
  import MapView from '$lib/components/network/MapView.svelte';
  import NodeViewList from '$lib/components/network/NodeViewList.svelte';
  import Panel from '$lib/components/hud/Panel.svelte';
  import { getMap, getMesh } from '$lib/stores/context';
  import type { TimeWindow } from '$lib/stores/map.svelte';

  const mapState = getMap();
  const mesh = getMesh();

  const windowOptions: { value: TimeWindow; label: string }[] = [
    { value: '1h', label: '1H' },
    { value: '6h', label: '6H' },
    { value: '24h', label: '24H' },
    { value: '7d', label: '7D' },
    { value: 'all', label: 'ALL' },
  ];
</script>

<div class="page">
  <Panel title="TACTICAL.MAP" idx="01"
         sub={`${mapState.positionsList.length} NODES · ${mapState.traceroutesInWindow.length} ROUTES`}
         dense>
    <div class="surface">
      <MapView onSelectNode={(n) => mesh.selectNode(n)} selectedNode={mesh.drawerOpen ? mesh.selectedNodeId : null} />

      <!-- Top-left status badge -->
      <div class="overlay legend" aria-live="polite">
        <span class="led"></span>
        <span class="legend-label">LIVE</span>
        <span class="legend-sep">·</span>
        <span class="legend-stat">{mapState.positionsList.length} NODES</span>
        <span class="legend-sep">·</span>
        <span class="legend-stat">{mapState.traceroutesInWindow.length} ROUTES</span>
      </div>

      <!-- Bottom-left controls -->
      <div class="overlay controls">
        <span class="bracket tl"></span>
        <span class="bracket tr"></span>
        <span class="bracket bl"></span>
        <span class="bracket br"></span>
        <div class="ctrl-group">
          <span class="ctrl-label">WINDOW</span>
          <div class="seg">
            {#each windowOptions as opt (opt.value)}
              <button
                class="seg-btn"
                class:on={mapState.timeWindow === opt.value}
                onclick={() => (mapState.timeWindow = opt.value)}
              >
                {opt.label}
              </button>
            {/each}
          </div>
        </div>
        <div class="ctrl-group">
          <span class="ctrl-label">SOURCE</span>
          <div class="seg">
            <button class="seg-btn" class:on={mapState.showMesh} onclick={() => (mapState.showMesh = !mapState.showMesh)}>MESH</button>
            <button class="seg-btn" class:on={mapState.showMqtt} onclick={() => (mapState.showMqtt = !mapState.showMqtt)}>MQTT</button>
          </div>
        </div>
        <div class="ctrl-group">
          <span class="ctrl-label">LAYERS</span>
          <div class="seg">
            <button class="seg-btn" class:on={mapState.showRoutes} onclick={() => (mapState.showRoutes = !mapState.showRoutes)}>ROUTES</button>
            <button class="seg-btn" class:on={mapState.showFlows} onclick={() => (mapState.showFlows = !mapState.showFlows)}>FLOWS</button>
          </div>
        </div>
        <div class="ctrl-group">
          <span class="ctrl-label">PANEL</span>
          <div class="seg">
            <button class="seg-btn" class:on={mapState.showViewList} onclick={() => (mapState.showViewList = !mapState.showViewList)}>LIST</button>
          </div>
        </div>
      </div>

      {#if mapState.showViewList}
        <NodeViewList onSelectNode={(n) => mesh.selectNode(n)} />
      {/if}
    </div>
  </Panel>
</div>

<style>
  .page {
    flex: 1;
    min-height: 0;
    display: flex;
    padding: 12px;
  }
  .page :global(.panel) { flex: 1; }

  .surface {
    position: relative;
    flex: 1;
    min-height: 0;
    overflow: hidden;
  }

  .overlay {
    position: absolute;
    background: color-mix(in srgb, var(--panel) 88%, transparent);
    backdrop-filter: blur(6px);
    -webkit-backdrop-filter: blur(6px);
    z-index: 1;
    font-family: var(--font-mono);
    font-size: 10px;
    letter-spacing: 1.5px;
    color: var(--text-dim);
  }

  .legend {
    top: 12px;
    left: 12px;
    padding: 6px 10px;
    display: flex;
    align-items: center;
    gap: 8px;
    border: 1px solid var(--border);
  }
  .led {
    width: 7px;
    height: 7px;
    border-radius: 4px;
    background: var(--accent);
    box-shadow: 0 0 8px var(--accent);
    animation: pulse 2s ease-in-out infinite;
  }
  .legend-label { color: var(--accent); font-weight: 600; }
  .legend-sep { color: var(--text-mute); }
  .legend-stat { color: var(--text); }

  @keyframes pulse {
    0%, 100% { opacity: 1; }
    50% { opacity: 0.55; }
  }

  .controls {
    bottom: 12px;
    left: 12px;
    padding: 8px 12px;
    display: flex;
    flex-wrap: wrap;
    gap: 12px 18px;
    align-items: center;
    border: 1px solid var(--border);
  }
  .bracket {
    position: absolute;
    width: 8px;
    height: 8px;
    border-style: solid;
    border-color: var(--accent);
    border-width: 0;
    pointer-events: none;
  }
  .bracket.tl { top: 0; left: 0;  border-top-width: 1px; border-left-width: 1px; }
  .bracket.tr { top: 0; right: 0; border-top-width: 1px; border-right-width: 1px; }
  .bracket.bl { bottom: 0; left: 0;  border-bottom-width: 1px; border-left-width: 1px; }
  .bracket.br { bottom: 0; right: 0; border-bottom-width: 1px; border-right-width: 1px; }

  .ctrl-group {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .ctrl-label {
    font-size: 9px;
    color: var(--text-mute);
    letter-spacing: 1.5px;
  }

  .seg {
    display: flex;
    gap: 1px;
    background: var(--border);
  }
  .seg-btn {
    padding: 4px 10px;
    font-family: var(--font-mono);
    font-size: 10px;
    letter-spacing: 1px;
    font-weight: 600;
    background: var(--panel);
    color: var(--text-dim);
    cursor: pointer;
  }
  .seg-btn:hover { color: var(--text); }
  .seg-btn.on { background: var(--panel-hi); color: var(--accent); }

  @media (max-width: 768px) {
    .controls {
      z-index: 3;
    }
  }
</style>
