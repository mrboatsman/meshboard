<script lang="ts">
  import SearchInput from '$lib/components/shared/SearchInput.svelte';

  interface Props {
    query: string;
    resultCount: number;
    onSearch: (query: string) => void;
    onClear: () => void;
  }

  let { query = $bindable(), resultCount, onSearch, onClear }: Props = $props();

  function handleInput() {
    onSearch(query);
  }

  function handleClear() {
    query = '';
    onClear();
  }
</script>

<div class="chat-search">
  <div class="search-field" oninput={handleInput}>
    <SearchInput bind:value={query} placeholder="Search messages..." />
  </div>
  {#if query.length >= 2}
    <span class="result-count text-label-sm">{resultCount} results</span>
    <button class="clear-btn" onclick={handleClear} aria-label="Clear search">
      <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="square" stroke-linejoin="miter">
        <path d="M18 6L6 18M6 6l12 12" />
      </svg>
    </button>
  {/if}
</div>

<style>
  .chat-search {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    padding: var(--space-2) var(--space-4);
    background: var(--surface-container);
  }

  .search-field {
    flex: 1;
  }

  .result-count {
    color: var(--on-surface-variant);
    flex-shrink: 0;
  }

  .clear-btn {
    background: none;
    border: none;
    color: var(--on-surface-variant);
    cursor: pointer;
    padding: var(--space-1);
    display: flex;
    align-items: center;
    justify-content: center;
    transition: color 0.15s;
  }

  .clear-btn:hover {
    color: var(--on-surface);
  }
</style>
