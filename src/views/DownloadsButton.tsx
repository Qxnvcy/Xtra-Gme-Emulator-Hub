import { useState } from "react";
import { clearDownloads, overallProgress, useDownloads, type DownloadItem } from "../downloads";
import { formatBytes } from "../format";

const R = 20;
const C = 2 * Math.PI * R;

const line = (i: DownloadItem): string => {
  if (i.state === "ok") return "Installed";
  if (i.state === "failed") return i.message ?? "Failed";
  if (i.state === "waiting") return "Waiting…";
  if (i.stage === "downloading")
    return i.total > 0
      ? `Downloading ${formatBytes(i.done)} of ${formatBytes(i.total)}`
      : `Downloading ${formatBytes(i.done)}`;
  return i.stage === "extracting" ? "Unpacking…" : i.stage ? "Finishing…" : "Starting…";
};

/** Round download button in the bottom right with a blue progress ring. */
export default function DownloadsButton() {
  const list = useDownloads();
  const [open, setOpen] = useState(false);
  const active = list.filter((i) => i.state === "waiting" || i.state === "working");
  const frac = active.length > 0 ? overallProgress(list) : 0;

  return (
    <div className="dl-wrap">
      {open && (
        <div className="dl-panel" role="dialog" aria-label="Downloads">
          <div className="dl-head">
            <strong>Downloads</strong>
            <button onClick={clearDownloads} disabled={list.length === active.length}>
              Clear
            </button>
          </div>
          {list.length === 0 ? (
            <p className="muted dl-empty">
              No downloads yet. When you install emulators they show up here and keep
              running in the background, so you can keep exploring the hub.
            </p>
          ) : (
            <div className="dl-list">
              {list.map((i) => (
                <div key={i.id} className="dl-item">
                  <div className="dl-row">
                    <span>{i.name}</span>
                    <span
                      className={`badge ${i.state === "ok" ? "ok" : i.state === "failed" ? "bad" : ""}`}
                    >
                      {i.state === "ok"
                        ? "Done"
                        : i.state === "failed"
                          ? "Failed"
                          : i.state === "working"
                            ? "Installing"
                            : "Waiting"}
                    </span>
                  </div>
                  {i.state === "working" && (
                    <progress
                      value={i.stage === "downloading" ? i.done : undefined}
                      max={i.total || undefined}
                    />
                  )}
                  <div className="muted dl-line">{line(i)}</div>
                </div>
              ))}
            </div>
          )}
        </div>
      )}
      <button
        className="dl-btn"
        onClick={() => setOpen((o) => !o)}
        aria-label={active.length > 0 ? `Downloads, ${Math.round(frac * 100)}% done` : "Downloads"}
        title="Downloads"
      >
        <svg width="52" height="52" viewBox="0 0 52 52" aria-hidden="true">
          <circle cx="26" cy="26" r={R} className="dl-track" />
          <circle
            cx="26"
            cy="26"
            r={R}
            className="dl-ring"
            strokeDasharray={C}
            strokeDashoffset={C * (1 - frac)}
            transform="rotate(-90 26 26)"
          />
          <path d="M26 15v14m0 0-6-6m6 6 6-6M18 35h16" className="dl-arrow" />
        </svg>
        {active.length > 0 && <span className="dl-count">{active.length}</span>}
      </button>
    </div>
  );
}
