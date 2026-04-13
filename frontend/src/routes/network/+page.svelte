<script lang="ts">
  import { getMesh } from '$lib/stores/context';
  import { formatNodeId } from '$lib/utils/format';
  import LinkMatrix from '$lib/components/network/LinkMatrix.svelte';
  import TracerouteGraph from '$lib/components/network/TracerouteGraph.svelte';
  import PacketDistribution from '$lib/components/network/PacketDistribution.svelte';
  import Button from '$lib/components/shared/Button.svelte';

  const API_BASE = '';
  const mesh = getMesh();

  let triggerStatus = $state<string | null>(null);

  async function triggerTraceroute(nodeNum: number) {
    triggerStatus = `Sending traceroute to ${formatNodeId(nodeNum)}...`;
    try {
      const res = await fetch(`${API_BASE}/api/traceroutes/trigger`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ node_num: nodeNum }),
      });
      if (res.ok) {
        triggerStatus = `Traceroute sent to ${formatNodeId(nodeNum)} — response may take minutes`;
        setTimeout(() => triggerStatus = null, 5000);
      } else {
        const body = await res.json().catch(() => ({}));
        triggerStatus = body.error ?? 'Failed to send traceroute';
      }
    } catch (e) {
      triggerStatus = `Error: ${e}`;
    }
  }

  let showNodePicker = $state(false);

  const nodeList = $derived(
    [...mesh.nodes.values()]
      .filter(n => n.long_name)
      .sort((a, b) => (a.long_name ?? '').localeCompare(b.long_name ?? ''))
  );
</script>

<div class="page">
  <h1 class="text-headline-lg title">NETWORK_ANALYSIS</h1>

  <section class="card">
    <PacketDistribution />
  </section>

  <section class="card">
    <h2 class="text-label-lg section-title">LINK QUALITY MATRIX</h2>
    <LinkMatrix />
  </section>

  <section class="card">
    <div class="traceroute-header">
      <h2 class="text-label-lg section-title">TRACEROUTE TOPOLOGY</h2>
      <div class="traceroute-actions">
        <Button variant="secondary" onclick={() => showNodePicker = !showNodePicker}>
          TRACEROUTE NODE
        </Button>
      </div>
    </div>

    {#if showNodePicker}
      <div class="node-picker">
        <span class="text-label-sm">SELECT TARGET NODE</span>
        <div class="node-picker-grid">
          {#each nodeList as node}
            <button
              class="node-pick-btn text-body-sm"
              onclick={() => { triggerTraceroute(node.node_num); showNodePicker = false; }}
            >
              {node.long_name}
            </button>
          {/each}
        </div>
      </div>
    {/if}

    {#if triggerStatus}
      <div class="trigger-status text-mono">{triggerStatus}</div>
    {/if}

    <TracerouteGraph />
  </section>
</div>

<style>
  .page {
    display: flex;
    flex-direction: column;
    gap: var(--space-5);
  }

  .title {
    color: var(--on-surface);
  }

  .card {
    background: var(--surface-container);
    padding: var(--space-5);
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
  }

  .section-title {
    color: var(--on-surface-variant);
  }

  .traceroute-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }

  .traceroute-actions {
    display: flex;
    gap: var(--space-2);
  }

  .node-picker {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    padding: var(--space-3);
    background: var(--surface-container-high);
  }

  .node-picker .text-label-sm {
    color: var(--on-surface-variant);
  }

  .node-picker-grid {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-1);
  }

  .node-pick-btn {
    background: var(--surface-container-highest);
    border: none;
    color: var(--on-surface);
    padding: var(--space-1) var(--space-3);
    cursor: pointer;
    transition: background 0.15s;
  }

  .node-pick-btn:hover {
    background: var(--primary-container);
    color: var(--on-primary-container);
  }

  .trigger-status {
    color: var(--primary-container);
    font-size: 12px;
    padding: var(--space-2) var(--space-3);
    background: var(--surface-container-high);
  }
</style>
