<script lang="ts">
  import { getMap, getMesh } from '$lib/stores/context';
  import { formatNodeId } from '$lib/utils/format';

  const mapState = getMap();
  const mesh = getMesh();

  interface Props {
    onSelectNode?: (nodeNum: number) => void;
  }

  let { onSelectNode }: Props = $props();

  interface Row {
    node_num: number;
    short_name: string;
    long_name: string;
    role: string;
  }

  const rows = $derived.by<Row[]>(() => {
    const ids = mapState.visibleNodeIds;
    const out: Row[] = [];
    for (const id of ids) {
      const n = mesh.nodes.get(id);
      out.push({
        node_num: id,
        short_name: n?.short_name ?? '',
        long_name: n?.long_name ?? formatNodeId(id),
        role: n?.role ?? 'CLIENT',
      });
    }
    out.sort((a, b) => {
      const an = a.short_name || a.long_name;
      const bn = b.short_name || b.long_name;
      return an.localeCompare(bn);
    });
    return out;
  });

  function roleColor(role: string): string {
    switch (role) {
      case 'ROUTER':
      case 'ROUTER_CLIENT':
        return '#00D2FD';
      case 'REPEATER':
        return '#FFB800';
      default:
        return '#00FF41';
    }
  }

  let collapsed = $state(false);
</script>

<div class="list-panel" class:collapsed aria-label="Nodes in view">
  <button
    type="button"
    class="header"
    aria-expanded={!collapsed}
    onclick={() => (collapsed = !collapsed)}
  >
    <span class="header-left">
      <span class="chev" aria-hidden="true">{collapsed ? '▸' : '▾'}</span>
      <span class="title">IN VIEW</span>
    </span>
    <span class="count">{rows.length}</span>
  </button>
  {#if !collapsed}
  <div class="scroll">
    {#if rows.length === 0}
      <div class="empty">No nodes in current viewport</div>
    {:else}
      <ul>
        {#each rows as row (row.node_num)}
          <li class="li">
            <button
              type="button"
              class="row"
              class:hovered={mapState.hoveredNode === row.node_num}
              class:selected={mesh.drawerOpen && mesh.selectedNodeId === row.node_num}
              style:animation-delay={mesh.drawerOpen && mesh.selectedNodeId === row.node_num
                ? `-${Date.now() % 1800}ms`
                : undefined}
              onmouseenter={() => (mapState.hoveredNode = row.node_num)}
              onmouseleave={() => {
                if (mapState.hoveredNode === row.node_num) mapState.hoveredNode = null;
              }}
              onclick={() => onSelectNode?.(row.node_num)}
            >
              <span class="dot" style:background={roleColor(row.role)}></span>
              <span class="short">{row.short_name || '—'}</span>
              <span class="long">{row.long_name}</span>
            </button>
          </li>
        {/each}
      </ul>
    {/if}
  </div>
  {/if}
</div>

<style>
  .list-panel {
    position: absolute;
    top: 12px;
    right: 12px;
    width: 240px;
    max-height: calc(100% - 24px);
    display: flex;
    flex-direction: column;
    background: color-mix(in srgb, var(--panel) 88%, transparent);
    backdrop-filter: blur(6px);
    -webkit-backdrop-filter: blur(6px);
    border: 1px solid var(--border);
    font-family: var(--font-mono);
    font-size: 11px;
    color: var(--text);
    z-index: 2;
  }

  .header {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 8px;
    padding: 6px 10px;
    background: var(--panel-hi, var(--surface-container-high));
    border: none;
    border-bottom: 1px solid var(--border);
    width: 100%;
    font: inherit;
    color: inherit;
    cursor: pointer;
    text-align: left;
  }
  .list-panel.collapsed .header {
    border-bottom: none;
  }
  .header:hover .title {
    color: #fff;
  }
  .header-left {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .chev {
    color: var(--accent);
    font-size: 10px;
    width: 10px;
  }
  .title {
    letter-spacing: 1.5px;
    color: var(--accent);
    font-weight: 600;
    font-size: 10px;
  }
  .count {
    color: var(--text-dim);
    font-size: 10px;
  }

  .scroll {
    overflow-y: auto;
    flex: 1;
    min-height: 0;
  }

  .empty {
    padding: 12px 10px;
    color: var(--text-mute);
    font-size: 10px;
    letter-spacing: 1px;
  }

  ul {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  .li {
    display: block;
  }

  .row {
    display: grid;
    grid-template-columns: 8px 48px 1fr;
    gap: 8px;
    align-items: center;
    padding: 5px 10px;
    cursor: pointer;
    width: 100%;
    text-align: left;
    background: transparent;
    border: none;
    border-bottom: 1px solid color-mix(in srgb, var(--border) 40%, transparent);
    font: inherit;
    color: inherit;
  }
  .row:hover,
  .row.hovered {
    background: var(--panel-hi, var(--surface-container-high));
    color: #fff;
  }
  .row.selected {
    background: color-mix(in srgb, #e884d8 22%, transparent);
    color: #fff;
    animation: selected-row-pulse 1.8s ease-in-out infinite;
  }
  .row.selected.hovered {
    background: color-mix(in srgb, #e884d8 32%, transparent);
  }
  @keyframes selected-row-pulse {
    0%, 100% {
      box-shadow: inset 3px 0 0 #e884d8, 0 0 0 0 rgba(232, 132, 216, 0.0);
    }
    50% {
      box-shadow: inset 3px 0 0 #e884d8, inset 0 0 12px rgba(232, 132, 216, 0.25);
    }
  }
  .row:focus-visible {
    outline: 1px solid var(--accent);
    outline-offset: -1px;
  }

  .dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
  }
  .short {
    color: var(--text);
    font-weight: 600;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .long {
    color: var(--text-dim);
    font-size: 10px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  @media (max-width: 768px) {
    .list-panel {
      max-height: 55%;
    }
  }
</style>
