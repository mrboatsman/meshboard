<script lang="ts">
  interface Props {
    kind: string;
    value: number;
    inline?: boolean;
  }

  let { kind, value, inline = false }: Props = $props();

  function formatValue(kind: string, value: number): string {
    switch (kind) {
      case 'temperature': return `${value.toFixed(1)}\u00B0C`;
      case 'battery_level': return `${Math.round(value)}%`;
      case 'voltage': return `${value.toFixed(2)}V`;
      case 'barometric_pressure': return `${value.toFixed(1)} hPa`;
      case 'relative_humidity': return `${value.toFixed(1)}%`;
      case 'channel_utilization': return `${value.toFixed(1)}%`;
      case 'air_util_tx': return `${value.toFixed(1)}%`;
      case 'uptime_seconds': return `${Math.floor(value / 3600)}h ${Math.floor((value % 3600) / 60)}m`;
      case 'altitude': return `${value.toFixed(0)}m`;
      case 'speed': return `${value.toFixed(1)} km/h`;
      case 'heading': return `${value.toFixed(0)}\u00B0`;
      case 'latitude':
      case 'longitude': return value.toFixed(6);
      default: return value.toFixed(2);
    }
  }

  function formatLabel(kind: string): string {
    return kind.replace(/_/g, ' ');
  }
</script>

{#if inline}
  <span class="inline-value">{formatValue(kind, value)}</span>
{:else}
  <div class="card">
    <span class="value text-mono">{formatValue(kind, value)}</span>
    <span class="label text-label-sm">{formatLabel(kind)}</span>
  </div>
{/if}

<style>
  .card {
    background: var(--surface-container-highest);
    border-radius: var(--radius);
    padding: var(--space-4) var(--space-5);
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
    min-width: 120px;
  }

  .value {
    color: var(--primary-container);
    font-size: 24px;
    font-weight: 600;
    line-height: 1.2;
  }

  .label {
    color: var(--on-surface-variant);
  }

  .inline-value {
    font-family: var(--font-mono);
    font-size: 12px;
    color: var(--primary-container);
  }
</style>
