<script lang="ts">
  import type { Snippet } from 'svelte';

  interface Props {
    children: Snippet;
    onclick?: () => void;
    accent?: boolean;
    magenta?: boolean;
    disabled?: boolean;
  }

  let { children, onclick, accent = false, magenta = false, disabled = false }: Props = $props();
</script>

<button
  type="button"
  class="btn"
  class:accent
  class:magenta
  {disabled}
  {onclick}
>
  {@render children()}
</button>

<style>
  .btn {
    padding: 7px 0;
    text-align: center;
    width: 100%;
    font-family: var(--font-mono);
    font-size: 10px;
    letter-spacing: 2px;
    font-weight: 600;
    text-transform: uppercase;
    border: 1px solid var(--border);
    color: var(--text-dim);
    background: transparent;
    cursor: pointer;
    transition: color 0.1s, border-color 0.1s, background-color 0.1s;
  }
  .btn:hover:not(:disabled) {
    color: var(--text);
    border-color: var(--border-hi);
    background: var(--panel-hi);
  }
  .btn.accent {
    border-color: var(--accent);
    color: var(--accent);
  }
  .btn.accent:hover:not(:disabled) {
    background: color-mix(in srgb, var(--accent) 10%, transparent);
  }
  .btn.magenta {
    border-color: var(--magenta);
    color: var(--magenta);
  }
  .btn.magenta:hover:not(:disabled) {
    background: color-mix(in srgb, var(--magenta) 10%, transparent);
  }
  .btn:disabled {
    opacity: 0.4;
    cursor: not-allowed;
  }
</style>
