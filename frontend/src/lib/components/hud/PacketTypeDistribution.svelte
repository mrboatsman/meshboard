<script lang="ts">
  import * as d3 from 'd3';
  import { onMount, onDestroy } from 'svelte';

  interface PacketBucket {
    bucket: string;
    portnum: number | null;
    portnum_label: string;
    count: number;
  }
  interface PacketTotal {
    portnum: number | null;
    portnum_label: string;
    count: number;
  }

  // Maps each known portnum_label to a HUD token. Anything unknown falls back
  // to text-dim so we don't mint new colors on the fly.
  const TYPE_COLORS: Record<string, string> = {
    TEXT_MESSAGE: 'var(--accent)',
    POSITION: 'var(--alert)',
    NODEINFO: 'var(--accent-2)',
    TELEMETRY: 'var(--magenta)',
    ROUTING: 'var(--text-dim)',
    NEIGHBORINFO: '#34d399',
    TRACEROUTE: '#f472b6',
    ADMIN: '#fb923c',
    ENCRYPTED: 'var(--offline)',
  };
  function color(label: string): string {
    return TYPE_COLORS[label] ?? 'var(--text-dim)';
  }

  type Range = '1h' | '6h' | '24h' | '7d';

  const RANGE_CONFIG: Record<Range, { hours: number; bucketMinutes: number }> = {
    '1h':  { hours: 1,   bucketMinutes: 5 },
    '6h':  { hours: 6,   bucketMinutes: 30 },
    '24h': { hours: 24,  bucketMinutes: 60 },
    '7d':  { hours: 168, bucketMinutes: 360 },
  };

  let range = $state<Range>('24h');
  let buckets = $state<PacketBucket[]>([]);
  let totals = $state<PacketTotal[]>([]);
  let loading = $state(true);

  let svgEl: SVGSVGElement | undefined = $state();
  let containerEl: HTMLDivElement | undefined = $state();

  // --- Pivoted data + label order derived once; used by both the draw
  //     effect and the hover tooltip so they stay in sync.
  interface PivotRow { bucket: string; [key: string]: string | number }

  const allLabels = $derived([...new Set(buckets.map((b) => b.portnum_label))].sort());

  const pivoted = $derived.by<PivotRow[]>(() => {
    if (buckets.length === 0) return [];
    const byBucket = d3.group(buckets, (d) => d.bucket);
    const labels = allLabels;
    return [...byBucket.entries()]
      .map(([bucket, items]) => {
        const row: PivotRow = { bucket };
        for (const label of labels) row[label] = 0;
        for (const item of items) row[item.portnum_label] = item.count;
        return row;
      })
      .sort((a, b) => a.bucket.localeCompare(b.bucket));
  });

  // --- Hover state + geometry shared between draw effect and HTML overlay.
  const MARGIN = { top: 10, right: 14, bottom: 22, left: 36 };
  // Most recent scales from the draw effect — used at hover time for precise
  // snapping. Plain `let`, not $state — hover reads them synchronously.
  let xScale: d3.ScaleTime<number, number> | null = null;

  let hoverIdx = $state<number | null>(null);
  let hoverX = $state(0);
  let containerRect = $state<DOMRect | null>(null);

  const hoverRow = $derived(
    hoverIdx != null && hoverIdx >= 0 && hoverIdx < pivoted.length ? pivoted[hoverIdx] : null,
  );

  const hoverBreakdown = $derived.by(() => {
    if (!hoverRow) return null;
    const entries = allLabels
      .map((label) => ({ label, count: (hoverRow[label] as number) ?? 0 }))
      .filter((e) => e.count > 0);
    const total = entries.reduce((s, e) => s + e.count, 0);
    entries.sort((a, b) => b.count - a.count);
    return {
      bucket: hoverRow.bucket as string,
      total,
      entries: entries.map((e) => ({
        ...e,
        pct: total > 0 ? (e.count / total) * 100 : 0,
      })),
    };
  });

  async function load() {
    loading = true;
    try {
      const cfg = RANGE_CONFIG[range];
      const to = new Date();
      const from = new Date(to.getTime() - cfg.hours * 60 * 60 * 1000);
      const qs = new URLSearchParams({
        bucket: String(cfg.bucketMinutes),
        from: from.toISOString(),
        to: to.toISOString(),
      });
      const [distRes, totRes] = await Promise.all([
        fetch(`/api/packets/distribution?${qs.toString()}`),
        fetch(`/api/packets/totals?from=${encodeURIComponent(from.toISOString())}&to=${encodeURIComponent(to.toISOString())}`),
      ]);
      if (distRes.ok) buckets = (await distRes.json()).data ?? [];
      if (totRes.ok) totals = (await totRes.json()).data ?? [];
    } catch (e) {
      console.error('Failed to load packet distribution:', e);
    } finally {
      loading = false;
    }
  }

  let pollId: ReturnType<typeof setInterval> | null = null;
  onMount(() => {
    load();
    pollId = setInterval(load, 60_000);
  });
  onDestroy(() => {
    if (pollId != null) clearInterval(pollId);
  });

  // Draw the chart whenever data (pivoted) or container size changes.
  $effect(() => {
    if (!svgEl || !containerEl || pivoted.length === 0) return;

    const width = containerEl.clientWidth;
    const height = containerEl.clientHeight;
    if (width === 0 || height === 0) return;

    const svg = d3.select(svgEl);
    svg.selectAll('*').remove();
    svg.attr('width', width).attr('height', height);

    const x = d3
      .scaleTime()
      .domain(d3.extent(pivoted, (d) => new Date(d.bucket)) as [Date, Date])
      .range([MARGIN.left, width - MARGIN.right]);
    xScale = x;

    const stack = d3
      .stack<PivotRow>()
      .keys(allLabels)
      .value((d, key) => (d[key] as number) ?? 0);

    const stacked = stack(pivoted);
    const yMax = d3.max(stacked, (layer) => d3.max(layer, (d) => d[1])) ?? 1;
    const y = d3.scaleLinear().domain([0, yMax]).nice().range([height - MARGIN.bottom, MARGIN.top]);

    const area = d3
      .area<d3.SeriesPoint<PivotRow>>()
      .x((d) => x(new Date(d.data.bucket)))
      .y0((d) => y(d[0]))
      .y1((d) => y(d[1]))
      .curve(d3.curveMonotoneX);

    svg
      .append('g')
      .selectAll('path')
      .data(stacked)
      .join('path')
      .attr('d', area as any)
      .attr('fill', (d) => color(d.key))
      .attr('opacity', 0.85);

    // Axes
    svg
      .append('g')
      .attr('transform', `translate(0,${height - MARGIN.bottom})`)
      .call(
        d3
          .axisBottom(x)
          .ticks(6)
          .tickFormat((d) => {
            const date = d as Date;
            return date.toLocaleTimeString('en-US', { hour12: false, hour: '2-digit', minute: '2-digit' });
          }),
      )
      .call((g) => g.select('.domain').remove())
      .call((g) => g.selectAll('.tick line').remove())
      .call((g) =>
        g
          .selectAll('.tick text')
          .attr('fill', 'var(--axis)')
          .attr('font-family', 'var(--font-mono)')
          .attr('font-size', '9px'),
      );

    svg
      .append('g')
      .attr('transform', `translate(${MARGIN.left},0)`)
      .call(d3.axisLeft(y).ticks(4))
      .call((g) => g.select('.domain').remove())
      .call((g) =>
        g
          .selectAll('.tick line')
          .attr('stroke', 'var(--grid)')
          .attr('stroke-dasharray', '2 4')
          .attr('opacity', 0.5)
          .attr('x2', width - MARGIN.left - MARGIN.right),
      )
      .call((g) =>
        g
          .selectAll('.tick text')
          .attr('fill', 'var(--axis)')
          .attr('font-family', 'var(--font-mono)')
          .attr('font-size', '9px'),
      );
  });

  // Re-render on container resize.
  $effect(() => {
    if (!containerEl) return;
    const observer = new ResizeObserver(() => {
      buckets = [...buckets];
    });
    observer.observe(containerEl);
    return () => observer.disconnect();
  });

  // --- Pointer handlers: snap to the nearest bucket using xScale.invert.
  function onPointerMove(e: PointerEvent) {
    if (!containerEl || !xScale || pivoted.length === 0) return;
    const rect = containerEl.getBoundingClientRect();
    containerRect = rect;
    const relX = e.clientX - rect.left;
    // Clamp to the plotted x-range so hovering the margins still snaps to the
    // edge buckets.
    const clampedX = Math.max(MARGIN.left, Math.min(rect.width - MARGIN.right, relX));
    const date = xScale.invert(clampedX);
    let bestIdx = 0;
    let bestDist = Infinity;
    for (let i = 0; i < pivoted.length; i++) {
      const bt = new Date(pivoted[i].bucket).getTime();
      const dist = Math.abs(bt - date.getTime());
      if (dist < bestDist) {
        bestDist = dist;
        bestIdx = i;
      }
    }
    hoverIdx = bestIdx;
    hoverX = xScale(new Date(pivoted[bestIdx].bucket as string));
  }

  function onPointerLeave() {
    hoverIdx = null;
  }

  function formatBucketTime(iso: string): string {
    const d = new Date(iso);
    if (range === '7d') {
      return d.toLocaleString('en-US', {
        month: 'short',
        day: '2-digit',
        hour: '2-digit',
        minute: '2-digit',
        hour12: false,
      });
    }
    return d.toLocaleTimeString('en-US', { hour12: false, hour: '2-digit', minute: '2-digit' });
  }

  // Clamp the tooltip inside the chart host.
  const tooltipLeft = $derived.by(() => {
    if (!containerRect) return hoverX;
    const TT_WIDTH = 220;
    const GUTTER = 12;
    const maxLeft = containerRect.width - TT_WIDTH - GUTTER;
    return Math.max(GUTTER, Math.min(maxLeft, hoverX + GUTTER));
  });
