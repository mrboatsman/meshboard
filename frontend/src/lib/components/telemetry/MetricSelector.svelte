<script lang="ts">
  interface Props {
    available: string[];
    selected: Set<string>;
    onToggle: (kind: string) => void;
  }

  let { available, selected, onToggle }: Props = $props();

  function formatLabel(kind: string): string {
    return kind.replace(/_/g, ' ');
  }
</script>

<div class="metric-selector">
  <span class="text-label-md section-label">METRICS</span>
  <div class="toggles">
    {#each available as kind}
      <button
        class="toggle-btn text-label-sm"
        class:active={selected.has(kind)}
        onclick={() => onToggle(kind)}
      >
        {formatLabel(kind)}
      </button>
    {/each}
  </div>
</div>

<style>
  .metric-selector {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
  }

  .section-label {
    color: var(--on-surface-variant);
  }

  .toggles {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
  }

  .toggle-btn {
    background: var(--surface-container-highest);
    color: var(--on-surface-variant);
    border: none;
    border-radius: var(--radius);
    padding: var(--space-1) var(--space-3);
    cursor: pointer;
    transition: background 0.15s, color 0.15s;
  }

  .toggle-btn:hover {
    background: var(--surface-bright);
  }

  .toggle-btn.active {
    background: var(--primary-container);
    color: var(--on-primary-container);
  }
</style>
