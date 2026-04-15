<script lang="ts">
  import { onMount, onDestroy } from 'svelte';
  import maplibregl, { type Map as MlMap, type GeoJSONSource } from 'maplibre-gl';
  import 'maplibre-gl/dist/maplibre-gl.css';
  import { Protocol } from 'pmtiles';
  import { noLabels } from 'protomaps-themes-base';
  import type { Position } from '$lib/types/mesh';
  import { getMesh } from '$lib/stores/context';
  import { formatNodeId } from '$lib/utils/format';

  interface Traceroute {
    id: number;
    from_node: number;
    to_node: number;
    route: number[];
    snr_towards: number[];
    route_back: number[];
    snr_back: number[];
    server_time: string;
  }

  interface Props {
    traceroute: Traceroute | null;
  }
  let { traceroute }: Props = $props();

  const mesh = getMesh();

  // Shared PMTiles protocol — safe to call repeatedly; MapLibre de-dupes.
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

  const PATH_SOURCE = 'tr-path';
  const PATH_LAYER_FWD = 'tr-path-fwd';
  const PATH_LAYER_BACK = 'tr-path-back';
  const NODES_SOURCE = 'tr-nodes';
  const NODES_LAYER = 'tr-nodes-circles';
  const LABELS_LAYER = 'tr-nodes-labels';

  let container: HTMLDivElement;
  let map: MlMap | null = null;
  let ready = $state(false);
  let labelMarkers: maplibregl.Marker[] = [];

  type NodePoint = {
    node_num: number;
    lng: number;
    lat: number;
    inferred: boolean;
    skew_secs: number | null;
  };

  /**
   * Bisect unknowns: any run of `null`s in `coords` becomes evenly-spaced
   * midpoints between the enclosing knowns. For leading/trailing runs where
   * only one side has a known anchor, extrapolate along the direction
   * established by the next known in the chain so unknowns float in a
   * straight line instead of stacking on top of the single anchor.
   */
  function bisectUnknowns(coords: (NodePoint | null)[]): NodePoint[] {
    const knownIdxs: number[] = [];
    for (let k = 0; k < coords.length; k++) if (coords[k] !== null) knownIdxs.push(k);
    if (knownIdxs.length === 0) return [];

    const mkInferred = (orig: NodePoint | null, lng: number, lat: number): NodePoint => ({
      node_num: orig === null ? 0 : orig.node_num,
      lng,
      lat,
      inferred: true,
      skew_secs: null,
    });

    const out: NodePoint[] = [];
    let i = 0;
    while (i < coords.length) {
      const c = coords[i];
      if (c !== null) {
        out.push(c);
        i++;
        continue;
      }
      // Run of nulls [i, j).
      let j = i;
      while (j < coords.length && coords[j] === null) j++;
      const runLen = j - i;
      const prev = i > 0 ? (coords[i - 1] as NodePoint) : null;
      const next = j < coords.length ? (coords[j] as NodePoint) : null;

      if (prev && next) {
        // Interior run — evenly spaced between the two knowns.
        for (let k = 0; k < runLen; k++) {
          const t = (k + 1) / (runLen + 1);
          out.push(mkInferred(
            coords[i + k],
            prev.lng + (next.lng - prev.lng) * t,
            prev.lat + (next.lat - prev.lat) * t,
          ));
        }
      } else if (prev && !next) {
        // Trailing run — extrapolate forward from (secondPrev → prev).
        const prevIdx = i - 1;
        const secondIdx = [...knownIdxs].reverse().find((k) => k < prevIdx);
        if (secondIdx !== undefined) {
          const second = coords[secondIdx] as NodePoint;
          const span = prevIdx - secondIdx;
          const dx = (prev.lng - second.lng) / span;
          const dy = (prev.lat - second.lat) / span;
          for (let k = 0; k < runLen; k++) {
            out.push(mkInferred(coords[i + k], prev.lng + dx * (k + 1), prev.lat + dy * (k + 1)));
          }
        } else {
          // Only one known in whole chain — offset slightly so markers don't overlap.
          for (let k = 0; k < runLen; k++) {
            out.push(mkInferred(coords[i + k], prev.lng + 0.0005 * (k + 1), prev.lat));
          }
        }
      } else if (!prev && next) {
        // Leading run — extrapolate backward from (next → secondNext).
        const nextIdx = j;
        const secondIdx = knownIdxs.find((k) => k > nextIdx);
        if (secondIdx !== undefined) {
          const second = coords[secondIdx] as NodePoint;
          const span = secondIdx - nextIdx;
          const dx = (next.lng - second.lng) / span;
          const dy = (next.lat - second.lat) / span;
          for (let k = 0; k < runLen; k++) {
            const stepsBefore = runLen - k;
            out.push(mkInferred(
              coords[i + k],
              next.lng + dx * stepsBefore,
              next.lat + dy * stepsBefore,
            ));
          }
        } else {
          for (let k = 0; k < runLen; k++) {
            const stepsBefore = runLen - k;
            out.push(mkInferred(coords[i + k], next.lng - 0.0005 * stepsBefore, next.lat));
          }
        }
      } else {
        // Unreachable: knownIdxs non-empty guarantees at least one side.
        i = j;
        continue;
      }
      i = j;
    }
    return out;
  }

  /**
   * Resolve coordinates for a chain of node_nums at a given timestamp by
   * hitting /api/map/positions/near, filling unknowns via bisection.
   */
  async function resolveChain(
    chain: number[],
    at: string,
  ): Promise<NodePoint[]> {
    if (chain.length === 0) return [];
    const res = await fetch('/api/map/positions/near', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ probes: chain.map((n) => ({ node_num: n, at })) }),
    });
    if (!res.ok) throw new Error(`positions/near ${res.status}`);
    const { data } = (await res.json()) as {
      data: { node_num: number; position: Position | null; skew_secs: number | null }[];
    };

    const arr: (NodePoint | null)[] = chain.map((n, idx) => {
      const probe = data[idx];
      if (!probe?.position) return null;
      return {
        node_num: n,
        lng: probe.position.longitude,
        lat: probe.position.latitude,
        inferred: false,
        skew_secs: probe.skew_secs,
      };
    });

    // Bisect, then re-attach real node_nums onto inferred entries.
    const filled: NodePoint[] = [];
    let knownIdx = 0;
    const withCoords = bisectUnknowns(arr);
    // Align withCoords back to `chain` — bisectUnknowns preserves length when
    // at least one anchor exists on each side / or one anchor.
    if (withCoords.length !== chain.length) {
      // Degenerate: no known position anywhere. Return empty.
      return [];
    }
    for (let i = 0; i < chain.length; i++) {
      const n = chain[i];
      const src = arr[i];
      if (src) {
        filled.push(src);
      } else {
        const w = withCoords[i];
        filled.push({ ...w, node_num: n });
      }
      knownIdx++;
    }
    return filled;
  }

  let points = $state<NodePoint[]>([]);
  let backPoints = $state<NodePoint[]>([]);

  $effect(() => {
    const tr = traceroute;
    if (!tr) {
      points = [];
      backPoints = [];
      return;
    }
    const forward = [tr.from_node, ...tr.route, tr.to_node];
    const back = tr.route_back.length > 0
      ? [tr.to_node, ...tr.route_back, tr.from_node]
      : [];
    (async () => {
      try {
        points = await resolveChain(forward, tr.server_time);
        backPoints = back.length > 0 ? await resolveChain(back, tr.server_time) : [];
        refresh();
        fitToPoints();
      } catch (e) {
        console.error('resolve chain failed:', e);
      }
    })();
  });

  function lineFC(pts: NodePoint[]): GeoJSON.FeatureCollection<GeoJSON.LineString> {
    if (pts.length < 2) return { type: 'FeatureCollection', features: [] };
    return {
      type: 'FeatureCollection',
      features: [
        {
          type: 'Feature',
          geometry: {
            type: 'LineString',
            coordinates: pts.map((p) => [p.lng, p.lat]),
          },
          properties: {},
        },
      ],
    };
  }

  function pointFC(
    pts: NodePoint[],
    direction: 'fwd' | 'back',
  ): GeoJSON.FeatureCollection<GeoJSON.Point> {
    return {
      type: 'FeatureCollection',
      features: pts.map((p, i) => {
        const n = mesh.nodes.get(p.node_num);
        const short = n?.short_name ?? null;
        const label = p.inferred
          ? '?'
          : (short ?? formatNodeId(p.node_num));
        return {
          type: 'Feature',
          id: `${direction}-${i}-${p.node_num}`,
          geometry: { type: 'Point', coordinates: [p.lng, p.lat] },
          properties: {
            node_num: p.node_num,
            inferred: p.inferred,
            label,
            is_endpoint: i === 0 || i === pts.length - 1 ? 1 : 0,
          },
        };
      }),
    };
  }

  function refresh() {
    if (!map || !ready) return;
    (map.getSource(PATH_SOURCE) as GeoJSONSource | undefined)?.setData(lineFC(points));
    const backSrc = map.getSource(`${PATH_SOURCE}-back`) as GeoJSONSource | undefined;
    backSrc?.setData(lineFC(backPoints));
    // Unique nodes across fwd+back for the label layer.
    const seen = new Set<string>();
    const combined: NodePoint[] = [];
    for (const p of [...points, ...backPoints]) {
      const key = `${p.node_num}:${p.lng.toFixed(5)},${p.lat.toFixed(5)}`;
      if (seen.has(key)) continue;
      seen.add(key);
      combined.push(p);
    }
    (map.getSource(NODES_SOURCE) as GeoJSONSource | undefined)?.setData(
      pointFC(combined, 'fwd'),
    );
    renderLabels(combined);
  }

  /**
   * Offline-safe labels. The Protomaps style we ship has `noLabels` (no glyphs)
   * so a MapLibre symbol layer would fail to render text. HTML markers bypass
   * glyphs entirely and follow the map via MapLibre's own projection.
   */
  function renderLabels(pts: NodePoint[]) {
    if (!map) return;
    for (const m of labelMarkers) m.remove();
    labelMarkers = [];
    for (const p of pts) {
      const n = mesh.nodes.get(p.node_num);
      const short = n?.short_name?.trim();
      // Label is ALWAYS the identity of the node — short name, falling back
      // to the hex node id, and only '?' when we know nothing about it.
      // Inferred *position* is conveyed by color, not by the label text.
      const identity =
        short && short.length > 0
          ? short
          : p.node_num > 0
            ? formatNodeId(p.node_num)
            : '?';
      // Suffix ◌ on inferred-position nodes so identity + uncertainty are
      // both readable in one glyph — color alone can be missed.
      const text = p.inferred ? `${identity} ◌` : identity;
      const el = document.createElement('div');
      el.className = `tr-label${p.inferred ? ' tr-label-inferred' : ''}`;
      el.textContent = text;
      const marker = new maplibregl.Marker({ element: el, anchor: 'top', offset: [0, 10] })
        .setLngLat([p.lng, p.lat])
        .addTo(map);
      labelMarkers.push(marker);
    }
  }

  function fitToPoints() {
    if (!map) return;
    const all = [...points, ...backPoints];
    if (all.length === 0) return;
    const bounds = new maplibregl.LngLatBounds();
    for (const p of all) bounds.extend([p.lng, p.lat]);
    map.fitBounds(bounds, { padding: 60, maxZoom: 14, duration: 300 });
  }

  onMount(() => {
    map = new maplibregl.Map({
      container,
      style: basemapStyle,
      center: [0, 20],
      zoom: 1.5,
      attributionControl: { compact: true },
    });
    map.addControl(new maplibregl.NavigationControl({ showCompass: false }), 'top-right');

    map.on('load', () => {
      if (!map) return;

      map.addSource(PATH_SOURCE, { type: 'geojson', data: lineFC([]) });
      map.addLayer({
        id: PATH_LAYER_FWD,
        type: 'line',
        source: PATH_SOURCE,
        paint: {
          'line-color': '#00D2FD',
          'line-width': 2.5,
          'line-opacity': 0.85,
        },
      });

      map.addSource(`${PATH_SOURCE}-back`, { type: 'geojson', data: lineFC([]) });
      map.addLayer({
        id: PATH_LAYER_BACK,
        type: 'line',
        source: `${PATH_SOURCE}-back`,
        paint: {
          'line-color': '#FFB800',
          'line-width': 2,
          'line-opacity': 0.7,
          'line-dasharray': [2, 2],
        },
      });

      map.addSource(NODES_SOURCE, { type: 'geojson', data: pointFC([], 'fwd') });
      map.addLayer({
        id: NODES_LAYER,
        type: 'circle',
        source: NODES_SOURCE,
        paint: {
          'circle-radius': [
            'case',
            ['==', ['get', 'is_endpoint'], 1], 9,
            7,
          ],
          'circle-color': [
            'case',
            ['get', 'inferred'], '#6B7280',
            '#00FF41',
          ],
          'circle-stroke-width': 2,
          'circle-stroke-color': [
            'case',
            ['get', 'inferred'], '#FFB800',
            '#10141a',
          ],
          'circle-opacity': [
            'case',
            ['get', 'inferred'], 0.6,
            1,
          ],
        },
      });

      // Labels disabled due to offline noLabels style lacking glyphs;
      // inferred nodes show "?" via a dedicated symbol fallback below.
      map.addLayer({
        id: LABELS_LAYER,
        type: 'circle',
        source: NODES_SOURCE,
        filter: ['get', 'inferred'],
        paint: {
          'circle-radius': 2,
          'circle-color': '#FFB800',
          'circle-opacity': 0.9,
        },
      });

      ready = true;
      refresh();
      fitToPoints();
    });
  });

  onDestroy(() => {
    for (const m of labelMarkers) m.remove();
    labelMarkers = [];
    map?.remove();
    map = null;
  });
