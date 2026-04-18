<script lang="ts">
  import {
    forceSimulation,
    forceLink,
    forceManyBody,
    forceCenter,
    forceCollide,
  } from 'd3-force';
  import { formatNodeId } from '$lib/utils/format';
  import { getMesh } from '$lib/stores/context';

  interface Edge {
    from_node: number;
    to_node: number;
    snr: number | null;
  }

  interface Props {
    nodes: Array<{ num: number; name: string; isRouter: boolean; online: boolean }>;
    edges: Edge[];
    layout: 'radial' | 'force' | 'tree';
  }

  let { nodes, edges, layout }: Props = $props();

  const mesh = getMesh();

  const W = 700;
  const H = 420;
  const CENTER = { x: W / 2, y: H / 2 };

  // Degree map — number of distinct link endpoints per node across `edges`.
  function degreeMap(): Map<number, number> {
    const m = new Map<number, number>();
    for (const e of edges) {
      m.set(e.from_node, (m.get(e.from_node) ?? 0) + 1);
      m.set(e.to_node, (m.get(e.to_node) ?? 0) + 1);
    }
    return m;
  }

  // Compute positions in one derived block — re-runs when layout or input changes.
  const positions = $derived.by(() => {
    const pos = new Map<number, { x: number; y: number }>();
    if (nodes.length === 0) return pos;

    if (layout === 'radial') {
      // Hub-and-spoke: highest-degree node at center; its direct neighbors on
      // ring 1; the rest on ring 2. Angles spread evenly within each ring.
      const deg = degreeMap();
      const sorted = [...nodes].sort(
        (a, b) => (deg.get(b.num) ?? 0) - (deg.get(a.num) ?? 0),
      );
      const hub = sorted[0];
      if (!hub) return pos;
      pos.set(hub.num, { x: CENTER.x, y: CENTER.y });

      const hubNeighbors = new Set<number>();
      for (const e of edges) {
        if (e.from_node === hub.num) hubNeighbors.add(e.to_node);
        else if (e.to_node === hub.num) hubNeighbors.add(e.from_node);
      }

      const ring1 = sorted.filter((n) => n.num !== hub.num && hubNeighbors.has(n.num));
      const ring2 = sorted.filter((n) => n.num !== hub.num && !hubNeighbors.has(n.num));

      const r1 = 110;
      const r2 = 190;
      ring1.forEach((n, i) => {
        const a = (i / Math.max(ring1.length, 1)) * Math.PI * 2 - Math.PI / 2;
        pos.set(n.num, { x: CENTER.x + Math.cos(a) * r1, y: CENTER.y + Math.sin(a) * r1 });
      });
      ring2.forEach((n, i) => {
        const a = (i / Math.max(ring2.length, 1)) * Math.PI * 2 - Math.PI / 2;
        pos.set(n.num, { x: CENTER.x + Math.cos(a) * r2, y: CENTER.y + Math.sin(a) * r2 });
      });
    } else if (layout === 'tree') {
      // Hop-count-ish tree: group by hop_count if known, else stride through.
      const byCol = new Map<number, Array<typeof nodes[0]>>();
      for (const n of nodes) {
        const node = mesh.nodes.get(n.num);
        const col = node?.hop_count ?? 0;
        if (!byCol.has(col)) byCol.set(col, []);
        byCol.get(col)!.push(n);
      }
      const cols = [...byCol.keys()].sort((a, b) => a - b);
      cols.forEach((colKey, ci) => {
        const col = byCol.get(colKey)!;
        col.forEach((n, ri) => {
          const x = 80 + ci * Math.min(180, (W - 160) / Math.max(cols.length - 1, 1));
          const y = 60 + (ri * (H - 120)) / Math.max(col.length - 1, 1);
          pos.set(n.num, { x, y });
        });
      });
    } else {
      // Real d3-force simulation. Seed positions with a deterministic hash so
      // the layout is reproducible across renders instead of snapping to a
      // different shape each time React/Svelte re-runs the derived block.
      interface SimNode {
        id: number;
        isRouter: boolean;
        x: number;
        y: number;
      }
      const simNodes: SimNode[] = nodes.map((n) => {
        const h = (n.num * 2654435761) >>> 0;
        return {
          id: n.num,
          isRouter: n.isRouter,
          x: CENTER.x + (((h & 0xffff) / 0xffff) - 0.5) * (W * 0.4),
          y: CENTER.y + ((((h >>> 16) & 0xffff) / 0xffff) - 0.5) * (H * 0.4),
        };
      });
      const byId = new Map(simNodes.map((n) => [n.id, n]));
      const simLinks = edges
        .filter((e) => byId.has(e.from_node) && byId.has(e.to_node))
        .map((e) => ({
          source: e.from_node,
          target: e.to_node,
          snr: e.snr,
        }));

      const sim = forceSimulation(simNodes as unknown as d3.SimulationNodeDatum[])
        .force(
          'link',
          forceLink(simLinks)
            .id((d: any) => d.id)
            .distance((l: any) => {
              // Strong SNR = short spring; unknown/negative = longer.
              const s = l.snr ?? 0;
              return Math.max(40, 110 - s * 4);
            })
            .strength(0.45),
        )
        .force('charge', forceManyBody().strength((n: any) => (n.isRouter ? -260 : -140)))
        .force('center', forceCenter(CENTER.x, CENTER.y))
        .force('collide', forceCollide(18))
        .stop();

      // Run a fixed number of ticks synchronously, then freeze.
      for (let i = 0; i < 300; i++) sim.tick();

      const pad = 24;
      for (const n of simNodes) {
        const x = Math.max(pad, Math.min(W - pad, n.x));
        const y = Math.max(pad, Math.min(H - pad, n.y));
        pos.set(n.id, { x, y });
      }
    }
    return pos;
  });

  function snrColor(snr: number | null): string {
    if (snr == null) return 'var(--text-mute)';
    if (snr < 0) return 'var(--critical)';
    if (snr < 3) return 'var(--alert)';
    return 'var(--accent)';
  }
