<script lang="ts">
  import * as d3 from 'd3';
  import { onDestroy } from 'svelte';
  import { goto } from '$app/navigation';
  import { getMesh, getWs } from '$lib/stores/context';
  import { formatNodeId, nodeColor } from '$lib/utils/format';
  import type { TracerouteEvent } from '$lib/types/websocket';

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

  interface GraphNode {
    id: number;
    name: string;
    appearances: number;
    x?: number;
    y?: number;
    fx?: number | null;
    fy?: number | null;
  }

  interface GraphEdge {
    source: number | GraphNode;
    target: number | GraphNode;
    weight: number;
    avgSnr: number;
  }

  const mesh = getMesh();
  const ws = getWs();

  let svgEl: SVGSVGElement | undefined = $state();
  let containerEl: HTMLDivElement | undefined = $state();
  let traceroutes = $state<Traceroute[]>([]);
  let loading = $state(true);
  let simulation: d3.Simulation<GraphNode, GraphEdge> | null = null;

  function resolveNodeName(nodeNum: number): string {
    const node = mesh.nodes.get(nodeNum);
    return node?.long_name ?? formatNodeId(nodeNum);
  }

  async function fetchTraceroutes() {
    loading = true;
    try {
      const res = await fetch('/api/traceroutes?limit=100');
      if (res.ok) {
        const data = await res.json();
        traceroutes = Array.isArray(data) ? data : data.data ?? [];
      } else {
        traceroutes = [];
      }
    } catch {
      traceroutes = [];
    } finally {
      loading = false;
    }
  }

  // Initial fetch
  $effect(() => {
    fetchTraceroutes();
  });

  // Live updates — append new traceroutes as they arrive
  const unsubscribe = ws.on('new_traceroute', (data: unknown) => {
    const tr = data as TracerouteEvent;
    const newEntry: Traceroute = {
      id: tr.id,
      from_node: tr.from_node,
      to_node: tr.to_node,
      route: tr.route,
      snr_towards: tr.snr_towards,
      route_back: tr.route_back,
      snr_back: tr.snr_back,
      server_time: tr.server_time,
    };
    traceroutes = [newEntry, ...traceroutes].slice(0, 200);
  });

  onDestroy(() => {
    unsubscribe();
  });

  $effect(() => {
    if (!svgEl || !containerEl || loading) return;
    if (traceroutes.length === 0) return;

    // Clean up previous simulation
    if (simulation) {
      simulation.stop();
      simulation = null;
    }

    const svg = d3.select(svgEl);
    svg.selectAll('*').remove();

    const width = containerEl.clientWidth;
    const height = Math.max(400, Math.min(600, width * 0.6));

    svg.attr('width', width).attr('height', height);

    // Extract nodes and edges from traceroutes
    const nodeAppearances = new Map<number, number>();
    const edgeMap = new Map<string, { weight: number; snrs: number[] }>();

    function processRoute(route: number[], snrs: number[]) {
      for (let i = 0; i < route.length; i++) {
        const nodeNum = route[i];
        nodeAppearances.set(nodeNum, (nodeAppearances.get(nodeNum) ?? 0) + 1);

        if (i < route.length - 1) {
          const from = route[i];
          const to = route[i + 1];
          const key = `${from}-${to}`;
          const existing = edgeMap.get(key) ?? { weight: 0, snrs: [] };
          existing.weight++;
          if (i < snrs.length) {
            existing.snrs.push(snrs[i] / 4); // SNR scaled by 4
          }
          edgeMap.set(key, existing);
        }
      }
    }

    for (const tr of traceroutes) {
      // Forward path: from_node -> route nodes -> to_node
      const forwardRoute = [tr.from_node, ...tr.route, tr.to_node];
      processRoute(forwardRoute, tr.snr_towards);

      // Return path
      if (tr.route_back && tr.route_back.length > 0) {
        const backRoute = [tr.to_node, ...tr.route_back, tr.from_node];
        processRoute(backRoute, tr.snr_back);
      }
    }

    const nodes: GraphNode[] = [...nodeAppearances.entries()].map(([id, appearances]) => ({
      id,
      name: resolveNodeName(id),
      appearances,
    }));

    const nodeIds = new Set(nodes.map(n => n.id));

    const edges: GraphEdge[] = [...edgeMap.entries()]
      .filter(([key]) => {
        const [from, to] = key.split('-').map(Number);
        return nodeIds.has(from) && nodeIds.has(to);
      })
      .map(([key, data]) => {
        const [from, to] = key.split('-').map(Number);
        const avgSnr = data.snrs.length > 0 ? data.snrs.reduce((a, b) => a + b, 0) / data.snrs.length : 0;
        return { source: from, target: to, weight: data.weight, avgSnr };
      });

    // Color scale for SNR on edges
    const snrColorScale = d3.scaleSequential(d3.interpolateRdYlGn).domain([-10, 15]);

    // Arrow marker
    const defs = svg.append('defs');
    defs.append('marker')
      .attr('id', 'arrowhead')
      .attr('viewBox', '0 -5 10 10')
      .attr('refX', 20)
      .attr('refY', 0)
      .attr('markerWidth', 6)
      .attr('markerHeight', 6)
      .attr('orient', 'auto')
      .append('path')
      .attr('d', 'M0,-5L10,0L0,5')
      .attr('fill', '#b9ccb2');

    // Main group for zoom/pan
    const g = svg.append('g');

    // Zoom behavior
    const zoom = d3.zoom<SVGSVGElement, unknown>()
      .scaleExtent([0.3, 4])
      .on('zoom', (event) => {
        g.attr('transform', event.transform);
      });

    svg.call(zoom);

    // Edge thickness scale
    const maxWeight = d3.max(edges, d => d.weight) ?? 1;
    const edgeWidthScale = d3.scaleLinear().domain([1, maxWeight]).range([1, 5]);

    // Draw edges
    const edgeSelection = g.selectAll<SVGLineElement, GraphEdge>('.edge')
      .data(edges)
      .enter()
      .append('line')
      .attr('class', 'edge')
      .attr('stroke', d => snrColorScale(d.avgSnr))
      .attr('stroke-width', d => edgeWidthScale(d.weight))
      .attr('stroke-opacity', 0.7)
      .attr('marker-end', 'url(#arrowhead)');

    // Cmd/Ctrl-click on a node navigates to its detail page.
    function maybeNavigate(event: MouseEvent, d: GraphNode) {
      if (event.metaKey || event.ctrlKey) {
        event.stopPropagation();
        event.preventDefault();
        goto(`/nodes/${d.id}`);
      }
    }

    // Draw nodes
    const nodeSelection = g.selectAll<SVGCircleElement, GraphNode>('.node')
      .data(nodes)
      .enter()
      .append('circle')
      .attr('class', 'node')
      .attr('r', d => Math.sqrt(d.appearances) * 5 + 8)
      .attr('fill', d => nodeColor(d.id))
      .attr('fill-opacity', 0.85)
      .attr('stroke', '#1c2026')
      .attr('stroke-width', 1.5)
      .style('cursor', 'grab')
      .on('click', (event, d) => maybeNavigate(event, d));

    nodeSelection
      .append('title')
      .text(d => `${d.name} — Cmd/Ctrl-click to open node page`);

    // Labels
    const labelSelection = g.selectAll<SVGTextElement, GraphNode>('.label')
      .data(nodes)
      .enter()
      .append('text')
      .attr('class', 'label')
      .attr('fill', '#b9ccb2')
      .attr('font-family', "'Space Grotesk', system-ui, sans-serif")
      .attr('font-size', '10px')
      .attr('letter-spacing', '0.5px')
      .attr('text-anchor', 'start')
      .attr('dx', d => Math.sqrt(d.appearances) * 5 + 12)
      .attr('dy', 4)
      .style('cursor', 'pointer')
      .text(d => d.name.toUpperCase())
      .on('click', (event, d) => maybeNavigate(event, d));

    // Force simulation
    const sim = d3.forceSimulation<GraphNode>(nodes)
      .force('link', d3.forceLink<GraphNode, GraphEdge>(edges).id(d => d.id).distance(100))
      .force('charge', d3.forceManyBody().strength(-300))
      .force('center', d3.forceCenter(width / 2, height / 2))
      .force('collide', d3.forceCollide<GraphNode>().radius(d => Math.sqrt(d.appearances) * 5 + 16))
      .on('tick', () => {
        edgeSelection
          .attr('x1', d => (d.source as GraphNode).x ?? 0)
          .attr('y1', d => (d.source as GraphNode).y ?? 0)
          .attr('x2', d => (d.target as GraphNode).x ?? 0)
          .attr('y2', d => (d.target as GraphNode).y ?? 0);

        nodeSelection
          .attr('cx', d => d.x ?? 0)
          .attr('cy', d => d.y ?? 0);

        labelSelection
          .attr('x', d => d.x ?? 0)
          .attr('y', d => d.y ?? 0);
      });

    simulation = sim;

    // Drag behavior
    const drag = d3.drag<SVGCircleElement, GraphNode>()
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

    nodeSelection.call(drag);

    // Legend
    const legendWidth = 120;
    const legendHeight = 10;
    const legendX = width - legendWidth - 20;
    const legendY = 20;

    const legendGroup = svg.append('g')
      .attr('transform', `translate(${legendX}, ${legendY})`);

    // Gradient for legend
    const gradientId = 'snr-gradient';
    const gradient = defs.append('linearGradient')
      .attr('id', gradientId)
      .attr('x1', '0%')
      .attr('x2', '100%');

    const stops = [0, 0.25, 0.5, 0.75, 1];
    for (const stop of stops) {
      const snrValue = -10 + stop * 25;
      gradient.append('stop')
        .attr('offset', `${stop * 100}%`)
        .attr('stop-color', snrColorScale(snrValue));
    }

    legendGroup.append('rect')
      .attr('width', legendWidth)
      .attr('height', legendHeight)
      .attr('fill', `url(#${gradientId})`);

    legendGroup.append('text')
      .attr('x', 0)
      .attr('y', legendHeight + 12)
      .attr('fill', '#b9ccb2')
      .attr('font-family', "'Space Grotesk', system-ui, sans-serif")
      .attr('font-size', '9px')
      .attr('letter-spacing', '0.5px')
      .text('-10 DB');

    legendGroup.append('text')
      .attr('x', legendWidth)
      .attr('y', legendHeight + 12)
      .attr('text-anchor', 'end')
      .attr('fill', '#b9ccb2')
      .attr('font-family', "'Space Grotesk', system-ui, sans-serif")
      .attr('font-size', '9px')
      .attr('letter-spacing', '0.5px')
      .text('15 DB');

    legendGroup.append('text')
      .attr('x', legendWidth / 2)
      .attr('y', -4)
      .attr('text-anchor', 'middle')
      .attr('fill', '#b9ccb2')
      .attr('font-family', "'Space Grotesk', system-ui, sans-serif")
      .attr('font-size', '9px')
      .attr('letter-spacing', '0.5px')
      .text('SNR');
  });

  onDestroy(() => {
    if (simulation) {
      simulation.stop();
      simulation = null;
    }
  });
</script>

<div class="traceroute-graph" bind:this={containerEl}>
  {#if loading}
    <div class="empty-state">
      <p class="text-mono">// LOADING TRACEROUTE DATA...</p>
    </div>
  {:else if traceroutes.length === 0}
    <div class="empty-state">
      <p class="text-mono">// NO TRACEROUTE DATA — INITIATE TRACEROUTE FROM YOUR DEVICE</p>
    </div>
  {:else}
    <svg bind:this={svgEl} class="viz"></svg>
  {/if}
</div>

<style>
  .traceroute-graph {
    position: relative;
    width: 100%;
    min-height: 400px;
  }

  .viz {
    display: block;
    width: 100%;
  }

  .empty-state {
    display: flex;
    align-items: center;
    justify-content: center;
    min-height: 400px;
  }

  .empty-state p {
    color: var(--primary-container);
    opacity: 0.7;
  }
</style>
