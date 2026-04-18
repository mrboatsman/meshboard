<script lang="ts">
  import * as d3 from 'd3';
  import { goto } from '$app/navigation';
  import { getMesh } from '$lib/stores/context';
  import { formatNodeId } from '$lib/utils/format';

  interface LinkEntry {
    from_node: number;
    to_node: number;
    snr: number | null;
    rssi: number | null;
    avg_snr: number | null;
    hop_count: number | null;
    source: string | null;
    count: number;
  }

  const mesh = getMesh();

  let svgEl: SVGSVGElement | undefined = $state();
  let containerEl: HTMLDivElement | undefined = $state();
  let links = $state<LinkEntry[]>([]);
  let loading = $state(true);
  let error = $state<string | null>(null);
  let tooltip = $state<{ x: number; y: number; from: string; to: string; snr: number | null; rssi: number | null; avg: number | null; hop: number | null; source: string | null; count: number; hasLink: boolean } | null>(null);
  let highlightedNode = $state<string | null>(null);

  function resolveNodeName(nodeNum: number): string {
    const node = mesh.nodes.get(nodeNum);
    return node?.long_name ?? formatNodeId(nodeNum);
  }

  async function fetchLinks() {
    loading = true;
    error = null;
    try {
      const res = await fetch('/api/links');
      if (res.ok) {
        const data = await res.json();
        links = Array.isArray(data) ? data : data.data ?? [];
      } else {
        links = [];
      }
    } catch {
      links = [];
      error = 'BACKEND UNAVAILABLE';
    } finally {
      loading = false;
    }
  }

  $effect(() => {
    fetchLinks();
  });

  $effect(() => {
    if (!svgEl || !containerEl || loading) return;

    const svg = d3.select(svgEl);
    svg.selectAll('*').remove();

    if (links.length === 0) return;

    // Extract unique node names
    const nodeNums = new Set<number>();
    for (const link of links) {
      nodeNums.add(link.from_node);
      nodeNums.add(link.to_node);
    }
    const nodeNames = [...nodeNums].map(n => ({ num: n, name: resolveNodeName(n) }))
      .sort((a, b) => a.name.localeCompare(b.name));

    // Build lookup
    const linkMap = new Map<string, LinkEntry>();
    for (const link of links) {
      linkMap.set(`${link.from_node}-${link.to_node}`, link);
    }

    const n = nodeNames.length;
    const containerWidth = containerEl.clientWidth;
    const margin = { top: 120, right: 20, bottom: 20, left: 120 };
    const availableSize = Math.min(containerWidth - margin.left - margin.right, 600);
    const cellSize = Math.max(16, Math.min(40, Math.floor(availableSize / n)));
    const width = margin.left + n * cellSize + margin.right;
    const height = margin.top + n * cellSize + margin.bottom;

    svg.attr('width', width).attr('height', height);

    const colorScale = d3.scaleSequential(d3.interpolateRdYlGn).domain([-10, 15]);

    const g = svg.append('g');

    // Cells
    for (let row = 0; row < n; row++) {
      for (let col = 0; col < n; col++) {
        const fromNode = nodeNames[row];
        const toNode = nodeNames[col];
        const key = `${fromNode.num}-${toNode.num}`;
        const link = linkMap.get(key);

        const cell = g.append('rect')
          .attr('x', margin.left + col * cellSize)
          .attr('y', margin.top + row * cellSize)
          .attr('width', cellSize - 1)
          .attr('height', cellSize - 1)
          .attr('fill', link && link.snr != null ? colorScale(link.snr) : '#0a0e14')
          .attr('class', 'matrix-cell')
          .style('cursor', 'pointer');

        cell.on('mouseenter', (event: MouseEvent) => {
          tooltip = {
            x: event.clientX,
            y: event.clientY,
            from: fromNode.name,
            to: toNode.name,
            snr: link?.snr ?? null,
            rssi: link?.rssi ?? null,
            avg: link?.avg_snr ?? null,
            hop: link?.hop_count ?? null,
            source: link?.source ?? null,
            count: link?.count ?? 0,
            hasLink: !!link,
          };
        });

        cell.on('mousemove', (event: MouseEvent) => {
          if (tooltip) {
            tooltip = { ...tooltip, x: event.clientX, y: event.clientY };
          }
        });

        cell.on('mouseleave', () => {
          tooltip = null;
        });

        cell.on('click', () => {
          highlightedNode = highlightedNode === fromNode.name ? null : fromNode.name;
        });
      }
    }

    // Highlight row/column
    if (highlightedNode) {
      const idx = nodeNames.findIndex(n => n.name === highlightedNode);
      if (idx >= 0) {
        // Row highlight
        g.append('rect')
          .attr('x', margin.left)
          .attr('y', margin.top + idx * cellSize)
          .attr('width', n * cellSize)
          .attr('height', cellSize - 1)
          .attr('fill', 'none')
          .attr('stroke', '#00ff41')
          .attr('stroke-width', 1.5)
          .attr('pointer-events', 'none');
        // Column highlight
        g.append('rect')
          .attr('x', margin.left + idx * cellSize)
          .attr('y', margin.top)
          .attr('width', cellSize - 1)
          .attr('height', n * cellSize)
          .attr('fill', 'none')
          .attr('stroke', '#00ff41')
          .attr('stroke-width', 1.5)
          .attr('pointer-events', 'none');
      }
    }

    // Y-axis labels (row = from_node)
    for (let i = 0; i < n; i++) {
      const num = nodeNames[i].num;
      const label = g.append('text')
        .attr('x', margin.left - 6)
        .attr('y', margin.top + i * cellSize + cellSize / 2)
        .attr('text-anchor', 'end')
        .attr('dominant-baseline', 'central')
        .attr('fill', highlightedNode === nodeNames[i].name ? '#00ff41' : '#b9ccb2')
        .attr('font-family', "'Space Grotesk', system-ui, sans-serif")
        .attr('font-size', '10px')
        .attr('letter-spacing', '0.5px')
        .style('cursor', 'pointer')
        .text(nodeNames[i].name.toUpperCase())
        .on('click', (event: MouseEvent) => {
          if (event.metaKey || event.ctrlKey) {
            event.stopPropagation();
            goto(`/nodes/${num}`);
          }
        });
      label.append('title').text(`${nodeNames[i].name} — Cmd/Ctrl-click to open node page`);
    }

    // X-axis labels (col = to_node)
    for (let i = 0; i < n; i++) {
      const num = nodeNames[i].num;
      const label = g.append('text')
        .attr('x', margin.left + i * cellSize + cellSize / 2)
        .attr('y', margin.top - 6)
        .attr('text-anchor', 'start')
        .attr('dominant-baseline', 'central')
        .attr('fill', highlightedNode === nodeNames[i].name ? '#00ff41' : '#b9ccb2')
        .attr('font-family', "'Space Grotesk', system-ui, sans-serif")
        .attr('font-size', '10px')
        .attr('letter-spacing', '0.5px')
        .attr('transform', `rotate(-45, ${margin.left + i * cellSize + cellSize / 2}, ${margin.top - 6})`)
        .style('cursor', 'pointer')
        .text(nodeNames[i].name.toUpperCase())
        .on('click', (event: MouseEvent) => {
          if (event.metaKey || event.ctrlKey) {
            event.stopPropagation();
            goto(`/nodes/${num}`);
          }
        });
      label.append('title').text(`${nodeNames[i].name} — Cmd/Ctrl-click to open node page`);
    }
  });
