<script lang="ts">
  import type { ConnectionState } from '$lib/types/mesh';
  import { goto } from '$app/navigation';
  import SearchInput from '$lib/components/shared/SearchInput.svelte';
  import StatusBadge from '$lib/components/shared/StatusBadge.svelte';
  import Button from '$lib/components/shared/Button.svelte';
  import { getMesh } from '$lib/stores/context';
  import { formatNodeId } from '$lib/utils/format';

  interface Props {
    connectionState?: ConnectionState;
  }

  let { connectionState = 'disconnected' }: Props = $props();

  const mesh = getMesh();

  const tabs = ['SENSORS', 'NODES', 'HEALTH'] as const;
  let activeTab = $state<string>('SENSORS');

  let query = $state('');
  let activeIndex = $state(0);
  let containerEl: HTMLDivElement | undefined = $state();

  // Normalize the query once per keystroke — trimmed, lowercased, and with a
  // hex variant so typing either the decimal node_num or "!c0ffee" or raw
  // "c0ffee" all hit the same candidates.
  const needle = $derived(query.trim().toLowerCase());

  const results = $derived.by(() => {
    if (needle.length === 0) return [];
    const hits: Array<{ node: import('$lib/types/mesh').Node; score: number }> = [];
    const digitsOnly = /^\d+$/.test(needle);
    const hexNeedle = needle.replace(/^!/, '');

    for (const node of mesh.nodes.values()) {
      const long = node.long_name?.toLowerCase() ?? '';
      const short = node.short_name?.toLowerCase() ?? '';
      const idHex = node.node_num.toString(16).padStart(8, '0');
      const idDec = node.node_num.toString();

      let score = -1;
      if (short && short === needle) score = 100;
      else if (long && long === needle) score = 95;
      else if (idHex === hexNeedle) score = 90;
      else if (short && short.startsWith(needle)) score = 80;
      else if (long && long.startsWith(needle)) score = 70;
      else if (idHex.startsWith(hexNeedle) && hexNeedle.length >= 2) score = 65;
      else if (digitsOnly && idDec.startsWith(needle)) score = 60;
      else if (long && long.includes(needle)) score = 40;
      else if (short && short.includes(needle)) score = 35;
      else if (idHex.includes(hexNeedle) && hexNeedle.length >= 3) score = 25;

      if (score >= 0) hits.push({ node, score });
    }

    hits.sort((a, b) => b.score - a.score);
    return hits.slice(0, 10).map((h) => h.node);
  });

  // Reset highlight when results change so arrow-keys start from the top.
  $effect(() => {
    // Touch .length to establish reactive dep.
    results.length;
    activeIndex = 0;
  });

  function selectNode(nodeNum: number) {
    query = '';
    goto(`/nodes/${nodeNum}`);
  }

  function handleKey(e: KeyboardEvent) {
    if (results.length === 0) return;
    if (e.key === 'ArrowDown') {
      e.preventDefault();
      activeIndex = (activeIndex + 1) % results.length;
    } else if (e.key === 'ArrowUp') {
      e.preventDefault();
      activeIndex = (activeIndex - 1 + results.length) % results.length;
    } else if (e.key === 'Enter') {
      e.preventDefault();
      selectNode(results[activeIndex].node_num);
    } else if (e.key === 'Escape') {
      query = '';
    }
  }

  function handleWindowClick(e: MouseEvent) {
    if (!containerEl) return;
    if (!containerEl.contains(e.target as Node)) query = '';
  }

  function handleConnect() {
    goto('/settings');
  }
</script>

<svelte:window onclick={handleWindowClick} />

