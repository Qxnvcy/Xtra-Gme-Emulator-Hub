import { useMemo, useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { api } from "../api";
import type { EmulatorInfo, RomFolder, ScanReport } from "../types";

interface Props {
  folders: RomFolder[];
  emulators: EmulatorInfo[];
  defaults: Record<string, string>;
  onChanged: () => void;
  onError: (msg: string) => void;
  onInfo: (msg: string) => void;
}

function summarize(reports: ScanReport[]): string {
  const added = reports.reduce((n, r) => n + r.upserted, 0);
  const removed = reports.reduce((n, r) => n + r.removed, 0);
  const skipped = reports.reduce((n, r) => n + r.skippedAmbiguous, 0);
  const errors = reports.reduce((n, r) => n + r.errors, 0);
  let text = `Scan finished: ${added} game(s) found, ${removed} removed.`;
  if (skipped > 0) {
    text += ` ${skipped} disc/image file(s) skipped because their type is ambiguous (support for those arrives with disc-based emulators).`;
  }
  if (errors > 0) {
    text += ` ${errors} folder(s) or file(s) could not be read; nothing was removed from those.`;
  }
  return text;
}

export default function SettingsView({
  folders,
  emulators,
  defaults,
  onChanged,
  onError,
  onInfo,
}: Props) {
  const [busy, setBusy] = useState(false);

  // system id -> { name, emulators that support it }
  const systems = useMemo(() => {
    const m = new Map<string, { name: string; emus: EmulatorInfo[] }>();
    for (const e of emulators) {
      e.systems.forEach((s, i) => {
        const cur = m.get(s) ?? { name: e.systemNames[i] ?? s, emus: [] };
        cur.emus.push(e);
        m.set(s, cur);
      });
    }
    return [...m.entries()].sort((a, b) => a[1].name.localeCompare(b[1].name));
  }, [emulators]);

  const rescan = async () => {
    setBusy(true);
    try {
      onInfo(summarize(await api.rescan()));
      onChanged();
    } catch (err) {
      onError(String(err));
    } finally {
      setBusy(false);
    }
  };

  const addFolder = async () => {
    try {
      const path = await open({ directory: true, multiple: false });
      if (typeof path !== "string") return;
      await api.addFolder(path);
      await rescan();
    } catch (err) {
      onError(String(err));
    }
  };

  const removeFolder = async (id: number) => {
    try {
      await api.removeFolder(id);
      onChanged();
    } catch (err) {
      onError(String(err));
    }
  };

  const setDefault = async (system: string, value: string) => {
    try {
      await api.setSystemDefault(system, value === "" ? null : value);
      onChanged();
    } catch (err) {
      onError(String(err));
    }
  };

  return (
    <>
      <h2 style={{ marginTop: 0 }}>ROM folders</h2>
      <p className="muted">
        Point Xtra-Gme at the folders where your own game files live. It never
        downloads or includes games, BIOS files, or keys.
      </p>
      <div className="toolbar">
        <button onClick={() => void addFolder()} disabled={busy}>
          Add folder…
        </button>
        <button onClick={() => void rescan()} disabled={busy || folders.length === 0}>
          {busy ? "Scanning…" : "Rescan all"}
        </button>
      </div>
      {folders.length === 0 && <p className="muted">No folders added yet.</p>}
      {folders.map((f) => (
        <div key={f.id} className="row">
          <code>{f.path}</code>
          <button className="danger" onClick={() => void removeFolder(f.id)}>
            Remove
          </button>
        </div>
      ))}

      <h2>Default emulator per system</h2>
      <p className="muted">
        “Automatic” uses the first installed emulator that supports the system.
        A game can also override this from its own screen.
      </p>
      {systems.map(([id, s]) => (
        <div key={id} className="row">
          <strong>{s.name}</strong>
          <select
            value={defaults[id] ?? ""}
            onChange={(e) => void setDefault(id, e.target.value)}
          >
            <option value="">Automatic</option>
            {s.emus.map((e) => (
              <option key={e.id} value={e.id}>
                {e.name}
                {e.installed ? "" : " (not installed)"}
              </option>
            ))}
          </select>
        </div>
      ))}
    </>
  );
}