</script>

<div class="link-matrix" bind:this={containerEl}>
  {#if loading}
    <div class="empty-state">
      <p class="text-mono">// LOADING LINK DATA...</p>
    </div>
  {:else if links.length === 0}
    <div class="empty-state">
      <p class="text-mono">// NO LINK DATA AVAILABLE{error ? ` — ${error}` : ''}</p>
    </div>
  {:else}
    <svg bind:this={svgEl} class="viz"></svg>
  {/if}

  {#if tooltip}
    <div
      class="tooltip"
      style="left: {tooltip.x + 12}px; top: {tooltip.y - 10}px;"
    >
      <div class="tooltip-row"><span class="tooltip-label">FROM</span> <span class="tooltip-value">{tooltip.from.toUpperCase()}</span></div>
      <div class="tooltip-row"><span class="tooltip-label">TO</span> <span class="tooltip-value">{tooltip.to.toUpperCase()}</span></div>
      {#if tooltip.hasLink}
        <div class="tooltip-row"><span class="tooltip-label">SNR</span> <span class="tooltip-value">{tooltip.snr != null ? `${tooltip.snr.toFixed(1)} dB` : '—'}</span></div>
        {#if tooltip.rssi != null}
          <div class="tooltip-row"><span class="tooltip-label">RSSI</span> <span class="tooltip-value">{tooltip.rssi} dBm</span></div>
        {/if}
        <div class="tooltip-row"><span class="tooltip-label">AVG 24H</span> <span class="tooltip-value">{tooltip.avg != null ? `${tooltip.avg.toFixed(1)} dB` : '—'}</span></div>
        {#if tooltip.hop != null}
          <div class="tooltip-row"><span class="tooltip-label">HOPS</span> <span class="tooltip-value">{tooltip.hop}</span></div>
        {/if}
        {#if tooltip.source}
          <div class="tooltip-row"><span class="tooltip-label">SOURCE</span> <span class="tooltip-value">{tooltip.source.toUpperCase()}</span></div>
        {/if}
        <div class="tooltip-row"><span class="tooltip-label">REPORTS</span> <span class="tooltip-value">{tooltip.count}</span></div>
      {:else}
        <div class="tooltip-row"><span class="tooltip-label">LINK</span> <span class="tooltip-value">NO DATA</span></div>
      {/if}
    </div>
  {/if}
</div>

<style>
  .link-matrix {
    position: relative;
    width: 100%;
    overflow-x: auto;
  }

  .viz {
    display: block;
  }

  .empty-state {
    display: flex;
    align-items: center;
    justify-content: center;
    min-height: 200px;
  }

  .empty-state p {
    color: var(--primary-container);
    opacity: 0.7;
  }

  .tooltip {
    position: fixed;
    background: var(--surface-container-highest);
    padding: var(--space-3);
    z-index: 100;
    pointer-events: none;
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 160px;
  }

  .tooltip-row {
    display: flex;
    justify-content: space-between;
    gap: var(--space-4);
  }

  .tooltip-label {
    font-family: var(--font-headline);
    font-size: 10px;
    letter-spacing: 0.5px;
    color: var(--on-surface-variant);
    text-transform: uppercase;
  }

  .tooltip-value {
    font-family: var(--font-mono);
    font-size: 11px;
    color: var(--on-surface);
  }
</style>
