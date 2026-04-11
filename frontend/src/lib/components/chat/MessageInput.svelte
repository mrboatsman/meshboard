<script lang="ts">
  interface Props {
    channel: number;
    channelName: string;
    onSend: (text: string) => void;
    disabled?: boolean;
  }

  let { channel, channelName, onSend, disabled = false }: Props = $props();

  let text = $state('');

  function handleKeydown(e: KeyboardEvent) {
    if (e.key === 'Enter' && !e.shiftKey) {
      e.preventDefault();
      submit();
    }
  }

  function submit() {
    const trimmed = text.trim();
    if (!trimmed || disabled) return;
    onSend(trimmed);
    text = '';
  }
</script>

<div class="input-bar">
  <span class="prefix">#{channelName} &gt;</span>
  <input
    type="text"
    class="message-input"
    bind:value={text}
    onkeydown={handleKeydown}
    placeholder={disabled ? '// DEVICE OFFLINE' : 'Send a message...'}
    {disabled}
  />
  <button class="send-btn" onclick={submit} disabled={disabled || !text.trim()} aria-label="Send message">
    <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="square" stroke-linejoin="miter">
      <path d="M5 12h14M12 5l7 7-7 7" />
    </svg>
  </button>
</div>

<style>
  .input-bar {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    padding: var(--space-3) var(--space-4);
    background: var(--surface-container);
  }

  .prefix {
    font-family: var(--font-mono);
    font-size: 13px;
    color: var(--primary-container);
    flex-shrink: 0;
    font-weight: 600;
  }

  .message-input {
    flex: 1;
    background: var(--surface-container-lowest);
    border: none;
    padding: var(--space-2) var(--space-3);
    color: var(--on-surface);
    font-family: var(--font-mono);
    font-size: 13px;
    outline: none;
    border-radius: var(--radius);
  }

  .message-input::placeholder {
    color: var(--on-surface-variant);
    opacity: 0.5;
  }

  .message-input:disabled {
    opacity: 0.4;
    cursor: not-allowed;
  }

  .send-btn {
    background: none;
    border: none;
    color: var(--primary-container);
    cursor: pointer;
    padding: var(--space-1);
    display: flex;
    align-items: center;
    justify-content: center;
    transition: opacity 0.15s;
  }

  .send-btn:disabled {
    opacity: 0.3;
    cursor: not-allowed;
  }

  .send-btn:not(:disabled):hover {
    opacity: 0.7;
  }
</style>
