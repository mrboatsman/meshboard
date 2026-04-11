<script lang="ts">
  interface Props {
    count: number;
    capacity?: number;
    label?: string;
    onclick?: () => void;
  }

  let { count = 0, capacity = 100, label = 'NODES ONLINE', onclick }: Props = $props();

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
      <span class="stat-value text-mono">24 ago</span>
      <span class="stat-label text-label-sm">LAST SEEN</span>
    </div>
    <div class="stat">
      <span class="stat-value text-mono">1.2k/h</span>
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
