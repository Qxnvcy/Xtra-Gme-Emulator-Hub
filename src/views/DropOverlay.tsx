import { formatBytes } from "../format";
import type { DropProgress } from "../types";

interface Props {
  /** Files are being dragged over the window (count of items). */
  hovering: number | null;
  /** The dropped files are being copied. */
  adding: DropProgress | null;
}

/** Full-window drop indicator while dragging, and a progress card while copying. */
export default function DropOverlay({ hovering, adding }: Props) {
  if (adding) {
    const pct = adding.total > 0 ? Math.min(100, Math.round((adding.done / adding.total) * 100)) : 0;
    return (
      <div className="overlay" role="status" aria-live="polite">
        <div className="dialog" style={{ width: "min(460px, 100%)" }}>
          <h2>Adding games…</h2>
          <p className="muted" style={{ wordBreak: "break-all" }}>
            {adding.name || "Getting ready…"}
          </p>
          <progress
            style={{ width: "100%" }}
            value={adding.total > 0 ? adding.done : undefined}
            max={adding.total || undefined}
          />
          <div className="muted">
            {adding.total > 0
              ? `${formatBytes(adding.done)} of ${formatBytes(adding.total)} (${pct}%)`
              : "Starting…"}
          </div>
        </div>
      </div>
    );
  }
  if (hovering === null) return null;
  return (
    <div className="dropzone" aria-hidden="true">
      <div className="dropbox">
        <div className="dropicon">↓</div>
        <div className="droptitle">Drop to add to your library</div>
        <div className="dropsub">
          {hovering} item{hovering === 1 ? "" : "s"} · they'll be copied into your Games folder
        </div>
      </div>
    </div>
  );
}
