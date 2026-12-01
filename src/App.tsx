import { useCallback, useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { api } from "./api";
import type {
  EmulatorInfo,
  Game,
  GameExited,
  Notice,
  RomFolder,
} from "./types";
import LibraryView from "./views/LibraryView";
import GameDialog from "./views/GameDialog";
import EmulatorsView from "./views/EmulatorsView";
import SettingsView from "./views/SettingsView";

type Tab = "library" | "emulators" | "settings";

export default function App() {
  const [tab, setTab] = useState<Tab>("library");
  const [games, setGames] = useState<Game[]>([]);
  const [emulators, setEmulators] = useState<EmulatorInfo[]>([]);
  const [folders, setFolders] = useState<RomFolder[]>([]);
  const [defaults, setDefaults] = useState<Record<string, string>>({});
  const [openGameId, setOpenGameId] = useState<number | null>(null);
  const [notice, setNotice] = useState<Notice | null>(null);

  const showError = useCallback(
    (text: string) => setNotice({ kind: "error", text }),
    [],
  );
  const showInfo = useCallback(
    (text: string) => setNotice({ kind: "info", text }),
    [],
  );

  const refresh = useCallback(async () => {
    try {
      const [g, e, f, d] = await Promise.all([
        api.listGames(),
        api.listEmulators(),
        api.listFolders(),
        api.getSystemDefaults(),
      ]);
      setGames(g);
      setEmulators(e);
      setFolders(f);
      setDefaults(d);
    } catch (err) {
      showError(String(err));
    }
  }, [showError]);

  useEffect(() => {
    void refresh();
  }, [refresh]);

  // The backend emits this when an emulator process ends.
  useEffect(() => {
    const unlisten = listen<GameExited>("game-exited", (ev) => {
      const { exitCode, seconds } = ev.payload;
      if (exitCode !== null && exitCode !== 0) {
        showError(
          `The emulator exited with code ${exitCode} after ${seconds}s. Open the game to read its log.`,
        );
      } else {
        showInfo(`Session ended after ${seconds}s.`);
      }
      void refresh();
    });
    return () => {
      void unlisten.then((f) => f());
    };
  }, [refresh, showError, showInfo]);

  const play = useCallback(
    async (gameId: number) => {
      try {
        await api.launchGame(gameId);
        showInfo("Launching…");
      } catch (err) {
        showError(String(err));
      }
    },
    [showError, showInfo],
  );

  const openGame = games.find((g) => g.id === openGameId) ?? null;

  return (
    <div className="app">
      <nav className="nav">
        <span className="brand">Xtra-Gme</span>
        {(["library", "emulators", "settings"] as Tab[]).map((t) => (
          <button
            key={t}
            className={tab === t ? "active" : ""}
            onClick={() => setTab(t)}
          >
            {t[0].toUpperCase() + t.slice(1)}
          </button>
        ))}
      </nav>

      {notice && (
        <div className={`notice ${notice.kind}`}>
          <span>{notice.text}</span>
          <button onClick={() => setNotice(null)}>Dismiss</button>
        </div>
      )}

      <main className="main">
        {tab === "library" && (
          <LibraryView
            games={games}
            onOpen={setOpenGameId}
            onPlay={play}
            onGoSettings={() => setTab("settings")}
          />
        )}
        {tab === "emulators" && (
          <EmulatorsView
            emulators={emulators}
            onChanged={refresh}
            onError={showError}
            onInfo={showInfo}
          />
        )}
        {tab === "settings" && (
          <SettingsView
            folders={folders}
            emulators={emulators}
            defaults={defaults}
            onChanged={refresh}
            onError={showError}
            onInfo={showInfo}
          />
        )}
      </main>

      {openGame && (
        <GameDialog
          game={openGame}
          emulators={emulators}
          onClose={() => setOpenGameId(null)}
          onPlay={play}
          onChanged={refresh}
          onError={showError}
        />
      )}
    </div>
  );
}
