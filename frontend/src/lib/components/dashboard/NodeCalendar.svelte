<script lang="ts">
  import { onMount } from 'svelte';

  type Filter = 'all' | 'mesh' | 'mqtt';

  interface Props {
    filter?: Filter;
  }

  let { filter = 'all' }: Props = $props();

  interface DailyCount {
    date: string; // "YYYY-MM-DD"
    all: number;
    mesh: number;
    mqtt: number;
  }

  let data = $state<DailyCount[]>([]);
  let loading = $state(true);

  onMount(async () => {
    try {
      const res = await fetch('/api/nodes/calendar');
      if (res.ok) {
        const json = await res.json();
        data = json.data ?? [];
      }
    } catch (e) {
      console.error('Failed to load calendar data:', e);
    } finally {
      loading = false;
    }
  });

  // Build a map of date -> count for the active filter
  const countMap = $derived(new Map(data.map(d => [d.date, d[filter]])));
  const maxCount = $derived(Math.max(1, ...data.map(d => d[filter])));

  // Generate calendar grid: last 365 days
  const CELL_SIZE = 13;
  const CELL_GAP = 3;
  const CELL_TOTAL = CELL_SIZE + CELL_GAP;

  // Month labels
  const MONTHS = ['JAN', 'FEB', 'MAR', 'APR', 'MAY', 'JUN', 'JUL', 'AUG', 'SEP', 'OCT', 'NOV', 'DEC'];
  const DAYS = ['', 'MON', '', 'WED', '', 'FRI', ''];

  interface CellData {
    date: string;
    count: number;
    x: number;
    y: number;
    weekday: number;
  }

  const calendarData = $derived.by(() => {
    const cells: CellData[] = [];
    const today = new Date();
    const start = new Date(today);
    start.setDate(start.getDate() - 364); // Go back ~1 year

    // Find the Sunday that starts the grid
    const gridStart = new Date(start);
    gridStart.setDate(gridStart.getDate() - gridStart.getDay());

    const end = new Date(today);
    let week = 0;
    const d = new Date(gridStart);

    while (d <= end) {
      const weekday = d.getDay();
      const dateStr = d.toISOString().slice(0, 10);
      const count = countMap.get(dateStr) ?? 0;

      // Only include dates from `start` onward (skip leading padding)
      if (d >= start) {
        cells.push({
          date: dateStr,
          count,
          x: week * CELL_TOTAL,
          y: weekday * CELL_TOTAL,
          weekday,
        });
      }

      d.setDate(d.getDate() + 1);
      if (d.getDay() === 0) week++;
    }

    return cells;
  });

  // Month label positions
  const monthLabels = $derived.by(() => {
    const labels: Array<{ text: string; x: number }> = [];
    let lastMonth = -1;
    for (const cell of calendarData) {
      const month = parseInt(cell.date.slice(5, 7)) - 1;
      if (month !== lastMonth && cell.weekday === 0) {
        labels.push({ text: MONTHS[month], x: cell.x });
        lastMonth = month;
      }
    }
    return labels;
  });

  const totalWeeks = $derived(
    calendarData.length > 0
      ? Math.ceil((calendarData[calendarData.length - 1].x) / CELL_TOTAL) + 1
      : 53
  );

  const svgWidth = $derived(totalWeeks * CELL_TOTAL + 30); // +30 for day labels
  const svgHeight = 7 * CELL_TOTAL + 24; // +24 for month labels

  function cellColor(count: number): string {
    if (count === 0) return 'var(--surface-container-lowest)';
    const intensity = Math.min(count / maxCount, 1);
    // Green scale matching the design system
    if (intensity < 0.25) return '#003907';
    if (intensity < 0.5) return '#005510';
    if (intensity < 0.75) return '#007117';
    return '#00ff41';
  }

  let hoveredCell = $state<CellData | null>(null);
</script>

<div class="calendar-container">
  <div class="calendar-header">
    <span class="text-label-lg">NODES SEEN PER DAY</span>
    {#if hoveredCell}
      <span class="hover-info text-mono">
        {hoveredCell.date}: {hoveredCell.count} node{hoveredCell.count !== 1 ? 's' : ''}
      </span>
    {/if}
  </div>

  {#if loading}
    <p class="text-mono loading">// LOADING CALENDAR DATA...</p>
  {:else if data.length === 0}
    <p class="text-mono empty">// NO HISTORICAL DATA YET</p>
  {:else}
    <div class="calendar-scroll">
      <svg width={svgWidth} height={svgHeight} class="calendar-svg">
        <!-- Month labels -->
        <g transform="translate(30, 12)">
          {#each monthLabels as label}
            <text
              x={label.x}
              y={0}
              class="month-label"
            >{label.text}</text>
          {/each}
        </g>

        <!-- Day labels -->
        <g transform="translate(0, 24)">
          {#each DAYS as day, i}
            {#if day}
              <text
                x={24}
                y={i * CELL_TOTAL + CELL_SIZE - 2}
                class="day-label"
              >{day}</text>
            {/if}
          {/each}
        </g>

        <!-- Cells -->
        <g transform="translate(30, 24)">
          {#each calendarData as cell}
            <!-- svelte-ignore a11y_no_static_element_interactions -->
            <rect
              x={cell.x}
              y={cell.y}
              width={CELL_SIZE}
              height={CELL_SIZE}
              fill={cellColor(cell.count)}
              class="cell"
              role="img"
              aria-label="{cell.date}: {cell.count} nodes"
              onmouseenter={() => hoveredCell = cell}
              onmouseleave={() => hoveredCell = null}
            >
              <title>{cell.date}: {cell.count} nodes</title>
            </rect>
          {/each}
        </g>
      </svg>
    </div>

    <!-- Legend -->
    <div class="legend-row">
      <span class="text-label-sm">LESS</span>
      <div class="legend-cells">
        <div class="legend-cell" style:background="var(--surface-container-lowest)"></div>
        <div class="legend-cell" style:background="#003907"></div>
        <div class="legend-cell" style:background="#005510"></div>
        <div class="legend-cell" style:background="#007117"></div>
        <div class="legend-cell" style:background="#00ff41"></div>
      </div>
      <span class="text-label-sm">MORE</span>
    </div>
  {/if}
</div>

<style>
  .calendar-container {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
    background: var(--surface-container-highest);
    padding: var(--space-5);
  }

  .calendar-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }

  .calendar-header .text-label-lg {
    color: var(--on-surface-variant);
  }

  .hover-info {
    color: var(--primary-container);
    font-size: 12px;
  }

  .loading, .empty {
    color: var(--primary-container);
    opacity: 0.5;
    padding: var(--space-4);
    text-align: center;
  }

  .calendar-scroll {
    overflow-x: auto;
    padding-bottom: var(--space-2);
  }

  .calendar-svg {
    display: block;
  }

  .month-label {
    font-family: var(--font-headline);
    font-size: 10px;
    fill: var(--on-surface-variant);
    letter-spacing: 0.5px;
  }

  .day-label {
    font-family: var(--font-headline);
    font-size: 9px;
    fill: var(--on-surface-variant);
    text-anchor: end;
    letter-spacing: 0.5px;
  }

  .cell {
    transition: opacity 0.1s;
  }

  .cell:hover {
    opacity: 0.8;
    stroke: var(--on-surface);
    stroke-width: 1;
  }

  .legend-row {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    justify-content: flex-end;
  }

  .legend-row .text-label-sm {
    color: var(--on-surface-variant);
    opacity: 0.6;
  }

  .legend-cells {
    display: flex;
    gap: 2px;
  }

  .legend-cell {
    width: 13px;
    height: 13px;
  }
</style>
