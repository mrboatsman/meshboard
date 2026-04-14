<script lang="ts">
  import { onMount, onDestroy } from 'svelte';
  import uPlot from 'uplot';
  import 'uplot/dist/uPlot.min.css';

  interface Props {
    /** Latest SNR sample (dB), purely decorative. */
    currentSnr?: number;
    /** Latest RSSI sample (dBm), purely decorative. */
    currentRssi?: number;
    /** Time range selector — passed by the dashboard. */
    timeRange?: '1H' | '24H' | '7D';
    /** Aggregation bucket in minutes. Derived from `timeRange` if omitted. */
    bucketMinutes?: number;
  }

  let {
    currentSnr = 0,
    currentRssi = 0,
    timeRange = '24H',
    bucketMinutes,
  }: Props = $props();

  interface SignalBucket {
    bucket: string; // ISO-ish, minute-truncated by backend
    avg_snr: number | null;
    avg_rssi: number | null;
    count: number;
  }

  let wrapEl: HTMLDivElement | undefined = $state();
  let chart: uPlot | null = null;
  let buckets = $state<SignalBucket[]>([]);
  let lastFetch = 0;

  const rangeHours = $derived(
    timeRange === '1H' ? 1 : timeRange === '7D' ? 24 * 7 : 24,
  );
  const effectiveBucket = $derived(
    bucketMinutes ?? (timeRange === '1H' ? 1 : timeRange === '7D' ? 60 : 15),
  );

  async function load() {
    const now = new Date();
    const from = new Date(now.getTime() - rangeHours * 3600_000).toISOString();
    const to = now.toISOString();
    const url = `/api/signal/history?bucket=${effectiveBucket}&from=${encodeURIComponent(from)}&to=${encodeURIComponent(to)}`;
    try {
      const res = await fetch(url);
      if (!res.ok) return;
      const { data } = (await res.json()) as { data: SignalBucket[] };
      buckets = data;
      lastFetch = Date.now();
    } catch {
      /* ignore */
    }
  }

  function buildData(): uPlot.AlignedData {
    if (buckets.length === 0) return [[]] as unknown as uPlot.AlignedData;
    const ts = buckets.map((b) => Math.floor(new Date(b.bucket).getTime() / 1000));
    const snr = buckets.map((b) => b.avg_snr);
    const rssi = buckets.map((b) => b.avg_rssi);
    return [ts, snr, rssi] as unknown as uPlot.AlignedData;
  }

  function buildOptions(w: number, h: number): uPlot.Options {
    return {
      width: w,
      height: h,
      padding: [12, 16, 8, 0],
      cursor: { drag: { x: true, y: false }, y: false },
      legend: { show: false },
      scales: {
        x: { time: true },
        snr: { auto: true },
        rssi: { auto: true },
      },
      axes: [
        {
          stroke: 'rgba(230,237,243,0.4)',
          grid: { stroke: 'rgba(230,237,243,0.06)' },
          ticks: { stroke: 'rgba(230,237,243,0.15)' },
        },
        {
          scale: 'snr',
          stroke: '#00FF41',
          grid: { stroke: 'rgba(230,237,243,0.06)' },
          ticks: { stroke: 'rgba(230,237,243,0.15)' },
          values: (_u, vs) => vs.map((v) => `${v.toFixed(0)} dB`),
        },
        {
          scale: 'rssi',
          side: 1,
          stroke: '#00D2FD',
          grid: { show: false },
          ticks: { stroke: 'rgba(230,237,243,0.15)' },
          values: (_u, vs) => vs.map((v) => `${v.toFixed(0)} dBm`),
        },
      ],
      series: [
        {},
        {
          label: 'SNR',
          scale: 'snr',
          stroke: '#00FF41',
          width: 2,
          spanGaps: true,
          points: { show: false },
        },
        {
          label: 'RSSI',
          scale: 'rssi',
          stroke: '#00D2FD',
          width: 2,
          spanGaps: true,
          points: { show: false },
        },
      ],
    };
  }

  function render() {
    if (!wrapEl) return;
    const rect = wrapEl.getBoundingClientRect();
    const w = Math.max(300, Math.floor(rect.width));
    const h = Math.max(160, Math.floor(rect.height));
    const data = buildData();
    if (chart) {
      chart.setSize({ width: w, height: h });
      chart.setData(data);
    } else {
      chart = new uPlot(buildOptions(w, h), data, wrapEl);
    }
  }

  $effect(() => {
    void buckets;
    render();
  });

  $effect(() => {
    void timeRange;
    void effectiveBucket;
    load();
  });

  let ro: ResizeObserver | null = null;
  let poll: ReturnType<typeof setInterval> | null = null;

  onMount(() => {
    load();
    if (wrapEl) {
      ro = new ResizeObserver(() => render());
      ro.observe(wrapEl);
    }
    // Refresh the chart every minute while the page is open.
    poll = setInterval(load, 60_000);
  });
  onDestroy(() => {
    ro?.disconnect();
    if (poll !== null) clearInterval(poll);
    chart?.destroy();
    chart = null;
  });

  const hasData = $derived(buckets.some((b) => b.avg_snr != null || b.avg_rssi != null));
</script>

<div class="chart-card">
  <div class="chart-header">
    <span class="chart-label text-label-sm">RX SIGNAL STRENGTH (SNR / RSSI)</span>
    <div class="chart-values">
      <span class="value-snr">{currentSnr.toFixed(1)} dB</span>
      <span class="value-rssi">{currentRssi} dBm</span>
    </div>
  </div>
  <div class="chart-area" bind:this={wrapEl}></div>
  {#if !hasData}
    <span class="chart-pending text-label-sm">// NO RX SAMPLES IN WINDOW</span>
  {/if}
</div>

<style>
  .chart-card {
    background: var(--surface-container-highest);
    padding: var(--space-5);
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
    height: 100%;
    min-height: 0;
    position: relative;
  }
  .chart-header {
    display: flex;
    justify-content: space-between;
    align-items: flex-start;
  }
  .chart-label {
    color: var(--on-surface-variant);
  }
  .chart-values {
    display: flex;
    gap: var(--space-4);
    align-items: baseline;
  }
  .value-snr {
    font-family: var(--font-mono);
    font-size: 28px;
    font-weight: 700;
    color: #00FF41;
    font-variant-numeric: tabular-nums lining-nums;
  }
  .value-rssi {
    font-family: var(--font-mono);
    font-size: 14px;
    color: #00D2FD;
    font-variant-numeric: tabular-nums lining-nums;
  }
  .chart-area {
    flex: 1;
    min-height: 0;
    position: relative;
  }
  .chart-pending {
    position: absolute;
    bottom: var(--space-5);
    left: 50%;
    transform: translateX(-50%);
    color: var(--on-surface-variant);
    opacity: 0.4;
    font-family: var(--font-mono);
  }
</style>
