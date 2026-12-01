export function formatPlaytime(seconds: number): string {
  if (seconds <= 0) return "Never played";
  if (seconds < 60) return `${seconds}s`;
  const minutes = Math.floor(seconds / 60);
  if (minutes < 60) return `${minutes} min`;
  const hours = Math.floor(minutes / 60);
  return `${hours} h ${minutes % 60} min`;
}

export function formatLastPlayed(ts: number | null): string {
  return ts === null ? "—" : new Date(ts * 1000).toLocaleString();
}
