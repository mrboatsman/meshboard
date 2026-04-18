<script lang="ts">
  interface Props {
    k: string;
    value: string | number;
    tone?: 'default' | 'accent' | 'accent2' | 'alert' | 'critical' | 'magenta';
  }

  let { k, value, tone = 'default' }: Props = $props();
</script>

<div class="kv">
  <div class="k">{k}</div>
  <div class="v" class:accent={tone === 'accent'} class:accent2={tone === 'accent2'}
       class:alert={tone === 'alert'} class:critical={tone === 'critical'} class:magenta={tone === 'magenta'}>
    {value}
  </div>
</div>

<style>
  .kv {
    background: var(--panel);
    padding: 8px 10px;
  }
  .k {
    font-family: var(--font-mono);
    font-size: 9px;
    color: var(--text-mute);
    letter-spacing: 1.5px;
    text-transform: uppercase;
  }
  .v {
    font-family: var(--font-mono);
    font-size: 13px;
    font-weight: 600;
    color: var(--text);
    margin-top: 2px;
  }
  .v.accent { color: var(--accent); }
  .v.accent2 { color: var(--accent-2); }
  .v.alert { color: var(--alert); }
  .v.critical { color: var(--critical); }
  .v.magenta { color: var(--magenta); }
</style>
