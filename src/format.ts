import type { ScanReport } from "./types";

/** One-line summary of a library scan, for the notice bar. */
export function summarizeScan(reports: ScanReport[]): string {
  const added = reports.reduce((n, r) => n + r.upserted, 0);
  const removed = reports.reduce((n, r) => n + r.removed, 0);
  const skipped = reports.reduce((n, r) => n + r.skippedAmbiguous, 0);
  const errors = reports.reduce((n, r) => n + r.errors, 0);
  let text = `Scan finished: ${added} game(s) found, ${removed} removed.`;
  if (skipped > 0) {
    text += ` ${skipped} disc/image file(s) skipped because their type couldn't be identified.`;
  }
  if (errors > 0) {
    text += ` ${errors} folder(s) or file(s) could not be read; nothing was removed from those.`;
  }
  return text;
}

export function formatPlaytime(seconds: number): string {
  if (seconds <= 0) return "Never played";
  if (seconds < 60) return `${seconds}s`;
  const minutes = Math.floor(seconds / 60);
  if (minutes < 60) return `${minutes} min`;
  const hours = Math.floor(minutes / 60);
  return `${hours} h ${minutes % 60} min`;
}

export function formatBytes(n: number): string {
  if (n < 1024 * 1024) return `${Math.max(1, Math.round(n / 1024))} KB`;
  if (n < 1024 * 1024 * 1024) return `${(n / (1024 * 1024)).toFixed(1)} MB`;
  return `${(n / (1024 * 1024 * 1024)).toFixed(2)} GB`;
}

export function formatLastPlayed(ts: number | null): string {
  return ts === null ? "—" : new Date(ts * 1000).toLocaleString();
}