</script>

<div class="wrap">
  <div class="controls">
    <div class="seg">
      {#each ['1h', '6h', '24h', '7d'] as const as r (r)}
        <button class="seg-btn" class:on={range === r} onclick={() => { range = r; load(); }}>{r.toUpperCase()}</button>
      {/each}
    </div>
  </div>

  <div
    class="chart-host"
    bind:this={containerEl}
    onpointermove={onPointerMove}
    onpointerleave={onPointerLeave}
    role="img"
    aria-label="Packet type distribution over time"
  >
    {#if loading && buckets.length === 0}
      <div class="empty">// LOADING PACKET DATA...</div>
    {:else if buckets.length === 0}
      <div class="empty">// NO PACKET DATA YET</div>
    {:else}
      <svg bind:this={svgEl}></svg>
      {#if hoverIdx != null}
        <div class="crosshair" style:left={`${hoverX}px`}></div>
        {#if hoverBreakdown}
          <div class="tooltip" style:left={`${tooltipLeft}px`}>
            <div class="tt-head">
              <span class="tt-time">{formatBucketTime(hoverBreakdown.bucket)}</span>
              <span class="tt-total">{hoverBreakdown.total} pkt</span>
            </div>
            {#if hoverBreakdown.entries.length === 0}
              <div class="tt-empty">// NO PACKETS</div>
            {:else}
              <div class="tt-rows">
                {#each hoverBreakdown.entries as e (e.label)}
                  <div class="tt-row">
                    <span class="tt-swatch" style:background={color(e.label)}></span>
                    <span class="tt-label">{e.label}</span>
                    <span class="tt-count">{e.count}</span>
                    <span class="tt-pct">{e.pct.toFixed(1)}%</span>
                  </div>
                {/each}
              </div>
            {/if}
          </div>
        {/if}
      {/if}
    {/if}
  </div>

  {#if totals.length > 0}
    <div class="legend">
      {#each totals as t (t.portnum_label)}
        <div class="legend-item">
          <span class="swatch" style:background={color(t.portnum_label)}></span>
          <span class="lbl">{t.portnum_label}</span>
          <span class="cnt">{t.count.toLocaleString()}</span>
        </div>
      {/each}
    </div>
  {/if}
</div>

<style>
  .wrap {
    display: flex;
    flex-direction: column;
    gap: 8px;
    flex: 1;
    min-height: 0;
  }
  .controls {
    display: flex;
    justify-content: flex-end;
  }
  .seg {
    display: flex;
    gap: 1px;
    background: var(--border);
  }
  .seg-btn {
    padding: 3px 8px;
    font-family: var(--font-mono);
    font-size: 10px;
    letter-spacing: 1px;
    font-weight: 600;
    background: var(--panel);
    color: var(--text-dim);
    cursor: pointer;
  }
  .seg-btn.on { background: var(--panel-hi); color: var(--accent); }

  .chart-host {
    flex: 1;
    min-height: 0;
    position: relative;
  }
  .chart-host svg { display: block; width: 100%; height: 100%; }

  .crosshair {
    position: absolute;
    top: 0;
    bottom: 22px;
    width: 1px;
    background: var(--magenta);
    opacity: 0.6;
    pointer-events: none;
  }

  .tooltip {
    position: absolute;
    top: 6px;
    width: 220px;
    background: var(--panel-hi);
    border: 1px solid var(--border-hi);
    padding: 8px 10px;
    pointer-events: none;
    z-index: 10;
  }
  .tt-head {
    display: flex;
    justify-content: space-between;
    align-items: baseline;
    padding-bottom: 6px;
    margin-bottom: 6px;
    border-bottom: 1px dashed var(--border);
    font-family: var(--font-mono);
    font-size: 10px;
  }
  .tt-time { color: var(--magenta); letter-spacing: 1.5px; }
  .tt-total { color: var(--text); }
  .tt-rows {
    display: flex;
    flex-direction: column;
    gap: 3px;
  }
  .tt-row {
    display: grid;
    grid-template-columns: 10px 1fr auto auto;
    gap: 6px;
    align-items: center;
    font-family: var(--font-mono);
    font-size: 10px;
  }
  .tt-swatch {
    width: 10px;
    height: 10px;
  }
  .tt-label { color: var(--text); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .tt-count { color: var(--text-dim); }
  .tt-pct { color: var(--accent); font-weight: 600; min-width: 42px; text-align: right; }
  .tt-empty {
    font-family: var(--font-mono);
    font-size: 10px;
    color: var(--text-mute);
  }

  .empty {
    font-family: var(--font-mono);
    font-size: 11px;
    color: var(--text-mute);
    padding: 12px 0;
  }

  .legend {
    display: flex;
    flex-wrap: wrap;
    gap: 4px 10px;
    align-items: center;
    font-family: var(--font-mono);
    font-size: 10px;
  }
  .legend-item {
    display: flex;
    align-items: center;
    gap: 5px;
  }
  .swatch {
    width: 10px;
    height: 10px;
    display: inline-block;
  }
  .lbl { color: var(--text); }
  .cnt { color: var(--text-mute); }
</style>
