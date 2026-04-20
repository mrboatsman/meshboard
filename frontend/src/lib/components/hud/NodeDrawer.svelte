<script lang="ts">
  import { getMesh, getWs } from '$lib/stores/context';
  import { formatNodeId } from '$lib/utils/format';
  import type { NodeEvent } from '$lib/types/mesh';
  import type { TracerouteEvent } from '$lib/types/websocket';
  import Panel from './Panel.svelte';
  import KV from './KV.svelte';
  import Btn from './Btn.svelte';

  interface Props {
    nodeNum: number | null;
    onClose: () => void;
  }

  let { nodeNum, onClose }: Props = $props();

  const mesh = getMesh();
  const ws = getWs();

  const TRACE_TIMEOUT_MS = 60_000;

  let events = $state<NodeEvent[]>([]);
  let loading = $state(false);
  let openEvent = $state<NodeEvent | null>(null);

  let composeOpen = $state(false);
  let composeText = $state('');
  let composeSending = $state(false);
  let composeError = $state<string | null>(null);
  let myNodeNum = $state<number | null>(null);

  // Roles that cannot reliably send/receive text messages. CLIENT_HIDDEN is
  // Meshtastic's "unmonitored" mode; REPEATER has no user-facing messaging.
  const UNMONITORED_ROLES = new Set(['CLIENT_HIDDEN', 'REPEATER']);
  function isUnmonitored(role: string | null | undefined): boolean {
    return role != null && UNMONITORED_ROLES.has(role);
  }

  $effect(() => {
    fetch('/api/my-node')
      .then((r) => (r.ok ? r.json() : null))
      .then((b) => {
        myNodeNum = b?.data?.node_num ?? null;
      })
      .catch(() => {});
  });

  function openEventModal(ev: NodeEvent) { openEvent = ev; }
  function closeEventModal() { openEvent = null; }

  function openCompose() {
    composeText = '';
    composeError = null;
    composeOpen = true;
  }
  function closeCompose() {
    if (composeSending) return;
    composeOpen = false;
  }

  async function sendMessage() {
    const trimmed = composeText.trim();
    if (!trimmed || nodeNum == null || composeSending) return;
    composeSending = true;
    composeError = null;
    try {
      const res = await fetch('/api/messages/send', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ text: trimmed, to_node: nodeNum }),
      });
      if (!res.ok) {
        composeError = `HTTP ${res.status}`;
        return;
      }
      composeOpen = false;
      composeText = '';
    } catch (e) {
      composeError = e instanceof Error ? e.message : 'send failed';
    } finally {
      composeSending = false;
    }
  }

  function handleComposeKey(e: KeyboardEvent) {
    if (e.key === 'Enter' && !e.shiftKey) {
      e.preventDefault();
      sendMessage();
    }
  }

  function handleModalKey(e: KeyboardEvent) {
    if (e.key !== 'Escape') return;
    if (composeOpen) closeCompose();
    else if (openEvent) closeEventModal();
  }

  async function copyJson() {
    if (!openEvent) return;
    try {
      await navigator.clipboard.writeText(JSON.stringify(openEvent, null, 2));
    } catch {
      // ignore
    }
  }

  // Live SNR trace — take the last 40 SNR samples from either raw packet
  // events (preferred) or recent traffic as a fallback.
  const sparkSeries = $derived.by(() => {
    const pts = events
      .slice()
      .reverse()
      .map((e) => e.snr)
      .filter((s): s is number => s != null && s !== 0);
    if (pts.length > 0) return pts.slice(-40);
    if (nodeNum == null) return [];
    return mesh.recentTraffic
      .filter((t) => t.nodeNum === nodeNum && t.snr !== 0)
      .map((t) => t.snr)
      .slice(0, 40)
      .reverse();
  });

  const sparkPath = $derived.by(() => {
    if (sparkSeries.length < 2) return '';
    const min = Math.min(...sparkSeries);
    const max = Math.max(...sparkSeries);
    const range = max - min || 1;
    return sparkSeries
      .map((v, i) => {
        const x = (i / (sparkSeries.length - 1)) * 260;
        const y = 60 - ((v - min) / range) * 56 - 2;
        return `${i === 0 ? 'M' : 'L'}${x.toFixed(1)},${y.toFixed(1)}`;
      })
      .join(' ');
  });

  let abort: AbortController | null = null;
  $effect(() => {
    const n = nodeNum;
    abort?.abort();
    if (n == null) {
      events = [];
      return;
    }
    const ctl = new AbortController();
    abort = ctl;
    loading = true;
    fetch(`/api/nodes/${n}/events?limit=10`, { signal: ctl.signal })
      .then((r) => (r.ok ? r.json() : { data: [] }))
      .then((b) => (events = (b?.data ?? []) as NodeEvent[]))
      .catch((e) => {
        if (e.name !== 'AbortError') events = [];
      })
      .finally(() => {
        if (!ctl.signal.aborted) loading = false;
      });
  });

  const node = $derived.by(() => (nodeNum != null ? mesh.nodes.get(nodeNum) ?? null : null));

  const myNode = $derived(myNodeNum != null ? mesh.nodes.get(myNodeNum) ?? null : null);
  const targetUnmonitored = $derived(isUnmonitored(node?.role));
  const selfUnmonitored = $derived(isUnmonitored(myNode?.role));
  const unmonitoredWarning = $derived.by(() => {
    if (selfUnmonitored && targetUnmonitored)
      return `Your node (${myNode?.role}) and the target (${node?.role}) are both in unmonitored mode — message will not be delivered.`;
    if (selfUnmonitored)
      return `Your node is in ${myNode?.role} mode — it cannot send direct messages.`;
    if (targetUnmonitored)
      return `Target is in ${node?.role} mode — it will not receive direct messages.`;
    return null;
  });

  function lastSeenAgo(iso: string | null): string {
    if (!iso) return '—';
    const ms = Date.now() - Date.parse(iso);
    if (!Number.isFinite(ms) || ms < 0) return '—';
    const s = Math.floor(ms / 1000);
    if (s < 60) return `${s}s`;
    const m = Math.floor(s / 60);
    if (m < 60) return `${m}m`;
    const h = Math.floor(m / 60);
    if (h < 24) return `${h}h`;
    return `${Math.floor(h / 24)}d`;
  }

  function formatHhmm(iso: string): string {
    const d = new Date(iso);
    return `${String(d.getHours()).padStart(2, '0')}:${String(d.getMinutes()).padStart(2, '0')}`;
  }

  // Battery + online derived from latest device telemetry if present.
  const batteryPct = $derived.by(() => {
    if (nodeNum == null) return null;
    const points = mesh.telemetry.get(nodeNum) ?? [];
    const bat = points.filter((p) => p.kind === 'battery_level');
    return bat.length > 0 ? Math.round(bat[bat.length - 1].value) : null;
  });

  const isOnline = $derived.by(() => {
    if (!node?.last_heard) return false;
    return Date.now() - Date.parse(node.last_heard) < 30 * 60 * 1000;
  });

  // Most recent traceroute involving this node. Seeded by a REST fetch on
  // selection change, then live-updated via WebSocket. The full displayed path
  // is [from_node, ...route, to_node] — Meshtastic's route field holds only
  // intermediate hops. snr_towards is protobuf-scaled (raw / 4 = dB).
  let latestTrace = $state<TracerouteEvent | null>(null);

  // Pending-trace state: timestamp when the user hit TRACE. Cleared when a
  // matching new_traceroute arrives or when TRACE_TIMEOUT_MS elapses.
  let pendingSince = $state<number | null>(null);
  let nowTick = $state(Date.now());
  let traceError = $state<string | null>(null);

  const pendingActive = $derived(
    pendingSince != null && nowTick - pendingSince < TRACE_TIMEOUT_MS,
  );
  const pendingElapsed = $derived(
    pendingSince != null ? Math.floor((nowTick - pendingSince) / 1000) : 0,
  );

  // Fetch most recent traceroute for this node whenever selection changes.
  let traceAbort: AbortController | null = null;
  $effect(() => {
    const n = nodeNum;
    traceAbort?.abort();
    latestTrace = null;
    pendingSince = null;
    traceError = null;
    if (n == null) return;
    const ctl = new AbortController();
    traceAbort = ctl;
    fetch(`/api/nodes/${n}/traceroutes?limit=1`, { signal: ctl.signal })
      .then((r) => (r.ok ? r.json() : { data: [] }))
      .then((b) => {
        const rows = (b?.data ?? []) as TracerouteEvent[];
        latestTrace = rows[0] ?? null;
      })
      .catch(() => {});
  });

  // Live update on WS — replace latestTrace when a new traceroute touches this
  // node, and clear any pending state since the round-trip completed.
  $effect(() => {
    const n = nodeNum;
    if (n == null) return;
    return ws.on('new_traceroute', (data: unknown) => {
      const tr = data as TracerouteEvent;
      if (tr.from_node !== n && tr.to_node !== n) return;
      latestTrace = tr;
      pendingSince = null;
      traceError = null;
    });
  });

  // While pending, tick every second to refresh elapsed display, and auto-clear
  // after TRACE_TIMEOUT_MS when no response arrives.
  $effect(() => {
    if (pendingSince == null) return;
    const start = pendingSince;
    const tick = setInterval(() => (nowTick = Date.now()), 1000);
    const to = setTimeout(() => {
      if (pendingSince === start) pendingSince = null;
    }, TRACE_TIMEOUT_MS);
    return () => {
      clearInterval(tick);
      clearTimeout(to);
    };
  });

  async function runTrace() {
    if (nodeNum == null || pendingActive) return;
    traceError = null;
    pendingSince = Date.now();
    nowTick = Date.now();
    try {
      const res = await fetch('/api/traceroutes/trigger', {
        method: 'POST',
        headers: { 'content-type': 'application/json' },
        body: JSON.stringify({ node_num: nodeNum }),
      });
      if (!res.ok) {
        pendingSince = null;
        traceError = `HTTP ${res.status}`;
      }
    } catch (e) {
      pendingSince = null;
      traceError = e instanceof Error ? e.message : 'send failed';
    }
  }

  // Full traceroute path + per-hop SNR (dB) for display.
  const tracePath = $derived.by(() => {
    if (!latestTrace) return null;
    const path = [latestTrace.from_node, ...latestTrace.route, latestTrace.to_node];
    const snrs = latestTrace.snr_towards.map((s) => (s != null ? s / 4 : null));
    return { path, snrs };
  });

  const traceSub = $derived.by(() => {
    if (pendingActive) return `PENDING ${pendingElapsed}s`;
    if (tracePath) {
      // route[] holds intermediate forwards; a direct radio link is 0 hops.
      const hops = Math.max(0, tracePath.path.length - 2);
      return `${hops} HOP${hops === 1 ? '' : 'S'}`;
    }
    return 'NONE';
  });

  /** Short name for hop display — falls back to !hex when node unknown. */
  function hopLabel(num: number): string {
    const n = mesh.nodes.get(num);
    return n?.short_name ?? n?.long_name ?? formatNodeId(num);
  }

  /** Transport of the most recent packet from this node: 'MQTT' or 'MESH'. */
  const lastTransport = $derived.by(() => {
    if (events.length === 0) return null;
    return events[0].via_mqtt ? 'MQTT' : 'MESH';
  });
