<script lang="ts">
  import { onMount, onDestroy } from 'svelte';
  import maplibregl, { type Map as MlMap } from 'maplibre-gl';
  import 'maplibre-gl/dist/maplibre-gl.css';
  import { Protocol } from 'pmtiles';
  import { noLabels } from 'protomaps-themes-base';

  interface Props {
    latitude: number;
    longitude: number;
    altitude: number | null;
    serverTime: string;
    label: string;
  }

  let { latitude, longitude, altitude, serverTime, label }: Props = $props();

  const pmtilesProtocol = new Protocol();
  maplibregl.addProtocol('pmtiles', pmtilesProtocol.tile);

  const BASEMAP_URL = `${window.location.origin}/api/tiles/basemap.pmtiles`;
  const basemapStyle: maplibregl.StyleSpecification = {
    version: 8,
    sources: {
      protomaps: {
        type: 'vector',
        url: `pmtiles://${BASEMAP_URL}`,
      },
    },
    layers: noLabels('protomaps', 'dark'),
  };

  let container: HTMLDivElement;
  let map: MlMap | null = null;
  let marker: maplibregl.Marker | null = null;
  let expanded = $state(false);

  function buildMap() {
    map = new maplibregl.Map({
      container,
      style: basemapStyle,
      center: [longitude, latitude],
      zoom: 12,
      attributionControl: { compact: true },
      interactive: expanded,
    });
    if (expanded) {
      map.addControl(new maplibregl.NavigationControl({ showCompass: false }), 'top-right');
    }
    const el = document.createElement('div');
    el.className = 'mini-marker';
    el.textContent = label;
    marker = new maplibregl.Marker({ element: el, anchor: 'bottom' })
      .setLngLat([longitude, latitude])
      .addTo(map);
  }

  onMount(() => {
    buildMap();
  });

  onDestroy(() => {
    marker?.remove();
    map?.remove();
    map = null;
    marker = null;
  });

  $effect(() => {
    if (!map) return;
    map.setCenter([longitude, latitude]);
    marker?.setLngLat([longitude, latitude]);
  });

  function toggleExpand() {
    expanded = !expanded;
    // Rebuild map to pick up the interactive flag and resize for new height.
    marker?.remove();
    map?.remove();
    // Wait for the DOM height transition to settle before re-creating.
    queueMicrotask(() => buildMap());
  }
</script>

<div class="wrap" class:expanded>
  <div bind:this={container} class="map"></div>
  <div class="overlay">
    <div class="coords">
      {latitude.toFixed(5)}, {longitude.toFixed(5)}
      {#if altitude != null}· {altitude.toFixed(0)}m{/if}
    </div>
    <button class="expand" type="button" onclick={toggleExpand}>
      {expanded ? 'COLLAPSE ×' : 'EXPAND ⛶'}
    </button>
  </div>
  {#if expanded}
    <div class="timestamp">
      LAST FIX · {new Date(serverTime).toLocaleString()}
    </div>
  {/if}
</div>

<style>
  .wrap {
    position: relative;
    width: 100%;
    height: 120px;
    background: var(--panel-hi);
    border: 1px solid var(--border);
    transition: height 0.15s ease;
    overflow: hidden;
  }
  .wrap.expanded {
    height: 360px;
  }
  .map {
    width: 100%;
    height: 100%;
  }
  .overlay {
    position: absolute;
    top: 0;
    left: 0;
    right: 0;
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 4px 6px;
    gap: 6px;
    background: linear-gradient(to bottom, rgb(10 14 20 / 0.85), transparent);
    pointer-events: none;
    z-index: 1;
  }
  .coords {
    font-family: var(--font-mono);
    font-size: 10px;
    color: var(--text-dim);
    letter-spacing: 0.5px;
  }
  .expand {
    font-family: var(--font-mono);
    font-size: 9px;
    letter-spacing: 1.5px;
    color: var(--accent);
    background: rgb(10 14 20 / 0.85);
    border: 1px solid var(--border);
    padding: 3px 6px;
    cursor: pointer;
    pointer-events: auto;
  }
  .expand:hover { color: var(--text); border-color: var(--accent); }
  .timestamp {
    position: absolute;
    bottom: 6px;
    left: 6px;
    font-family: var(--font-mono);
    font-size: 9px;
    letter-spacing: 1px;
    color: var(--text-mute);
    background: rgb(10 14 20 / 0.85);
    padding: 3px 6px;
    z-index: 1;
  }
  :global(.mini-marker) {
    font-family: var(--font-mono);
    font-size: 10px;
    font-weight: 700;
    letter-spacing: 0.5px;
    color: var(--bg);
    background: var(--accent);
    padding: 3px 6px;
    white-space: nowrap;
    transform: translateY(-4px);
    text-transform: uppercase;
  }
  :global(.mini-marker::after) {
    content: '';
    position: absolute;
    bottom: -4px;
    left: 50%;
    transform: translateX(-50%);
    width: 0;
    height: 0;
    border-left: 4px solid transparent;
    border-right: 4px solid transparent;
    border-top: 4px solid var(--accent);
  }
</style>