<header class="topnav">
  <div class="topnav-left">
    <span class="topnav-title">MESHTASTIC OS</span>
    <div class="topnav-tabs">
      {#each tabs as tab}
        <button class="tab" class:active={activeTab === tab} onclick={() => (activeTab = tab)}>
          {tab}
        </button>
      {/each}
    </div>
  </div>

  <div class="topnav-center"></div>

  <div class="topnav-right">
    <div class="search-container" bind:this={containerEl}>
      <div onkeydown={handleKey} role="combobox" tabindex="-1" aria-expanded={results.length > 0} aria-controls="node-search-results">
        <SearchInput bind:value={query} placeholder="Search nodes..." />
      </div>
      {#if results.length > 0}
        <ul id="node-search-results" class="results" role="listbox">
          {#each results as node, i}
            <li
              class="result"
              class:active={i === activeIndex}
              role="option"
              aria-selected={i === activeIndex}
            >
              <button type="button" class="result-btn" onclick={() => selectNode(node.node_num)}>
                <span class="short">{node.short_name ?? '—'}</span>
                <span class="long">{node.long_name ?? 'Unnamed'}</span>
                <span class="id">{formatNodeId(node.node_num)}</span>
              </button>
            </li>
          {/each}
        </ul>
      {:else if needle.length > 0}
        <div class="results empty">NO NODES MATCH "{query.toUpperCase()}"</div>
      {/if}
    </div>
    <StatusBadge status={connectionState} />
    <Button variant="secondary" onclick={handleConnect}>
      {connectionState === 'connected' ? 'CONNECTED' : 'CONNECT'}
    </Button>
  </div>
</header>

<style>
  .topnav {
    height: 56px;
    display: flex;
    align-items: center;
    padding: 0 var(--space-5);
    background: var(--surface-container);
    gap: var(--space-4);
  }

  .topnav-left {
    display: flex;
    align-items: center;
    gap: var(--space-6);
  }

  .topnav-title {
    font-family: var(--font-headline);
    font-size: 13px;
    font-weight: 600;
    letter-spacing: 1.5px;
    color: var(--on-surface);
    white-space: nowrap;
  }

  .topnav-tabs {
    display: flex;
    gap: 0;
  }

  .tab {
    font-family: var(--font-headline);
    font-size: 11px;
    font-weight: 500;
    letter-spacing: 0.5px;
    color: var(--on-surface-variant);
    background: none;
    border: none;
    padding: var(--space-2) var(--space-4);
    cursor: pointer;
    transition: color 0.15s;
    position: relative;
  }

  .tab:hover {
    color: var(--on-surface);
  }

  .tab.active {
    color: var(--primary-fixed-dim);
  }

  .tab.active::after {
    content: '';
    position: absolute;
    bottom: -2px;
    left: var(--space-4);
    right: var(--space-4);
    height: 2px;
    background: var(--primary-fixed-dim);
  }

  .topnav-center {
    flex: 1;
  }

  .topnav-right {
    display: flex;
    align-items: center;
    gap: var(--space-3);
  }

  .search-container {
    position: relative;
    width: 260px;
  }

  .results {
    position: absolute;
    top: calc(100% + 4px);
    left: 0;
    right: 0;
    max-height: 360px;
    overflow-y: auto;
    background: var(--surface-container-highest);
    z-index: 50;
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .results.empty {
    padding: var(--space-3);
    font-family: var(--font-mono);
    font-size: 11px;
    letter-spacing: 0.5px;
    color: var(--on-surface-variant);
    opacity: 0.7;
  }

  .result {
    margin: 0;
    padding: 0;
  }

  .result-btn {
    display: grid;
    grid-template-columns: 48px 1fr auto;
    gap: var(--space-3);
    align-items: baseline;
    width: 100%;
    padding: var(--space-2) var(--space-3);
    background: transparent;
    border: none;
    color: var(--on-surface);
    text-align: left;
    cursor: pointer;
    font-family: var(--font-body);
    transition: background-color 0.1s;
  }

  .result-btn:hover,
  .result.active .result-btn {
    background: var(--surface-container);
  }

  .short {
    font-family: var(--font-mono);
    font-size: 12px;
    color: var(--primary-fixed-dim);
    text-transform: uppercase;
  }

  .long {
    font-size: 13px;
    color: var(--on-surface);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .id {
    font-family: var(--font-mono);
    font-size: 11px;
    color: var(--on-surface-variant);
  }
</style>