</script>

<svg width="100%" height="100%" viewBox={`0 0 ${W} ${H}`} preserveAspectRatio="xMidYMid meet">
  <defs>
    <pattern id="hudgrid" width="40" height="40" patternUnits="userSpaceOnUse">
      <path d="M 40 0 L 0 0 0 40" fill="none" stroke="var(--grid)" stroke-width="0.5" opacity="0.5" />
    </pattern>
  </defs>
  <rect width={W} height={H} fill="url(#hudgrid)" />

  {#each edges as e, i (i)}
    {@const a = positions.get(e.from_node)}
    {@const b = positions.get(e.to_node)}
    {#if a && b}
      <line x1={a.x} y1={a.y} x2={b.x} y2={b.y}
            stroke={snrColor(e.snr)} stroke-opacity="0.25" stroke-width="1" />
    {/if}
  {/each}

  {#each nodes as n (n.num)}
    {@const p = positions.get(n.num)}
    {#if p}
      {@const size = n.isRouter ? 9 : 5}
      {@const fill = n.online ? (n.isRouter ? 'var(--accent)' : 'var(--accent-2)') : 'var(--offline)'}
      <g
        class="node"
        role="button"
        tabindex="0"
        aria-label={`Select node ${n.name}`}
        onclick={() => mesh.selectNode(n.num)}
        onkeydown={(e) => { if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); mesh.selectNode(n.num); } }}
      >
        <circle cx={p.x} cy={p.y} r={size} fill={fill} opacity={n.online ? 1 : 0.5} />
        {#if n.isRouter}
          <circle cx={p.x} cy={p.y} r={size + 4} fill="none" stroke={fill} stroke-opacity="0.4" />
        {/if}
        <text x={p.x + size + 4} y={p.y + 3} font-size="8" fill="var(--text-dim)" font-family="var(--font-mono)">
          {n.name}
        </text>
      </g>
    {/if}
  {/each}
</svg>

<style>
  svg { display: block; width: 100%; height: 100%; }
  .node { cursor: pointer; }
  .node:hover text { fill: var(--text); }
  .node:focus { outline: none; }
</style>
