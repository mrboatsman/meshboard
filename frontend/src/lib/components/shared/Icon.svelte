<script lang="ts">
  interface Props {
    name: string;
    size?: number;
  }

  let { name, size = 20 }: Props = $props();

  const icons: Record<string, string> = {
    chart: 'M3 3v18h18M7 16l4-4 4 4 4-8',
    message: 'M21 15a2 2 0 0 1-2 2H7l-4 4V5a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2z',
    settings: 'M12 15a3 3 0 1 0 0-6 3 3 0 0 0 0 6zM19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 0 1-4 0v-.09A1.65 1.65 0 0 0 9 19.4a1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06A1.65 1.65 0 0 0 4.68 15a1.65 1.65 0 0 0-1.51-1H3a2 2 0 0 1 0-4h.09A1.65 1.65 0 0 0 4.6 9a1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06A1.65 1.65 0 0 0 9 4.68a1.65 1.65 0 0 0 1-1.51V3a2 2 0 0 1 4 0v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06A1.65 1.65 0 0 0 19.4 9a1.65 1.65 0 0 0 1.51 1H21a2 2 0 0 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1z',
    search: 'M21 21l-6-6m2-5a7 7 0 1 1-14 0 7 7 0 0 1 14 0z',
    dashboard: 'M3 9l9-7 9 7v11a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z',
    network: 'M12 2a3 3 0 0 0-3 3c0 1.1.6 2 1.5 2.6L9 12H5.5A2.5 2.5 0 0 0 3 14.5 2.5 2.5 0 0 0 5.5 17H7l2 5h6l2-5h1.5a2.5 2.5 0 0 0 2.5-2.5A2.5 2.5 0 0 0 18.5 12H15l-1.5-4.4c.9-.6 1.5-1.5 1.5-2.6a3 3 0 0 0-3-3z',
    map: 'M1 6v15l7-3 8 3 7-3V3l-7 3-8-3-7 3zM8 3v15M16 6v15',
  };

  const fillIcons = new Set(['message']);
</script>

<svg
  width={size}
  height={size}
  viewBox="0 0 24 24"
  fill={fillIcons.has(name) ? 'currentColor' : 'none'}
  stroke="currentColor"
  stroke-width="2"
  stroke-linecap="square"
  stroke-linejoin="miter"
>
  <path d={icons[name] ?? icons['dashboard']} />
</svg>
