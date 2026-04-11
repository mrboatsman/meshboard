<script lang="ts">
  interface Props {
    value?: string;
    placeholder?: string;
  }

  let { value = $bindable(''), placeholder = 'Search...' }: Props = $props();
</script>

<div class="search-wrapper">
  <svg class="search-icon" width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="square" stroke-linejoin="miter">
    <path d="M21 21l-6-6m2-5a7 7 0 1 1-14 0 7 7 0 0 1 14 0z" />
  </svg>
  <input
    type="text"
    bind:value
    {placeholder}
    class="search-input"
  />
</div>

<style>
  .search-wrapper {
    position: relative;
    display: flex;
    align-items: center;
  }

  .search-icon {
    position: absolute;
    left: var(--space-3);
    color: var(--on-surface-variant);
    pointer-events: none;
  }

  .search-input {
    width: 100%;
    padding: var(--space-2) var(--space-3) var(--space-2) var(--space-8);
    background: var(--surface-container-lowest);
    border: 1px solid rgb(59 75 55 / 0.2);
    border-radius: var(--radius);
    color: var(--on-surface);
    font-family: var(--font-body);
    font-size: 13px;
    line-height: 1.4;
    outline: none;
    transition: border-color 0.15s;
  }

  .search-input::placeholder {
    color: var(--on-surface-variant);
    opacity: 0.6;
  }

  .search-input:focus {
    border-color: var(--primary);
  }
</style>
