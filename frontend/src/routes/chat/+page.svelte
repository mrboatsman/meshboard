<script lang="ts">
  import { getChat, getConnection } from '$lib/stores/context';
  import ChannelList from '$lib/components/chat/ChannelList.svelte';
  import MessageFeed from '$lib/components/chat/MessageFeed.svelte';
  import MessageInput from '$lib/components/chat/MessageInput.svelte';
  import ChatSearch from '$lib/components/chat/ChatSearch.svelte';

  const chat = getChat();
  const connection = getConnection();

  const isConnected = $derived(connection.state === 'connected');

  const activeLabel = $derived.by(() => {
    if (chat.activeThread.kind === 'channel') {
      const idx = chat.activeThread.index;
      const name =
        chat.channels.find((c) => c.index === idx)?.name ?? `Channel ${idx}`;
      return `#${name}`;
    }
    const peer = chat.activeThread.peer;
    const nick = chat.dmThreads.find((d) => d.peer === peer)?.nick ?? `node_${peer.toString(16).padStart(8, '0')}`;
    return `@${nick}`;
  });

  const inputChannelName = $derived.by(() => {
    const t = chat.activeThread;
    if (t.kind === 'channel') {
      return chat.channels.find((c) => c.index === t.index)?.name ?? `Channel ${t.index}`;
    }
    return chat.dmThreads.find((d) => d.peer === t.peer)?.nick ?? 'dm';
  });

  const displayMessages = $derived(
    chat.searchQuery.length >= 2 ? chat.searchResults : chat.channelMessages,
  );

  function handleSend(text: string) {
    const body =
      chat.activeThread.kind === 'channel'
        ? { text, channel: chat.activeThread.index }
        : { text, to_node: chat.activeThread.peer };
    fetch('/api/messages/send', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(body),
    });
  }

  function handleSearch(query: string) {
    chat.search(query);
  }

  function handleClearSearch() {
    chat.searchQuery = '';
    chat.searchResults = [];
  }
</script>

<div class="chat-layout">
  <ChannelList
    channels={chat.channels}
    dms={chat.dmThreads}
    active={chat.activeThread}
    onSelectChannel={(index) => chat.setChannel(index)}
    onSelectDm={(peer) => chat.setDm(peer)}
  />
  <div class="chat-main">
    <div class="chat-header">
      <span class="active-indicator text-label-sm">Active: {activeLabel}</span>
    </div>
    <ChatSearch
      bind:query={chat.searchQuery}
      resultCount={chat.searchResults.length}
      onSearch={handleSearch}
      onClear={handleClearSearch}
    />
    <MessageFeed messages={displayMessages} />
    <MessageInput
      channel={chat.activeThread.kind === 'channel' ? chat.activeThread.index : 0}
      channelName={inputChannelName}
      onSend={handleSend}
      disabled={!isConnected}
    />
  </div>
</div>

<style>
  .chat-layout {
    display: flex;
    height: 100%;
    background: var(--surface-container-low);
  }

  .chat-main {
    flex: 1;
    display: flex;
    flex-direction: column;
    min-width: 0;
  }

  @media (max-width: 768px) {
    .chat-layout {
      flex-direction: column;
    }
  }

  .chat-header {
    display: flex;
    align-items: center;
    padding: var(--space-3) var(--space-4);
    background: var(--surface-container);
  }

  .active-indicator {
    color: var(--primary-container);
  }
</style>
