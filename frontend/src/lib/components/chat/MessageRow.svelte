<script lang="ts">
  import type { Message } from '$lib/types/mesh';
  import { formatTimestamp, formatNodeId, nodeColor } from '$lib/utils/format';
  import NodeLink from '$lib/components/shared/NodeLink.svelte';

  interface Props {
    message: Message;
  }

  let { message }: Props = $props();

  const username = $derived(message.from_long_name ?? formatNodeId(message.from_node));
  const color = $derived(nodeColor(message.from_node));
  const timestamp = $derived(formatTimestamp(message.rx_time));

  const signalInfo = $derived.by(() => {
    const parts: string[] = [];
    if (message.snr != null) parts.push(`SNR: ${message.snr.toFixed(1)}dB`);
    if (message.rssi != null) parts.push(`RSSI: ${message.rssi}dBm`);
    if (message.hop_start != null && message.hop_limit != null) {
      const hops = message.hop_start - message.hop_limit;
      parts.push(`${hops} hop${hops !== 1 ? 's' : ''}`);
    }
    return parts.join(' / ');
  });
</script>

<div class="message-row">
  <span class="timestamp">[{timestamp}]</span>
  <span class="bracket">&lt;</span><NodeLink nodeNum={message.from_node} class="username-link"><span class="username" style:color={color}>{username}</span></NodeLink><span class="bracket">&gt;</span>
  <span class="text">{message.text}</span>
  {#if signalInfo}
    <span class="signal">{signalInfo}</span>
  {/if}
</div>

<style>
  .message-row {
    display: flex;
    align-items: baseline;
    gap: var(--space-1);
    padding: var(--space-1) var(--space-3);
    font-family: var(--font-mono);
    font-size: 13px;
    line-height: 1.6;
    transition: background 0.1s;
  }

  .message-row:hover {
    background: var(--surface-container);
  }

  .message-row:hover .signal {
    opacity: 1;
  }

  .timestamp {
    color: var(--on-surface-variant);
    flex-shrink: 0;
  }

  .bracket {
    color: var(--on-surface-variant);
    flex-shrink: 0;
  }

  .username {
    font-weight: 700;
    flex-shrink: 0;
  }

  .text {
    color: var(--on-surface);
    word-break: break-word;
    min-width: 0;
  }

  .signal {
    color: var(--on-surface-variant);
    opacity: 0;
    font-size: 11px;
    flex-shrink: 0;
    margin-left: auto;
    padding-left: var(--space-3);
    transition: opacity 0.15s;
  }

  @media (max-width: 768px) {
    .message-row {
      flex-wrap: wrap;
      padding: var(--space-1) var(--space-2);
      font-size: 12px;
    }

    .text {
      flex-basis: 100%;
      padding-left: var(--space-4);
    }

    .signal {
      display: none;
    }
  }
</style>
