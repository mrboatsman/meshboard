<script lang="ts">
  import { getMesh } from '$lib/stores/context';
  import SignalChart from '$lib/components/dashboard/SignalChart.svelte';
  import NodeGauge from '$lib/components/dashboard/NodeGauge.svelte';
  import MetricCard from '$lib/components/dashboard/MetricCard.svelte';
  import TrafficTable from '$lib/components/dashboard/TrafficTable.svelte';
  import NodeCalendar from '$lib/components/dashboard/NodeCalendar.svelte';
  import Button from '$lib/components/shared/Button.svelte';
  import { onMount, onDestroy } from 'svelte';

  const mesh = getMesh();

  let packetActivity = $state<{ last_seen: string | null; packets_last_hour: number }>(
    { last_seen: null, packets_last_hour: 0 },
  );

  type NetFilter = 'all' | 'mesh' | 'mqtt';
  let netFilter = $state<NetFilter>('all');
  let onlineCounts = $state<{ all: number; mesh: number; mqtt: number }>(
    { all: 0, mesh: 0, mqtt: 0 },
  );

  async function loadPacketActivity() {
    try {
      const res = await fetch('/api/packets/activity');
      if (!res.ok) return;
      const { data } = await res.json();
      packetActivity = data;
    } catch {
      /* ignore */
    }
  }

  async function loadOnlineCounts() {
    try {
      const res = await fetch('/api/nodes/online?window_secs=1800');
      if (!res.ok) return;
      const { data } = await res.json();
      onlineCounts = data;
    } catch {
      /* ignore */
    }
  }

  let activityPoll: ReturnType<typeof setInterval> | null = null;
  onMount(() => {
    loadPacketActivity();
    loadOnlineCounts();
    activityPoll = setInterval(() => {
      loadPacketActivity();
      loadOnlineCounts();
    }, 30_000);
  });
  onDestroy(() => {
    if (activityPoll !== null) clearInterval(activityPoll);
  });

  let timeRange = $state<'1H' | '24H' | '7D'>('24H');
  let showCalendar = $state(false);

  const onlineCount = $derived(onlineCounts[netFilter]);

  // Derive metrics from real telemetry data
  const latestChannelUtil = $derived.by(() => {
    for (const [, points] of mesh.telemetry) {
      const cu = points.filter(p => p.kind === 'channel_utilization');
      if (cu.length > 0) return cu[cu.length - 1].value;
    }
    return 0;
  });

  const latestBattery = $derived.by(() => {
    for (const [, points] of mesh.telemetry) {
      const bat = points.filter(p => p.kind === 'battery_level');
      if (bat.length > 0) return bat[bat.length - 1].value;
    }
    return 0;
  });

  const latestAirUtil = $derived.by(() => {
    for (const [, points] of mesh.telemetry) {
      const au = points.filter(p => p.kind === 'air_util_tx');
      if (au.length > 0) return au[au.length - 1].value;
    }
    return 0;
  });

  // Latest SNR/RSSI from any recent message or node
  const latestSignal = $derived.by(() => {
    const nodes = [...mesh.nodes.values()];
    let bestSnr = 0;
    let bestRssi = 0;
    for (const n of nodes) {
      if (n.snr != null && n.snr !== 0) bestSnr = n.snr;
      if (n.rssi != null && n.rssi !== 0) bestRssi = n.rssi;
    }
    return { snr: bestSnr, rssi: bestRssi };
  });
</script>

<div class="dashboard">
  <header class="dashboard-header">
    <div class="header-left">
      <h1 class="text-headline-lg">OPERATIONAL_OVERVIEW</h1>
      <p class="header-subtitle text-label-sm">
        NODES: {mesh.nodeCount} | MESSAGES: {mesh.messages.length} | TRAFFIC: {mesh.recentTraffic.length}
      </p>
    </div>
    <div class="header-right">
      <Button
        variant="secondary"
        onclick={() => (timeRange = timeRange === '24H' ? '1H' : timeRange === '1H' ? '7D' : '24H')}
      >
        TIME: {timeRange}
      </Button>
    </div>
  </header>

  <div class="main-grid">
    <div class="chart-section">
      <SignalChart
        currentRssi={latestSignal.rssi}
        currentSnr={latestSignal.snr}
        {timeRange}
      />
    </div>
    <div class="gauge-section">
      <div class="net-filter">
        <button
          class="filter-btn text-label-sm"
          class:active={netFilter === 'all'}
          onclick={() => (netFilter = 'all')}
        >ALL</button>
        <button
          class="filter-btn text-label-sm mesh"
          class:active={netFilter === 'mesh'}
          onclick={() => (netFilter = 'mesh')}
        >MESH</button>
        <button
          class="filter-btn text-label-sm mqtt"
          class:active={netFilter === 'mqtt'}
          onclick={() => (netFilter = 'mqtt')}
        >MQTT</button>
      </div>
      <NodeGauge
        count={onlineCount}
        capacity={Math.max(onlineCounts.all, mesh.nodeCount, 50)}
        onclick={() => showCalendar = !showCalendar}
        lastSeen={packetActivity.last_seen}
        packetsLastHour={packetActivity.packets_last_hour}
      />
    </div>
  </div>

  {#if showCalendar}
    <NodeCalendar filter={netFilter} />
  {/if}

  <div class="metrics-row">
    <MetricCard value={Math.round(latestBattery)} label="BATTERY LEVEL" />
    <MetricCard value={Math.round(latestChannelUtil)} label="CHANNEL UTIL" />
    <MetricCard value={Math.round(latestAirUtil)} label="AIR UTIL TX" />
    <MetricCard value={mesh.messages.length > 0 ? 100 : 0} label="MSG RECEIVED" />
  </div>

  <div class="traffic-section">
    <TrafficTable entries={mesh.recentTraffic} />
  </div>
</div>

<style>
  .dashboard {
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
  }

  .dashboard-header {
    display: flex;
    justify-content: space-between;
    align-items: flex-start;
    gap: var(--space-4);
  }

  .header-left {
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
  }

  .header-left h1 {
    color: var(--on-surface);
    margin: 0;
  }

  .header-subtitle {
    color: var(--on-surface-variant);
  }

  .header-right {
    flex-shrink: 0;
  }

  .main-grid {
    display: grid;
    grid-template-columns: 1fr 240px;
    gap: var(--space-4);
  }

  .chart-section {
    min-width: 0;
  }

  .gauge-section {
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
  }

  .net-filter {
    display: flex;
    gap: 2px;
  }

  .filter-btn {
    flex: 1;
    padding: var(--space-1) var(--space-2);
    background: var(--surface-container);
    color: var(--on-surface-variant);
    border: none;
    cursor: pointer;
    font-size: 10px;
    letter-spacing: 0.5px;
    transition: background 0.15s, color 0.15s;
  }

  .filter-btn:hover {
    background: var(--surface-bright);
  }

  .filter-btn.active {
    background: var(--primary-container);
    color: var(--on-primary-container);
  }

  .filter-btn.mqtt.active {
    background: #a78bfa;
    color: #1a1a2e;
  }

  .metrics-row {
    display: grid;
    grid-template-columns: repeat(4, 1fr);
    gap: var(--space-4);
  }

  .traffic-section {
    min-width: 0;
  }

  @media (max-width: 900px) {
    .main-grid {
      grid-template-columns: 1fr;
    }

    .metrics-row {
      grid-template-columns: repeat(2, 1fr);
    }
  }
</style>