</script>

<div class="wrap">
  <div bind:this={container} class="map"></div>
  {#if traceroute}
    <div class="caption">
      {points.filter((p) => p.inferred).length + backPoints.filter((p) => p.inferred).length} UNKNOWN ·
      {new Date(traceroute.server_time).toLocaleString()}
    </div>

    <div class="legend">
      <div class="legend-row">
        <span class="sw sw-fwd"></span>
        <span>FORWARD ROUTE</span>
      </div>
      <div class="legend-row">
        <span class="sw sw-back"></span>
        <span>RETURN ROUTE</span>
      </div>
      <div class="legend-row">
        <span class="sw sw-inferred"></span>
        <span>POSITION UNKNOWN (◌)</span>
      </div>
    </div>
  {:else}
    <div class="empty">// SELECT A TRACEROUTE FROM THE RELATIONS TABLE</div>
  {/if}
</div>

<style>
  .wrap {
    position: relative;
    width: 100%;
    height: 100%;
    min-height: 0;
  }
  .map {
    width: 100%;
    height: 100%;
  }
  .caption {
    position: absolute;
    top: var(--space-3);
    left: var(--space-3);
    padding: var(--space-2) var(--space-3);
    background: rgb(10 14 20 / 0.8);
    backdrop-filter: blur(8px);
    font-family: var(--font-headline);
    font-size: 10px;
    letter-spacing: 1px;
    color: var(--on-surface-variant);
    z-index: 1;
  }
  .empty {
    position: absolute;
    inset: 0;
    display: flex;
    align-items: center;
    justify-content: center;
    font-family: var(--font-mono);
    font-size: 12px;
    color: var(--on-surface-variant);
    opacity: 0.5;
    pointer-events: none;
  }

  :global(.tr-label) {
    font-family: var(--font-headline);
    font-size: 10px;
    letter-spacing: 0.5px;
    color: #e6edf3;
    background: rgb(10 14 20 / 0.75);
    padding: 2px 6px;
    white-space: nowrap;
    pointer-events: none;
    text-transform: uppercase;
  }
  :global(.tr-label-inferred) {
    color: #FFB800;
    font-weight: 600;
  }

  .legend {
    position: absolute;
    bottom: var(--space-3);
    right: var(--space-3);
    padding: var(--space-2) var(--space-3);
    background: rgb(10 14 20 / 0.8);
    backdrop-filter: blur(8px);
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
    font-family: var(--font-headline);
    font-size: 10px;
    letter-spacing: 1px;
    color: var(--on-surface-variant);
    z-index: 1;
  }
  .legend-row {
    display: flex;
    align-items: center;
    gap: var(--space-2);
  }
  .sw {
    width: 18px;
    height: 2px;
    display: inline-block;
  }
  .sw-fwd {
    background: #00D2FD;
  }
  .sw-back {
    background: repeating-linear-gradient(
      90deg,
      #FFB800 0 4px,
      transparent 4px 8px
    );
  }
  .sw-inferred {
    width: 10px;
    height: 10px;
    border-radius: 50%;
    background: #6B7280;
    border: 2px solid #FFB800;
    box-sizing: border-box;
  }
</style>
