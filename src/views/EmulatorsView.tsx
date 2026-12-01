import { useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { api } from "../api";
import type { EmulatorInfo, ManifestPreview } from "../types";

interface Props {
  emulators: EmulatorInfo[];
  onChanged: () => void;
  onError: (msg: string) => void;
  onInfo: (msg: string) => void;
}

export default function EmulatorsView({ emulators, onChanged, onError, onInfo }: Props) {
  const [preview, setPreview] = useState<ManifestPreview | null>(null);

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
      onInfo(`Added ${info.name}. Put its files in ${info.installDir}`);
      onChanged();
    } catch (err) {
      onError(String(err));
    }
  };

  const remove = async (id: string) => {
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
        <button onClick={() => void pickManifest()}>Import manifest…</button>
        <button onClick={onChanged}>Refresh</button>
      </div>
      <p className="muted">
        Automatic downloading arrives in the next stage. For now, copy an
        emulator's files into its install folder (shown below) so that the
        executable sits directly inside it.
      </p>

      {emulators.map((e) => (
        <div key={e.id} className="row">
          <div>
            <h3>
              {e.name} <span className="muted">{e.version}</span>
              <span className={`badge ${e.installed ? "ok" : "warn"}`}>
                {e.installed ? "Installed" : "Not installed"}
              </span>
              <span className="badge">{e.builtin ? "Built-in" : "Custom"}</span>
              {e.unverifiedSource && <span className="badge bad">Unverified source</span>}
            </h3>
            <div className="muted">Systems: {e.systemNames.join(", ")}</div>
            <div className="muted">
              Install folder: <code>{e.installDir}</code> (expects <code>{e.exe}</code>)
            </div>
            {e.missingRequirements.length > 0 && (
              <div className="muted" style={{ color: "var(--warn)" }}>
                Missing required files:
                {e.missingRequirements.map((p) => (
                  <div key={p}>
                    <code>{p}</code>
                  </div>
                ))}
              </div>
            )}
          </div>
          {!e.builtin && (
            <button className="danger" onClick={() => void remove(e.id)}>
              Remove
            </button>
          )}
        </div>
      ))}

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
