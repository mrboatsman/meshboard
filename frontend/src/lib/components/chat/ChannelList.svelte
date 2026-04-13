<script lang="ts">
  interface Channel {
    index: number;
    name: string;
    messageCount: number;
    lastMessageAt: string | null;
  }

  interface Props {
    channels: Channel[];
    activeChannel: number;
    onSelect: (index: number) => void;
  }

  let { channels, activeChannel, onSelect }: Props = $props();
</script>

<aside class="channel-list">
  <div class="header text-label-sm">Channels</div>
  <nav class="channels">
    {#each channels as channel (channel.index)}
      <button
        class="channel"
        class:active={channel.index === activeChannel}
        onclick={() => onSelect(channel.index)}
      >
        <span class="channel-name">#{channel.name}</span>
        {#if channel.messageCount > 0}
          <span class="badge">{channel.messageCount}</span>
        {/if}
      </button>
    {/each}
  </nav>
</aside>

<style>
  .channel-list {
    width: 200px;
    flex-shrink: 0;
    background: var(--surface-container-lowest);
    display: flex;
    flex-direction: column;
    overflow-y: auto;
  }

  .header {
    padding: var(--space-4) var(--space-4) var(--space-3);
    color: var(--on-surface-variant);
  }

  .channels {
    display: flex;
    flex-direction: column;
  }

  .channel {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-2);
    padding: var(--space-2) var(--space-4);
    background: none;
    border: none;
    border-left: 2px solid transparent;
    cursor: pointer;
    text-align: left;
    font-family: var(--font-mono);
    font-size: 13px;
    color: var(--on-surface-variant);
    transition: color 0.15s, border-color 0.15s;
  }

  .channel:hover {
    color: var(--on-surface);
  }

  .channel.active {
    border-left-color: var(--primary-container);
    color: var(--primary-fixed-dim);
  }

  .channel-name {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .badge {
    font-family: var(--font-mono);
    font-size: 11px;
    color: var(--on-surface-variant);
    background: var(--surface-container);
    padding: 1px var(--space-2);
    flex-shrink: 0;
  }

  /* Phone: collapse to a horizontal tab strip across the top. */
  @media (max-width: 768px) {
    .channel-list {
      width: 100%;
      max-height: none;
      flex-direction: row;
      overflow-x: auto;
      overflow-y: hidden;
      scrollbar-width: none;
    }

    .channel-list::-webkit-scrollbar {
      display: none;
    }

    .header {
      display: none;
    }

    .channels {
      flex-direction: row;
    }

    .channel {
      border-left: none;
      border-bottom: 2px solid transparent;
      padding: var(--space-2) var(--space-3);
      white-space: nowrap;
      flex-shrink: 0;
    }

    .channel.active {
      border-left-color: transparent;
      border-bottom-color: var(--primary-container);
    }
  }
</style>
