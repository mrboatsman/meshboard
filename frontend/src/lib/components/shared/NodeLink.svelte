<script lang="ts">
  import type { Snippet } from 'svelte';
  import { page } from '$app/state';
  import { getMesh } from '$lib/stores/context';

  // A clickable node reference that navigates to the per-node detail page.
  // Pass the node_num and any inline content (usually the name to display).
  // Cmd/Ctrl-click, middle-click, and right-click → new-tab etc. work as
  // expected because this is a plain anchor.
  //
  // On the per-node detail page (/nodes/[node_num]) a plain left-click instead
  // opens the NODE.SUM drawer for the target node, so the user can peek at
  // another node without losing their current page.
  interface Props {
    nodeNum: number;
    /** Optional custom class (e.g. to preserve existing table cell styling). */
    class?: string;
    children: Snippet;
  }

  let { nodeNum, class: klass = '', children }: Props = $props();

  const mesh = getMesh();

  function onClick(e: MouseEvent) {
    if (e.metaKey || e.ctrlKey || e.shiftKey || e.altKey || e.button !== 0) return;
    if (!page.route.id?.startsWith('/nodes/[node_num]')) return;
    e.preventDefault();
    mesh.selectNode(nodeNum);
  }
</script>

<a href="/nodes/{nodeNum}" class="node-link {klass}" onclick={onClick}>{@render children()}</a>

<style>
  .node-link {
    color: inherit;
    text-decoration: none;
    cursor: pointer;
    border-bottom: 1px dotted transparent;
    transition: color 0.15s, border-color 0.15s;
  }

  .node-link:hover {
    color: var(--primary-fixed-dim);
    border-bottom-color: currentColor;
  }
</style>
