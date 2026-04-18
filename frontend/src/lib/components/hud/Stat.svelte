<script lang="ts">
  interface Props {
    label: string;
    value: string | number;
    /** Tint the value — 'accent' (green), 'accent2' (blue), or any raw color. */
    tone?: 'default' | 'accent' | 'accent2' | 'alert' | 'critical' | 'magenta';
  }

  let { label, value, tone = 'default' }: Props = $props();
</script>

<div class="stat">
  <span class="label">{label}</span>
  <span class="value" class:accent={tone === 'accent'} class:accent2={tone === 'accent2'}
        class:alert={tone === 'alert'} class:critical={tone === 'critical'} class:magenta={tone === 'magenta'}>
    {value}
  </span>
</div>

<style>
  .stat {
    display: flex;
    align-items: baseline;
    gap: 6px;
    font-family: var(--font-mono);
  }
  .label {
    font-size: 9px;
    color: var(--text-mute);
    letter-spacing: 1.5px;
    text-transform: uppercase;
  }
  .value {
    font-size: 11px;
    color: var(--text);
    font-weight: 500;
  }
  .value.accent { color: var(--accent); }
  .value.accent2 { color: var(--accent-2); }
  .value.alert { color: var(--alert); }
  .value.critical { color: var(--critical); }
  .value.magenta { color: var(--magenta); }
</style>
