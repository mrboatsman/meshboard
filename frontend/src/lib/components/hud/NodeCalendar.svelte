<script lang="ts">
  import { onMount } from 'svelte';

  type Filter = 'all' | 'mesh' | 'mqtt';

  interface Props {
    filter?: Filter;
  }

  let { filter = 'all' }: Props = $props();

  interface DailyCount {
    date: string;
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

  const countMap = $derived(new Map(data.map((d) => [d.date, d[filter]])));
  const maxCount = $derived(Math.max(1, ...data.map((d) => d[filter])));

  const CELL_SIZE = 12;
  const CELL_GAP = 2;
  const CELL_TOTAL = CELL_SIZE + CELL_GAP;
  const MONTHS = ['JAN', 'FEB', 'MAR', 'APR', 'MAY', 'JUN', 'JUL', 'AUG', 'SEP', 'OCT', 'NOV', 'DEC'];
  const DAYS = ['', 'MON', '', 'WED', '', 'FRI', ''];

  interface CellData {
    date: string;
    count: number;
    x: number;
    y: number;
    weekday: number;
  }

  // Build a GH-style heatmap: 7 rows × ~53 weeks, covering the last 365 days.
  const calendarData = $derived.by(() => {
    const cells: CellData[] = [];
    const today = new Date();
    const start = new Date(today);
    start.setDate(start.getDate() - 364);

    const gridStart = new Date(start);
    gridStart.setDate(gridStart.getDate() - gridStart.getDay());

    const end = new Date(today);
    let week = 0;
    const d = new Date(gridStart);

    while (d <= end) {
      const weekday = d.getDay();
      const dateStr = d.toISOString().slice(0, 10);
      const count = countMap.get(dateStr) ?? 0;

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
      ? Math.ceil(calendarData[calendarData.length - 1].x / CELL_TOTAL) + 1
      : 53,
  );

  const svgWidth = $derived(totalWeeks * CELL_TOTAL + 30);
  const svgHeight = 7 * CELL_TOTAL + 22;

  // Four-step HUD green ramp from the offline panel color up to accent.
  function cellColor(count: number): string {
    if (count === 0) return 'var(--panel-hi)';
    const intensity = Math.min(count / maxCount, 1);
    if (intensity < 0.25) return '#0e3524';
    if (intensity < 0.5) return '#1f6b48';
    if (intensity < 0.75) return '#2fa971';
    return 'var(--accent)';
  }

  let hoveredCell = $state<CellData | null>(null);

  let scrollEl: HTMLDivElement | undefined = $state();

  // Scroll to the far right once the SVG has rendered so the latest week is in view.
  // Re-pin on resize (e.g. desktop ↔ mobile) until the user scrolls manually.
  let userScrolled = $state(false);
  $effect(() => {
    svgWidth;
    if (loading) return;
    if (!scrollEl) return;
    const pin = () => {
      if (!scrollEl || userScrolled) return;
      scrollEl.scrollLeft = scrollEl.scrollWidth;
    };
    requestAnimationFrame(pin);
    const ro = new ResizeObserver(() => requestAnimationFrame(pin));
    ro.observe(scrollEl);
    const onScroll = () => {
      if (!scrollEl) return;
      const atRight = scrollEl.scrollWidth - scrollEl.scrollLeft - scrollEl.clientWidth < 4;
      userScrolled = !atRight;
    };
    scrollEl.addEventListener('scroll', onScroll, { passive: true });
    return () => {
      ro.disconnect();
      scrollEl?.removeEventListener('scroll', onScroll);
    };
  });
</script>

<div class="wrap">
  {#if hoveredCell}
    <div class="hover-badge" aria-live="polite">
      {hoveredCell.date} · {hoveredCell.count} node{hoveredCell.count !== 1 ? 's' : ''}
    </div>
  {/if}

  {#if loading}
    <div class="empty">// LOADING CALENDAR...</div>
  {:else if data.length === 0}
    <div class="empty">// NO HISTORICAL DATA YET</div>
  {:else}
    <div class="scroll" bind:this={scrollEl}>
      <svg width={svgWidth} height={svgHeight}>
        <g transform="translate(30, 10)">
          {#each monthLabels as label (label.x)}
            <text x={label.x} y={0} class="month-label">{label.text}</text>
          {/each}
        </g>

        <g transform="translate(0, 22)">
          {#each DAYS as day, i (i)}
            {#if day}
              <text x={24} y={i * CELL_TOTAL + CELL_SIZE - 2} class="day-label">{day}</text>
            {/if}
          {/each}
        </g>

        <g transform="translate(30, 22)">
          {#each calendarData as cell (cell.date)}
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
              onmouseenter={() => (hoveredCell = cell)}
              onmouseleave={() => (hoveredCell = null)}
            >
              <title>{cell.date}: {cell.count} nodes</title>
            </rect>
          {/each}
        </g>
      </svg>
    </div>

    <div class="legend">
      <span class="lcap">LESS</span>
      <span class="sw" style:background="var(--panel-hi)"></span>
      <span class="sw" style:background="#0e3524"></span>
      <span class="sw" style:background="#1f6b48"></span>
      <span class="sw" style:background="#2fa971"></span>
      <span class="sw" style:background="var(--accent)"></span>
      <span class="lcap">MORE</span>
    </div>
  {/if}
</div>

<style>
  .wrap {
    position: relative;
    display: flex;
    flex-direction: column;
    gap: 6px;
    min-height: 0;
    flex: 1;
  }

  .hover-badge {
    position: absolute;
    top: -2px;
    right: 0;
    font-family: var(--font-mono);
    font-size: 10px;
    letter-spacing: 1px;
    color: var(--accent);
    background: var(--panel);
    padding: 0 4px;
    pointer-events: none;
    z-index: 2;
  }

  .empty {
    font-family: var(--font-mono);
    font-size: 11px;
    color: var(--text-mute);
    padding: 10px 0;
  }

  .scroll {
    overflow-x: auto;
    flex: 1;
    min-height: 0;
  }
  svg { display: block; }

  .month-label {
    font-family: var(--font-mono);
    font-size: 9px;
    fill: var(--text-mute);
    letter-spacing: 1px;
  }
  .day-label {
    font-family: var(--font-mono);
    font-size: 8px;
    fill: var(--text-mute);
    text-anchor: end;
    letter-spacing: 1px;
  }
  .cell {
    transition: stroke-width 0.1s;
  }
  .cell:hover {
    stroke: var(--text);
    stroke-width: 1;
  }

  .legend {
    display: flex;
    align-items: center;
    gap: 3px;
    justify-content: flex-end;
    font-family: var(--font-mono);
  }
  .lcap {
    font-size: 8px;
    color: var(--text-mute);
    letter-spacing: 1.5px;
    padding: 0 4px;
  }
  .sw {
    width: 10px;
    height: 10px;
    display: inline-block;
  }
</style>
