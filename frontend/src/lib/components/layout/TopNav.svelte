<script lang="ts">
  import type { ConnectionState } from '$lib/types/mesh';
  import { goto } from '$app/navigation';
  import SearchInput from '$lib/components/shared/SearchInput.svelte';
  import StatusBadge from '$lib/components/shared/StatusBadge.svelte';
  import Button from '$lib/components/shared/Button.svelte';

  interface Props {
    connectionState?: ConnectionState;
  }

  let { connectionState = 'disconnected' }: Props = $props();

  let searchValue = $state('');

  const tabs = ['SENSORS', 'NODES', 'HEALTH'] as const;
  let activeTab = $state<string>('SENSORS');

  function handleConnect() {
    goto('/settings');
  }
</script>

<header class="topnav">
  <div class="topnav-left">
    <span class="topnav-title">MESHTASTIC OS</span>
    <div class="topnav-tabs">
      {#each tabs as tab}
        <button
          class="tab"
          class:active={activeTab === tab}
          onclick={() => activeTab = tab}
        >
          {tab}
        </button>
      {/each}
    </div>
  </div>

  <div class="topnav-center"></div>

  <div class="topnav-right">
    <div class="search-container">
      <SearchInput bind:value={searchValue} placeholder="Search nodes..." />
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
    width: 200px;
  }
</style>
