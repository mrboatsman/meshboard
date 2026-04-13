<script lang="ts">
  import * as d3 from 'd3';
  import { onDestroy } from 'svelte';
  import { goto } from '$app/navigation';
  import { getMesh, getWs } from '$lib/stores/context';
  import { formatNodeId, nodeColor } from '$lib/utils/format';
  import type { TracerouteEvent } from '$lib/types/websocket';

  interface Props {
    nodeNum: number;
    /**
     * When provided, the graph renders only this traceroute's subpath
     * between us and target (ignoring the aggregate map). Used by the
     * detail page to let the user drill into a specific traceroute row.
     */
    override?: Traceroute | null;
  }

  let { nodeNum, override = null }: Props = $props();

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

  interface EdgeData {
    from: number;
    to: number;
    snr: number | null;
    server_time: string; // ISO
  }

  interface GraphNode {
    id: number;
    name: string;
    x?: number;
    y?: number;
    fx?: number | null;
    fy?: number | null;
  }

  interface GraphEdge {
    source: number | GraphNode;
    target: number | GraphNode;
    snr: number | null;
    age_s: number; // seconds since last observation
  }

  const mesh = getMesh();
  const ws = getWs();

  let svgEl: SVGSVGElement | undefined = $state();
  let containerEl: HTMLDivElement | undefined = $state();

  // Latest-per-edge map, keyed by `${from}->${to}`. Holds the most recent
  // directed SNR observation from any traceroute that touches this node.
  // The most recent traceroute that bridges us and the target. When the
  // parent hasn't picked a specific row, this is what we render.
  let latestTrace = $state<Traceroute | null>(null);
  let loading = $state(true);
  let lastUpdate = $state<number>(Date.now());
  let myNodeNum = $state<number | null>(null);
  let simulation: d3.Simulation<GraphNode, GraphEdge> | null = null;

  /** Does a traceroute's forward OR return path contain both our node and
   *  the target? If so, we can extract the subpath between them. */
  function pathsBridgeUsAndTarget(tr: Traceroute, me: number, target: number): boolean {
    const fwd = [tr.from_node, ...tr.route, tr.to_node];
    if (fwd.includes(me) && fwd.includes(target)) return true;
    if (tr.route_back && tr.route_back.length > 0) {
      const back = [tr.to_node, ...tr.route_back, tr.from_node];
      if (back.includes(me) && back.includes(target)) return true;
    }
    return false;
  }

  /** Slice a linear path down to just the segment between us and target,
   *  preserving direction. Returns null if either endpoint isn't in the path.
   *  Also returns the matching SNR slice (one SNR per hop). */
  function subpath(
    path: number[],
    snrs: number[],
    me: number,
    target: number,
  ): { path: number[]; snrs: number[] } | null {
    const iMe = path.indexOf(me);
    const iTarget = path.indexOf(target);
    if (iMe === -1 || iTarget === -1) return null;
    const [lo, hi] = iMe < iTarget ? [iMe, iTarget] : [iTarget, iMe];
    const sliced = path.slice(lo, hi + 1);
    // snr_towards[i] corresponds to the hop from path[i] to path[i+1].
    const slicedSnrs = snrs.slice(lo, hi);
    // If we inverted direction (target comes first in path), reverse.
    if (iMe > iTarget) {
      sliced.reverse();
      slicedSnrs.reverse();
    }
    return { path: sliced, snrs: slicedSnrs };
  }

  /**
   * Walk a single direction of a traceroute (forward or back) and upsert each
   * hop edge into the latest-per-edge map, but only if the incoming
   * observation is newer than what we already have for that edge.
   */
  function mergePath(
    map: Map<string, EdgeData>,
    path: number[],
    snrs: number[],
    observedAt: string,
  ): boolean {
    let changed = false;
    const ts = new Date(observedAt).getTime();
    for (let i = 0; i < path.length - 1; i++) {
      const from = path[i];
      const to = path[i + 1];
      const key = `${from}->${to}`;
      // snr_towards[i] is the SNR of hop i (from i to i+1), scaled by 4.
      const raw = i < snrs.length ? snrs[i] : undefined;
      const snr = raw != null ? raw / 4 : null;

      const existing = map.get(key);
      if (existing && new Date(existing.server_time).getTime() >= ts) continue;
      map.set(key, { from, to, snr, server_time: observedAt });
      changed = true;
    }
    return changed;
  }

  /**
   * Ingest only the subpath between our node and the target (inclusive),
   * from both forward and return directions. An individual traceroute may
   * not have us and the target adjacent — our node could be the origin and
   * the target a mid-route hop, or any other combination — so we slice the
   * full path down to just the portion that represents the us↔target hop
   * chain, then merge those edges.
   */
  function ingest(tr: Traceroute, map: Map<string, EdgeData>) {
    if (myNodeNum == null) return false;
    let changed = false;

    const forwardPath = [tr.from_node, ...tr.route, tr.to_node];
    const fwd = subpath(forwardPath, tr.snr_towards, myNodeNum, nodeNum);
    if (fwd && fwd.path.length >= 2) {
      if (mergePath(map, fwd.path, fwd.snrs, tr.server_time)) changed = true;
    }

    if (tr.route_back && tr.route_back.length > 0) {
      const backPath = [tr.to_node, ...tr.route_back, tr.from_node];
      const back = subpath(backPath, tr.snr_back, myNodeNum, nodeNum);
      if (back && back.path.length >= 2) {
        if (mergePath(map, back.path, back.snrs, tr.server_time)) changed = true;
      }
    }
    return changed;
  }

  async function fetchInitial() {
    loading = true;
    try {
      // Fetch our own node_num (from persisted MyInfo) and this node's
      // traceroutes in parallel.
      const [myRes, trRes] = await Promise.all([
        fetch('/api/my-node').then((r) => (r.ok ? r.json() : null)),
        fetch(`/api/nodes/${nodeNum}/traceroutes`).then((r) => (r.ok ? r.json() : null)),
      ]);

      myNodeNum = myRes?.data?.node_num ?? null;

      const rows = ((trRes?.data ?? []) as Traceroute[]).filter((tr) =>
        myNodeNum != null ? pathsBridgeUsAndTarget(tr, myNodeNum, nodeNum) : false,
      );

      // /api/nodes/{n}/traceroutes returns most-recent first, so the first
      // qualifying row is the freshest us↔target trace.
      latestTrace = rows[0] ?? null;
      lastUpdate = Date.now();
    } finally {
      loading = false;
    }
  }

  // Refetch whenever the viewed node changes.
  $effect(() => {
    nodeNum;
    fetchInitial();
  });

  // Live updates — promote a newly arrived traceroute to "latest" when it
  // bridges our node and the target AND is newer than what we have.
  const unsubscribe = ws.on('new_traceroute', (data: unknown) => {
    const tr = data as TracerouteEvent;
    if (myNodeNum == null) return;
    const candidate = tr as Traceroute;
    if (!pathsBridgeUsAndTarget(candidate, myNodeNum, nodeNum)) return;
    if (
      !latestTrace ||
      new Date(candidate.server_time).getTime() >
        new Date(latestTrace.server_time).getTime()
    ) {
      latestTrace = candidate;
      lastUpdate = Date.now();
    }
  });

  onDestroy(() => {
    unsubscribe();
    if (simulation) simulation.stop();
  });

  function resolveNodeName(n: number): string {
    const node = mesh.nodes.get(n);
    if (node?.short_name) return node.short_name;
    if (node?.long_name) return node.long_name;
    return formatNodeId(n);
  }

  // Render — re-runs whenever the edge map or node name lookups change.
  $effect(() => {
    if (!svgEl || !containerEl) return;
    if (loading) return;

    // touch lastUpdate so WS-driven swaps trigger re-render reliably.
    lastUpdate;

    // Always render a single traceroute: either the one the parent explicitly
    // chose, or the most recent qualifying one.
    const active = override ?? latestTrace;
    let edgeList: EdgeData[] = [];
    if (active && myNodeNum != null) {
      const tmp = new Map<string, EdgeData>();
      ingest(active, tmp);
      edgeList = [...tmp.values()];
    }

    if (simulation) {
      simulation.stop();
      simulation = null;
    }
    const svg = d3.select(svgEl);
    svg.selectAll('*').remove();

    const width = containerEl.clientWidth;
    const height = Math.max(360, Math.min(520, width * 0.55));
    svg.attr('width', width).attr('height', height);

    if (edgeList.length === 0) return;

    const nowMs = Date.now();
    const nodeIds = new Set<number>();
    for (const e of edgeList) {
      nodeIds.add(e.from);
      nodeIds.add(e.to);
    }
    const nodes: GraphNode[] = [...nodeIds].map((id) => ({ id, name: resolveNodeName(id) }));

    const graphEdges: GraphEdge[] = edgeList.map((e) => ({
      source: e.from,
      target: e.to,
      snr: e.snr,
      age_s: (nowMs - new Date(e.server_time).getTime()) / 1000,
    }));

    // Color by SNR — red (bad) to green (good). Grey if no SNR.
    const snrColor = d3.scaleSequential(d3.interpolateRdYlGn).domain([-10, 15]);

    // Arrowhead markers for directed edges.
    const defs = svg.append('defs');
    defs
      .append('marker')
      .attr('id', 'arrow-nt')
      .attr('viewBox', '0 -5 10 10')
      .attr('refX', 22)
      .attr('refY', 0)
      .attr('markerWidth', 6)
      .attr('markerHeight', 6)
      .attr('orient', 'auto')
      .append('path')
      .attr('d', 'M0,-5L10,0L0,5')
      .attr('fill', '#b9ccb2');

    const g = svg.append('g');

    svg.call(
      d3
        .zoom<SVGSVGElement, unknown>()
        .scaleExtent([0.3, 4])
        .on('zoom', (event) => g.attr('transform', event.transform)),
    );

    // Fade edges older than 10 min.
    const opacityFor = (age_s: number) => Math.max(0.25, 1 - age_s / 600);

    const edgeSel = g
      .selectAll<SVGLineElement, GraphEdge>('.edge')
      .data(graphEdges)
      .enter()
      .append('line')
      .attr('class', 'edge')
      .attr('stroke', (d) => (d.snr != null ? snrColor(d.snr) : '#6a7a65'))
      .attr('stroke-width', 2)
      .attr('stroke-opacity', (d) => opacityFor(d.age_s))
      .attr('marker-end', 'url(#arrow-nt)');

    // Role-specific styling: the backend-connected node (origin of our view)
    // is electric blue, the searched target is primary green, every other hop
    // uses the rotating palette.
    const TARGET_COLOR = '#00ff41'; // primary green — the node we're viewing
    const BACKEND_COLOR = '#00d2fd'; // electric blue — our own node

    function roleColor(id: number): string {
      if (id === nodeNum) return TARGET_COLOR;
      if (myNodeNum != null && id === myNodeNum) return BACKEND_COLOR;
      return nodeColor(id);
    }
    function roleRadius(id: number): number {
      if (id === nodeNum || (myNodeNum != null && id === myNodeNum)) return 14;
      return 9;
    }

    // Cmd/Ctrl-click navigates to that node's detail page. Plain clicks are
    // left for dragging (the force-layout drag handler takes them).
    function maybeNavigate(event: MouseEvent, d: GraphNode) {
      if (event.metaKey || event.ctrlKey) {
        event.stopPropagation();
        event.preventDefault();
        goto(`/nodes/${d.id}`);
      }
    }

    const nodeSel = g
      .selectAll<SVGCircleElement, GraphNode>('.node')
      .data(nodes)
      .enter()
      .append('circle')
      .attr('class', 'node')
      .attr('r', (d) => roleRadius(d.id))
      .attr('fill', (d) => roleColor(d.id))
      .attr('fill-opacity', 0.9)
      .attr('stroke', (d) => roleColor(d.id))
      .attr('stroke-width', (d) =>
        d.id === nodeNum || (myNodeNum != null && d.id === myNodeNum) ? 2.5 : 1.5,
      )
      .style('cursor', 'grab')
      .on('click', (event, d) => maybeNavigate(event, d));

    nodeSel
      .append('title')
      .text((d) => `${d.name} — Cmd/Ctrl-click to open node page`);

    const labelSel = g
      .selectAll<SVGTextElement, GraphNode>('.label')
      .data(nodes)
      .enter()
      .append('text')
      .attr('class', 'label')
      .attr('fill', (d) => roleColor(d.id))
      .attr('font-family', "'Space Grotesk', system-ui, sans-serif")
      .attr('font-size', '10px')
      .attr('letter-spacing', '0.5px')
      .attr('text-anchor', 'start')
      .attr('dx', (d) => roleRadius(d.id) + 4)
      .attr('dy', 4)
      .text((d) => {
        let name = d.name.toUpperCase();
        if (d.id === nodeNum) name += ' (TARGET)';
        else if (myNodeNum != null && d.id === myNodeNum) name += ' (OURS)';
        return name;
      })
      .style('cursor', 'pointer')
      .on('click', (event, d) => maybeNavigate(event, d));

    const sim = d3
      .forceSimulation<GraphNode>(nodes)
      .force(
        'link',
        d3
          .forceLink<GraphNode, GraphEdge>(graphEdges)
          .id((d) => d.id)
          .distance(110),
      )
      .force('charge', d3.forceManyBody().strength(-320))
      .force('center', d3.forceCenter(width / 2, height / 2))
      .force('collide', d3.forceCollide<GraphNode>().radius(22))
      .on('tick', () => {
        edgeSel
          .attr('x1', (d) => (d.source as GraphNode).x ?? 0)
          .attr('y1', (d) => (d.source as GraphNode).y ?? 0)
          .attr('x2', (d) => (d.target as GraphNode).x ?? 0)
          .attr('y2', (d) => (d.target as GraphNode).y ?? 0);
        nodeSel.attr('cx', (d) => d.x ?? 0).attr('cy', (d) => d.y ?? 0);
        labelSel.attr('x', (d) => d.x ?? 0).attr('y', (d) => d.y ?? 0);
      });

    simulation = sim;

    const drag = d3
      .drag<SVGCircleElement, GraphNode>()
      .on('start', (event, d) => {
        if (!event.active) sim.alphaTarget(0.3).restart();
        d.fx = d.x;
        d.fy = d.y;
      })
      .on('drag', (event, d) => {
        d.fx = event.x;
        d.fy = event.y;
      })
      .on('end', (event, d) => {
        if (!event.active) sim.alphaTarget(0);
        d.fx = null;
        d.fy = null;
      });
    nodeSel.call(drag);
  });
