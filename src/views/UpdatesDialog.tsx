import { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { api } from "../api";
import { formatBytes } from "../format";
import type { EmulatorInfo, InstallProgress } from "../types";

interface Props {
  /** Installed emulators that have an update or a newer upstream release. */
  items: EmulatorInfo[];
  onDone: () => void;
  onClose: () => void;
  onError: (msg: string) => void;
}

type Status = "waiting" | "working" | "ok" | "failed";

/** "Some of your emulators can be updated." with an Update now button. */
export default function UpdatesDialog({ items, onDone, onClose, onError }: Props) {
  // What "Update now" can do: the hub's own newer version, or a newer
  // upstream release it can download and check itself.
  const manifestUpdate = (e: EmulatorInfo) => e.updateAvailable && e.hasSource;
  const now = items.filter((e) => manifestUpdate(e) || e.upstreamInstallable);
  const [status, setStatus] = useState<Record<string, Status>>({});
  const [progress, setProgress] = useState<Record<string, InstallProgress>>({});
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    const u = listen<InstallProgress>("install-progress", (ev) =>
      setProgress((p) => ({ ...p, [ev.payload.id]: ev.payload })),
    );
    return () => {
      void u.then((f) => f());
    };
  }, []);

  const updateNow = async () => {
    setBusy(true);
    let failed = 0;
    for (const e of now) {
      setStatus((s) => ({ ...s, [e.id]: "working" }));
      try {
        await api.installEmulator(e.id, false, !manifestUpdate(e));
        setStatus((s) => ({ ...s, [e.id]: "ok" }));
      } catch (err) {
        failed += 1;
        setStatus((s) => ({ ...s, [e.id]: "failed" }));
        onError(`${e.name}: ${String(err)}`);
      }
    }
    setBusy(false);
    if (failed === 0) onDone();
  };

  const line = (e: EmulatorInfo): string => {
    const p = progress[e.id];
    if (status[e.id] === "working") {
      if (!p) return "Starting…";
      if (p.stage === "downloading")
        return p.total > 0
          ? `Downloading ${formatBytes(p.done)} of ${formatBytes(p.total)}`
          : `Downloading ${formatBytes(p.done)}`;
      return p.stage === "extracting" ? "Unpacking…" : "Finishing…";
    }
    if (status[e.id] === "ok") return "Updated";
    if (status[e.id] === "failed") return "Failed. Try again from the Emulators tab.";
    if (manifestUpdate(e))
      return `Installed ${e.installedVersion ?? "?"}, update to ${e.version}`;
    if (e.upstreamInstallable)
      return `Newer release ${e.upstreamVersion} is out. It will be downloaded and checked for you.`;
    return `Newer release ${e.upstreamVersion} is out, but it can't be installed automatically. Get it from its release page.`;
  };

  return (
    <div className="overlay" onClick={busy ? undefined : onClose}>
      <div
        className="dialog"
        style={{ width: "min(560px, 100%)" }}
        onClick={(e) => e.stopPropagation()}
        role="dialog"
        aria-labelledby="updates-title"
      >
        <h2 id="updates-title">Emulator updates</h2>
        <p className="muted">
          {now.length > 0
            ? "These emulators can be updated. Your saves and settings in their folders are kept."
            : "There are newer releases of these emulators."}
        </p>

        {items.map((e) => (
          <div key={e.id} className="row">
            <div style={{ flex: 1, minWidth: 0 }}>
              <strong>{e.name}</strong>
              <div className="muted">{line(e)}</div>
              {status[e.id] === "working" && (
                <progress
                  style={{ width: "100%", marginTop: 6 }}
                  value={progress[e.id]?.stage === "downloading" ? progress[e.id].done : undefined}
                  max={progress[e.id]?.total || undefined}
                />
              )}
            </div>
            {!manifestUpdate(e) && !e.upstreamInstallable && e.upstreamUrl && (
              <button onClick={() => void api.openReleasePage(e.id).catch((err) => onError(String(err)))}>
                View release
              </button>
            )}
          </div>
        ))}

        <div className="actions">
          <button onClick={onClose} disabled={busy}>
            Later
          </button>
          {now.length > 0 && (
            <button className="primary" onClick={() => void updateNow()} disabled={busy}>
              {busy ? "Updating…" : `Update now (${now.length})`}
            </button>
          )}
        </div>
      </div>
    </div>
  );
}
