<script lang="ts">
  import { page } from '$app/state';
  import Icon from '$lib/components/shared/Icon.svelte';

  const navItems = [
    { label: 'DASHBOARD', icon: 'dashboard', href: '/' },
    { label: 'TELEMETRY', icon: 'chart', href: '/telemetry' },
    { label: 'NETWORK', icon: 'network', href: '/network' },
    { label: 'MAP', icon: 'map', href: '/map' },
    { label: 'CHAT', icon: 'message', href: '/chat' },
    { label: 'SETTINGS', icon: 'settings', href: '/settings' },
  ] as const;

  function isActive(href: string): boolean {
    if (href === '/') return page.url.pathname === '/';
    return page.url.pathname.startsWith(href);
  }
</script>

<aside class="sidebar">
  <div class="logo">
    <span class="logo-title logo-title-full">COMMAND</span>
    <span class="logo-title logo-title-short">CMD</span>
    <span class="logo-subtitle">MESH·NET</span>
  </div>

  <nav class="nav">
    {#each navItems as item}
      <a
        href={item.href}
        class="nav-item"
        class:active={isActive(item.href)}
      >
        <div class="active-bar"></div>
        <Icon name={item.icon} size={18} />
        <span class="nav-label">{item.label}</span>
      </a>
    {/each}
  </nav>

  <div class="operator">
    <div class="operator-dot"></div>
    <span class="operator-label">OPERATOR ACTIVE</span>
  </div>
</aside>

<style>
  .sidebar {
    width: 220px;
    min-width: 220px;
    height: 100vh;
    display: flex;
    flex-direction: column;
    background: rgb(10 14 20 / 0.8);
    backdrop-filter: blur(12px);
    -webkit-backdrop-filter: blur(12px);
    position: relative;
    z-index: 10;
  }

  .logo {
    padding: var(--space-6) var(--space-5);
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .logo-title {
    font-family: var(--font-headline);
    font-size: 20px;
    font-weight: 700;
    letter-spacing: 3px;
    color: var(--primary-container);
  }

  .logo-title-short {
    display: none;
  }

  .logo-subtitle {
    font-family: var(--font-headline);
    font-size: 11px;
    font-weight: 500;
    letter-spacing: 2px;
    color: var(--on-surface-variant);
  }

  .nav {
    flex: 1;
    display: flex;
    flex-direction: column;
    gap: 2px;
    padding: var(--space-2) 0;
  }

  .nav-item {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    padding: var(--space-3) var(--space-5);
    text-decoration: none;
    color: var(--on-surface-variant);
    font-family: var(--font-headline);
    font-size: 11px;
    font-weight: 500;
    letter-spacing: 0.5px;
    text-transform: uppercase;
    position: relative;
    transition: color 0.15s;
  }

  .nav-item:hover {
    color: var(--on-surface);
  }

  .active-bar {
    position: absolute;
    left: 0;
    top: 50%;
    transform: translateY(-50%);
    width: 2px;
    height: 0;
    background: var(--primary-fixed-dim);
    transition: height 0.15s;
  }

  .nav-item.active {
    color: var(--primary-fixed-dim);
  }

  .nav-item.active .active-bar {
    height: 60%;
  }

  .nav-label {
    line-height: 1;
  }

  .operator {
    padding: var(--space-4) var(--space-5);
    display: flex;
    align-items: center;
    gap: var(--space-2);
  }

  .operator-dot {
    width: 6px;
    height: 6px;
    border-radius: var(--radius-full);
    background: var(--primary-container);
    box-shadow: 0 0 6px var(--primary-container);
  }

  .operator-label {
    font-family: var(--font-headline);
    font-size: 10px;
    font-weight: 500;
    letter-spacing: 0.5px;
    color: var(--on-surface-variant);
  }

  /* Collapsed mode on phones — icons only, labels hidden. */
  @media (max-width: 768px) {
    .sidebar {
      width: 56px;
      min-width: 56px;
    }

    .logo {
      padding: var(--space-4) 0;
      align-items: center;
    }

    .logo-title {
      font-size: 14px;
      letter-spacing: 1px;
    }

    .logo-title-full {
      display: none;
    }

    .logo-title-short {
      display: inline;
    }

    .logo-subtitle {
      display: none;
    }

    .nav-item {
      padding: var(--space-3) 0;
      justify-content: center;
      gap: 0;
    }

    .nav-label {
      display: none;
    }

    .operator {
      padding: var(--space-4) 0;
      justify-content: center;
    }

    .operator-label {
      display: none;
    }
  }
</style>
