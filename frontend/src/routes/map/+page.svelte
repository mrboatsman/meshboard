<script lang="ts">
  import MapView from '$lib/components/network/MapView.svelte';
  import { getMap, getMesh } from '$lib/stores/context';
  import type { TimeWindow } from '$lib/stores/map.svelte';

  const mapState = getMap();
  const mesh = getMesh();

  let selectedNode = $state<number | null>(null);

  const windowOptions: { value: TimeWindow; label: string }[] = [
    { value: '1h', label: '1H' },
    { value: '6h', label: '6H' },
    { value: '24h', label: '24H' },
    { value: '7d', label: '7D' },
    { value: 'all', label: 'ALL' },
  ];

  const selected = $derived(
    selectedNode !== null ? (mesh.nodes.get(selectedNode) ?? null) : null,
  );
  const selectedPos = $derived(
    selectedNode !== null ? (mapState.latestPositions.get(selectedNode) ?? null) : null,
  );

  function fmtCoord(v: number): string {
    return v.toFixed(6);
  }

  function fmtTime(iso: string): string {
    return new Date(iso).toLocaleString();
  }
</script>

<div class="map-page">
  <div class="map-surface">
    <MapView onSelectNode={(n) => (selectedNode = n)} {selectedNode} />

    <div class="legend">
      <span class="label-sm">LIVE · {mapState.positionsList.length} NODES · {mapState.traceroutesInWindow.length} ROUTES</span>
    </div>

    <div class="time-window">
      <span class="label-sm">WINDOW</span>
      {#each windowOptions as opt}
        <button
          class="win-btn"
          class:active={mapState.timeWindow === opt.value}
          onclick={() => (mapState.timeWindow = opt.value)}
        >
          {opt.label}
        </button>
      {/each}
      <span class="label-sm divider">SOURCE</span>
      <button
        class="win-btn"
        class:active={mapState.showMesh}
        onclick={() => (mapState.showMesh = !mapState.showMesh)}
      >
        MESH
      </button>
      <button
        class="win-btn"
        class:active={mapState.showMqtt}
        onclick={() => (mapState.showMqtt = !mapState.showMqtt)}
      >
        MQTT
      </button>
      <span class="label-sm divider">LAYERS</span>
      <button
        class="win-btn"
        class:active={mapState.showRoutes}
        onclick={() => (mapState.showRoutes = !mapState.showRoutes)}
      >
        ROUTES
      </button>
    </div>
  </div>

  {#if selected && selectedPos}
    <aside class="detail">
      <header>
        <span class="short">{selected.short_name ?? '----'}</span>
        <a class="long link" href={`/nodes/${selected.node_num}`}>
          {selected.long_name ?? `!${selected.node_num.toString(16)}`}
        </a>
        <button class="close" onclick={() => (selectedNode = null)} aria-label="Close">×</button>
      </header>
      <dl>
        <dt>ROLE</dt>
        <dd>{selected.role ?? '—'}</dd>
        <dt>LAT</dt>
        <dd class="mono">{fmtCoord(selectedPos.latitude)}</dd>
        <dt>LON</dt>
        <dd class="mono">{fmtCoord(selectedPos.longitude)}</dd>
        {#if selectedPos.altitude != null}
          <dt>ALT</dt>
          <dd class="mono">{selectedPos.altitude.toFixed(0)} m</dd>
        {/if}
        <dt>SEEN</dt>
        <dd>{fmtTime(selectedPos.server_time)}</dd>
      </dl>
    </aside>
  {/if}
</div>

<style>
  .map-page {
    position: relative;
    display: flex;
    height: 100%;
    min-height: calc(100vh - 120px);
    gap: var(--space-4);
  }

  .map-surface {
    flex: 1;
    position: relative;
    background: var(--surface-container);
    min-height: 500px;
  }

  .legend {
    position: absolute;
    top: var(--space-3);
    left: var(--space-3);
    padding: var(--space-2) var(--space-3);
    background: rgb(10 14 20 / 0.8);
    backdrop-filter: blur(8px);
    z-index: 1;
  }

  .label-sm {
    font-family: var(--font-headline);
    font-size: 10px;
    letter-spacing: 1px;
    text-transform: uppercase;
    color: var(--on-surface-variant);
  }

  .detail {
    width: 280px;
    background: var(--surface-container-high);
    padding: var(--space-4);
    font-family: var(--font-body);
  }

  .detail header {
    display: flex;
    align-items: baseline;
    gap: var(--space-2);
    margin-bottom: var(--space-4);
  }

  .short {
    font-family: var(--font-headline);
    font-size: 14px;
    letter-spacing: 1px;
    color: var(--primary-fixed-dim);
  }

  .long {
    font-size: 12px;
    color: var(--on-surface-variant);
    flex: 1;
  }

  .link {
    text-decoration: none;
    border-bottom: 1px dotted color-mix(in srgb, var(--on-surface-variant) 50%, transparent);
    transition: color 0.15s, border-color 0.15s;
  }
  .link:hover {
    color: var(--primary-fixed-dim);
    border-bottom-color: var(--primary-fixed-dim);
  }

  .close {
    background: transparent;
    border: none;
    color: var(--on-surface-variant);
    font-size: 20px;
    cursor: pointer;
    padding: 0 4px;
    line-height: 1;
  }
  .close:hover {
    color: var(--on-surface);
  }

  dl {
    display: grid;
    grid-template-columns: 70px 1fr;
    gap: var(--space-2) var(--space-3);
    margin: 0;
  }

  dt {
    font-family: var(--font-headline);
    font-size: 10px;
    letter-spacing: 1px;
    color: var(--on-surface-variant);
    align-self: center;
  }

  dd {
    margin: 0;
    font-size: 13px;
    color: var(--on-surface);
  }

  .mono {
    font-family: var(--font-mono, ui-monospace, monospace);
  }

  .time-window {
    position: absolute;
    bottom: var(--space-3);
    left: var(--space-3);
    display: flex;
    align-items: center;
    gap: var(--space-2);
    padding: var(--space-2) var(--space-3);
    background: rgb(10 14 20 / 0.8);
    backdrop-filter: blur(8px);
    z-index: 1;
  }

  .win-btn {
    background: transparent;
    border: 1px solid color-mix(in srgb, var(--outline-variant) 20%, transparent);
    color: var(--on-surface-variant);
    font-family: var(--font-headline);
    font-size: 10px;
    letter-spacing: 1px;
    padding: 4px 8px;
    cursor: pointer;
    transition: color 0.15s, border-color 0.15s;
  }
  .win-btn:hover {
    color: var(--on-surface);
  }
  .win-btn.active {
    color: var(--primary-fixed-dim);
    border-color: var(--primary-fixed-dim);
  }
  .divider {
    margin-left: var(--space-2);
    padding-left: var(--space-2);
    border-left: 1px solid color-mix(in srgb, var(--outline-variant) 25%, transparent);
  }
</style>
