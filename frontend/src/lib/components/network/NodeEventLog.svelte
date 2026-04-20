<script lang="ts">
  import { onDestroy } from 'svelte';
  import { getMesh } from '$lib/stores/context';
  import { formatNodeId, formatTimestamp } from '$lib/utils/format';
  import type { NodeEvent, NodeEventPayload, TelemetryMetrics } from '$lib/types/mesh';

  interface Props {
    nodeNum: number;
  }
  let { nodeNum }: Props = $props();

  const mesh = getMesh();

  /**
   * Filter labels exposed in the chips. Order here drives the chip order in
   * the UI. Each entry maps the display label to the `types=` query-param
   * token the backend understands (see `parse_types` in node_events.rs).
   */
  const FILTERS: { label: string; token: string }[] = [
    { label: 'TEXT', token: 'text' },
    { label: 'TELEMETRY', token: 'telemetry' },
    { label: 'POSITION', token: 'position' },
    { label: 'NODEINFO', token: 'nodeinfo' },
    { label: 'TRACEROUTE', token: 'traceroute' },
    { label: 'NEIGHBORINFO', token: 'neighborinfo' },
    { label: 'ROUTING', token: 'routing' },
    { label: 'ENCRYPTED', token: 'encrypted' },
  ];

  let selected = $state<Set<string>>(new Set());
  let events = $state<NodeEvent[]>([]);
  let loading = $state(true);
  let openEvent = $state<NodeEvent | null>(null);

  let abort: AbortController | null = null;

  function openEventModal(ev: NodeEvent) {
    openEvent = ev;
  }
  function closeEventModal() {
    openEvent = null;
  }
  function handleModalKey(e: KeyboardEvent) {
    if (e.key === 'Escape' && openEvent) closeEventModal();
  }
  async function copyJson() {
    if (!openEvent) return;
    try {
      await navigator.clipboard.writeText(JSON.stringify(openEvent, null, 2));
    } catch {
      // ignore
    }
  }
  function formatHhmm(iso: string): string {
    const d = new Date(iso);
    return `${String(d.getHours()).padStart(2, '0')}:${String(d.getMinutes()).padStart(2, '0')}`;
  }

  function toggle(token: string) {
    const next = new Set(selected);
    if (next.has(token)) next.delete(token);
    else next.add(token);
    selected = next;
  }

  function clearFilters() {
    selected = new Set();
  }

  $effect(() => {
    const n = nodeNum;
    const typesParam = [...selected].join(',');
    abort?.abort();
    const ctl = new AbortController();
    abort = ctl;
    loading = true;
    const url = new URL(`/api/nodes/${n}/events`, window.location.origin);
    url.searchParams.set('limit', '100');
    if (typesParam) url.searchParams.set('types', typesParam);
    fetch(url, { signal: ctl.signal })
      .then((r) => (r.ok ? r.json() : { data: [] }))
      .then((body) => {
        events = (body?.data ?? []) as NodeEvent[];
      })
      .catch((e) => {
        if (e.name !== 'AbortError') events = [];
      })
      .finally(() => {
        if (!ctl.signal.aborted) loading = false;
      });
  });

  onDestroy(() => abort?.abort());

  function resolveNodeName(id: number): string {
    const n = mesh.nodes.get(id);
    return n?.short_name || n?.long_name || formatNodeId(id);
  }

  function summarizeTelemetry(m: TelemetryMetrics): string {
    const parts: string[] = [];
    const push = (label: string, v: number | null | undefined, unit = '', digits = 1) => {
      if (v == null || v === 0) return;
      parts.push(`${label}=${v.toFixed(digits)}${unit}`);
    };
    switch (m.variant) {
      case 'device':
        push('bat', m.battery_level, '%', 0);
        push('v', m.voltage, 'V', 2);
        push('chutil', m.channel_utilization, '%');
        push('airtx', m.air_util_tx, '%');
        if (m.uptime_seconds) parts.push(`up=${Math.floor(m.uptime_seconds / 3600)}h`);
        break;
      case 'environment':
        push('t', m.temperature, '°C');
        push('rh', m.relative_humidity, '%');
        push('p', m.barometric_pressure, 'hPa', 1);
        push('v', m.voltage, 'V', 2);
        push('i', m.current, 'A', 3);
        break;
      case 'power':
        push('ch1v', m.ch1_voltage, 'V', 2);
        push('ch1i', m.ch1_current, 'A', 3);
        push('ch2v', m.ch2_voltage, 'V', 2);
        push('ch2i', m.ch2_current, 'A', 3);
        push('ch3v', m.ch3_voltage, 'V', 2);
        push('ch3i', m.ch3_current, 'A', 3);
        break;
      case 'air_quality':
        push('pm10', m.pm10_standard, '', 0);
        push('pm25', m.pm25_standard, '', 0);
        push('pm100', m.pm100_standard, '', 0);
        break;
    }
    return parts.length > 0 ? parts.join('  ') : '(no values)';
  }

  function summarizePayload(p: NodeEventPayload): string {
    switch (p.type) {
      case 'text':
        return p.text;
      case 'telemetry':
        return summarizeTelemetry(p.metrics);
      case 'position': {
        if (p.latitude == null || p.longitude == null) return '(no fix)';
        const alt = p.altitude != null ? `  alt=${p.altitude}m` : '';
        return `${p.latitude.toFixed(5)}, ${p.longitude.toFixed(5)}${alt}`;
      }
      case 'nodeinfo':
        return `${p.long_name}${p.short_name ? ` (${p.short_name})` : ''}`;
      case 'traceroute':
        return `fwd=${p.route.length} hop(s), back=${p.route_back.length} hop(s)`;
      case 'neighborinfo':
        return `${p.neighbors.length} neighbor(s)`;
      case 'routing':
        return 'routing ack / error';
      case 'admin':
        return 'admin packet';
      case 'encrypted':
        return 'encrypted payload';
      case 'raw':
        return `port=${p.portnum} (${p.bytes_len}B)`;
      case 'unknown':
        return '';
    }
  }
