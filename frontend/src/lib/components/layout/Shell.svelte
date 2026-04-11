<script lang="ts">
  import type { Snippet } from 'svelte';
  import type { ConnectionState } from '$lib/types/mesh';
  import Sidebar from './Sidebar.svelte';
  import TopNav from './TopNav.svelte';

  interface Props {
    children: Snippet;
    connectionState?: ConnectionState;
  }

  let { children, connectionState = 'disconnected' }: Props = $props();
</script>

<div class="shell">
  <Sidebar />
  <div class="main-area">
    <TopNav {connectionState} />
    <main class="content">
      {@render children()}
    </main>
  </div>
</div>

<style>
  .shell {
    display: flex;
    height: 100vh;
    overflow: hidden;
  }

  .main-area {
    flex: 1;
    display: flex;
    flex-direction: column;
    min-width: 0;
  }

  .content {
    flex: 1;
    overflow-y: auto;
    padding: var(--space-6);
    background: var(--surface-container-low);
  }
</style>
