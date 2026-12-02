import { useEffect, useMemo, useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { api } from "../api";
import { summarizeScan } from "../format";
import type { EmulatorInfo, Game, HubFolderKind, RomFolder } from "../types";

interface Props {
  folders: RomFolder[];
  emulators: EmulatorInfo[];
  defaults: Record<string, string>;
  removedGames: Game[];
  onRestore: (gameId: number) => void;
  onRunSetup: () => void;
  onOpenFolder: (kind: HubFolderKind) => void;
  onChanged: () => void;
  onError: (msg: string) => void;
  onInfo: (msg: string) => void;
}

export default function SettingsView({
  folders,
  emulators,
  defaults,
  removedGames,
  onRestore,
  onRunSetup,
  onOpenFolder,
  onChanged,
  onError,
  onInfo,
}: Props) {
  const [busy, setBusy] = useState(false);
  const [closeHub, setCloseHub] = useState(false);
  const [checkUpdates, setCheckUpdates] = useState(true);

  const [startMenu, setStartMenu] = useState(false);

  useEffect(() => {
    api.getCloseOnLaunch().then(setCloseHub).catch(() => undefined);
    api.getStartMenu().then(setStartMenu).catch(() => undefined);
    api.getUpdateCheck().then(setCheckUpdates).catch(() => undefined);
  }, []);

  const changeStartMenu = async (on: boolean) => {
    setStartMenu(on);
    try {
      await api.setStartMenu(on);
      onInfo(
        on
          ? "Added to the Start menu. Type its name in Windows search to find it."
          : "Removed from the Start menu.",
      );
    } catch (err) {
      setStartMenu(!on);
      onError(String(err));
    }
  };

  const changeCheckUpdates = async (on: boolean) => {
    setCheckUpdates(on);
    try {
      await api.setUpdateCheck(on);
    } catch (err) {
      setCheckUpdates(!on);
      onError(String(err));
    }
  };

  const changeCloseHub = async (on: boolean) => {
    setCloseHub(on);
    try {
      await api.setCloseOnLaunch(on);
    } catch (err) {
      setCloseHub(!on);
      onError(String(err));
    }
  };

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
      onInfo(summarizeScan(await api.rescan()));
      onChanged();
      void api.startCoverJob();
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
      <h2 style={{ marginTop: 0 }}>Setup</h2>
      <p className="muted">
        Pick your consoles and install the emulators for them in one go.
      </p>
      <div className="toolbar">
        <button onClick={onRunSetup}>Run setup again…</button>
      </div>

      <h2>Windows</h2>
      <label className="switchrow">
        <input
          type="checkbox"
          checked={startMenu}
          onChange={(e) => void changeStartMenu(e.target.checked)}
        />
        <span>
          <strong>Show in the Start menu and Windows search</strong>
          <br />
          <span className="muted">
            Adds a shortcut for your account only (no administrator rights), so
            you can type "Xtra-Gme" in Start to open it. If you move the hub
            folder, the shortcut fixes itself the next time you open the hub.
            Unticking removes it.
          </span>
        </span>
      </label>

      <h2>Updates</h2>
      <label className="switchrow">
        <input
          type="checkbox"
          checked={checkUpdates}
          onChange={(e) => void changeCheckUpdates(e.target.checked)}
        />
        <span>
          <strong>Look for emulator updates when the app starts</strong>
          <br />
          <span className="muted">
            Asks GitHub whether the emulators you installed from there have a
            newer release. Only the public release pages are contacted; nothing
            about you or your games is sent.
          </span>
        </span>
      </label>

      <h2>When a game starts</h2>
      <label className="switchrow">
        <input
          type="checkbox"
          checked={closeHub}
          onChange={(e) => void changeCloseHub(e.target.checked)}
        />
        <span>
          <strong>Close the hub window while a game is running</strong>
          <br />
          <span className="muted">
            The hub window closes when you press Play, but the hub keeps running
            quietly in the background (look for its icon under the arrow in the
            taskbar's hidden icons). It opens again by itself when the game
            closes, or right-click the icon and choose Open to bring it back sooner.
          </span>
        </span>
      </label>

      <h2>Hub folders</h2>
      <p className="muted">
        Everything lives next to the app: emulators in the Emulators folder and
        your games in the Games folder.
      </p>
      <div className="toolbar">
        <button onClick={() => onOpenFolder("emulators")}>
          Open Emulators folder
        </button>
        <button onClick={() => onOpenFolder("games")}>Open Games folder</button>
      </div>

      <h2>ROM folders</h2>
      <p className="muted">
        The Games folder is always scanned. You can add more folders where your
        own game files live. Xtra-Gme never downloads or includes games, BIOS
        files, or keys.
      </p>
      <div className="toolbar">
        <button onClick={() => void addFolder()} disabled={busy}>
          Add folder…
        </button>
        <button onClick={() => void rescan()} disabled={busy || folders.length === 0}>
          {busy ? "Scanning…" : "Rescan all"}
        </button>
      </div>
      {folders.map((f) => (
        <div key={f.id} className="row">
          <span>
            <code>{f.path}</code>
            {f.builtin && <span className="badge ok">Built-in</span>}
          </span>
          {!f.builtin && (
            <button className="danger" onClick={() => void removeFolder(f.id)}>
              Remove
            </button>
          )}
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

      <h2>Removed games</h2>
      <p className="muted">
        Games you removed from the library. Their files are still in your folders;
        restoring one brings it back with its play time and settings.
      </p>
      {removedGames.length === 0 ? (
        <p className="muted">Nothing removed.</p>
      ) : (
        removedGames.map((g) => (
          <div key={g.id} className="row">
            <span>
              <strong>{g.title}</strong>
              <span className="muted"> · {g.systemName}</span>
            </span>
            <button onClick={() => onRestore(g.id)}>Restore</button>
          </div>
        ))
      )}
    </>
  );
}
