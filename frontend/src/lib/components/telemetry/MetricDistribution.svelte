<script lang="ts">
  import * as d3 from 'd3';
  import { onMount } from 'svelte';

  interface MetricBucket {
    bucket: string;
    kind: string;
    count: number;
  }

  const API_BASE = '';

  let svgEl: SVGSVGElement | undefined = $state();
  let containerEl: HTMLDivElement | undefined = $state();
  let buckets = $state<MetricBucket[]>([]);
  let loading = $state(true);
  let bucketSize = $state<number>(60);

  const KIND_COLORS: Record<string, string> = {
    temperature: '#00ff41',
    battery_level: '#ffb800',
    voltage: '#00d2fd',
    barometric_pressure: '#a78bfa',
    relative_humidity: '#34d399',
    channel_utilization: '#f472b6',
    air_util_tx: '#fb923c',
    uptime_seconds: '#22d3ee',
    gas_resistance: '#ffd792',
    latitude: '#84967e',
    longitude: '#6b7280',
    altitude: '#38bdf8',
    speed: '#ff6b6b',
    heading: '#dfe2eb',
    env_voltage: '#10b981',
    env_current: '#ef4444',
  };

  function getColor(kind: string): string {
    return KIND_COLORS[kind] ?? '#dfe2eb';
  }

  function formatLabel(kind: string): string {
    return kind.replace(/_/g, ' ').toUpperCase();
  }

  async function loadData() {
    loading = true;
    try {
      const res = await fetch(`${API_BASE}/api/telemetry/distribution?bucket=${bucketSize}`);
      if (res.ok) {
        const json = await res.json();
        buckets = json.data ?? [];
      }
    } catch (e) {
      console.error('Failed to load metric distribution:', e);
    } finally {
      loading = false;
    }
  }

  onMount(loadData);

  // Compute totals from the buckets
  const totals = $derived.by(() => {
    const map = new Map<string, number>();
    for (const b of buckets) {
      map.set(b.kind, (map.get(b.kind) ?? 0) + b.count);
    }
    return [...map.entries()]
      .map(([kind, count]) => ({ kind, count }))
      .sort((a, b) => b.count - a.count);
  });

  $effect(() => {
    if (!svgEl || !containerEl || buckets.length === 0) return;

    const width = containerEl.clientWidth;
    const height = 280;
    const margin = { top: 20, right: 20, bottom: 40, left: 50 };

    const svg = d3.select(svgEl);
    svg.selectAll('*').remove();
    svg.attr('width', width).attr('height', height);

    const allKinds = [...new Set(buckets.map(b => b.kind))].sort();
    const byBucket = d3.group(buckets, d => d.bucket);

    interface PivotRow {
      bucket: string;
      [key: string]: string | number;
    }

    const pivoted: PivotRow[] = [...byBucket.entries()].map(([bucket, items]) => {
      const row: PivotRow = { bucket };
      for (const kind of allKinds) row[kind] = 0;
      for (const item of items) row[item.kind] = item.count;
      return row;
    }).sort((a, b) => a.bucket.localeCompare(b.bucket));

    if (pivoted.length === 0) return;

    const x = d3.scaleTime()
      .domain(d3.extent(pivoted, d => new Date(d.bucket)) as [Date, Date])
      .range([margin.left, width - margin.right]);

    const stack = d3.stack<PivotRow>()
      .keys(allKinds)
      .value((d, key) => (d[key] as number) ?? 0)
      .order(d3.stackOrderNone)
      .offset(d3.stackOffsetNone);

    const stacked = stack(pivoted);

    const yMax = d3.max(stacked, layer => d3.max(layer, d => d[1])) ?? 1;
    const y = d3.scaleLinear()
      .domain([0, yMax])
      .nice()
      .range([height - margin.bottom, margin.top]);

    const area = d3.area<d3.SeriesPoint<PivotRow>>()
      .x(d => x(new Date(d.data.bucket)))
      .y0(d => y(d[0]))
      .y1(d => y(d[1]))
      .curve(d3.curveMonotoneX);

    svg.append('g')
      .selectAll('path')
      .data(stacked)
      .join('path')
      .attr('d', area as any)
      .attr('fill', d => getColor(d.key))
      .attr('opacity', 0.85)
      .append('title')
      .text(d => formatLabel(d.key));

    // X axis
    svg.append('g')
      .attr('transform', `translate(0,${height - margin.bottom})`)
      .call(d3.axisBottom(x).ticks(8).tickFormat(d => {
        const date = d as Date;
        return date.toLocaleTimeString('en-US', { hour12: false, hour: '2-digit', minute: '2-digit' });
      }))
      .call(g => g.select('.domain').attr('stroke', '#84967e'))
      .call(g => g.selectAll('.tick line').attr('stroke', '#84967e'))
      .call(g => g.selectAll('.tick text').attr('fill', '#84967e').attr('font-family', 'Inter, sans-serif').attr('font-size', '10px'));

    // Y axis
    svg.append('g')
      .attr('transform', `translate(${margin.left},0)`)
      .call(d3.axisLeft(y).ticks(5))
      .call(g => g.select('.domain').attr('stroke', '#84967e'))
      .call(g => g.selectAll('.tick line').attr('stroke', 'rgba(132, 150, 126, 0.15)').attr('x2', width - margin.left - margin.right))
      .call(g => g.selectAll('.tick text').attr('fill', '#84967e').attr('font-family', 'Inter, sans-serif').attr('font-size', '10px'));

    svg.append('text')
      .attr('transform', 'rotate(-90)')
      .attr('x', -(height / 2))
      .attr('y', 14)
      .attr('fill', '#84967e')
      .attr('font-family', 'Space Grotesk, sans-serif')
      .attr('font-size', '10px')
      .attr('text-anchor', 'middle')
      .text('READINGS');
  });

  $effect(() => {
    if (!containerEl) return;
    const observer = new ResizeObserver(() => { buckets = [...buckets]; });
    observer.observe(containerEl);
    return () => observer.disconnect();
  });
