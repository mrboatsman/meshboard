<script lang="ts">
  import { onMount, onDestroy } from 'svelte';
  import maplibregl, { type Map as MlMap, type GeoJSONSource } from 'maplibre-gl';
  import 'maplibre-gl/dist/maplibre-gl.css';
  import { Protocol } from 'pmtiles';
  import { noLabels } from 'protomaps-themes-base';
  import type { Position, Node } from '$lib/types/mesh';
  import { getMap, getMesh } from '$lib/stores/context';

  // Register the pmtiles:// protocol with MapLibre so GeoJSON/tile fetches
  // for that scheme are resolved via range requests through our backend.
  // Safe to call multiple times — MapLibre tracks protocols by name.
  const pmtilesProtocol = new Protocol();
  maplibregl.addProtocol('pmtiles', pmtilesProtocol.tile);

  interface Props {
    onSelectNode?: (nodeNum: number) => void;
    selectedNode?: number | null;
    /** When set on mount, center on this node (overrides saved view). */
    focusNode?: number | null;
    /** If non-null, only render nodes/links/routes where the node is in this set. */
    nodeFilter?: Set<number> | null;
  }

  let {
    onSelectNode,
    selectedNode = null,
    focusNode = null,
    nodeFilter = null,
  }: Props = $props();

  function allowed(nodeNum: number): boolean {
    return nodeFilter ? nodeFilter.has(nodeNum) : true;
  }

  const mapState = getMap();
  const mesh = getMesh();

  let container: HTMLDivElement;
  let map: MlMap | null = null;
  let ready = $state(false);

  const NODES_SOURCE = 'nodes';
  const NODES_LAYER = 'nodes-circles';
  const PULSE_LAYER = 'nodes-pulse';
  const LINKS_SOURCE = 'links';
  const LINKS_LAYER = 'links-lines';
  const TRACEROUTES_SOURCE = 'traceroutes';
  const TRACEROUTES_LAYER = 'traceroutes-lines';
  const TRAIL_SOURCE = 'trail';
  const TRAIL_LAYER = 'trail-line';
  const FLOWS_SOURCE = 'flows';
  const FLOWS_HALO_LAYER = 'flows-halo';
  const FLOWS_DOT_LAYER = 'flows-dot';

  // Per-flow animation state. Each dot advances along an N-hop path at a
  // fixed per-hop speed so long traceroutes are visibly longer-lived than
  // single-hop broadcasts. `startMs` is set on spawn; the RAF loop reads it.
  interface ActiveFlow {
    id: number;
    kind: 'message' | 'telemetry' | 'position' | 'node_update' | 'traceroute';
    coords: GeoJSON.Position[]; // [[lng,lat], ...] length >= 2
    startMs: number;
    durationMs: number;
  }
  const FLOW_HOP_MS = 1600;
  let activeFlows: ActiveFlow[] = [];
  let flowRaf: number | null = null;

  function flowColor(kind: ActiveFlow['kind']): string {
    switch (kind) {
      case 'message':     return '#50e3a4'; // accent green — user-visible traffic
      case 'traceroute':  return '#e884d8'; // magenta
      case 'telemetry':   return '#6cc5ff'; // accent2
      case 'position':    return '#ffb86b'; // alert/amber
      case 'node_update': return '#c8d0d4'; // text
    }
  }

  // Map a single 0..1 progress over the full path to an interpolated point
  // plus the hop-segment index it falls within. Returns null past the end.
  function pointOnPath(coords: GeoJSON.Position[], t: number): GeoJSON.Position | null {
    if (t <= 0) return coords[0];
    if (t >= 1) return coords[coords.length - 1];
    const segs = coords.length - 1;
    const scaled = t * segs;
    const i = Math.floor(scaled);
    const f = scaled - i;
    const a = coords[i];
    const b = coords[i + 1];
    return [a[0] + (b[0] - a[0]) * f, a[1] + (b[1] - a[1]) * f];
  }

  function flowsToGeoJson(now: number): GeoJSON.FeatureCollection<GeoJSON.Point> {
    const features: GeoJSON.Feature<GeoJSON.Point>[] = [];
    for (const f of activeFlows) {
      const t = (now - f.startMs) / f.durationMs;
      if (t < 0 || t > 1) continue;
      const p = pointOnPath(f.coords, t);
      if (!p) continue;
      features.push({
        type: 'Feature',
        geometry: { type: 'Point', coordinates: p },
        properties: { kind: f.kind, t, color: flowColor(f.kind) },
      });
    }
    return { type: 'FeatureCollection', features };
  }

  function tickFlows(): void {
    if (!map || !ready) return;
    const src = map.getSource(FLOWS_SOURCE) as GeoJSONSource | undefined;
    if (!src) return;
    const now = performance.now();
    // Drop finished flows.
    activeFlows = activeFlows.filter((f) => now - f.startMs <= f.durationMs);
    src.setData(flowsToGeoJson(now));
    if (activeFlows.length > 0) {
      flowRaf = requestAnimationFrame(tickFlows);
    } else {
      flowRaf = null;
    }
  }

  function spawnFlow(flow: { id: number; kind: ActiveFlow['kind']; path: number[] }): void {
    const pos = mapState.latestPositions;
    const coords: GeoJSON.Position[] = [];
    for (const n of flow.path) {
      const p = pos.get(n);
      if (!p) continue;
      coords.push([p.longitude, p.latitude]);
    }
    if (coords.length < 2) return;
    activeFlows.push({
      id: flow.id,
      kind: flow.kind,
      coords,
      startMs: performance.now(),
      durationMs: Math.max(900, (coords.length - 1) * FLOW_HOP_MS),
    });
    if (flowRaf == null) flowRaf = requestAnimationFrame(tickFlows);
  }

  // Empty style — dark canvas. Real basemap arrives in a later task.
  // Basemap style: Protomaps "dark" theme against our backend-served PMTiles.
  // noLabels = no external font dependency, which keeps the map fully offline.
  // Labels can be re-enabled in a later iteration by bundling font glyphs.
  const BASEMAP_URL = `${window.location.origin}/api/tiles/basemap.pmtiles`;
  const basemapStyle: maplibregl.StyleSpecification = {
    version: 8,
    sources: {
      protomaps: {
        type: 'vector',
        url: `pmtiles://${BASEMAP_URL}`,
        attribution:
          '<a href="https://protomaps.com">Protomaps</a> © <a href="https://openstreetmap.org">OSM</a>',
      },
    },
    layers: noLabels('protomaps', 'dark'),
  };

  function positionsToGeoJson(
    positions: Position[],
    nodes: Map<number, Node>,
  ): GeoJSON.FeatureCollection<GeoJSON.Point> {
    return {
      type: 'FeatureCollection',
      features: positions
        .filter((p) => allowed(p.node_num))
        .map((p) => {
        const n = nodes.get(p.node_num);
        return {
          type: 'Feature',
          // Feature id is required for setFeatureState; use node_num.
          id: p.node_num,
          geometry: { type: 'Point', coordinates: [p.longitude, p.latitude] },
          properties: {
            node_num: p.node_num,
            short_name: n?.short_name ?? '',
            long_name: n?.long_name ?? '',
            role: n?.role ?? 'CLIENT',
            server_time: p.server_time,
          },
        };
      }),
    };
  }

  function roleColor(role: string): string {
    switch (role) {
      case 'ROUTER':
      case 'ROUTER_CLIENT':
        return '#00D2FD'; // electric blue
      case 'REPEATER':
        return '#FFB800'; // amber
      default:
        return '#00FF41'; // green
    }
  }

  function emptyFC(): GeoJSON.FeatureCollection<GeoJSON.LineString> {
    return { type: 'FeatureCollection', features: [] };
  }

  function linksToGeoJson(): GeoJSON.FeatureCollection<GeoJSON.LineString> {
    const pos = mapState.latestPositions;
    // Only draw links between nodes that pass the current source filter.
    const visible = new Set(mapState.positionsList.map((p) => p.node_num));
    const features: GeoJSON.Feature<GeoJSON.LineString>[] = [];
    // De-dupe by unordered pair so we draw at most one line between A<->B.
    const seen = new Set<string>();
    for (const l of mapState.links) {
      if (!visible.has(l.from_node) || !visible.has(l.to_node)) continue;
      if (!allowed(l.from_node) || !allowed(l.to_node)) continue;
      const a = pos.get(l.from_node);
      const b = pos.get(l.to_node);
      if (!a || !b) continue;
      const key = l.from_node < l.to_node
        ? `${l.from_node}-${l.to_node}`
        : `${l.to_node}-${l.from_node}`;
      if (seen.has(key)) continue;
      seen.add(key);
      features.push({
        type: 'Feature',
        geometry: {
          type: 'LineString',
          coordinates: [[a.longitude, a.latitude], [b.longitude, b.latitude]],
        },
        properties: {
          snr: l.snr ?? 0,
          source: l.source ?? 'unknown',
        },
      });
    }
    return { type: 'FeatureCollection', features };
  }

  function tracerouteToPath(
    from: number,
    to: number,
    route: number[],
  ): GeoJSON.Position[] | null {
    const pos = mapState.latestPositions;
    const nodes = [from, ...route, to];
    const coords: GeoJSON.Position[] = [];
    for (const n of nodes) {
      const p = pos.get(n);
      if (!p) continue; // skip unknown hops, still draw between known ones
      coords.push([p.longitude, p.latitude]);
    }
    return coords.length >= 2 ? coords : null;
  }

  function traceroutesToGeoJson(): GeoJSON.FeatureCollection<GeoJSON.LineString> {
    const features: GeoJSON.Feature<GeoJSON.LineString>[] = [];
    if (!mapState.showRoutes) return { type: 'FeatureCollection', features };
    const filter = selectedNode;
    const visible = new Set(mapState.positionsList.map((p) => p.node_num));
    for (const tr of mapState.traceroutesInWindow) {
      if (filter !== null) {
        const involved =
          tr.from_node === filter ||
          tr.to_node === filter ||
          tr.route.includes(filter) ||
          tr.route_back.includes(filter);
        if (!involved) continue;
      }
      // Drop the whole route if either endpoint is hidden by the source filter.
      if (!visible.has(tr.from_node) || !visible.has(tr.to_node)) continue;
      if (!allowed(tr.from_node) || !allowed(tr.to_node)) continue;
      const forward = tracerouteToPath(tr.from_node, tr.to_node, tr.route);
      if (forward) {
        features.push({
          type: 'Feature',
          geometry: { type: 'LineString', coordinates: forward },
          properties: { id: tr.id, direction: 'forward' },
        });
      }
      if (tr.route_back.length > 0) {
        const back = tracerouteToPath(tr.to_node, tr.from_node, tr.route_back);
        if (back) {
          features.push({
            type: 'Feature',
            geometry: { type: 'LineString', coordinates: back },
            properties: { id: tr.id, direction: 'back' },
          });
        }
      }
    }
    return { type: 'FeatureCollection', features };
  }

  function trailToGeoJson(
    history: Position[],
  ): GeoJSON.FeatureCollection<GeoJSON.LineString> {
    if (history.length < 2) return emptyFC();
    // History is returned newest-first; reverse for chronological drawing.
    const ordered = [...history].reverse();
    return {
      type: 'FeatureCollection',
      features: [
        {
          type: 'Feature',
          geometry: {
            type: 'LineString',
            coordinates: ordered.map((p) => [p.longitude, p.latitude]),
          },
          properties: { node_num: ordered[0].node_num },
        },
      ],
    };
  }

  function updateSource(): void {
    if (!map || !ready) return;
    const nodeSrc = map.getSource(NODES_SOURCE) as GeoJSONSource | undefined;
    nodeSrc?.setData(positionsToGeoJson(mapState.positionsList, mesh.nodes));
    const linkSrc = map.getSource(LINKS_SOURCE) as GeoJSONSource | undefined;
    linkSrc?.setData(linksToGeoJson());
    const trSrc = map.getSource(TRACEROUTES_SOURCE) as GeoJSONSource | undefined;
    trSrc?.setData(traceroutesToGeoJson());
    updateVisibleNodeIds();
  }

  function updateVisibleNodeIds(): void {
    if (!map || !ready) return;
    const bounds = map.getBounds();
    const next = new Set<number>();
    for (const p of mapState.positionsList) {
      if (bounds.contains([p.longitude, p.latitude])) {
        next.add(p.node_num);
      }
    }
    mapState.visibleNodeIds = next;
  }

  async function loadTrail(nodeNum: number | null) {
    if (!map || !ready) return;
    const src = map.getSource(TRAIL_SOURCE) as GeoJSONSource | undefined;
    if (!src) return;
    if (nodeNum === null) {
      src.setData(emptyFC());
      return;
    }
    const history = await mapState.fetchHistory(nodeNum, { limit: 500 });
    src.setData(trailToGeoJson(history));
  }

  // Reactively push updates whenever positions / links / routes / filters change.
  $effect(() => {
    void mapState.positionsList;
    void mapState.links;
    void mapState.traceroutesInWindow;
    void mapState.showRoutes;
    void mesh.nodes;
    void selectedNode;
    void nodeFilter;
    updateSource();
  });

  // Load position history trail when the selected node changes.
  $effect(() => {
    void ready;
    loadTrail(selectedNode);
  });

  // Drive feature-state `selected` so the dot highlights. Also clears when
  // the selection moves to a different node.
  let previouslySelected: number | null = null;
  let selectedPulseMarker: maplibregl.Marker | null = null;
  $effect(() => {
    const sel = selectedNode;
    const positions = mapState.latestPositions;
    const isReady = ready;
    if (!map || !isReady) return;
    if (previouslySelected !== null && previouslySelected !== sel) {
      try {
        map.setFeatureState(
          { source: NODES_SOURCE, id: previouslySelected },
          { selected: false },
        );
      } catch {
        /* feature may no longer exist */
      }
    }
    if (sel !== null && positions.has(sel)) {
      map.setFeatureState({ source: NODES_SOURCE, id: sel }, { selected: true });
    }
    previouslySelected = sel;

    // Pulsing DOM marker for selected node.
    selectedPulseMarker?.remove();
    selectedPulseMarker = null;
    if (sel !== null) {
      const p = positions.get(sel);
      if (p) {
        // Outer element MUST NOT have CSS transform animations — MapLibre
        // sets its transform to position the marker. Inner child animates.
        const el = document.createElement('div');
        el.className = 'selected-pulse';
        const halo = document.createElement('div');
        halo.className = 'selected-pulse-halo';
        // Align pulse phase to wall clock so list row + map halo breathe
        // in sync even though they mount at different moments.
        halo.style.animationDelay = `-${Date.now() % 1800}ms`;
        el.appendChild(halo);
        selectedPulseMarker = new maplibregl.Marker({ element: el, anchor: 'center' })
          .setLngLat([p.longitude, p.latitude])
          .addTo(map);
      }
    }
  });

  // Mirror mapState.hoveredNode onto map feature-state `hover` so list-side
  // hover (and map-side hover) both light up the same dot.
  let previouslyHovered: number | null = null;
  $effect(() => {
    // Read reactive state FIRST so Svelte tracks deps even if map not ready yet.
    const current = mapState.hoveredNode;
    const positions = mapState.latestPositions;
    const isReady = ready;
    if (!map || !isReady) return;
    if (previouslyHovered !== null && previouslyHovered !== current) {
      try {
        map.setFeatureState(
          { source: NODES_SOURCE, id: previouslyHovered },
          { hover: false },
        );
      } catch {
        /* feature may no longer exist */
      }
    }
    if (current !== null && positions.has(current)) {
      map.setFeatureState({ source: NODES_SOURCE, id: current }, { hover: true });
    }
    previouslyHovered = current;
  });

  // Live activity glow: whenever mapState.pulse() fires, flash the node for ~800ms.
  $effect(() => {
    void mapState.activityTick;
    const nodeNum = mapState.lastActiveNode;
    if (!map || !ready || nodeNum == null) return;
    if (!mapState.latestPositions.has(nodeNum)) return;
    map.setFeatureState({ source: NODES_SOURCE, id: nodeNum }, { hot: true });
    const m = map;
    const id = nodeNum;
    // Flip back almost immediately — the transition on circle-opacity
    // (1000ms) and circle-radius (450ms) do the easing, so we get a
    // quick swell + slow graceful fade.
    const t = setTimeout(() => {
      try {
        m.setFeatureState({ source: NODES_SOURCE, id }, { hot: false });
      } catch {
        /* map may have been destroyed */
      }
    }, 150);
    return () => clearTimeout(t);
  });

  // Directional flow animation: consume mapState.lastFlow on every tick.
  $effect(() => {
    void mapState.flowTick;
    const flow = mapState.lastFlow;
    if (!map || !ready || !flow || !mapState.showFlows) return;
    spawnFlow({ id: flow.id, kind: flow.kind, path: flow.path });
  });

  interface SavedView {
    lng: number;
    lat: number;
    zoom: number;
  }
  const VIEW_STORAGE_KEY = 'meshboard:mapView';

  function loadSavedView(): SavedView | null {
    try {
      const raw = localStorage.getItem(VIEW_STORAGE_KEY);
      if (!raw) return null;
      const v = JSON.parse(raw) as SavedView;
      if (
        typeof v.lng === 'number' &&
        typeof v.lat === 'number' &&
        typeof v.zoom === 'number'
      ) {
        return v;
      }
    } catch {
      /* ignore */
    }
    return null;
  }

  function saveView(m: MlMap) {
    const c = m.getCenter();
    const view: SavedView = { lng: c.lng, lat: c.lat, zoom: m.getZoom() };
    try {
      localStorage.setItem(VIEW_STORAGE_KEY, JSON.stringify(view));
    } catch {
      /* quota / private mode */
    }
  }

  onMount(() => {
    // Priority: explicit focusNode > saved view > first known position > world.
    const focused = focusNode != null ? mapState.latestPositions.get(focusNode) : null;
    const saved = focused ? null : loadSavedView();
    const firstPos = mapState.positionsList[0];
    const initialCenter: [number, number] = focused
      ? [focused.longitude, focused.latitude]
      : saved
        ? [saved.lng, saved.lat]
        : firstPos
          ? [firstPos.longitude, firstPos.latitude]
          : [0, 20];
    const initialZoom = focused ? 13 : (saved?.zoom ?? (firstPos ? 10 : 1.5));

    map = new maplibregl.Map({
      container,
      style: basemapStyle,
      center: initialCenter,
      zoom: initialZoom,
      attributionControl: { compact: true },
    });
    map.addControl(new maplibregl.NavigationControl({ showCompass: false }), 'top-right');

    map.on('load', () => {
      if (!map) return;

      // Draw order: links (bottom), traceroutes, trail, nodes (top).
      map.addSource(LINKS_SOURCE, { type: 'geojson', data: emptyFC() });
      map.addLayer({
        id: LINKS_LAYER,
        type: 'line',
        source: LINKS_SOURCE,
        paint: {
          // Opacity rises with SNR: -20dB → 0.1, +10dB → 0.9
          'line-opacity': [
            'interpolate', ['linear'], ['get', 'snr'],
            -20, 0.1,
            10, 0.9,
          ],
          'line-color': '#6B7280',
          'line-width': 1,
        },
      });

      map.addSource(TRACEROUTES_SOURCE, { type: 'geojson', data: emptyFC() });
      map.addLayer({
        id: TRACEROUTES_LAYER,
        type: 'line',
        source: TRACEROUTES_SOURCE,
        paint: {
          'line-color': '#00D2FD',
          'line-width': 2,
          'line-opacity': 0.75,
          'line-dasharray': [2, 2],
        },
      });

      map.addSource(TRAIL_SOURCE, { type: 'geojson', data: emptyFC() });
      map.addLayer({
        id: TRAIL_LAYER,
        type: 'line',
        source: TRAIL_SOURCE,
        paint: {
          'line-color': '#FFB800',
          'line-width': 2,
          'line-opacity': 0.8,
        },
      });

      map.addSource(NODES_SOURCE, {
        type: 'geojson',
        data: positionsToGeoJson(mapState.positionsList, mesh.nodes),
      });
      // Soft halo layer drawn beneath the node dots. Opacity + radius are
      // driven by feature-state `hot`; paint transitions ease the swell/fade.
      const roleColorExpr: maplibregl.ExpressionSpecification = [
        'match',
        ['get', 'role'],
        'ROUTER', '#00D2FD',
        'ROUTER_CLIENT', '#00D2FD',
        'REPEATER', '#FFB800',
        /* default */ '#00FF41',
      ];
      map.addLayer({
        id: PULSE_LAYER,
        type: 'circle',
        source: NODES_SOURCE,
        paint: {
          'circle-radius': [
            'case',
            ['boolean', ['feature-state', 'hover'], false], 16,
            ['boolean', ['feature-state', 'hot'], false], 22,
            7,
          ],
          'circle-color': [
            'case',
            ['boolean', ['feature-state', 'hover'], false], '#FFFFFF',
            roleColorExpr,
          ],
          'circle-opacity': [
            'case',
            ['boolean', ['feature-state', 'hover'], false], 0.3,
            ['boolean', ['feature-state', 'hot'], false], 0.35,
            0,
          ],
          'circle-blur': 0.6,
          'circle-stroke-width': 0,
          // Gentle swell in ~400ms, slow fade over ~1s.
          'circle-radius-transition': { duration: 220 },
          'circle-opacity-transition': { duration: 220 },
        },
      });

      // Flow animation: traveling dots with a soft halo.
      map.addSource(FLOWS_SOURCE, { type: 'geojson', data: { type: 'FeatureCollection', features: [] } });
      map.addLayer({
        id: FLOWS_HALO_LAYER,
        type: 'circle',
        source: FLOWS_SOURCE,
        paint: {
          'circle-radius': 10,
          'circle-color': ['get', 'color'],
          'circle-opacity': ['interpolate', ['linear'], ['get', 't'], 0, 0.15, 0.2, 0.35, 0.9, 0.15, 1, 0],
          'circle-blur': 0.6,
          'circle-stroke-width': 0,
        },
      });
      map.addLayer({
        id: FLOWS_DOT_LAYER,
        type: 'circle',
        source: FLOWS_SOURCE,
        paint: {
          'circle-radius': 3.2,
          'circle-color': ['get', 'color'],
          'circle-opacity': ['interpolate', ['linear'], ['get', 't'], 0, 0.8, 0.1, 1, 0.9, 1, 1, 0],
          'circle-stroke-width': 0,
        },
      });

      map.addLayer({
        id: NODES_LAYER,
        type: 'circle',
        source: NODES_SOURCE,
        paint: {
          'circle-radius': [
            'case',
            ['boolean', ['feature-state', 'hover'], false], 12,
            7,
          ],
          'circle-color': roleColorExpr,
          'circle-stroke-width': [
            'case',
            ['boolean', ['feature-state', 'hover'], false], 3,
            2,
          ],
          'circle-stroke-color': [
            'case',
            ['boolean', ['feature-state', 'hover'], false], '#FFFFFF',
            '#10141a',
          ],
          'circle-radius-transition': { duration: 180 },
          'circle-stroke-width-transition': { duration: 180 },
          'circle-stroke-color-transition': { duration: 180 },
          'circle-color-transition': { duration: 180 },
        },
      });

      map.on('click', NODES_LAYER, (e) => {
        const f = e.features?.[0];
        if (!f) return;
        const nodeNum = f.properties?.node_num as number | undefined;
        if (typeof nodeNum === 'number') onSelectNode?.(nodeNum);
      });
      map.on('mouseenter', NODES_LAYER, () => {
        if (map) map.getCanvas().style.cursor = 'pointer';
      });
      map.on('mouseleave', NODES_LAYER, () => {
        if (map) map.getCanvas().style.cursor = '';
        if (mapState.hoveredNode !== null) mapState.hoveredNode = null;
      });
      map.on('mousemove', NODES_LAYER, (e) => {
        const f = e.features?.[0];
        const nodeNum = f?.properties?.node_num as number | undefined;
        if (typeof nodeNum === 'number' && mapState.hoveredNode !== nodeNum) {
          mapState.hoveredNode = nodeNum;
        }
      });

      ready = true;
      updateSource();

      // Only auto-fit to nodes on very first load (no saved view). Otherwise
      // respect the operator's last position.
      if (!saved) {
        const pts = mapState.positionsList;
        if (pts.length > 0) {
          const bounds = new maplibregl.LngLatBounds();
          for (const p of pts) bounds.extend([p.longitude, p.latitude]);
          map.fitBounds(bounds, { padding: 60, maxZoom: 13, duration: 0 });
        }
      }
    });

    // Persist view on any user-driven pan/zoom. moveend fires once per gesture
    // (including zoom/rotate), so this keeps localStorage writes infrequent.
    map.on('moveend', () => {
      if (map) saveView(map);
      updateVisibleNodeIds();
    });
  });

  onDestroy(() => {
    if (flowRaf != null) cancelAnimationFrame(flowRaf);
    flowRaf = null;
    activeFlows = [];
    selectedPulseMarker?.remove();
    selectedPulseMarker = null;
    map?.remove();
    map = null;
  });
