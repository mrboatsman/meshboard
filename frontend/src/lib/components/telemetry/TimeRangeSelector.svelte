<script lang="ts">
  interface Props {
    selected: string;
    onSelect: (range: string) => void;
  }

  let { selected, onSelect }: Props = $props();

  const ranges = ['1h', '6h', '12h', '24h', 'live'] as const;
</script>

<div class="time-range">
  {#each ranges as range}
    <button
      class="range-btn text-label-md"
      class:active={selected === range}
      onclick={() => onSelect(range)}
    >
      {range.toUpperCase()}
    </button>
  {/each}
</div>

<style>
  .time-range {
    display: flex;
    gap: 0;
  }

  .range-btn {
    background: var(--surface-container-highest);
    color: var(--on-surface-variant);
    border: none;
    border-radius: var(--radius);
    padding: var(--space-2) var(--space-4);
    cursor: pointer;
    transition: background 0.15s, color 0.15s;
  }

  .range-btn:hover {
    background: var(--surface-bright);
  }

  .range-btn.active {
    background: var(--primary-container);
    color: var(--on-primary-container);
  }
</style>
