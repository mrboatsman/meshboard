<script lang="ts">
  import { onMount } from 'svelte';
  import { getMesh } from '$lib/stores/context';

  interface ActivityEvent {
    time: string;
    via_mqtt: boolean;
  }

  interface NodeActivity {
    node_num: number;
    events: ActivityEvent[];
  }

  const mesh = getMesh();

  let activity = $state<NodeActivity[]>([]);
  let loading = $state(false);
  let hiddenNodes = $state<Set<number>>(new Set());
  let mqttFilter = $state<'all' | 'mesh' | 'mqtt'>('all');

  // Zoom/pan state
  let viewStart = $state<number>(Date.now() - 24 * 60 * 60 * 1000); // 24h ago
  let viewEnd = $state<number>(Date.now());

  // Canvas ref
  let canvasEl: HTMLCanvasElement | undefined = $state();
  let containerEl: HTMLDivElement | undefined = $state();

  // Preset time ranges
  function setRange(hours: number) {
    viewEnd = Date.now();
    viewStart = viewEnd - hours * 60 * 60 * 1000;
  }

  // Fetch activity data
  async function loadActivity() {
    loading = true;
    try {
      const res = await fetch('/api/nodes/activity');
      if (res.ok) {
        const { data } = await res.json();
        activity = data;
      }
    } catch (e) {
      console.error('Failed to load activity:', e);
    } finally {
      loading = false;
    }
  }

  onMount(() => {
    loadActivity();
    // Refresh every 30 seconds
    const interval = setInterval(loadActivity, 30_000);
    return () => clearInterval(interval);
  });

  function getNodeName(nodeNum: number): string {
    return mesh.nodes.get(nodeNum)?.long_name ?? `!${nodeNum.toString(16).padStart(8, '0')}`;
  }

  // Filter events based on mqtt filter
  function filterEvents(events: ActivityEvent[]): ActivityEvent[] {
    if (mqttFilter === 'all') return events;
    if (mqttFilter === 'mqtt') return events.filter(e => e.via_mqtt);
    return events.filter(e => !e.via_mqtt); // 'mesh'
  }

  // Visible (non-hidden) nodes sorted by most recent activity
  const visibleNodes = $derived.by(() => {
    return activity
      .filter(a => !hiddenNodes.has(a.node_num))
      .map(a => ({ ...a, events: filterEvents(a.events) }))
      .filter(a => a.events.length > 0)
      .sort((a, b) => {
        const lastA = a.events.length > 0 ? a.events[a.events.length - 1].time : '';
        const lastB = b.events.length > 0 ? b.events[b.events.length - 1].time : '';
        return lastB.localeCompare(lastA);
      });
  });

  function toggleNode(nodeNum: number) {
    const next = new Set(hiddenNodes);
    if (next.has(nodeNum)) next.delete(nodeNum);
    else next.add(nodeNum);
    hiddenNodes = next;
  }

  function showAll() {
    hiddenNodes = new Set();
  }

  // Draw the timeline
  const ROW_HEIGHT = 24;
  const LABEL_WIDTH = 180;
  const DOT_RADIUS = 3;

  $effect(() => {
    if (!canvasEl || !containerEl) return;
    const nodes = visibleNodes;
    // Reference viewStart/viewEnd so effect re-runs on change
    const vStart = viewStart;
    const vEnd = viewEnd;

    const dpr = window.devicePixelRatio || 1;
    const containerWidth = containerEl.clientWidth;
    const chartWidth = containerWidth;
    const chartHeight = Math.max(nodes.length * ROW_HEIGHT + 40, 100);

    canvasEl.width = chartWidth * dpr;
    canvasEl.height = chartHeight * dpr;
    canvasEl.style.width = `${chartWidth}px`;
    canvasEl.style.height = `${chartHeight}px`;

    const ctx = canvasEl.getContext('2d');
    if (!ctx) return;
    ctx.scale(dpr, dpr);
    ctx.clearRect(0, 0, chartWidth, chartHeight);

    const timeWidth = chartWidth - LABEL_WIDTH;
    const timeRange = vEnd - vStart;

    function timeToX(ts: number): number {
      return LABEL_WIDTH + ((ts - vStart) / timeRange) * timeWidth;
    }

    // Colors for nodes (cycle through)
    const colors = [
      '#00ff41', '#00d2fd', '#ffb800', '#ff6b6b', '#a78bfa',
      '#34d399', '#f472b6', '#38bdf8', '#fb923c', '#22d3ee',
      '#ffd792', '#84967e',
    ];

    // Draw time axis
    ctx.strokeStyle = 'rgba(132, 150, 126, 0.2)';
    ctx.lineWidth = 1;

    // Calculate nice tick intervals
    const hourMs = 60 * 60 * 1000;
    const minMs = 60 * 1000;
    let tickInterval: number;
    if (timeRange <= 2 * hourMs) tickInterval = 10 * minMs;
    else if (timeRange <= 6 * hourMs) tickInterval = 30 * minMs;
    else if (timeRange <= 24 * hourMs) tickInterval = hourMs;
    else if (timeRange <= 72 * hourMs) tickInterval = 3 * hourMs;
    else tickInterval = 6 * hourMs;

    const firstTick = Math.ceil(vStart / tickInterval) * tickInterval;
    ctx.fillStyle = '#84967e';
    ctx.font = '10px Inter, sans-serif';
    ctx.textAlign = 'center';

    for (let t = firstTick; t <= vEnd; t += tickInterval) {
      const x = timeToX(t);
      if (x < LABEL_WIDTH) continue;

      ctx.beginPath();
      ctx.moveTo(x, 0);
      ctx.lineTo(x, chartHeight - 20);
      ctx.stroke();

      const d = new Date(t);
      const label = d.toLocaleTimeString('en-US', { hour12: false, hour: '2-digit', minute: '2-digit' });
      ctx.fillText(label, x, chartHeight - 5);
    }

    // Draw rows
    for (let i = 0; i < nodes.length; i++) {
      const node = nodes[i];
      const y = i * ROW_HEIGHT + ROW_HEIGHT / 2;
      const color = colors[i % colors.length];

      // Node label
      ctx.fillStyle = '#dfe2eb';
      ctx.font = '11px Inter, sans-serif';
      ctx.textAlign = 'right';
      const name = getNodeName(node.node_num);
      const truncName = name.length > 22 ? name.slice(0, 20) + '..' : name;
      ctx.fillText(truncName, LABEL_WIDTH - 8, y + 4);

      // Row separator
      ctx.strokeStyle = 'rgba(132, 150, 126, 0.08)';
      ctx.beginPath();
      ctx.moveTo(LABEL_WIDTH, (i + 1) * ROW_HEIGHT);
      ctx.lineTo(chartWidth, (i + 1) * ROW_HEIGHT);
      ctx.stroke();

      // Activity dots + connecting lines
      // Connect dots that are within 20 minutes of each other
      const GAP_THRESHOLD = 20 * 60 * 1000;
      const MQTT_COLOR = '#a78bfa'; // purple for MQTT
      ctx.lineWidth = 2;

      let prevTs = -Infinity;
      let prevX = 0;

      for (const evt of node.events) {
        const ts = new Date(evt.time).getTime();
        if (ts < vStart || ts > vEnd) continue;
        const x = timeToX(ts);
        const dotColor = evt.via_mqtt ? MQTT_COLOR : color;

        // Draw connecting line if within threshold
        if (ts - prevTs <= GAP_THRESHOLD && prevTs > -Infinity) {
          ctx.globalAlpha = 0.3;
          ctx.strokeStyle = dotColor;
          ctx.beginPath();
          ctx.moveTo(prevX, y);
          ctx.lineTo(x, y);
          ctx.stroke();
          ctx.globalAlpha = 1.0;
        }

        // Draw dot — mesh dots are circles, MQTT dots are diamonds
        ctx.fillStyle = dotColor;
        if (evt.via_mqtt) {
          ctx.save();
          ctx.translate(x, y);
          ctx.rotate(Math.PI / 4);
          ctx.fillRect(-DOT_RADIUS, -DOT_RADIUS, DOT_RADIUS * 2, DOT_RADIUS * 2);
          ctx.restore();
        } else {
          ctx.beginPath();
          ctx.arc(x, y, DOT_RADIUS, 0, Math.PI * 2);
          ctx.fill();
        }

        prevTs = ts;
        prevX = x;
      }
    }
  });

  // Horizontal scroll/swipe zooms the time axis, vertical scroll passes through for page scroll
  function handleWheel(e: WheelEvent) {
    // Only act on horizontal scroll (deltaX)
    if (Math.abs(e.deltaX) <= Math.abs(e.deltaY)) return;

    e.preventDefault();
    const rect = canvasEl?.getBoundingClientRect();
    if (!rect || !canvasEl) return;

    const mouseX = e.clientX - rect.left;
    const timeWidth = rect.width - LABEL_WIDTH;
    if (mouseX < LABEL_WIDTH) return;

    const fraction = (mouseX - LABEL_WIDTH) / timeWidth;
    const range = viewEnd - viewStart;
    const zoomFactor = e.deltaX > 0 ? 1.1 : 0.9; // swipe right = zoom out, left = zoom in
    const newRange = Math.max(range * zoomFactor, 5 * 60 * 1000); // min 5 minutes
    const pivot = viewStart + fraction * range;

    viewStart = pivot - fraction * newRange;
    viewEnd = pivot + (1 - fraction) * newRange;
  }

  // Mouse drag to pan
  let dragging = $state(false);
  let dragStartX = 0;
  let dragStartViewStart = 0;
  let dragStartViewEnd = 0;

  function handleMouseDown(e: MouseEvent) {
    const rect = canvasEl?.getBoundingClientRect();
    if (!rect) return;
    if (e.clientX - rect.left < LABEL_WIDTH) return;

    dragging = true;
    dragStartX = e.clientX;
    dragStartViewStart = viewStart;
    dragStartViewEnd = viewEnd;
  }

  function handleMouseMove(e: MouseEvent) {
    if (!dragging || !canvasEl) return;
    const rect = canvasEl.getBoundingClientRect();
    const timeWidth = rect.width - LABEL_WIDTH;
    const dx = e.clientX - dragStartX;
    const range = dragStartViewEnd - dragStartViewStart;
    const shift = -(dx / timeWidth) * range;
    viewStart = dragStartViewStart + shift;
    viewEnd = dragStartViewEnd + shift;
  }

  function handleMouseUp() {
    dragging = false;
  }
