import type { IntakeReport, Notice, ScanReport } from "./types";

/** What to tell the user after files were dropped on the window. */
export function summarizeDrop(r: IntakeReport): Notice {
  const n = r.copied.length;
  const why = r.skipped
    .slice(0, 3)
    .map((s) => `${s.name} ${s.reason}`)
    .join("; ");
  const more = r.skipped.length > 3 ? `; and ${r.skipped.length - 3} more` : "";
  if (n === 0) {
    return {
      kind: "error",
      text: `Nothing was added. ${why || "No game files were found."}${more}`,
    };
  }
  const added = `Added ${n} file${n === 1 ? "" : "s"} to your Games folder.`;
  return r.skipped.length === 0
    ? { kind: "info", text: added }
    : { kind: "info", text: `${added} Skipped ${r.skipped.length}: ${why}${more}.` };
}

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
