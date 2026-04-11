export function formatNodeId(nodeNum: number): string {
  return '!' + nodeNum.toString(16).padStart(8, '0');
}

export function formatTimestamp(iso: string): string {
  const d = new Date(iso);
  return d.toLocaleTimeString('en-US', {
    hour12: false,
    hour: '2-digit',
    minute: '2-digit',
    second: '2-digit',
  });
}

export function formatDate(iso: string): string {
  const d = new Date(iso);
  return d.toLocaleDateString('en-US', {
    year: 'numeric',
    month: 'short',
    day: 'numeric',
  });
}

export function formatDbm(value: number): string {
  return `${value} dBm`;
}

export function formatTemperature(celsius: number): string {
  return `${celsius.toFixed(1)}\u00B0C`;
}

export function nodeColor(nodeNum: number): string {
  const colors = [
    '#00ff41',
    '#00d2fd',
    '#ffb800',
    '#ff6b6b',
    '#a78bfa',
    '#34d399',
    '#f472b6',
    '#38bdf8',
    '#fb923c',
    '#22d3ee',
  ];
  return colors[nodeNum % colors.length];
}
