<script lang="ts">
  import { formatNodeId, formatTimestamp } from '$lib/utils/format';
  import NodeLink from '$lib/components/shared/NodeLink.svelte';
  import { getMesh } from '$lib/stores/context';
  import type { TrafficEntry } from '$lib/stores/mesh.svelte';

  interface Props {
    entries: TrafficEntry[];
  }

  let { entries = [] }: Props = $props();

  const mesh = getMesh();

  let selectedEntry = $state<TrafficEntry | null>(null);

  const typeColors: Record<string, string> = {
    TEXT_MESSAGE: 'var(--primary-container)',
    POSITION_UPDATE: '#ffb800',
    TELEMETRY_ENV: 'var(--secondary-container)',
    TELEMETRY_DEV: 'var(--secondary-container)',
    NODE_INFO: 'var(--on-surface-variant)',
    NODE_INFO_LOST: 'var(--error)',
    TRACEROUTE: 'var(--on-surface-variant)',
  };

  function typeColor(type: string): string {
    for (const [key, color] of Object.entries(typeColors)) {
      if (type.includes(key) || type.startsWith('TELEMETRY')) return typeColors['TELEMETRY_ENV'] ?? color;
      if (type === key) return color;
    }
    return typeColors[type] ?? 'var(--on-surface-variant)';
  }

  function getNodeName(nodeNum: number): string {
    return mesh.nodes.get(nodeNum)?.long_name ?? formatNodeId(nodeNum);
  }

  function formatJson(obj: Record<string, unknown>): string {
    return JSON.stringify(obj, null, 2);
  }

  function handleKeydown(e: KeyboardEvent) {
    if (e.key === 'Escape') selectedEntry = null;
  }
</script>

<svelte:window onkeydown={handleKeydown} />