</script>

<aside class="drawer">
  <Panel magenta title="NODE.SUM">
    {#snippet right()}
      {#if nodeNum != null}
        <a class="details" href="/nodes/{nodeNum}">DETAILS →</a>
      {/if}
      <button class="close" type="button" onclick={onClose}>CLOSE ×</button>
    {/snippet}

    <div class="identity">
      <div class="name">{node?.long_name ?? node?.short_name ?? '—'}</div>
      <div class="meta">
        {nodeNum != null ? formatNodeId(nodeNum) : '—'} ·
        {node?.role ?? '—'} ·
        {lastSeenAgo(node?.last_heard ?? null)} ago
        {#if lastTransport}
          · <span class="via" class:via-mqtt={lastTransport === 'MQTT'}>VIA {lastTransport}</span>
        {/if}
      </div>
    </div>

    <div class="kpi-grid">
      <KV k="SNR" value={node?.snr != null ? `${node.snr.toFixed(1)} dB` : '—'} tone="accent" />
      <KV k="RSSI" value={node?.rssi != null ? `${node.rssi} dBm` : '—'} tone="accent2" />
      <KV k="BAT" value={batteryPct != null ? `${batteryPct}%` : '—'}
          tone={batteryPct != null && batteryPct < 50 ? 'alert' : 'accent'} />
      <KV k="STATE" value={isOnline ? 'ONLINE' : 'OFFLINE'}
          tone={isOnline ? 'accent' : 'critical'} />
    </div>
  </Panel>

  <Panel title="SIGNAL.TRACE" idx="01">
    <svg class="spark" viewBox="0 0 260 60" preserveAspectRatio="none">
      {#if sparkPath}
        <path d={sparkPath} fill="none" stroke="var(--accent)" stroke-width="1.2" />
      {:else}
        <line x1="0" y1="30" x2="260" y2="30" stroke="var(--border)" stroke-dasharray="2 3" />
      {/if}
    </svg>
  </Panel>

  <Panel title="TRACEROUTE" idx="02" sub={traceSub}>
    {#if pendingActive}
      <div class="pending">
        <span class="spinner">◐</span>
        <span>TRACING... {pendingElapsed}s / {TRACE_TIMEOUT_MS / 1000}s</span>
      </div>
      {#if tracePath && tracePath.path.length > 0}
        <div class="hops hops-dim">
          {#each tracePath.path as hop, i (i)}
            <div class="hop">
              <span class="hop-idx">{String(i).padStart(2, '0')}</span>
              <span class="hop-id" title={formatNodeId(hop)}>{hopLabel(hop)}</span>
              {#if tracePath.snrs[i] != null}
                <span class="hop-snr">SNR {tracePath.snrs[i]!.toFixed(1)} dB</span>
              {/if}
            </div>
          {/each}
        </div>
      {/if}
    {:else if traceError}
      <div class="empty alert">// TRACE FAILED: {traceError}</div>
    {:else if tracePath && tracePath.path.length > 0}
      <div class="hops">
        {#each tracePath.path as hop, i (i)}
          <div class="hop">
            <span class="hop-idx">{String(i).padStart(2, '0')}</span>
            <span class="hop-id" title={formatNodeId(hop)}>{hopLabel(hop)}</span>
            {#if tracePath.snrs[i] != null}
              <span class="hop-snr">SNR {tracePath.snrs[i]!.toFixed(1)} dB</span>
            {/if}
          </div>
        {/each}
      </div>
    {:else}
      <div class="empty">// NO TRACEROUTE ON RECORD</div>
    {/if}
  </Panel>

  <Panel title="RECENT.MSG" idx="03">
    {#if loading && events.length === 0}
      <div class="empty">// LOADING...</div>
    {:else if events.length === 0}
      <div class="empty">// NO PACKETS</div>
    {:else}
      <div class="msgs">
        {#each events.slice(0, 6) as ev (ev.id)}
          <button class="msg" type="button" onclick={() => openEventModal(ev)}>
            <span class="msg-time">{formatHhmm(ev.server_time)}</span>
            <span class="msg-label">{ev.portnum_label}</span>
            <span class="msg-chev">›</span>
          </button>
        {/each}
      </div>
    {/if}
  </Panel>

  <div class="actions">
    <Btn accent onclick={openCompose} disabled={nodeNum == null}>MESSAGE</Btn>
    <Btn magenta onclick={runTrace} disabled={pendingActive || nodeNum == null}>TRACE</Btn>
  </div>
</aside>

<svelte:window onkeydown={handleModalKey} />

{#if openEvent}
  <div
    class="modal-backdrop"
    role="button"
    tabindex="-1"
    aria-label="Close packet detail"
    onclick={closeEventModal}
    onkeydown={(e) => (e.key === 'Enter' || e.key === ' ') && closeEventModal()}
  >
    <div
      class="modal"
      role="dialog"
      tabindex="-1"
      aria-modal="true"
      aria-label="Packet detail"
      onclick={(e) => e.stopPropagation()}
      onkeydown={(e) => e.stopPropagation()}
    >
      <header class="modal-head">
        <div class="modal-title">
          <span class="modal-idx">[PKT]</span>
          <span>{openEvent.portnum_label}</span>
          <span class="modal-sub">· {formatHhmm(openEvent.server_time)} · ID {openEvent.packet_id}</span>
        </div>
        <div class="modal-actions">
          <button class="mbtn" type="button" onclick={copyJson}>COPY</button>
          <button class="mbtn" type="button" onclick={closeEventModal}>CLOSE ×</button>
        </div>
      </header>
      <div class="modal-meta">
        <div><span class="mk">FROM</span><span class="mv">{formatNodeId(openEvent.from_node)}</span></div>
        <div><span class="mk">TO</span><span class="mv">{formatNodeId(openEvent.to_node)}</span></div>
        <div><span class="mk">PORT</span><span class="mv">{openEvent.portnum ?? '—'}</span></div>
        <div><span class="mk">SNR</span><span class="mv">{openEvent.snr != null ? `${openEvent.snr.toFixed(1)} dB` : '—'}</span></div>
        <div><span class="mk">RSSI</span><span class="mv">{openEvent.rssi != null ? `${openEvent.rssi} dBm` : '—'}</span></div>
        <div><span class="mk">HOP</span><span class="mv">{openEvent.hop_start != null && openEvent.hop_limit != null ? `${openEvent.hop_start - openEvent.hop_limit}/${openEvent.hop_start}` : '—'}</span></div>
        <div><span class="mk">MQTT</span><span class="mv">{openEvent.via_mqtt ? 'YES' : 'NO'}</span></div>
      </div>
      <pre class="modal-json">{JSON.stringify(openEvent, null, 2)}</pre>
    </div>
  </div>
{/if}

{#if composeOpen}
  <div
    class="modal-backdrop"
    role="button"
    tabindex="-1"
    aria-label="Close compose"
    onclick={closeCompose}
    onkeydown={(e) => (e.key === 'Enter' || e.key === ' ') && closeCompose()}
  >
    <div
      class="modal compose-modal"
      role="dialog"
      tabindex="-1"
      aria-modal="true"
      aria-label="Compose message"
      onclick={(e) => e.stopPropagation()}
      onkeydown={(e) => e.stopPropagation()}
    >
      <header class="modal-head">
        <div class="modal-title">
          <span class="modal-idx">[MSG]</span>
          <span>DIRECT MESSAGE</span>
          <span class="modal-sub">· TO {nodeNum != null ? formatNodeId(nodeNum) : '—'} · {node?.long_name ?? node?.short_name ?? ''}</span>
        </div>
        <div class="modal-actions">
          <button class="mbtn" type="button" onclick={closeCompose} disabled={composeSending}>CLOSE ×</button>
        </div>
      </header>
      <div class="compose-body">
        {#if unmonitoredWarning}
          <div class="compose-warn">⚠ {unmonitoredWarning}</div>
        {/if}
        <!-- svelte-ignore a11y_autofocus -->
        <textarea
          class="compose-input"
          bind:value={composeText}
          onkeydown={handleComposeKey}
          placeholder="Write a message..."
          rows="4"
          autofocus
          disabled={composeSending}
        ></textarea>
        {#if composeError}
          <div class="compose-error">// SEND FAILED: {composeError}</div>
        {/if}
        <div class="compose-foot">
          <span class="compose-hint">ENTER SEND · SHIFT+ENTER NEWLINE</span>
          <button
            class="mbtn compose-send"
            type="button"
            onclick={sendMessage}
            disabled={composeSending || !composeText.trim() || nodeNum == null}
          >
            {composeSending ? 'SENDING...' : 'SEND →'}
          </button>
        </div>
      </div>
    </div>
  </div>
{/if}

<style>
  .drawer {
    width: 300px;
    flex-shrink: 0;
    border-left: 1px solid var(--border);
    background: var(--panel);
    padding: 12px;
    display: flex;
    flex-direction: column;
    gap: 10px;
    overflow-y: auto;
    overflow-x: hidden;
  }

  @media (max-width: 768px) {
    .drawer {
      position: fixed;
      top: 44px;
      right: 0;
      bottom: 0;
      left: 0;
      width: auto;
      z-index: 100;
      border-left: none;
      border-top: 1px solid var(--border);
    }
  }

  .close {
    font-family: var(--font-mono);
    font-size: 10px;
    letter-spacing: 2px;
    color: var(--text-dim);
    cursor: pointer;
  }
  .close:hover { color: var(--magenta); }

  .details {
    font-family: var(--font-mono);
    font-size: 10px;
    letter-spacing: 2px;
    color: var(--magenta);
    text-decoration: none;
    margin-right: 10px;
  }
  .details:hover { color: var(--text); }

  .identity {
    padding: 4px 0 2px;
  }
  .name {
    font-family: var(--font-body);
    font-size: 14px;
    color: var(--text);
    font-weight: 600;
    margin-bottom: 2px;
  }
  .meta {
    font-family: var(--font-mono);
    font-size: 11px;
    color: var(--text-dim);
  }
  .via {
    color: var(--accent);
    letter-spacing: 1px;
  }
  .via-mqtt {
    color: var(--accent-2);
  }

  .kpi-grid {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 1px;
    background: var(--border);
    margin-top: 6px;
  }

  .spark {
    width: 100%;
    height: 70px;
    display: block;
  }

  .hops {
    font-family: var(--font-mono);
    font-size: 10px;
    line-height: 1.7;
    display: flex;
    flex-direction: column;
  }
  .hop {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .hop-idx { color: var(--text-mute); width: 18px; }
  .hop-id { color: var(--accent); }
  .hop-id:last-child { color: var(--magenta); }
  .hop-snr { color: var(--text-mute); margin-left: auto; font-size: 9px; }

  .msgs {
    font-family: var(--font-mono);
    font-size: 10px;
    line-height: 1.6;
    display: flex;
    flex-direction: column;
  }
  .msg {
    display: flex;
    gap: 8px;
    padding: 3px 2px;
    border: none;
    border-bottom: 1px dashed var(--border);
    background: transparent;
    color: inherit;
    font: inherit;
    text-align: left;
    cursor: pointer;
    align-items: center;
  }
  .msg:last-child { border-bottom: none; }
  .msg:hover { background: var(--panel-hi); }
  .msg-time { color: var(--text-mute); }
  .msg-label { color: var(--accent-2); flex: 1; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .msg-chev { color: var(--text-mute); font-size: 12px; }

  .empty {
    font-family: var(--font-mono);
    font-size: 10px;
    color: var(--text-mute);
    letter-spacing: 1px;
  }
  .empty.alert { color: var(--magenta); }

  .pending {
    display: flex;
    align-items: center;
    gap: 6px;
    font-family: var(--font-mono);
    font-size: 10px;
    color: var(--magenta);
    letter-spacing: 1px;
    padding: 2px 0 6px;
  }
  .spinner {
    display: inline-block;
    animation: spin 1s linear infinite;
  }
  @keyframes spin {
    to { transform: rotate(360deg); }
  }
  .hops-dim { opacity: 0.45; }

  .actions {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 4px;
    margin-top: 2px;
  }

  .modal-backdrop {
    position: fixed;
    inset: 0;
    background: rgba(0, 0, 0, 0.6);
    backdrop-filter: blur(2px);
    display: flex;
    align-items: center;
    justify-content: center;
    z-index: 1000;
    padding: 20px;
  }

  .modal {
    background: var(--panel);
    border: 1px solid var(--magenta);
    width: min(720px, 100%);
    max-height: 85vh;
    display: flex;
    flex-direction: column;
    min-height: 0;
  }

  .modal-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 10px 12px;
    border-bottom: 1px solid var(--border);
    gap: 10px;
  }

  .modal-title {
    display: flex;
    align-items: baseline;
    gap: 8px;
    font-family: var(--font-mono);
    font-size: 12px;
    letter-spacing: 1.5px;
    color: var(--magenta);
    font-weight: 600;
    text-transform: uppercase;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .modal-idx {
    font-size: 9px;
    color: var(--text-mute);
    letter-spacing: 1.5px;
  }
  .modal-sub {
    font-size: 10px;
    color: var(--text-mute);
    letter-spacing: 1px;
  }

  .modal-actions { display: flex; gap: 4px; flex-shrink: 0; }
  .mbtn {
    font-family: var(--font-mono);
    font-size: 10px;
    letter-spacing: 2px;
    color: var(--text-dim);
    background: transparent;
    border: 1px solid var(--border);
    padding: 4px 8px;
    cursor: pointer;
  }
  .mbtn:hover { color: var(--text); border-color: var(--border-hi); }

  .modal-meta {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(120px, 1fr));
    gap: 1px;
    background: var(--border);
    padding: 1px;
  }
  .modal-meta > div {
    background: var(--panel);
    padding: 6px 10px;
    display: flex;
    flex-direction: column;
    gap: 2px;
    font-family: var(--font-mono);
  }
  .mk {
    font-size: 9px;
    letter-spacing: 1.5px;
    color: var(--text-mute);
  }
  .mv {
    font-size: 12px;
    color: var(--text);
  }

  .modal-json {
    margin: 0;
    padding: 12px;
    overflow: auto;
    font-family: var(--font-mono);
    font-size: 11px;
    line-height: 1.5;
    color: var(--accent-2);
    background: var(--bg);
    white-space: pre;
    flex: 1;
    min-height: 0;
  }

  .compose-modal {
    border-color: var(--accent);
    width: min(520px, 100%);
  }
  .compose-modal .modal-title { color: var(--accent); }

  .compose-body {
    padding: 12px;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .compose-input {
    width: 100%;
    background: var(--bg);
    border: 1px solid var(--border);
    color: var(--text);
    font-family: var(--font-mono);
    font-size: 12px;
    line-height: 1.5;
    padding: 8px 10px;
    outline: none;
    resize: vertical;
    min-height: 80px;
  }
  .compose-input:focus { border-color: var(--accent); }
  .compose-input:disabled { opacity: 0.5; cursor: not-allowed; }

  .compose-error {
    font-family: var(--font-mono);
    font-size: 10px;
    color: var(--magenta);
    letter-spacing: 1px;
  }

  .compose-warn {
    font-family: var(--font-mono);
    font-size: 10px;
    line-height: 1.5;
    letter-spacing: 0.5px;
    color: var(--magenta);
    border: 1px solid var(--magenta);
    padding: 6px 8px;
    background: color-mix(in srgb, var(--magenta) 8%, transparent);
  }

  .compose-foot {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
  }
  .compose-hint {
    font-family: var(--font-mono);
    font-size: 9px;
    letter-spacing: 1.5px;
    color: var(--text-mute);
  }
  .compose-send {
    border-color: var(--accent);
    color: var(--accent);
  }
  .compose-send:hover:not(:disabled) {
    background: color-mix(in srgb, var(--accent) 10%, transparent);
  }
  .compose-send:disabled { opacity: 0.4; cursor: not-allowed; }
</style>