</script>

<div class="feed">
  <div class="filter-row">
    {#each FILTERS as f}
      <button
        class="chip"
        class:active={selected.has(f.token)}
        onclick={() => toggle(f.token)}
      >
        {f.label}
      </button>
    {/each}
    {#if selected.size > 0}
      <button class="clear" onclick={clearFilters}>CLEAR ×</button>
    {/if}
  </div>

  {#if loading && events.length === 0}
    <p class="empty">// LOADING PACKETS...</p>
  {:else if events.length === 0}
    <p class="empty">// NO PACKETS RECORDED FOR THIS NODE</p>
  {:else}
    <ul class="rows">
      {#each events as ev (ev.id)}
        {@const to = ev.to_node >>> 0}
        <li class="row">
          <span class="time">{formatTimestamp(ev.server_time)}</span>
          <button
            type="button"
            class="label label-btn"
            class:mqtt={ev.via_mqtt}
            onclick={() => openEventModal(ev)}
            title="Show packet detail"
          >
            {ev.portnum_label}
          </button>
          <span class="to">
            {#if to === 0xffffffff}
              BROADCAST
            {:else}
              → {resolveNodeName(to)}
            {/if}
          </span>
          <span class="body">{summarizePayload(ev.payload)}</span>
        </li>
      {/each}
    </ul>
  {/if}
</div>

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
        <div><span class="mk">FROM</span><span class="mv">{resolveNodeName(openEvent.from_node)}</span></div>
        <div><span class="mk">TO</span><span class="mv">{openEvent.to_node >>> 0 === 0xffffffff ? 'BROADCAST' : resolveNodeName(openEvent.to_node)}</span></div>
        <div><span class="mk">PORT</span><span class="mv">{openEvent.portnum ?? '—'}</span></div>
        <div><span class="mk">SNR</span><span class="mv">{openEvent.snr != null ? `${openEvent.snr.toFixed(1)} dB` : '—'}</span></div>
        <div><span class="mk">RSSI</span><span class="mv">{openEvent.rssi != null ? `${openEvent.rssi} dBm` : '—'}</span></div>
        <div><span class="mk">HOP</span><span class="mv">{openEvent.hop_start != null && openEvent.hop_limit != null ? `${openEvent.hop_start - openEvent.hop_limit}/${openEvent.hop_start}` : '—'}</span></div>
        <div><span class="mk">VIA</span><span class="mv">{openEvent.via_mqtt ? 'MQTT' : 'MESH'}</span></div>
      </div>
      <pre class="modal-json">{JSON.stringify(openEvent, null, 2)}</pre>
    </div>
  </div>
{/if}

<style>
  .feed {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
  }

  .filter-row {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
    align-items: center;
  }

  .chip {
    font-family: var(--font-headline);
    font-size: 10px;
    letter-spacing: 0.75px;
    padding: var(--space-2) var(--space-3);
    background: var(--surface-container-lowest);
    color: var(--on-surface-variant);
    border: 1px solid transparent;
    cursor: pointer;
    transition: background-color 0.15s, color 0.15s;
  }
  .chip:hover { color: var(--on-surface); }
  .chip.active {
    background: var(--primary);
    color: var(--on-primary);
  }

  .clear {
    font-family: var(--font-headline);
    font-size: 10px;
    letter-spacing: 0.75px;
    padding: var(--space-2) var(--space-3);
    background: transparent;
    color: var(--primary-fixed-dim);
    border: none;
    cursor: pointer;
  }

  .empty {
    font-family: var(--font-mono);
    font-size: 11px;
    color: var(--on-surface-variant);
    opacity: 0.7;
    margin: 0;
  }

  .rows {
    list-style: none;
    padding: 0;
    margin: 0;
    display: flex;
    flex-direction: column;
  }

  .row {
    display: grid;
    grid-template-columns: 80px 110px 140px 1fr;
    gap: var(--space-3);
    padding: var(--space-2) 0;
    border-bottom: 1px solid rgb(59 75 55 / 0.08);
    font-size: 12px;
    align-items: baseline;
  }

  .time {
    font-family: var(--font-mono);
    font-size: 11px;
    color: var(--on-surface-variant);
  }

  .label {
    font-family: var(--font-headline);
    font-size: 10px;
    letter-spacing: 0.75px;
    color: var(--primary-fixed-dim);
  }
  .label.mqtt { color: var(--tertiary, #ffb800); }

  .label-btn {
    background: transparent;
    border: none;
    padding: 0;
    margin: 0;
    text-align: left;
    cursor: pointer;
    text-transform: inherit;
    transition: color 0.15s, text-shadow 0.15s;
  }
  .label-btn:hover {
    color: var(--on-surface);
    text-shadow: 0 0 6px currentColor;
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
    background: var(--panel, var(--surface));
    border: 1px solid var(--accent, var(--primary));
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
    border-bottom: 1px solid var(--border, var(--surface-container));
    gap: 10px;
  }
  .modal-title {
    display: flex;
    align-items: baseline;
    gap: 8px;
    font-family: var(--font-mono);
    font-size: 12px;
    letter-spacing: 1.5px;
    color: var(--accent, var(--primary));
    font-weight: 600;
    text-transform: uppercase;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .modal-idx {
    font-size: 9px;
    color: var(--text-mute, var(--on-surface-variant));
    letter-spacing: 1.5px;
  }
  .modal-sub {
    font-size: 10px;
    color: var(--text-mute, var(--on-surface-variant));
    letter-spacing: 1px;
  }
  .modal-actions { display: flex; gap: 4px; flex-shrink: 0; }
  .mbtn {
    font-family: var(--font-mono);
    font-size: 10px;
    letter-spacing: 2px;
    color: var(--text-dim, var(--on-surface-variant));
    background: transparent;
    border: 1px solid var(--border, var(--surface-container));
    padding: 4px 8px;
    cursor: pointer;
  }
  .mbtn:hover { color: var(--on-surface); }
  .modal-meta {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(120px, 1fr));
    gap: 1px;
    background: var(--border, var(--surface-container));
    padding: 1px;
  }
  .modal-meta > div {
    background: var(--panel, var(--surface));
    padding: 6px 10px;
    display: flex;
    flex-direction: column;
    gap: 2px;
    font-family: var(--font-mono);
  }
  .mk {
    font-size: 9px;
    letter-spacing: 1.5px;
    color: var(--text-mute, var(--on-surface-variant));
  }
  .mv {
    font-size: 12px;
    color: var(--on-surface);
  }
  .modal-json {
    margin: 0;
    padding: 12px;
    overflow: auto;
    font-family: var(--font-mono);
    font-size: 11px;
    line-height: 1.5;
    color: var(--accent-2, var(--secondary));
    background: var(--bg, var(--surface-container-lowest));
    white-space: pre;
    flex: 1;
    min-height: 0;
  }

  .to {
    font-family: var(--font-mono);
    font-size: 11px;
    color: var(--on-surface-variant);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .body {
    font-family: var(--font-mono);
    color: var(--on-surface);
    word-break: break-word;
    white-space: pre-wrap;
  }
</style>
