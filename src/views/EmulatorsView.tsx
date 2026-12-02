import { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { open } from "@tauri-apps/plugin-dialog";
import { api } from "../api";
import { formatBytes } from "../format";
import { MAKER_ORDER, makerOf } from "../makers";
import type {
  EmulatorInfo,
  HubFolderKind,
  InstallProgress,
  ManifestPreview,
} from "../types";

interface Props {
  emulators: EmulatorInfo[];
  onOpenFolder: (kind: HubFolderKind) => void;
  onChanged: () => void;
  onError: (msg: string) => void;
  onInfo: (msg: string) => void;
}

function progressText(p: InstallProgress | undefined): string {
  if (!p) return "Starting…";
  if (p.stage === "downloading") {
    return p.total > 0
      ? `Downloading ${formatBytes(p.done)} of ${formatBytes(p.total)}`
      : `Downloading ${formatBytes(p.done)}`;
  }
  if (p.stage === "extracting") return "Unpacking…";
  return "Finishing…";
}

export default function EmulatorsView({
  emulators,
  onOpenFolder,
  onChanged,
  onError,
  onInfo,
}: Props) {
  const [preview, setPreview] = useState<ManifestPreview | null>(null);
  const [busy, setBusy] = useState<Record<string, boolean>>({});
  const [progress, setProgress] = useState<Record<string, InstallProgress>>({});
  const [confirmInstall, setConfirmInstall] = useState<EmulatorInfo | null>(null);
  const [trusted, setTrusted] = useState(false);
  const [query, setQuery] = useState("");
  const [checking, setChecking] = useState(false);

  const checkNow = async () => {
    setChecking(true);
    try {
      const n = await api.checkEmulatorUpdates();
      onChanged();
      onInfo(
        n > 0
          ? `${n} emulator${n === 1 ? " has" : "s have"} a newer release.`
          : "No newer releases found.",
      );
    } catch (err) {
      onError(String(err));
    } finally {
      setChecking(false);
    }
  };
  const [confirmUninstall, setConfirmUninstall] = useState<EmulatorInfo | null>(null);

  useEffect(() => {
    const unlisten = listen<InstallProgress>("install-progress", (ev) => {
      setProgress((prev) => ({ ...prev, [ev.payload.id]: ev.payload }));
    });
    return () => {
      void unlisten.then((f) => f());
    };
  }, []);

  const doInstall = async (e: EmulatorInfo, allowUnverified: boolean, upstream = false) => {
    setBusy((b) => ({ ...b, [e.id]: true }));
    try {
      const r = await api.installEmulator(e.id, allowUnverified, upstream);
      onInfo(
        r.verified
          ? `${r.emulator.name} installed. The download matched its pinned SHA-256.`
          : `${r.emulator.name} installed, but the download could not be verified. Its SHA-256 was ${r.sha256}. Add that to the manifest to pin it.`,
      );
      onChanged();
    } catch (err) {
      onError(String(err));
    } finally {
      setBusy((b) => {
        const { [e.id]: _done, ...rest } = b;
        return rest;
      });
      setProgress((p) => {
        const { [e.id]: _done, ...rest } = p;
        return rest;
      });
    }
  };

  const clickInstall = (e: EmulatorInfo) => {
    if (e.unverifiedSource) {
      setTrusted(false);
      setConfirmInstall(e);
    } else {
      void doInstall(e, false);
    }
  };

  const confirmedInstall = () => {
    if (!confirmInstall || !trusted) return;
    const e = confirmInstall;
    setConfirmInstall(null);
    void doInstall(e, true);
  };

  const doUninstall = async () => {
    if (!confirmUninstall) return;
    const e = confirmUninstall;
    setConfirmUninstall(null);
    try {
      await api.uninstallEmulator(e.id);
      onInfo(`${e.name} was removed.`);
      onChanged();
    } catch (err) {
      onError(String(err));
    }
  };

  const pickManifest = async () => {
    try {
      const path = await open({
        multiple: false,
        directory: false,
        filters: [{ name: "Emulator manifest", extensions: ["json"] }],
      });
      if (typeof path !== "string") return;
      setPreview(await api.previewManifest(path));
    } catch (err) {
      onError(String(err));
    }
  };

  const confirmImport = async () => {
    if (!preview) return;
    try {
      // Imports exactly the text that was shown, not the file again.
      const info = await api.importManifest(preview.json);
      setPreview(null);
      onInfo(
        info.hasSource
          ? `Added ${info.name}. You can install it from this list.`
          : `Added ${info.name}. Put its files in ${info.installDir}`,
      );
      onChanged();
    } catch (err) {
      onError(String(err));
    }
  };

  const removeManifest = async (id: string) => {
    try {
      await api.removeUserManifest(id);
      onChanged();
    } catch (err) {
      onError(String(err));
    }
  };

  return (
    <>
      <div className="toolbar">
        <button className="primary" onClick={() => onOpenFolder("emulators")}>
          Open Emulators folder
        </button>
        <button onClick={() => void pickManifest()}>Import manifest…</button>
        <button onClick={onChanged}>Refresh</button>
        <button
          disabled={checking}
          onClick={() => void checkNow()}
          title="Ask GitHub whether newer releases of your installed emulators exist"
        >
          {checking ? "Checking…" : "Check for updates"}
        </button>
      </div>
      <p className="muted">
        Installs come from each emulator's official release and are checked against a
        pinned SHA-256 before anything is unpacked. Each emulator gets its own folder.
      </p>

      <input
        type="search"
        className="emu-search"
        placeholder="Add any console to highlight (e.g. Wii U, PlayStation, N64)…"
        value={query}
        onChange={(e) => setQuery(e.target.value)}
        aria-label="Highlight emulators by console"
      />

      {MAKER_ORDER.map((maker) => {
        const list = emulators.filter((e) => makerOf(e.systems[0] ?? "") === maker);
        if (list.length === 0) return null;
        return (
          <div key={maker}>
            <div className="grp">{maker.toUpperCase()}</div>
            <div className="etiles">
              {list.map((e) => {
                const working = busy[e.id] === true;
                const q = query.trim().toLowerCase();
                const hit =
                  q !== "" &&
                  (e.name.toLowerCase().includes(q) ||
                    e.systemNames.some((n) => n.toLowerCase().includes(q)) ||
                    e.systems.some((n) => n.toLowerCase().includes(q)));
                return (
                  <div
                    key={e.id}
                    className={`etile${hit ? " hit" : ""}${q !== "" && !hit ? " dim" : ""}`}
                  >
                    <div className="etile-head">
                      <span className="etile-name">{e.name}</span>
                      <span className="muted">{e.version}</span>
                      <span className={`badge ${e.installed ? "ok" : "warn"}`}>
                        {e.installed ? (e.manual ? "Installed (manual)" : "Installed") : "Not installed"}
                      </span>
                      {e.updateAvailable && <span className="badge warn">Update available</span>}
                      {e.upstreamVersion && !e.updateAvailable && (
                        <span className="badge warn" title={`Latest release: ${e.upstreamVersion}`}>
                          Newer release
                        </span>
                      )}
                      {!e.builtin && <span className="badge">Custom</span>}
                      {e.unverifiedSource && <span className="badge bad">Unverified</span>}
                    </div>
                    <div className="etile-sub">{e.systemNames.join(", ")}</div>
                    {e.notes && <div className="etile-sub">{e.notes}</div>}
                    <div className="etile-path" title={`${e.installDir} (expects ${e.exe})`}>
                      {e.installDir}
                    </div>
                    {e.missingRequirements.length > 0 && (
                      <div className="etile-warn">
                        Missing files:
                        {e.missingRequirements.map((p) => (
                          <div key={p}>
                            <code>{p}</code>
                          </div>
                        ))}
                      </div>
                    )}
                    {working && (
                      <div>
                        <progress
                          style={{ width: "100%" }}
                          value={progress[e.id]?.stage === "downloading" ? progress[e.id].done : undefined}
                          max={progress[e.id]?.total || undefined}
                        />
                        <div className="muted">{progressText(progress[e.id])}</div>
                      </div>
                    )}
                    <div className="etile-foot">
                      {!e.hasSource && !e.installed && e.homepage && (
                        <>
                          <button
                            className="primary"
                            title={e.homepage}
                            onClick={() => void api.openEmulatorPage(e.id).catch((err) => onError(String(err)))}
                          >
                            Get {e.name}
                          </button>
                          <button
                            onClick={() => void api.openEmulatorFolder(e.id).catch((err) => onError(String(err)))}
                          >
                            Open its folder
                          </button>
                        </>
                      )}
                      {e.installed && e.upstreamVersion && !e.updateAvailable && e.upstreamInstallable && (
                        <button
                          className="primary"
                          disabled={working}
                          onClick={() => void doInstall(e, false, true)}
                        >
                          Update to {e.upstreamVersion}
                        </button>
                      )}
                      {e.installed && e.upstreamVersion && !e.updateAvailable && !e.upstreamInstallable && e.upstreamUrl && (
                        <button
                          onClick={() => void api.openReleasePage(e.id).catch((err) => onError(String(err)))}
                        >
                          View {e.upstreamVersion}
                        </button>
                      )}
                      {e.hasSource && !e.installed && (
                        <button className="primary" disabled={working} onClick={() => clickInstall(e)}>
                          Install{e.downloadSize ? ` · ${formatBytes(e.downloadSize)}` : ""}
                        </button>
                      )}
                      {e.updateAvailable && (
                        <button className="primary" disabled={working} onClick={() => clickInstall(e)}>
                          Update
                        </button>
                      )}
                      {e.installed && (
                        <button className="danger" disabled={working} onClick={() => setConfirmUninstall(e)}>
                          Uninstall
                        </button>
                      )}
                      {!e.builtin && (
                        <button className="danger" onClick={() => void removeManifest(e.id)}>
                          Remove manifest
                        </button>
                      )}
                    </div>
                  </div>
                );
              })}
            </div>
          </div>
        );
      })}

      {confirmInstall && (
        <div className="overlay" onClick={() => setConfirmInstall(null)}>
          <div className="dialog" onClick={(ev) => ev.stopPropagation()}>
            <h2>Install without verification?</h2>
            <p>
              <strong>{confirmInstall.name}</strong> has a download address but
              no pinned SHA-256, so Xtra-Gme can't check that the file is the one
              its author published.
            </p>
            <p className="muted">
              Download address: <code>{confirmInstall.sourceUrl}</code>
            </p>
            <label style={{ display: "flex", gap: 8, alignItems: "flex-start" }}>
              <input
                type="checkbox"
                checked={trusted}
                onChange={(ev) => setTrusted(ev.target.checked)}
              />
              <span>
                I understand this download can't be verified, and I trust where it
                comes from.
              </span>
            </label>
            <div className="actions">
              <button onClick={() => setConfirmInstall(null)}>Cancel</button>
              <button
                className="primary"
                disabled={!trusted}
                onClick={confirmedInstall}
              >
                Download and install
              </button>
            </div>
          </div>
        </div>
      )}

      {confirmUninstall && (
        <div className="overlay" onClick={() => setConfirmUninstall(null)}>
          <div className="dialog" onClick={(ev) => ev.stopPropagation()}>
            <h2>Uninstall {confirmUninstall.name}?</h2>
            <p>
              This deletes everything in <code>{confirmUninstall.installDir}</code>,
              including any save files, save states, and settings the emulator
              keeps there. Your game files are not touched. This can't be undone.
            </p>
            <div className="actions">
              <button onClick={() => setConfirmUninstall(null)}>Cancel</button>
              <button className="danger" onClick={() => void doUninstall()}>
                Delete emulator
              </button>
            </div>
          </div>
        </div>
      )}

      {preview && (
        <div className="overlay" onClick={() => setPreview(null)}>
          <div className="dialog" onClick={(ev) => ev.stopPropagation()}>
            <h2>Add this emulator?</h2>
            {preview.replaces && (
              <p style={{ color: "var(--warn)" }}>
                This will replace the existing emulator “{preview.replaces}”.
              </p>
            )}
            <p className="muted">
              Importing lets this manifest decide which program is started and
              with which arguments. Only continue if you trust where it came from.
            </p>
            <dl className="kv">
              <dt>Name</dt>
              <dd>
                {preview.manifest.name} {preview.manifest.version}
              </dd>
              <dt>Id</dt>
              <dd>
                <code>{preview.manifest.id}</code>
              </dd>
              <dt>Systems</dt>
              <dd>{preview.manifest.systems.join(", ")}</dd>
              <dt>Will run</dt>
              <dd>
                <code>{preview.manifest.exe}</code> with arguments{" "}
                <code>
                  {preview.manifest.launch.map((a) => JSON.stringify(a)).join(" ")}
                </code>
              </dd>
              <dt>Download</dt>
              <dd>
                {preview.manifest.source ? (
                  <>
                    <code>{preview.manifest.source.url}</code>
                    <br />
                    {preview.manifest.source.sha256 ? (
                      <>SHA-256 pinned</>
                    ) : (
                      <span style={{ color: "var(--danger)" }}>
                        No SHA-256 — unverified
                      </span>
                    )}
                  </>
                ) : (
                  "None (you add the files yourself)"
                )}
              </dd>
              <dt>Needs files</dt>
              <dd>
                {preview.manifest.requires.length === 0
                  ? "None"
                  : preview.manifest.requires.map((r) => (
                      <div key={r.folder + r.file}>
                        <code>
                          {r.folder ? `${r.folder}/` : ""}
                          {r.file}
                        </code>
                        {r.note ? ` — ${r.note}` : ""}
                      </div>
                    ))}
              </dd>
              {preview.manifest.create_files.length > 0 && (
                <>
                  <dt>Creates files</dt>
                  <dd>
                    {preview.manifest.create_files.map((f) => (
                      <div key={f}>
                        <code>{f}</code>
                      </div>
                    ))}
                  </dd>
                </>
              )}
            </dl>
            <div className="actions">
              <button onClick={() => setPreview(null)}>Cancel</button>
              <button className="primary" onClick={() => void confirmImport()}>
                Add emulator
              </button>
            </div>
          </div>
        </div>
      )}
    </>
  );
}
