<script lang="ts">
  import type { ConnectionState } from '$lib/types/mesh';

  interface Props {
    status: ConnectionState;
  }

  let { status }: Props = $props();

  const labels: Record<ConnectionState, string> = {
    connected: 'CONNECTED',
    disconnected: 'OFFLINE',
    reconnecting: 'RECONNECTING',
    scanning: 'SCANNING',
    connecting: 'CONNECTING',
  };
</script>

<div class="badge badge-{status}">
  <span class="dot"></span>
  <span class="label">{labels[status]}</span>
</div>

<style>
  .badge {
    display: inline-flex;
    align-items: center;
    gap: var(--space-2);
    font-family: var(--font-headline);
    font-size: 11px;
    font-weight: 500;
    letter-spacing: 0.5px;
    text-transform: uppercase;
    padding: var(--space-1) var(--space-3);
  }

  .dot {
    width: 6px;
    height: 6px;
    border-radius: var(--radius-full);
    flex-shrink: 0;
  }

  .badge-connected .dot {
    background: var(--primary-container);
    box-shadow: 0 0 6px var(--primary-container);
  }

  .badge-connected .label {
    color: var(--primary-container);
  }

  .badge-disconnected .dot {
    background: var(--error);
  }

  .badge-disconnected .label {
    color: var(--error);
  }

  .badge-reconnecting .dot {
    background: var(--tertiary-container);
    animation: pulse 1.5s ease-in-out infinite;
  }

  .badge-reconnecting .label {
    color: var(--tertiary-container);
  }

  .badge-scanning .dot {
    background: var(--secondary-container);
    animation: pulse 1.5s ease-in-out infinite;
  }

  .badge-scanning .label {
    color: var(--secondary-container);
  }

  .badge-connecting .dot {
    background: var(--tertiary-container);
    animation: pulse 1s ease-in-out infinite;
  }

  .badge-connecting .label {
    color: var(--tertiary-container);
  }

  @keyframes pulse {
    0%, 100% { opacity: 1; }
    50% { opacity: 0.3; }
  }
</style>
