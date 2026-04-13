<script lang="ts">
  import type { Snippet } from 'svelte';

  // A clickable node reference that navigates to the per-node detail page.
  // Pass the node_num and any inline content (usually the name to display).
  // Cmd/Ctrl-click, middle-click, and right-click → new-tab etc. work as
  // expected because this is a plain anchor.
  interface Props {
    nodeNum: number;
    /** Optional custom class (e.g. to preserve existing table cell styling). */
    class?: string;
    children: Snippet;
  }

  let { nodeNum, class: klass = '', children }: Props = $props();
</script>

<a href="/nodes/{nodeNum}" class="node-link {klass}">{@render children()}</a>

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