</script>

<div class="wrap" bind:this={containerEl}>
  {#snippet activeCaption()}
    {@const active = override ?? latestTrace}
    {#if active}
      TRACEROUTE #{active.id} — {new Date(active.server_time).toLocaleString()}
      {override ? '(PINNED)' : '(LATEST)'}
    {:else}
      LIVE TOPOLOGY — US ↔ TARGET
    {/if}
  {/snippet}
  <div class="meta">
    <span class="caption">{@render activeCaption()}</span>
  </div>
  {#if loading}
    <p class="empty">// LOADING TRACEROUTE DATA...</p>
  {:else if myNodeNum == null}
    <p class="empty">// OUR OWN NODE NOT KNOWN YET — CONNECT A DEVICE TO ESTABLISH ORIGIN</p>
  {:else if !(override ?? latestTrace)}
    <p class="empty">// NO TRACEROUTES BETWEEN OUR NODE AND THIS TARGET YET — TRIGGER ONE FROM /NETWORK</p>
  {:else}
    <svg bind:this={svgEl} class="viz"></svg>
  {/if}
</div>

<style>
  .wrap {
    position: relative;
    width: 100%;
  }

  .meta {
    display: flex;
    justify-content: space-between;
    align-items: baseline;
    margin-bottom: var(--space-2);
  }

  .caption {
    font-family: var(--font-headline);
    font-size: 10px;
    letter-spacing: 0.75px;
    color: var(--on-surface-variant);
  }

  .viz {
    display: block;
    width: 100%;
  }

  .empty {
    font-family: var(--font-mono);
    font-size: 11px;
    color: var(--on-surface-variant);
    opacity: 0.7;
    padding: var(--space-4);
  }
</style>
