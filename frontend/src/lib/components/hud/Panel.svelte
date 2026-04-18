<script lang="ts">
  import type { Snippet } from 'svelte';

  interface Props {
    title?: string;
    idx?: string;
    sub?: string;
    right?: Snippet;
    children?: Snippet;
    /** Drop the padded header + padding — consumer fills the whole panel. */
    dense?: boolean;
    /** Magenta brackets instead of accent green (used by NodeDrawer). */
    magenta?: boolean;
  }

  let { title, idx, sub, right, children, dense = false, magenta = false }: Props = $props();
</script>

<div class="panel" class:dense class:magenta>
  <span class="bracket tl"></span>
  <span class="bracket tr"></span>
  <span class="bracket bl"></span>
  <span class="bracket br"></span>

  {#if !dense && title}
    <header class="head">
      <div class="head-left">
        {#if idx}<span class="idx">[{idx}]</span>{/if}
        <span class="title">{title}</span>
        {#if sub}<span class="sub">· {sub}</span>{/if}
      </div>
      {#if right}
        <div class="head-right">{@render right()}</div>
      {/if}
    </header>
  {/if}

  <div class="body">
    {#if children}{@render children()}{/if}
  </div>
</div>

<style>
  .panel {
    position: relative;
    display: flex;
    flex-direction: column;
    min-height: 0;
    min-width: 0;
    background: var(--panel);
    border: 1px solid var(--border);
    padding: 10px 12px;
    overflow: hidden;
  }

  .panel.dense {
    padding: 0;
  }

  .bracket {
    position: absolute;
    width: 8px;
    height: 8px;
    border-style: solid;
    border-color: var(--accent);
    border-width: 0;
    pointer-events: none;
  }

  .panel.magenta .bracket {
    border-color: var(--magenta);
  }

  .bracket.tl { top: 0; left: 0;  border-top-width: 1px; border-left-width: 1px; }
  .bracket.tr { top: 0; right: 0; border-top-width: 1px; border-right-width: 1px; }
  .bracket.bl { bottom: 0; left: 0;  border-bottom-width: 1px; border-left-width: 1px; }
  .bracket.br { bottom: 0; right: 0; border-bottom-width: 1px; border-right-width: 1px; }

  .head {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    margin-bottom: 8px;
    gap: 8px;
  }

  .head-left {
    display: flex;
    align-items: baseline;
    gap: 8px;
    min-width: 0;
  }

  .idx {
    font-family: var(--font-mono);
    font-size: 9px;
    color: var(--text-mute);
    letter-spacing: 1.5px;
    flex-shrink: 0;
  }

  .title {
    font-family: var(--font-mono);
    font-size: 11px;
    color: var(--accent);
    letter-spacing: 2px;
    font-weight: 600;
    text-transform: uppercase;
  }

  .panel.magenta .title {
    color: var(--magenta);
  }

  .sub {
    font-family: var(--font-mono);
    font-size: 9px;
    color: var(--text-mute);
    letter-spacing: 1.5px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .head-right {
    font-family: var(--font-mono);
    font-size: 10px;
    color: var(--text-dim);
    flex-shrink: 0;
  }

  .body {
    flex: 1;
    min-height: 0;
    min-width: 0;
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }
</style>