</script>

<svelte:window onmousemove={handleMouseMove} onmouseup={handleMouseUp} />

<div class="timeline-container">
  <div class="timeline-header">
    <span class="text-label-lg">NODE ACTIVITY TIMELINE</span>
    <div class="toolbar">
      <div class="filter-group">
        <button class="filter-btn text-label-sm" class:active={mqttFilter === 'all'} onclick={() => mqttFilter = 'all'}>ALL</button>
        <button class="filter-btn text-label-sm mesh" class:active={mqttFilter === 'mesh'} onclick={() => mqttFilter = 'mesh'}>MESH</button>
        <button class="filter-btn text-label-sm mqtt" class:active={mqttFilter === 'mqtt'} onclick={() => mqttFilter = 'mqtt'}>MQTT</button>
      </div>
      <div class="range-buttons">
        <button class="range-btn text-label-sm" onclick={() => setRange(1)}>1H</button>
        <button class="range-btn text-label-sm" onclick={() => setRange(6)}>6H</button>
        <button class="range-btn text-label-sm" onclick={() => setRange(12)}>12H</button>
        <button class="range-btn text-label-sm" onclick={() => setRange(24)}>24H</button>
        <button class="range-btn text-label-sm" onclick={() => setRange(72)}>3D</button>
        <button class="range-btn text-label-sm" onclick={() => setRange(168)}>7D</button>
        <button class="range-btn text-label-sm refresh" onclick={loadActivity}>REFRESH</button>
      </div>
    </div>
  </div>

  {#if loading && activity.length === 0}
    <p class="text-mono loading">// LOADING ACTIVITY DATA...</p>
  {:else}
    <div class="chart-area" bind:this={containerEl}>
      <canvas
        bind:this={canvasEl}
        onwheel={handleWheel}
        onmousedown={handleMouseDown}
        class:dragging
      ></canvas>
    </div>

    <div class="legend">
      <div class="legend-header">
        <span class="text-label-sm">NODES ({activity.length})</span>
        <div class="legend-actions">
          <button class="text-action text-label-sm" onclick={showAll}>SHOW ALL</button>
        </div>
      </div>
      <div class="legend-items">
        {#each activity as node, i}
          {@const color = ['#00ff41','#00d2fd','#ffb800','#ff6b6b','#34d399','#f472b6','#38bdf8','#fb923c','#22d3ee','#ffd792','#84967e','#00e639'][i % 12]}
          {@const meshCount = node.events.filter(e => !e.via_mqtt).length}
          {@const mqttCount = node.events.filter(e => e.via_mqtt).length}
          <button
            class="legend-item"
            class:hidden={hiddenNodes.has(node.node_num)}
            onclick={() => toggleNode(node.node_num)}
          >
            <span class="legend-dot" style:background={hiddenNodes.has(node.node_num) ? 'var(--surface-bright)' : color}></span>
            <a
              class="legend-name text-body-sm node-inline-link"
              href="/nodes/{node.node_num}"
              onclick={(e) => e.stopPropagation()}
            >{getNodeName(node.node_num)}</a>
            <span class="legend-count text-mono">{meshCount}</span>
            {#if mqttCount > 0}
              <span class="legend-mqtt text-mono" title="via MQTT">{mqttCount}m</span>
            {/if}
          </button>
        {/each}
      </div>
    </div>
  {/if}

  <p class="hint text-body-sm">Scroll to zoom, drag to pan. Click nodes to show/hide. Circles = mesh, diamonds = MQTT.</p>
</div>

<style>
  .timeline-container {
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
  }

  .timeline-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    flex-wrap: wrap;
    gap: var(--space-3);
  }

  .timeline-header .text-label-lg {
    color: var(--on-surface-variant);
  }

  .toolbar {
    display: flex;
    gap: var(--space-4);
    align-items: center;
  }

  .filter-group {
    display: flex;
    gap: 0;
  }

  .filter-btn {
    background: var(--surface-container-highest);
    color: var(--on-surface-variant);
    border: none;
    padding: var(--space-1) var(--space-3);
    cursor: pointer;
    transition: background 0.15s, color 0.15s;
  }

  .filter-btn:hover { background: var(--surface-bright); }
  .filter-btn.active { background: var(--primary-container); color: var(--on-primary-container); }
  .filter-btn.mqtt.active { background: #a78bfa; color: #1a1a2e; }
  .filter-btn.mesh.active { background: var(--primary-container); color: var(--on-primary-container); }

  .range-buttons {
    display: flex;
    gap: var(--space-1);
  }

  .range-btn {
    background: var(--surface-container-highest);
    color: var(--on-surface-variant);
    border: none;
    padding: var(--space-1) var(--space-3);
    cursor: pointer;
    transition: background 0.15s;
  }

  .range-btn:hover {
    background: var(--surface-bright);
    color: var(--on-surface);
  }

  .range-btn.refresh {
    color: var(--primary-fixed-dim);
  }

  .chart-area {
    background: var(--surface-container);
    overflow: hidden;
  }

  canvas {
    display: block;
    cursor: crosshair;
  }

  canvas.dragging {
    cursor: grabbing;
  }

  .loading {
    color: var(--primary-container);
    opacity: 0.7;
    padding: var(--space-8);
    text-align: center;
  }

  .legend {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
  }

  .legend-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }

  .legend-header .text-label-sm {
    color: var(--on-surface-variant);
  }

  .text-action {
    background: none;
    border: none;
    color: var(--primary-fixed-dim);
    cursor: pointer;
    padding: var(--space-1) var(--space-2);
  }

  .text-action:hover {
    color: var(--primary-container);
  }

  .legend-items {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-1);
  }

  .legend-item {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    background: var(--surface-container-highest);
    border: none;
    padding: 3px var(--space-3) 3px var(--space-2);
    cursor: pointer;
    transition: opacity 0.15s;
  }

  .legend-item.hidden {
    opacity: 0.35;
  }

  .legend-item:hover {
    background: var(--surface-bright);
  }

  .legend-dot {
    width: 8px;
    height: 8px;
    flex-shrink: 0;
  }

  .legend-name {
    color: var(--on-surface);
    white-space: nowrap;
  }

  .legend-count {
    color: var(--on-surface-variant);
    font-size: 11px;
    opacity: 0.6;
  }

  .legend-mqtt {
    color: #a78bfa;
    font-size: 10px;
    opacity: 0.8;
  }

  .legend-actions {
    display: flex;
    gap: var(--space-3);
  }

  .hint {
    color: var(--on-surface-variant);
    opacity: 0.5;
  }
  .node-inline-link {
    color: inherit;
    text-decoration: none;
    border-bottom: 1px dotted transparent;
    transition: color 0.15s, border-color 0.15s;
  }
  .node-inline-link:hover {
    color: var(--primary-fixed-dim);
    border-bottom-color: currentColor;
  }
</style>
