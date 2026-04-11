<script lang="ts">
  interface Props {
    value: number;
    label: string;
    status?: 'good' | 'warning' | 'critical';
  }

  let { value, label, status }: Props = $props();

  const resolvedStatus = $derived(status ?? (value > 70 ? 'good' : value > 30 ? 'warning' : 'critical'));

  const statusColor = $derived(
    resolvedStatus === 'good'
      ? 'var(--primary-container)'
      : resolvedStatus === 'warning'
        ? '#ffb800'
        : 'var(--error)'
  );
</script>

<div class="metric-card">
  <span class="metric-value" style:color={statusColor}>
    {value}%
  </span>
  <div class="metric-bar">
    <div
      class="metric-bar-fill"
      style:width="{value}%"
      style:background={statusColor}
    ></div>
  </div>
  <span class="metric-label text-label-sm">{label}</span>
</div>

<style>
  .metric-card {
    background: var(--surface-container-highest);
    padding: var(--space-5);
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
    align-items: flex-start;
  }

  .metric-value {
    font-family: var(--font-mono);
    font-size: 36px;
    font-weight: 700;
    line-height: 1;
    font-variant-numeric: tabular-nums lining-nums;
  }

  .metric-bar {
    width: 100%;
    height: 4px;
    background: var(--surface-container-low);
  }

  .metric-bar-fill {
    height: 100%;
    transition: width 0.4s ease;
  }

  .metric-label {
    color: var(--on-surface-variant);
  }
</style>