</script>

<div class="dist-container">
  <div class="dist-header">
    <span class="text-label-lg">METRIC TYPE DISTRIBUTION</span>
    <div class="controls">
      <select class="bucket-select text-mono" bind:value={bucketSize} onchange={loadData}>
        <option value={15}>15 MIN</option>
        <option value={60}>HOURLY</option>
        <option value={360}>6 HOUR</option>
        <option value={1440}>DAILY</option>
      </select>
      <button class="refresh-btn text-label-sm" onclick={loadData}>REFRESH</button>
    </div>
  </div>

  {#if loading && buckets.length === 0}
    <p class="text-mono status">// LOADING METRIC DATA...</p>
  {:else if buckets.length === 0}
    <p class="text-mono status">// NO TELEMETRY DATA YET</p>
  {:else}
    <div class="chart-area" bind:this={containerEl}>
      <svg bind:this={svgEl}></svg>
    </div>

    <div class="legend">
      {#each totals as t}
        <div class="legend-item">
          <span class="legend-color" style:background={getColor(t.kind)}></span>
          <span class="legend-label text-label-sm">{formatLabel(t.kind)}</span>
          <span class="legend-count text-mono">{t.count.toLocaleString()}</span>
        </div>
      {/each}
    </div>
  {/if}
</div>

<style>
  .dist-container {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
  }

  .dist-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    flex-wrap: wrap;
    gap: var(--space-3);
  }

  .dist-header .text-label-lg { color: var(--on-surface-variant); }

  .controls {
    display: flex;
    gap: var(--space-2);
    align-items: center;
  }

  .bucket-select {
    background: var(--surface-container-highest);
    color: var(--on-surface);
    border: none;
    padding: var(--space-1) var(--space-3);
    font-size: 11px;
    cursor: pointer;
    outline: none;
  }

  .bucket-select:focus { outline: 1px solid var(--primary-container); }

  .refresh-btn {
    background: var(--surface-container-highest);
    border: none;
    color: var(--primary-fixed-dim);
    padding: var(--space-1) var(--space-3);
    cursor: pointer;
  }

  .refresh-btn:hover {
    color: var(--primary-container);
    background: var(--surface-bright);
  }

  .chart-area {
    background: var(--surface-container);
    overflow: hidden;
  }

  .chart-area svg { display: block; }

  .status {
    color: var(--primary-container);
    opacity: 0.5;
    padding: var(--space-6);
    text-align: center;
  }

  .legend {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
  }

  .legend-item {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    padding: 3px var(--space-3);
    background: var(--surface-container-highest);
  }

  .legend-color {
    width: 12px;
    height: 12px;
    flex-shrink: 0;
  }

  .legend-label { color: var(--on-surface); }

  .legend-count {
    color: var(--on-surface-variant);
    font-size: 11px;
    opacity: 0.7;
  }
</style>
