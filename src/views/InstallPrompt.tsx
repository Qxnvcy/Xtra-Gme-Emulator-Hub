import { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { api } from "../api";
import { formatBytes } from "../format";
import type { Game, InstallProgress, NeedEmulator } from "../types";

interface Props {
  game: Game;
  need: NeedEmulator;
  /** Called when the emulator was installed, so the game can be started. */
  onInstalled: () => void;
  onClose: () => void;
  onError: (msg: string) => void;
  onOpenFolder: () => void;
}

/** "This game needs an emulator you don't have. Download it?" */
export default function InstallPrompt({
  game,
  need,
  onInstalled,
  onClose,
  onError,
  onOpenFolder,
}: Props) {
  const [busy, setBusy] = useState(false);
  const [progress, setProgress] = useState<InstallProgress | null>(null);

  useEffect(() => {
    const u = listen<InstallProgress>("install-progress", (ev) => {
      if (ev.payload.id === need.id) setProgress(ev.payload);
    });
    return () => {
      void u.then((f) => f());
    };
  }, [need.id]);

  const download = async () => {
    setBusy(true);
    try {
      await api.installEmulator(need.id, false);
      onInstalled();
    } catch (err) {
      setBusy(false);
      onError(String(err));
      onClose();
    }
  };

  const line = (): string => {
    if (!progress) return "Starting…";
    if (progress.stage === "downloading") {
      return progress.total > 0
        ? `Downloading ${formatBytes(progress.done)} of ${formatBytes(progress.total)}`
        : `Downloading ${formatBytes(progress.done)}`;
    }
    return progress.stage === "extracting" ? "Unpacking…" : "Finishing…";
  };

  return (
    <div className="overlay" onClick={busy ? undefined : onClose}>
      <div
        className="dialog"
        style={{ width: "min(480px, 100%)" }}
        onClick={(e) => e.stopPropagation()}
        role="dialog"
        aria-labelledby="install-prompt-title"
      >
        <h2 id="install-prompt-title">{need.name} isn't installed</h2>
        <p>
          <strong>{game.title}</strong> is a {need.systemName} game, and playing it
          needs <strong>{need.name}</strong>
          {need.downloadSize ? ` (${formatBytes(need.downloadSize)} to download)` : ""}.
        </p>

        {need.canDownload ? (
          <p className="muted">
            Xtra-Gme will download it from its official release, check it, and then
            start your game.
          </p>
        ) : (
          <p className="muted">
            This one can't be downloaded automatically. Put its files in{" "}
            <code>{need.installDir}</code> and try again.
          </p>
        )}

        {busy && (
          <div style={{ marginTop: 8 }}>
            <progress
              style={{ width: "100%" }}
              value={progress?.stage === "downloading" ? progress.done : undefined}
              max={progress?.total || undefined}
            />
            <div className="muted">{line()}</div>
          </div>
        )}

        <div className="actions">
          {need.canDownload ? (
            <>
              <button onClick={onClose} disabled={busy}>
                Don't download
              </button>
              <button className="primary" onClick={() => void download()} disabled={busy}>
                {busy ? "Downloading…" : `Download ${need.name} and play`}
              </button>
            </>
          ) : (
            <>
              <button onClick={onOpenFolder}>Open Emulators folder</button>
              <button className="primary" onClick={onClose}>
                OK
              </button>
            </>
          )}
        </div>
      </div>
    </div>
  );
}
