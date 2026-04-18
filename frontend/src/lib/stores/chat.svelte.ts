import type { Message } from '$lib/types/mesh';
import type { MeshState } from './mesh.svelte';

const BROADCAST = 0xffffffff;

export type ActiveThread =
  | { kind: 'channel'; index: number }
  | { kind: 'dm'; peer: number };

export interface DmThread {
  peer: number;
  nick: string;
  messageCount: number;
  lastMessageAt: string | null;
}

export class ChatState {
  private mesh: MeshState;

  activeThread = $state<ActiveThread>({ kind: 'channel', index: 0 });
  searchQuery = $state('');
  searchResults = $state<Message[]>([]);
  isSearching = $state(false);

  constructor(mesh: MeshState) {
    this.mesh = mesh;
  }

  channelMessages = $derived.by(() => {
    if (this.activeThread.kind === 'channel') {
      const idx = this.activeThread.index;
      return this.mesh.messages.filter(
        (m) => m.channel === idx && m.to_node === BROADCAST,
      );
    }
    const peer = this.activeThread.peer;
    const me = this.mesh.myNodeNum;
    if (me == null) return [];
    return this.mesh.messages.filter(
      (m) =>
        m.to_node !== BROADCAST &&
        ((m.from_node === me && m.to_node === peer) ||
          (m.from_node === peer && m.to_node === me)),
    );
  });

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
    // Only broadcast messages count toward channels; DMs are tracked separately.
    for (const msg of this.mesh.messages) {
      if (msg.to_node !== BROADCAST) continue;
      const existing = channelSet.get(msg.channel);
      if (!existing) {
        channelSet.set(msg.channel, {
          index: msg.channel,
          name: msg.channel === 0 ? 'LongFast' : `Channel ${msg.channel}`,
          messageCount: 1,
          lastMessageAt: msg.server_time,
        });
      } else if (!this.mesh.configuredChannels.some((c) => c.index === msg.channel)) {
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

  /** Private-message threads, keyed by the other node in each conversation. */
  dmThreads = $derived.by<DmThread[]>(() => {
    const me = this.mesh.myNodeNum;
    if (me == null) return [];
    const byPeer = new Map<number, DmThread>();
    for (const msg of this.mesh.messages) {
      if (msg.to_node === BROADCAST) continue;
      let peer: number;
      if (msg.from_node === me) peer = msg.to_node;
      else if (msg.to_node === me) peer = msg.from_node;
      else continue;
      const node = this.mesh.nodes.get(peer);
      const nick =
        node?.short_name ??
        node?.long_name ??
        `node_${peer.toString(16).padStart(8, '0')}`;
      const existing = byPeer.get(peer);
      if (!existing) {
        byPeer.set(peer, {
          peer,
          nick,
          messageCount: 1,
          lastMessageAt: msg.server_time,
        });
      } else {
        existing.nick = nick;
        existing.messageCount++;
        if (msg.server_time > (existing.lastMessageAt ?? '')) {
          existing.lastMessageAt = msg.server_time;
        }
      }
    }
    return [...byPeer.values()].sort((a, b) => {
      const at = a.lastMessageAt ?? '';
      const bt = b.lastMessageAt ?? '';
      return bt.localeCompare(at);
    });
  });

  setChannel(index: number): void {
    this.activeThread = { kind: 'channel', index };
  }

  setDm(peer: number): void {
    this.activeThread = { kind: 'dm', peer };
  }

  async search(query: string): Promise<void> {
    this.searchQuery = query;
    if (query.length < 2) {
      this.searchResults = [];
      return;
    }
    const lower = query.toLowerCase();
    this.searchResults = this.mesh.messages.filter((m) =>
      m.text.toLowerCase().includes(lower),
    );
  }
}
