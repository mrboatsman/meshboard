<script lang="ts">
  interface Props {
    nodes: Array<{ num: number; name: string }>;
    selected: number | null;
    onSelect: (num: number) => void;
  }

  let { nodes, selected, onSelect }: Props = $props();
</script>

<div class="node-selector">
  <label class="text-label-md label" for="node-select">NODE</label>
  <select
    id="node-select"
    class="select text-mono"
    value={selected ?? ''}
    onchange={(e) => {
      const val = (e.target as HTMLSelectElement).value;
      if (val) onSelect(Number(val));
    }}
  >
    <option value="" disabled>Select node...</option>
    {#each nodes as node}
      <option value={node.num}>{node.name}</option>
    {/each}
  </select>
</div>

<style>
  .node-selector {
    display: flex;
    align-items: center;
    gap: var(--space-3);
  }

  .label {
    color: var(--on-surface-variant);
    white-space: nowrap;
  }

  .select {
    background: var(--surface-container-highest);
    color: var(--on-surface);
    border: none;
    border-radius: var(--radius);
    padding: var(--space-2) var(--space-4);
    font-size: 14px;
    min-width: 240px;
    cursor: pointer;
    outline: none;
  }

  .select:focus {
    outline: 1px solid var(--primary-container);
  }

  option {
    background: var(--surface-container-highest);
    color: var(--on-surface);
  }
</style>
