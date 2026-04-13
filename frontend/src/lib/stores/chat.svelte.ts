import type { Message } from '$lib/types/mesh';
import type { MeshState } from './mesh.svelte';

export class ChatState {
  private mesh: MeshState;

  activeChannel = $state(0);
  searchQuery = $state('');
  searchResults = $state<Message[]>([]);
  isSearching = $state(false);

  constructor(mesh: MeshState) {
    this.mesh = mesh;
  }

  channelMessages = $derived.by(() =>
    this.mesh.messages.filter((m) => m.channel === this.activeChannel)
  );

  channels = $derived.by(() => {
    const channelSet = new Map<
      number,
      { index: number; name: string; messageCount: number; lastMessageAt: string | null }
    >();

    // Seed from device-configured channels so empty channels are still visible.
    for (const c of this.mesh.configuredChannels) {
      channelSet.set(c.index, {
        index: c.index,
        name: c.name,
        messageCount: c.message_count,
        lastMessageAt: c.last_message_at,
      });
    }

    // Overlay live message stats (handles messages arriving after initial load).
    for (const msg of this.mesh.messages) {
      const existing = channelSet.get(msg.channel);
      if (!existing) {
        channelSet.set(msg.channel, {
          index: msg.channel,
          name: msg.channel === 0 ? 'LongFast' : `Channel ${msg.channel}`,
          messageCount: 1,
          lastMessageAt: msg.server_time,
        });
      } else if (!this.mesh.configuredChannels.some((c) => c.index === msg.channel)) {
        // Only count messages manually for channels not covered by the API
        // snapshot — otherwise we'd double-count messages already in the
        // message_count from the backend.
        existing.messageCount++;
        if (msg.server_time > (existing.lastMessageAt ?? '')) {
          existing.lastMessageAt = msg.server_time;
        }
      } else if (msg.server_time > (existing.lastMessageAt ?? '')) {
        existing.lastMessageAt = msg.server_time;
      }
    }

    if (!channelSet.has(0)) {
      channelSet.set(0, { index: 0, name: 'LongFast', messageCount: 0, lastMessageAt: null });
    }
    return [...channelSet.values()].sort((a, b) => a.index - b.index);
  });

  setChannel(index: number): void {
    this.activeChannel = index;
  }

  async search(query: string): Promise<void> {
    this.searchQuery = query;
    if (query.length < 2) {
      this.searchResults = [];
      return;
    }
    const lower = query.toLowerCase();
    this.searchResults = this.mesh.messages.filter((m) =>
      m.text.toLowerCase().includes(lower)
    );
  }
}
