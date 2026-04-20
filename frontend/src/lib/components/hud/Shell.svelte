<script lang="ts">
  import type { Snippet } from 'svelte';
  import { page } from '$app/state';
  import { goto } from '$app/navigation';
  import { getMesh, getConnection } from '$lib/stores/context';
  import { formatNodeId } from '$lib/utils/format';
  import Stat from './Stat.svelte';

  interface Props {
    children: Snippet;
  }

  let { children }: Props = $props();

  const mesh = getMesh();
  const connection = getConnection();

  let query = $state('');
  let activeIndex = $state(0);
  let searchEl: HTMLDivElement | undefined = $state();
  let inputEl: HTMLInputElement | undefined = $state();

  const needle = $derived(query.trim().toLowerCase());

  const results = $derived.by(() => {
    if (needle.length === 0) return [];
    const hits: Array<{ node: import('$lib/types/mesh').Node; score: number }> = [];
    const digitsOnly = /^\d+$/.test(needle);
    const hexNeedle = needle.replace(/^!/, '');

    for (const node of mesh.nodes.values()) {
      const long = node.long_name?.toLowerCase() ?? '';
      const short = node.short_name?.toLowerCase() ?? '';
      const idHex = node.node_num.toString(16).padStart(8, '0');
      const idDec = node.node_num.toString();

      let score = -1;
      if (short && short === needle) score = 100;
      else if (long && long === needle) score = 95;
      else if (idHex === hexNeedle) score = 90;
      else if (short && short.startsWith(needle)) score = 80;
      else if (long && long.startsWith(needle)) score = 70;
      else if (idHex.startsWith(hexNeedle) && hexNeedle.length >= 2) score = 65;
      else if (digitsOnly && idDec.startsWith(needle)) score = 60;
      else if (long && long.includes(needle)) score = 40;
      else if (short && short.includes(needle)) score = 35;
      else if (idHex.includes(hexNeedle) && hexNeedle.length >= 3) score = 25;

      if (score >= 0) hits.push({ node, score });
    }

    hits.sort((a, b) => b.score - a.score);
    return hits.slice(0, 10).map((h) => h.node);
  });

  $effect(() => {
    results.length;
    activeIndex = 0;
  });

  function selectNode(nodeNum: number) {
    query = '';
    goto(`/nodes/${nodeNum}`);
  }

  function handleKey(e: KeyboardEvent) {
    if (results.length === 0) return;
    if (e.key === 'ArrowDown') {
      e.preventDefault();
      activeIndex = (activeIndex + 1) % results.length;
    } else if (e.key === 'ArrowUp') {
      e.preventDefault();
      activeIndex = (activeIndex - 1 + results.length) % results.length;
    } else if (e.key === 'Enter') {
      e.preventDefault();
      selectNode(results[activeIndex].node_num);
    } else if (e.key === 'Escape') {
      query = '';
      inputEl?.blur();
    }
  }

  function handleWindowClick(e: MouseEvent) {
    if (!searchEl) return;
    if (!searchEl.contains(e.target as Node)) query = '';
  }

  function handleGlobalKey(e: KeyboardEvent) {
    if ((e.ctrlKey || e.metaKey) && e.key === 'k') {
      e.preventDefault();
      inputEl?.focus();
      inputEl?.select();
    }
  }

  // Ticking UTC clock for the top bar
  let now = $state(new Date());
  $effect(() => {
    const id = setInterval(() => (now = new Date()), 1000);
    return () => clearInterval(id);
  });

  const utcTime = $derived(
    `${String(now.getUTCHours()).padStart(2, '0')}:${String(now.getUTCMinutes()).padStart(2, '0')}:${String(now.getUTCSeconds()).padStart(2, '0')}`,
  );

  // Live packet rate — count entries in mesh.recentTraffic that landed in the last second.
  let pktRate = $state(0);
  $effect(() => {
    const id = setInterval(() => {
      const cutoff = Date.now() - 60_000;
      const recent = mesh.recentTraffic.filter((e) => {
        const t = Date.parse(e.time);
        return !Number.isNaN(t) && t >= cutoff;
      });
      pktRate = Math.round(recent.length / 60 * 10) / 10;
    }, 1000);
    return () => clearInterval(id);
  });

  const connectedLabel = $derived(connection.state === 'connected' ? 'OK' : 'DOWN');
  const isLive = $derived(connection.state === 'connected');

  const ourShortName = $derived.by(() => {
    if (mesh.myNodeNum == null) return null;
    return mesh.nodes.get(mesh.myNodeNum)?.short_name ?? null;
  });

  const nav = [
    { k: 'DSH', href: '/' },
    { k: 'TEL', href: '/telemetry' },
    { k: 'NET', href: '/network' },
    { k: 'MAP', href: '/map' },
    { k: 'MSG', href: '/chat' },
    { k: 'SET', href: '/settings' },
  ];

  function isActive(href: string): boolean {
    if (href === '/') return page.url.pathname === '/';
    return page.url.pathname.startsWith(href);
  }

  const activeLabel = $derived.by(() => {
    const p = page.url.pathname;
    if (p === '/') return 'OVERVIEW';
    if (p.startsWith('/telemetry')) return 'TELEMETRY';
    if (p.startsWith('/network')) return 'NETWORK';
    if (p.startsWith('/map')) return 'MAP';
    if (p.startsWith('/chat')) return 'CHAT';
    if (p.startsWith('/settings')) return 'SETTINGS';
    if (p.startsWith('/nodes')) return 'NODE';
    return 'OVERVIEW';
  });
