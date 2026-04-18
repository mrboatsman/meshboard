<script lang="ts">
  interface Point { snr: number; rssi: number; t: number }

  interface Props {
    data: Point[];
    width?: number;
    height?: number;
  }

  let { data, width = 500, height = 180 }: Props = $props();

  const pad = { t: 20, r: 52, b: 28, l: 52 };
  const w = $derived(width - pad.l - pad.r);
  const h = $derived(height - pad.t - pad.b);

  const snrMin = -14;
  const snrMax = -2;
  const rssiMin = -120;
  const rssiMax = -78;

  function x(i: number, len: number): number {
    return pad.l + (len <= 1 ? 0 : (i / (len - 1)) * w);
  }
  function ySnr(v: number): number {
    const clamped = Math.max(snrMin, Math.min(snrMax, v));
    return pad.t + (1 - (clamped - snrMin) / (snrMax - snrMin)) * h;
  }
  function yRssi(v: number): number {
    const clamped = Math.max(rssiMin, Math.min(rssiMax, v));
    return pad.t + (1 - (clamped - rssiMin) / (rssiMax - rssiMin)) * h;
  }

  const snrPath = $derived(
    data.length === 0
      ? ''
      : data.map((d, i) => `${i === 0 ? 'M' : 'L'}${x(i, data.length).toFixed(1)},${ySnr(d.snr).toFixed(1)}`).join(' '),
  );
  const rssiPath = $derived(
    data.length === 0
      ? ''
      : data.map((d, i) => `${i === 0 ? 'M' : 'L'}${x(i, data.length).toFixed(1)},${yRssi(d.rssi).toFixed(1)}`).join(' '),
  );

  const snrTicks = [-4, -6, -8, -10, -12];
  const rssiTicks = [-80, -90, -100, -110, -120];
</script>

<svg {width} {height} viewBox={`0 0 ${width} ${height}`} preserveAspectRatio="none">
  {#each snrTicks as t (t)}
    <line x1={pad.l} x2={pad.l + w} y1={ySnr(t)} y2={ySnr(t)}
          stroke="var(--grid)" stroke-width="1" stroke-dasharray="2 4" opacity="0.5" />
    <text x={pad.l - 8} y={ySnr(t) + 3} text-anchor="end"
          font-size="10" fill="var(--axis)" font-family="var(--font-mono)">{t}dB</text>
  {/each}
  {#each rssiTicks as t (t)}
    <text x={pad.l + w + 8} y={yRssi(t) + 3}
          font-size="10" fill="var(--axis)" font-family="var(--font-mono)">{t} dBm</text>
  {/each}

  {#if snrPath}
    <path d={snrPath} fill="none" stroke="var(--accent)" stroke-width="1.8" />
  {/if}
  {#if rssiPath}
    <path d={rssiPath} fill="none" stroke="var(--accent-2)" stroke-width="1.8" opacity="0.9" />
  {/if}

</svg>

<style>
  svg { display: block; width: 100%; height: 100%; }
</style>
