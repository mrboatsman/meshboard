<script lang="ts">
  interface Props {
    count: number;
    total: number;
    size?: number;
  }

  let { count, total, size = 120 }: Props = $props();

  const r = $derived(size / 2 - 14);
  const c = $derived(2 * Math.PI * r);
  const pct = $derived(total > 0 ? Math.max(0, Math.min(1, count / total)) : 0);
</script>

<svg width={size} height={size} viewBox={`0 0 ${size} ${size}`}>
  <circle cx={size / 2} cy={size / 2} r={r} fill="none" stroke="var(--grid)" stroke-width="6" />
  <circle
    cx={size / 2}
    cy={size / 2}
    r={r}
    fill="none"
    stroke="var(--accent)"
    stroke-width="6"
    stroke-linecap="round"
    stroke-dasharray={`${c * pct} ${c}`}
    transform={`rotate(-90 ${size / 2} ${size / 2})`}
  />
  <text
    x={size / 2}
    y={size / 2 + 4}
    text-anchor="middle"
    font-size="30"
    font-weight="600"
    fill="var(--accent)"
    font-family="var(--font-mono)"
  >
    {count}
  </text>
</svg>

<style>
  svg { display: block; }
</style>