</script>

<div bind:this={container} class="map-root"></div>

<style>
  .map-root {
    width: 100%;
    height: 100%;
    min-height: 0;
  }

  :global(.selected-pulse) {
    width: 0;
    height: 0;
    pointer-events: none;
    position: relative;
  }
  :global(.selected-pulse-halo) {
    position: absolute;
    top: 50%;
    left: 50%;
    width: 28px;
    height: 28px;
    margin-top: -14px;
    margin-left: -14px;
    border-radius: 50%;
    background: radial-gradient(
      circle,
      rgba(232, 132, 216, 1) 0%,
      rgba(232, 132, 216, 0.95) 25%,
      rgba(232, 132, 216, 0.7) 45%,
      rgba(232, 132, 216, 0.35) 65%,
      rgba(232, 132, 216, 0) 80%
    );
    filter: drop-shadow(0 0 14px rgba(232, 132, 216, 0.95));
    animation: selected-pulse-halo 1.8s ease-in-out infinite;
  }
  @keyframes selected-pulse-halo {
    0%, 100% {
      transform: scale(0.9);
      opacity: 1;
    }
    50% {
      transform: scale(1.4);
      opacity: 0.85;
    }
  }

  /* Tone MapLibre's default controls toward the command-center palette. */
  :global(.maplibregl-ctrl-group) {
    background: var(--surface-container);
    border-radius: 0;
    box-shadow: none;
  }
  :global(.maplibregl-ctrl-group button) {
    background: transparent;
    border-radius: 0;
  }
  :global(.maplibregl-ctrl-group button + button) {
    border-top-color: var(--surface-container-high);
  }
</style>
