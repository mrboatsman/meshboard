<script lang="ts">
  import type { TelemetryPoint } from '$lib/types/mesh';
  import uPlot from 'uplot';
  import 'uplot/dist/uPlot.min.css';
  import { onDestroy } from 'svelte';

  interface NodeSeries {
    nodeNum: number;
    name: string;
    points: TelemetryPoint[];
  }

  interface Props {
    series: NodeSeries[];
    kind: string;
  }

  let { series, kind }: Props = $props();

  const SERIES_COLORS = [
    '#00ff41', '#00d2fd', '#ffb800', '#ff6b6b', '#a78bfa',
    '#34d399', '#f472b6', '#38bdf8', '#fb923c', '#22d3ee',
    '#ffd792', '#84967e',
  ];

  let containerEl: HTMLDivElement | undefined = $state();
  let chart: uPlot | null = null;

  function buildData(nodeSeries: NodeSeries[]): uPlot.AlignedData {
    if (nodeSeries.length === 0) {
      return [[]] as unknown as uPlot.AlignedData;
    }

    // Collect ALL unique timestamps from all nodes and sort them
    const allTsSet = new Set<number>();
    const perNode: Map<number, number>[] = [];

    for (const ns of nodeSeries) {
      const tsMap = new Map<number, number>();
      for (const p of ns.points) {
        const ts = Math.floor(new Date(p.server_time).getTime() / 1000);
        allTsSet.add(ts);
        tsMap.set(ts, p.value);
      }
      perNode.push(tsMap);
    }

    const timestamps = [...allTsSet].sort((a, b) => a - b);
    if (timestamps.length === 0) {
      return [[]] as unknown as uPlot.AlignedData;
    }

    // For each node, fill in values at each timestamp (null if no data)
    const result: (number | null)[][] = [timestamps as (number | null)[]];
    for (const tsMap of perNode) {
      result.push(timestamps.map(ts => tsMap.get(ts) ?? null));
    }

    return result as uPlot.AlignedData;
  }

  // Store resolved colors so the plugin can look them up by series index
  let seriesColors: string[] = [];

  // Plugin: draws lines between non-null points, skipping nulls
  function gaplessLinePlugin(): uPlot.Plugin {
    return {
      hooks: {
        drawSeries: (u: uPlot, si: number) => {
          const ctx = u.ctx;
          const d = u.data[si] as (number | null)[];
          if (!d) return;

          const color = seriesColors[si] ?? '#dfe2eb';
          const xData = u.data[0] as number[];

          ctx.save();
          ctx.beginPath();
          ctx.strokeStyle = color;
          ctx.lineWidth = 2;
          ctx.lineJoin = 'round';

          let moved = false;
          for (let i = 0; i < xData.length; i++) {
            const val = d[i];
            if (val === null || val === undefined) continue;

            const cx = Math.round(u.valToPos(xData[i], 'x', true));
            const cy = Math.round(u.valToPos(val, u.series[si].scale ?? 'y', true));

            if (!moved) {
              ctx.moveTo(cx, cy);
              moved = true;
            } else {
              ctx.lineTo(cx, cy);
            }
          }
          ctx.stroke();

          // Draw points
          ctx.fillStyle = color;
          for (let i = 0; i < xData.length; i++) {
            const val = d[i];
            if (val === null || val === undefined) continue;
            const cx = Math.round(u.valToPos(xData[i], 'x', true));
            const cy = Math.round(u.valToPos(val, u.series[si].scale ?? 'y', true));
            ctx.beginPath();
            ctx.arc(cx, cy, 3, 0, Math.PI * 2);
            ctx.fill();
          }

          ctx.restore();
        },
      },
    };
  }

  function buildOpts(nodeSeries: NodeSeries[], width: number): uPlot.Options {
    // Build the color lookup for the plugin
    seriesColors = ['', ...nodeSeries.map((_, i) => SERIES_COLORS[i % SERIES_COLORS.length])];

    const uSeries: uPlot.Series[] = [
      { label: 'Time' },
      ...nodeSeries.map((ns, i) => ({
        label: ns.name,
        stroke: SERIES_COLORS[i % SERIES_COLORS.length],
        width: 2,
        points: { show: false },
        // Disable uPlot's default path drawing — our plugin handles it
        paths: () => null,
      })),
    ];

    return {
      width,
      height: 350,
      padding: [16, 16, 0, 0],
      plugins: [gaplessLinePlugin()],
      cursor: {
        drag: { x: true, y: false },
      },
      scales: {
        x: { time: true },
      },
      axes: [
        {
          stroke: '#84967e',
          grid: { stroke: 'rgba(132, 150, 126, 0.15)', width: 1 },
          ticks: { stroke: 'rgba(132, 150, 126, 0.15)', width: 1 },
          font: '11px Inter, sans-serif',
        },
        {
          stroke: '#84967e',
          grid: { stroke: 'rgba(132, 150, 126, 0.15)', width: 1 },
          ticks: { stroke: 'rgba(132, 150, 126, 0.15)', width: 1 },
          font: '11px Inter, sans-serif',
          label: kind.replace(/_/g, ' ').toUpperCase(),
          labelFont: '11px Space Grotesk, sans-serif',
          labelSize: 20,
        },
      ],
      legend: {
        show: true,
      },
      series: uSeries,
    };
  }

  $effect(() => {
    if (!containerEl) return;

    // Access props to ensure reactivity
    const currentSeries = series;
    const currentKind = kind;

    const uData = buildData(currentSeries);
    const width = containerEl.clientWidth || 600;

    if (chart) {
      chart.destroy();
      chart = null;
    }

    // Clear the container before creating a new chart
    while (containerEl.firstChild) {
      containerEl.removeChild(containerEl.firstChild);
    }

    if (currentSeries.length > 0 && (uData[0] as number[]).length > 0) {
      const opts = buildOpts(currentSeries, width);
      chart = new uPlot(opts, uData, containerEl);
    }
  });

  $effect(() => {
    if (!containerEl) return;
    const observer = new ResizeObserver((entries) => {
      for (const entry of entries) {
        if (chart) {
          chart.setSize({ width: entry.contentRect.width, height: 350 });
        }
      }
    });
    observer.observe(containerEl);
    return () => observer.disconnect();
  });

  onDestroy(() => {
    if (chart) {
      chart.destroy();
      chart = null;
    }
  });
</script>

<div class="chart-wrapper">
  <div class="chart-container" bind:this={containerEl}></div>
  {#if series.length === 0}
    <div class="empty text-mono">// SELECT NODES TO PLOT</div>
  {/if}
</div>

<style>
  .chart-wrapper {
    position: relative;
    width: 100%;
    min-height: 350px;
    background: var(--surface-container);
  }

  .chart-container {
    width: 100%;
  }

  .chart-container :global(.u-wrap) {
    background: transparent !important;
  }

  .chart-container :global(.u-legend) {
    font-family: var(--font-mono);
    font-size: 11px;
    color: var(--on-surface-variant);
    padding: 8px 16px;
  }

  .chart-container :global(.u-legend .u-label) {
    font-family: var(--font-headline);
    font-size: 11px;
  }

  .chart-container :global(.u-legend .u-series) {
    padding: 2px 8px;
  }

  .chart-container :global(.u-legend .u-marker) {
    width: 12px !important;
    height: 3px !important;
    border-radius: 0 !important;
  }

  .empty {
    position: absolute;
    inset: 0;
    display: flex;
    align-items: center;
    justify-content: center;
    color: var(--on-surface-variant);
    opacity: 0.5;
  }
</style>