</script>

<svelte:window onclick={handleWindowClick} onkeydown={handleGlobalKey} />

<div class="hud">
  <div class="scanlines" aria-hidden="true"></div>

  <header class="topbar">
    <div class="brand">
      <span class="brand-diamond"></span>
      <span class="brand-title">MESHBOARD</span>
      <span class="brand-sub">·{ourShortName ?? '———'}</span>
    </div>
    <span class="divider">│</span>
    <div class="breadcrumb">
      <span class="cmd">CMD</span>
      <span class="arrow">▸</span>
      <span class="active">{activeLabel}</span>
    </div>
    <div class="spacer"></div>
    <div
      class="search"
      bind:this={searchEl}
      onkeydown={handleKey}
      role="combobox"
      tabindex="-1"
      aria-expanded={results.length > 0}
      aria-controls="hud-node-search-results"
    >
      <span class="search-prompt">›</span>
      <input
        bind:this={inputEl}
        bind:value={query}
        type="text"
        placeholder="SEARCH NODES"
        class="search-input"
        spellcheck="false"
        autocomplete="off"
      />
      <span class="search-kbd">⌘K</span>
      {#if results.length > 0}
        <ul id="hud-node-search-results" class="results" role="listbox">
          {#each results as node, i (node.node_num)}
            <li
              class="result"
              class:active={i === activeIndex}
              role="option"
              aria-selected={i === activeIndex}
            >
              <button type="button" class="result-btn" onclick={() => selectNode(node.node_num)}>
                <span class="r-short">{node.short_name ?? '—'}</span>
                <span class="r-long">{node.long_name ?? 'Unnamed'}</span>
                <span class="r-id">{formatNodeId(node.node_num)}</span>
              </button>
            </li>
          {/each}
        </ul>
      {:else if needle.length > 0}
        <div class="results empty">NO NODES MATCH "{query.toUpperCase()}"</div>
      {/if}
    </div>
    <Stat label="UTC" value={utcTime} />
    <Stat label="NODES" value={mesh.nodeCount} tone="default" />
    <Stat label="MSG" value={mesh.messages.length} tone="default" />
    <Stat label="LINK" value={connectedLabel} tone={isLive ? 'accent' : 'critical'} />
    <Stat label="PKT/s" value={pktRate.toFixed(1)} tone="accent" />
    <div class="live-badge" class:offline={!isLive}>● {isLive ? 'LIVE' : 'OFFLINE'}</div>
  </header>

  <div class="body">
    <nav class="rail">
      {#each nav as item (item.href)}
        <a class="rail-item" class:active={isActive(item.href)} href={item.href}>
          {item.k}
        </a>
      {/each}
      <div class="rail-spacer"></div>
      <div class="rail-heart" class:live={isLive}></div>
    </nav>

    <main class="content">
      {@render children()}
    </main>
  </div>
</div>

<style>
  .hud {
    display: flex;
    flex-direction: column;
    width: 100vw;
    height: 100vh;
    background: var(--bg);
    color: var(--text);
    font-family: var(--font-mono);
    font-size: 12px;
    position: relative;
    overflow: hidden;
  }

  .scanlines {
    position: absolute;
    inset: 0;
    pointer-events: none;
    z-index: 1;
    background-image: repeating-linear-gradient(
      0deg,
      rgba(255, 255, 255, 0.012) 0px,
      rgba(255, 255, 255, 0.012) 1px,
      transparent 1px,
      transparent 3px
    );
  }

  .topbar {
    height: 44px;
    background: var(--panel);
    border-bottom: 1px solid var(--border);
    display: flex;
    align-items: center;
    padding: 0 16px;
    gap: 16px;
    position: relative;
    z-index: 10;
  }

  .brand {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .brand-diamond {
    width: 14px;
    height: 14px;
    border: 2px solid var(--accent);
    transform: rotate(45deg);
  }
  .brand-title {
    font-weight: 700;
    letter-spacing: 2px;
    font-size: 13px;
    color: var(--accent);
  }
  .brand-sub {
    color: var(--text-mute);
    font-size: 10px;
    letter-spacing: 2px;
  }

  .divider { color: var(--text-mute); font-size: 10px; }

  .breadcrumb {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 10px;
    letter-spacing: 2px;
  }
  .cmd { color: var(--text-dim); }
  .arrow { color: var(--text-mute); }
  .active { color: var(--accent); }

  .spacer { flex: 1; }

  .search {
    position: relative;
    display: flex;
    align-items: center;
    gap: 6px;
    width: 260px;
    height: 28px;
    padding: 0 8px;
    background: var(--bg);
    border: 1px solid var(--border);
  }
  .search:focus-within {
    border-color: var(--accent);
  }
  .search-prompt {
    color: var(--accent);
    font-size: 12px;
    line-height: 1;
  }
  .search-input {
    flex: 1;
    background: transparent;
    border: none;
    outline: none;
    color: var(--text);
    font-family: var(--font-mono);
    font-size: 11px;
    letter-spacing: 1px;
    text-transform: uppercase;
  }
  .search-input::placeholder {
    color: var(--text-mute);
    letter-spacing: 2px;
  }
  .search-kbd {
    color: var(--text-mute);
    font-size: 9px;
    letter-spacing: 1px;
    padding: 2px 4px;
    border: 1px solid var(--border);
  }
  .search:focus-within .search-kbd { display: none; }

  .results {
    position: absolute;
    top: calc(100% + 4px);
    left: 0;
    right: 0;
    max-height: 360px;
    overflow-y: auto;
    background: var(--panel);
    border: 1px solid var(--border-hi);
    z-index: 50;
    margin: 0;
    padding: 0;
    list-style: none;
  }
  .results.empty {
    padding: 8px 10px;
    font-family: var(--font-mono);
    font-size: 10px;
    letter-spacing: 1.5px;
    color: var(--text-mute);
  }
  .result { margin: 0; padding: 0; }
  .result-btn {
    display: grid;
    grid-template-columns: 56px 1fr auto;
    gap: 10px;
    align-items: baseline;
    width: 100%;
    padding: 8px 10px;
    background: transparent;
    border: none;
    border-left: 2px solid transparent;
    color: var(--text);
    text-align: left;
    cursor: pointer;
    font-family: var(--font-mono);
  }
  .result-btn:hover,
  .result.active .result-btn {
    background: var(--panel-hi);
    border-left-color: var(--accent);
  }
  .r-short {
    font-size: 11px;
    color: var(--accent);
    letter-spacing: 1px;
    text-transform: uppercase;
  }
  .r-long {
    font-size: 11px;
    color: var(--text);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .r-id {
    font-size: 10px;
    color: var(--text-mute);
    letter-spacing: 1px;
  }

  .live-badge {
    padding: 4px 10px;
    border: 1px solid var(--accent);
    color: var(--accent);
    font-size: 10px;
    letter-spacing: 2px;
    font-weight: 600;
  }
  .live-badge.offline {
    border-color: var(--critical);
    color: var(--critical);
  }

  .body {
    flex: 1;
    display: flex;
    overflow: hidden;
    position: relative;
    z-index: 2;
    min-height: 0;
  }

  .rail {
    width: 56px;
    border-right: 1px solid var(--border);
    background: var(--panel);
    display: flex;
    flex-direction: column;
    padding: 8px 0;
    gap: 2px;
    flex-shrink: 0;
  }
  .rail-item {
    padding: 12px 0;
    text-align: center;
    font-family: var(--font-mono);
    font-size: 10px;
    letter-spacing: 2px;
    font-weight: 600;
    color: var(--text-dim);
    border-left: 2px solid transparent;
    text-decoration: none;
    transition: color 0.1s, background-color 0.1s;
  }
  .rail-item:hover {
    color: var(--text);
    background: var(--panel-hi);
  }
  .rail-item.active {
    color: var(--accent);
    background: var(--panel-hi);
    border-left-color: var(--accent);
  }

  .rail-spacer { flex: 1; }
  .rail-heart {
    width: 8px;
    height: 8px;
    border-radius: 4px;
    background: var(--offline);
    margin: 8px auto;
  }
  .rail-heart.live {
    background: var(--accent);
    box-shadow: 0 0 10px var(--accent);
    animation: pulse 2s ease-in-out infinite;
  }

  @keyframes pulse {
    0%, 100% { opacity: 1; }
    50% { opacity: 0.55; }
  }

  .content {
    flex: 1;
    min-width: 0;
    min-height: 0;
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }

  @media (max-width: 768px) {
    .body {
      overflow-y: auto;
      overflow-x: hidden;
    }
    .content {
      overflow: visible;
      min-height: auto;
    }
    .brand {
      display: none;
    }
    .divider {
      display: none;
    }
  }
</style>
