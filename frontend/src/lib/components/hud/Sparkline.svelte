<script lang="ts">
  interface Props {
    points: number[];
    color?: string;
    height?: number;
  }

  let { points, color = 'var(--accent)', height = 14 }: Props = $props();

  const path = $derived.by(() => {
    if (points.length < 2) return '';
    const min = Math.min(...points);
    const max = Math.max(...points);
    const range = max - min || 1;
    const h = height - 2;
    return points
      .map((v, i) => {
        const x = (i / (points.length - 1)) * 120;
        const y = 1 + (1 - (v - min) / range) * h;
        return `${i === 0 ? 'M' : 'L'}${x.toFixed(1)},${y.toFixed(1)}`;
      })
      .join(' ');
  });
</script>

<svg width="100%" {height} viewBox={`0 0 120 ${height}`} preserveAspectRatio="none">
  {#if path}
    <path d={path} fill="none" stroke={color} stroke-width="1" opacity="0.7" />
  {/if}
</svg>

<style>
  svg { display: block; width: 100%; }
</style>
