<script lang="ts">
  import type { Message } from '$lib/types/mesh';
  import MessageRow from './MessageRow.svelte';

  interface Props {
    messages: Message[];
  }

  let { messages }: Props = $props();

  let feedEl: HTMLElement | undefined = $state();
  let isAtBottom = $state(true);
  let hasNewMessages = $state(false);

  function checkScroll() {
    if (!feedEl) return;
    const threshold = 50;
    const wasAtBottom = isAtBottom;
    isAtBottom = feedEl.scrollHeight - feedEl.scrollTop - feedEl.clientHeight < threshold;
    if (isAtBottom && hasNewMessages) {
      hasNewMessages = false;
    }
    if (!wasAtBottom && isAtBottom) {
      hasNewMessages = false;
    }
  }

  function scrollToBottom() {
    if (!feedEl) return;
    feedEl.scrollTop = feedEl.scrollHeight;
    hasNewMessages = false;
    isAtBottom = true;
  }

  $effect(() => {
    // Access messages to trigger reactivity
    const _len = messages.length;
    if (isAtBottom && feedEl) {
      requestAnimationFrame(() => {
        if (feedEl) {
          feedEl.scrollTop = feedEl.scrollHeight;
        }
      });
    } else if (_len > 0 && !isAtBottom) {
      hasNewMessages = true;
    }
  });
</script>

<div class="feed-container">
  <div class="feed" bind:this={feedEl} onscroll={checkScroll}>
    {#if messages.length === 0}
      <div class="empty">// NO MESSAGES IN CHANNEL</div>
    {:else}
      {#each messages as message (message.id)}
        <MessageRow {message} />
      {/each}
    {/if}
  </div>
  {#if hasNewMessages}
    <button class="new-messages" onclick={scrollToBottom}>
      NEW MESSAGES
    </button>
  {/if}
</div>

<style>
  .feed-container {
    position: relative;
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
  }

  .feed {
    flex: 1;
    overflow-y: auto;
    padding: var(--space-2) 0;
    scrollbar-width: none;
  }

  .feed::-webkit-scrollbar {
    display: none;
  }

  .empty {
    display: flex;
    align-items: center;
    justify-content: center;
    height: 100%;
    font-family: var(--font-mono);
    font-size: 14px;
    color: var(--primary-container);
    opacity: 0.5;
  }

  .new-messages {
    position: absolute;
    bottom: var(--space-3);
    left: 50%;
    transform: translateX(-50%);
    background: var(--primary-container);
    color: var(--on-primary-container);
    border: none;
    padding: var(--space-1) var(--space-4);
    font-family: var(--font-headline);
    font-size: 11px;
    font-weight: 600;
    letter-spacing: 0.5px;
    text-transform: uppercase;
    cursor: pointer;
    border-radius: var(--radius);
    transition: opacity 0.15s;
  }

  .new-messages:hover {
    opacity: 0.85;
  }
</style>
