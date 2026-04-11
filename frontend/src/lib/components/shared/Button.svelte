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

<button
  class="btn btn-{variant}"
  {onclick}
  {disabled}
>
  {@render children()}
</button>

<style>
  .btn {
    font-family: var(--font-headline);
    font-size: 13px;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.5px;
    padding: var(--space-2) var(--space-4);
    border: none;
    border-radius: var(--radius);
    cursor: pointer;
    transition: opacity 0.15s;
    line-height: 1.4;
  }

  .btn:disabled {
    opacity: 0.4;
    cursor: not-allowed;
  }

  .btn:not(:disabled):hover {
    opacity: 0.85;
  }

  .btn-primary {
    background: var(--primary-container);
    color: var(--on-primary-container);
  }

  .btn-secondary {
    background: transparent;
    color: var(--on-surface);
    border: 1px solid rgb(59 75 55 / 0.2);
  }

  .btn-secondary:not(:disabled):hover {
    border-color: rgb(59 75 55 / 0.5);
  }
</style>
