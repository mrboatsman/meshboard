<script lang="ts">
  interface Props {
    count: number;
    capacity?: number;
    label?: string;
    onclick?: () => void;
    /** ISO timestamp of the most recent packet — empty = "NEVER". */
    lastSeen?: string | null;
    /** Packets received in the trailing 60 minutes. */
    packetsLastHour?: number;
  }

  let {
    count = 0,
    capacity = 100,
    label = 'NODES ONLINE',
    onclick,
    lastSeen = null,
    packetsLastHour = 0,
  }: Props = $props();

  function fmtAgo(iso: string | null): string {
    if (!iso) return 'NEVER';
    const t = new Date(iso).getTime();
    if (!Number.isFinite(t)) return 'NEVER';
    const sec = Math.max(0, Math.floor((Date.now() - t) / 1000));
    if (sec < 60) return `${sec}s AGO`;
    const min = Math.floor(sec / 60);
    if (min < 60) return `${min}m AGO`;
    const hr = Math.floor(min / 60);
    if (hr < 24) return `${hr}h AGO`;
    const d = Math.floor(hr / 24);
    return `${d}d AGO`;
  }

  function fmtRate(perHour: number): string {
    if (perHour < 1000) return `${perHour}/h`;
    return `${(perHour / 1000).toFixed(1)}k/h`;
  }

  // Tick every 10s so "X min ago" stays current without needing a refetch.
  let now = $state(Date.now());
  $effect(() => {
    const id = setInterval(() => (now = Date.now()), 10_000);
    return () => clearInterval(id);
  });
  const agoLabel = $derived((() => { void now; return fmtAgo(lastSeen); })());

  const radius = 70;
  const strokeWidth = 8;
  const circumference = 2 * Math.PI * radius;
  const fillPercent = $derived(Math.min(count / Math.max(capacity, 1), 1));
  const dashOffset = $derived(circumference * (1 - fillPercent));
</script>

<!-- svelte-ignore a11y_click_events_have_key_events -->
<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="gauge-card" class:clickable={!!onclick} onclick={onclick}>
  <div class="gauge-container">
    <svg width="180" height="180" viewBox="0 0 180 180">
      <!-- Background ring -->
      <circle
        cx="90"
        cy="90"
        r={radius}
        fill="none"
        stroke="var(--surface-container-low)"
        stroke-width={strokeWidth}
      />
      <!-- Fill ring -->
      <circle
        cx="90"
        cy="90"
        r={radius}
        fill="none"
        stroke="var(--primary-container)"
        stroke-width={strokeWidth}
        stroke-dasharray={circumference}
        stroke-dashoffset={dashOffset}
        stroke-linecap="butt"
        transform="rotate(-90 90 90)"
        class="gauge-fill"
      />
    </svg>
    <div class="gauge-value">
      <span class="count text-display-sm">{count}</span>
    </div>
  </div>
  <span class="gauge-label text-label-sm">{label}</span>
  <div class="gauge-stats">
    <div class="stat">
      <span class="stat-value text-mono">{agoLabel}</span>
      <span class="stat-label text-label-sm">LAST SEEN</span>
    </div>
    <div class="stat">
      <span class="stat-value text-mono">{fmtRate(packetsLastHour)}</span>
      <span class="stat-label text-label-sm">PKT RATE</span>
    </div>
  </div>
</div>

<style>
  .gauge-card {
    background: var(--surface-container-highest);
    padding: var(--space-5);
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: var(--space-3);
  }

  .gauge-container {
    position: relative;
    width: 180px;
    height: 180px;
    display: flex;
    align-items: center;
    justify-content: center;
  }

  .gauge-container svg {
    position: absolute;
    inset: 0;
  }

  .gauge-value {
    position: relative;
    display: flex;
    align-items: center;
    justify-content: center;
  }

  .count {
    color: var(--primary-container);
    font-variant-numeric: tabular-nums lining-nums;
  }

  .gauge-fill {
    filter: drop-shadow(0 0 6px var(--primary-container));
    transition: stroke-dashoffset 0.5s ease;
  }

  .gauge-label {
    color: var(--on-surface-variant);
  }

  .gauge-card.clickable {
    cursor: pointer;
    transition: background 0.15s;
  }

  .gauge-card.clickable:hover {
    background: var(--surface-bright);
  }

  .gauge-card.clickable .gauge-label::after {
    content: ' >';
    color: var(--primary-fixed-dim);
  }

  .gauge-stats {
    display: flex;
    gap: var(--space-6);
    margin-top: var(--space-2);
  }

  .stat {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: var(--space-1);
  }

  .stat-value {
    color: var(--on-surface);
    font-size: 13px;
  }

  .stat-label {
    color: var(--on-surface-variant);
    font-size: 10px;
  }
</style>
