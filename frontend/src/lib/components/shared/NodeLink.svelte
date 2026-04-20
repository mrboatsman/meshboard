<script lang="ts">
  import type { Snippet } from 'svelte';
  import { getMesh } from '$lib/stores/context';

  // A clickable node reference. Plain left-click opens the NODE.SUM drawer
  // for the target node, so the user can peek at its summary, send a direct
  // message, or jump to the full detail page via the drawer's DETAILS link
  // without losing their current view. Cmd/Ctrl/shift/middle-click fall
  // through to the anchor and navigate to /nodes/[node_num] as expected.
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