<div class="traffic-card">
  <div class="traffic-header">
    <span class="traffic-title text-label-sm">RECENT NODE TRAFFIC</span>
    <span class="live-indicator text-label-sm">LIVE TERMINAL</span>
  </div>
  <div class="table-wrapper">
    <table>
      <thead>
        <tr>
          <th class="text-label-sm">NODE ID</th>
          <th class="text-label-sm">PAYLOAD TYPE</th>
          <th class="text-label-sm">SNR</th>
          <th class="text-label-sm">RSSI</th>
          <th class="text-label-sm">TIMESTAMP</th>
        </tr>
      </thead>
      <tbody>
        {#if entries.length === 0}
          <tr class="empty-row">
            <td colspan="5">
              <span class="empty-text">// AWAITING TRAFFIC DATA</span>
            </td>
          </tr>
        {:else}
          {#each entries as entry}
            <tr class="clickable-row" onclick={() => selectedEntry = entry}>
              <td class="node-id"><NodeLink nodeNum={entry.nodeNum}>{formatNodeId(entry.nodeNum)}</NodeLink></td>
              <td>
                <span class="payload-type" style:color={typeColor(entry.type)}>
                  {entry.type}
                </span>
              </td>
              <td class="numeric">{entry.snr.toFixed(2)}</td>
              <td class="numeric">{entry.rssi}</td>
              <td class="numeric">{entry.time.includes('T') ? formatTimestamp(entry.time) : entry.time}</td>
            </tr>
          {/each}
        {/if}
      </tbody>
    </table>
  </div>
</div>

<!-- Detail Modal -->
{#if selectedEntry}
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <div class="modal-overlay" onclick={() => selectedEntry = null}>
    <div class="modal" onclick={(e) => e.stopPropagation()}>
      <div class="modal-header">
        <h3 class="text-label-lg">PACKET DETAIL</h3>
        <button class="close-btn text-label-sm" onclick={() => selectedEntry = null}>ESC</button>
      </div>

      <div class="modal-meta">
        <div class="meta-row">
          <span class="meta-label text-label-sm">NODE</span>
          <span class="meta-value text-mono"><NodeLink nodeNum={selectedEntry.nodeNum}>{getNodeName(selectedEntry.nodeNum)}</NodeLink></span>
        </div>
        <div class="meta-row">
          <span class="meta-label text-label-sm">NODE ID</span>
          <span class="meta-value text-mono"><NodeLink nodeNum={selectedEntry.nodeNum}>{formatNodeId(selectedEntry.nodeNum)}</NodeLink></span>
        </div>
        <div class="meta-row">
          <span class="meta-label text-label-sm">TYPE</span>
          <span class="meta-value text-mono" style:color={typeColor(selectedEntry.type)}>{selectedEntry.type}</span>
        </div>
        <div class="meta-row">
          <span class="meta-label text-label-sm">TIME</span>
          <span class="meta-value text-mono">{selectedEntry.time}</span>
        </div>
        <div class="meta-row">
          <span class="meta-label text-label-sm">SNR</span>
          <span class="meta-value text-mono">{selectedEntry.snr.toFixed(2)}</span>
        </div>
        <div class="meta-row">
          <span class="meta-label text-label-sm">RSSI</span>
          <span class="meta-value text-mono">{selectedEntry.rssi}</span>
        </div>
      </div>

      <div class="modal-json">
        <div class="json-header text-label-sm">RAW DATA</div>
        <pre class="json-content text-mono">{formatJson(selectedEntry.raw)}</pre>
      </div>
    </div>
  </div>
{/if}

<style>
  .traffic-card {
    background: var(--surface-container-highest);
    display: flex;
    flex-direction: column;
  }

  .traffic-header {
    display: flex;
    justify-content: space-between;
    align-items: center;
    padding: var(--space-4) var(--space-5);
  }

  .traffic-title {
    color: var(--on-surface-variant);
  }

  .live-indicator {
    color: var(--primary-container);
    animation: pulse 2s ease-in-out infinite;
  }

  @keyframes pulse {
    0%, 100% { opacity: 1; }
    50% { opacity: 0.4; }
  }

  .table-wrapper {
    overflow-x: auto;
  }

  table {
    width: 100%;
    border-collapse: collapse;
  }

  thead tr {
    background: var(--surface-container-high);
  }

  th {
    text-align: left;
    padding: var(--space-2) var(--space-5);
    color: var(--on-surface-variant);
    white-space: nowrap;
  }

  tbody tr {
    background: var(--surface-container-low);
  }

  tbody tr:nth-child(even) {
    background: var(--surface-container);
  }

  .clickable-row {
    cursor: pointer;
    transition: background 0.1s;
  }

  .clickable-row:hover {
    background: var(--surface-bright) !important;
  }

  td {
    padding: var(--space-2) var(--space-5);
    font-family: var(--font-mono);
    font-size: 13px;
    color: var(--on-surface);
    white-space: nowrap;
    font-variant-numeric: tabular-nums lining-nums;
  }

  .node-id {
    color: var(--secondary-container);
  }

  .payload-type {
    font-family: var(--font-headline);
    font-size: 11px;
    font-weight: 500;
    letter-spacing: 0.5px;
    text-transform: uppercase;
  }

  .numeric {
    text-align: right;
  }

  .empty-row td {
    text-align: center;
    padding: var(--space-8);
  }

  .empty-text {
    font-family: var(--font-mono);
    font-size: 13px;
    color: var(--on-surface-variant);
    opacity: 0.5;
  }

  /* Modal */
  .modal-overlay {
    position: fixed;
    inset: 0;
    background: rgba(0, 0, 0, 0.7);
    display: flex;
    align-items: center;
    justify-content: center;
    z-index: 1000;
    backdrop-filter: blur(4px);
  }

  .modal {
    background: var(--surface-container);
    max-width: 700px;
    width: 90%;
    max-height: 85vh;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
  }

  .modal-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: var(--space-4) var(--space-5);
    background: var(--surface-container-high);
  }

  .modal-header h3 {
    color: var(--on-surface);
  }

  .close-btn {
    background: var(--surface-container-highest);
    border: none;
    color: var(--on-surface-variant);
    padding: var(--space-1) var(--space-3);
    cursor: pointer;
  }

  .close-btn:hover {
    color: var(--on-surface);
    background: var(--surface-bright);
  }

  .modal-meta {
    padding: var(--space-4) var(--space-5);
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
  }

  .meta-row {
    display: flex;
    align-items: center;
    gap: var(--space-4);
  }

  .meta-label {
    width: 80px;
    flex-shrink: 0;
    color: var(--on-surface-variant);
  }

  .meta-value {
    color: var(--on-surface);
    font-size: 13px;
  }

  .modal-json {
    border-top: 1px solid var(--surface-container-highest);
  }

  .json-header {
    padding: var(--space-3) var(--space-5);
    color: var(--on-surface-variant);
    background: var(--surface-container-high);
  }

  .json-content {
    padding: var(--space-4) var(--space-5);
    background: var(--surface-container-lowest);
    color: var(--primary-container);
    font-size: 12px;
    line-height: 1.6;
    overflow-x: auto;
    white-space: pre;
    margin: 0;
  }
</style>
