<script lang="ts">
  import type { Snippet } from 'svelte';

  interface Props {
    variant?: 'primary' | 'secondary';
    onclick?: (e: MouseEvent) => void;
    disabled?: boolean;
    children: Snippet;
  }

  let { variant = 'primary', onclick, disabled = false, children }: Props = $props();
</script>

<button class="btn btn-{variant}" {onclick} {disabled}>
  {@render children()}
</button>

<style>
  .btn {
    font-family: var(--font-mono);
    font-size: 11px;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 1.5px;
    padding: 6px 14px;
    background: transparent;
    border: 1px solid var(--border);
    color: var(--text-dim);
    cursor: pointer;
    transition: color 0.15s, border-color 0.15s, background-color 0.15s;
    line-height: 1.3;
  }
  .btn:disabled {
    opacity: 0.4;
    cursor: not-allowed;
  }
  .btn:not(:disabled):hover {
    color: var(--text);
    border-color: var(--border-hi);
    background: var(--panel-hi);
  }

  .btn-primary {
    border-color: var(--accent);
    color: var(--accent);
  }
  .btn-primary:not(:disabled):hover {
    background: color-mix(in srgb, var(--accent) 12%, transparent);
    color: var(--accent);
    border-color: var(--accent);
  }
</style>
