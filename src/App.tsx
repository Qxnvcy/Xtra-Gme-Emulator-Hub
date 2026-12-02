import { useCallback, useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import { api } from "./api";
import type {
  CoverInfo,
  CoverJobEvent,
  DropProgress,
  EmulatorInfo,
  Game,
  GameActions,
  GameExited,
  HubFolderKind,
  ChooseEmulator,
  NeedEmulator,
  Notice,
  RomFolder,
} from "./types";
import ChooseEmulatorDialog from "./views/ChooseEmulatorDialog";
import InstallPrompt from "./views/InstallPrompt";
import CoversSection from "./views/CoversSection";
import HomeView from "./views/HomeView";
import { summarizeDrop, summarizeScan } from "./format";
import DropOverlay from "./views/DropOverlay";
import { invalidateCover } from "./views/Cover";
import LibraryView from "./views/LibraryView";
import GameDialog from "./views/GameDialog";
import EmulatorsView from "./views/EmulatorsView";
import SettingsView from "./views/SettingsView";
import BugReportView from "./views/BugReportView";
import UpdatesDialog from "./views/UpdatesDialog";
import SetupDialog from "./views/SetupDialog";
import DownloadsButton from "./views/DownloadsButton";
import { startDownloadTracking } from "./downloads";
import CustomizeView from "./views/CustomizeView";
import LoadingScreen, { LOADING_STEPS } from "./views/LoadingScreen";
import {
  DEFAULT_PREFS,
  applyPrefs,
  parsePrefs,
  prefersReducedMotion,
  type UiPrefs,
} from "./theme/prefs";

type Tab = "home" | "library" | "emulators" | "settings" | "customize" | "bug";

const TABS: { id: Tab; label: string }[] = [
  { id: "home", label: "Home" },
  { id: "library", label: "Library" },
  { id: "emulators", label: "Emulators" },
  { id: "settings", label: "Settings" },
  { id: "customize", label: "Customization" },
  { id: "bug", label: "Report a bug" },
];

export default function App() {
  const [tab, setTab] = useState<Tab>("home");
  const [refreshing, setRefreshing] = useState(false);
  const [games, setGames] = useState<Game[]>([]);
  const [removed, setRemoved] = useState<Game[]>([]);
  const [confirmRemove, setConfirmRemove] = useState<Game | null>(null);
  const [pickEmu, setPickEmu] = useState<{ game: Game; choose: ChooseEmulator } | null>(null);
  const [needEmu, setNeedEmu] = useState<{ game: Game; need: NeedEmulator } | null>(null);
  const [emulators, setEmulators] = useState<EmulatorInfo[]>([]);
  const [folders, setFolders] = useState<RomFolder[]>([]);
  const [defaults, setDefaults] = useState<Record<string, string>>({});
  const [openGameId, setOpenGameId] = useState<number | null>(null);
  const [notice, setNotice] = useState<Notice | null>(null);
  const [showSetup, setShowSetup] = useState(false);
  const [updateItems, setUpdateItems] = useState<EmulatorInfo[] | null>(null);
  const [prefs, setPrefs] = useState<UiPrefs>(DEFAULT_PREFS);
  // The loading screen starts visible so the app never flashes half-built;
  // it hides itself right away if the user has turned it off.
  const [loading, setLoading] = useState({ show: true, step: 0 });
  const advance = useCallback(
    (step: number) =>
      setLoading((l) => (l.show ? { ...l, step: Math.max(l.step, step) } : l)),
    [],
  );
  const finishLoading = useCallback(() => setLoading({ show: false, step: 0 }), []);
  // Cover art: null = the user hasn't been asked about automatic download yet.
  const [coversAuto, setCoversAuto] = useState<boolean | null>(null);
  const [coverVersion, setCoverVersion] = useState(0);
  const [coverInfo, setCoverInfo] = useState<Record<number, CoverInfo>>({});
  const [coverJob, setCoverJob] = useState<CoverJobEvent | null>(null);
  // Drag and drop: how many items are hovering over the window, and copy progress.
  const [hovering, setHovering] = useState<number | null>(null);
  const [adding, setAdding] = useState<DropProgress | null>(null);

  const showError = useCallback(
    (text: string) => setNotice({ kind: "error", text }),
    [],
  );

  const refreshCoverInfo = useCallback(async () => {
    try {
      const list = await api.listCoverInfo();
      setCoverInfo(Object.fromEntries(list.map((c) => [c.gameId, c])));
    } catch {
      /* the covers list is optional; ignore */
    }
  }, []);

  const bumpCovers = useCallback(() => {
    setCoverVersion((v) => v + 1);
    void refreshCoverInfo();
  }, [refreshCoverInfo]);

  useEffect(() => {
    void api.getCoversAuto().then(setCoversAuto).catch(() => undefined);
    void refreshCoverInfo();
  }, [refreshCoverInfo]);

  useEffect(() => {
    startDownloadTracking();
  }, []);

  // The tray icon's right-click menu can jump to a screen.
  useEffect(() => {
    const u = listen<string>("navigate", (ev) => {
      if (ev.payload === "home" || ev.payload === "library") setTab(ev.payload);
    });
    return () => {
      void u.then((f) => f());
    };
  }, []);

  // The background lookup tells us when a game's cover changes, and its progress.
  useEffect(() => {
    const u1 = listen<{ gameId: number }>("covers-updated", (ev) => {
      invalidateCover(ev.payload.gameId);
      bumpCovers();
    });
    const u2 = listen<CoverJobEvent>("covers-job", (ev) => setCoverJob(ev.payload));
    return () => {
      void u1.then((f) => f());
      void u2.then((f) => f());
    };
  }, [bumpCovers]);

  const answerCovers = async (on: boolean) => {
    try {
      await api.setCoversAuto(on);
      setCoversAuto(on);
    } catch (err) {
      showError(String(err));
    }
  };

  // Appearance: load what was saved, apply it to the page, save every change.
  useEffect(() => {
    applyPrefs(prefs);
  }, [prefs]);

  useEffect(() => {
    void (async () => {
      try {
        const saved = parsePrefs(await api.getUiPrefs());
        setPrefs(saved);
        if (!saved.bootAnimation || prefersReducedMotion()) finishLoading();
        else advance(1);
      } catch {
        /* keep the defaults if the saved choices can't be read */
        advance(1);
      }
    })();
  }, [advance, finishLoading]);

  // "Preview loading screen" in Customization: a short simulated start.
  const previewLoading = () => {
    setLoading({ show: true, step: 0 });
    [1, 2, 3, 4].forEach((n) => window.setTimeout(() => advance(n), n * 500));
  };

  const updatePrefs = (patch: Partial<UiPrefs>) => {
    const next = { ...prefs, ...patch };
    setPrefs(next);
    api.setUiPrefs(JSON.stringify(next)).catch((err) => showError(String(err)));
  };
  const showInfo = useCallback(
    (text: string) => setNotice({ kind: "info", text }),
    [],
  );

  const refresh = useCallback(async () => {
    try {
      const [g, e, f, d, rm] = await Promise.all([
        api.listGames(),
        api.listEmulators(),
        api.listFolders(),
        api.getSystemDefaults(),
        api.listRemovedGames(),
      ]);
      setRemoved(rm);
      setGames(g);
      setEmulators(e);
      setFolders(f);
      setDefaults(d);
    } catch (err) {
      showError(String(err));
    }
  }, [showError]);

  // The top-bar Refresh button: rescan the game folders, reload everything,
  // and look for any covers that are still missing.
  const fullRefresh = useCallback(async () => {
    setRefreshing(true);
    try {
      const reports = await api.rescan();
      await refresh();
      void api.startCoverJob();
      showInfo(summarizeScan(reports));
    } catch (err) {
      showError(String(err));
    } finally {
      setRefreshing(false);
    }
  }, [refresh, showError, showInfo]);

  // The three-dots menu on game cards.
  const changeIcon = useCallback(
    async (g: Game) => {
      try {
        const path = await openDialog({
          multiple: false,
          directory: false,
          filters: [{ name: "Images", extensions: ["png", "jpg", "jpeg"] }],
        });
        if (typeof path !== "string") return;
        await api.setCustomCover(g.id, path);
        invalidateCover(g.id);
        bumpCovers();
        showInfo(`Changed the icon for ${g.title}.`);
      } catch (err) {
        showError(String(err));
      }
    },
    [bumpCovers, showError, showInfo],
  );

  const resetIcon = useCallback(
    async (g: Game) => {
      try {
        await api.resetCover(g.id);
        invalidateCover(g.id);
        bumpCovers();
        showInfo(`${g.title} is using its automatic icon again.`);
      } catch (err) {
        showError(String(err));
      }
    },
    [bumpCovers, showError, showInfo],
  );

  const togglePin = useCallback(
    async (g: Game) => {
      const pin = g.pinnedAt === null;
      try {
        await api.setGamePinned(g.id, pin);
        await refresh();
        showInfo(pin ? `Pinned ${g.title} to Home.` : `Unpinned ${g.title} from Home.`);
      } catch (err) {
        showError(String(err));
      }
    },
    [refresh, showError, showInfo],
  );

  const doRemove = useCallback(async () => {
    const g = confirmRemove;
    setConfirmRemove(null);
    if (!g) return;
    try {
      await api.removeGame(g.id);
      await refresh();
      showInfo(`Removed ${g.title} from your library. You can restore it in Settings.`);
    } catch (err) {
      showError(String(err));
    }
  }, [confirmRemove, refresh, showError, showInfo]);

  const restoreGame = useCallback(
    async (gameId: number) => {
      try {
        await api.restoreGame(gameId);
        await refresh();
        void api.startCoverJob();
      } catch (err) {
        showError(String(err));
      }
    },
    [refresh, showError],
  );

  // Save a drag-and-drop order, then reload so every screen agrees.
  const saveOrder = useCallback(
    async (saving: Promise<void>) => {
      try {
        await saving;
      } catch (err) {
        showError(String(err));
      }
      await refresh();
    },
    [refresh, showError],
  );

  const gameActions: GameActions = {
    hasCustomCover: (id) => coverInfo[id]?.source === "custom",
    onChangeIcon: (g) => void changeIcon(g),
    onResetIcon: (g) => void resetIcon(g),
    onTogglePin: (g) => void togglePin(g),
    onRemove: (g) => setConfirmRemove(g),
  };

  // Files dropped on the window are copied into the Games folder, then the
  // library is refreshed so they show up straight away.
  const handleDrop = useCallback(
    async (paths: string[]) => {
      if (paths.length === 0) return;
      setAdding({ name: "", done: 0, total: 0 });
      try {
        const report = await api.addDropped(paths);
        setAdding(null);
        if (report.copied.length > 0) {
          await api.rescan();
          await refresh();
          void api.startCoverJob();
        }
        setNotice(summarizeDrop(report));
      } catch (err) {
        setAdding(null);
        showError(String(err));
      }
    },
    [refresh, showError],
  );

  useEffect(() => {
    let cancelled = false;
    let unlisten: (() => void) | undefined;
    // Drag and drop is a convenience: if it can't start, the rest of the app
    // must still work.
    try {
      getCurrentWebview()
        .onDragDropEvent((ev) => {
          const p = ev.payload;
          if (p.type === "enter") setHovering(p.paths.length);
          else if (p.type === "leave") setHovering(null);
          else if (p.type === "drop") {
            setHovering(null);
            void handleDrop(p.paths);
          }
        })
        .then((u) => {
          if (cancelled) u();
          else unlisten = u;
        })
        .catch(() => undefined);
    } catch {
      /* no drag and drop in this environment */
    }
    return () => {
      cancelled = true;
      unlisten?.();
    };
  }, [handleDrop]);

  useEffect(() => {
    const u = listen<DropProgress>("drop-progress", (ev) => {
      setAdding((cur) => (cur ? ev.payload : cur));
    });
    return () => {
      void u.then((f) => f());
    };
  }, []);

  // Look for newer emulator releases (if the user hasn't turned that off) and
  // show the "Update now" box when something needs attention. Releases the hub
  // can't install yet are only mentioned once per version.
  const checkForUpdates = useCallback(async () => {
    try {
      if (!(await api.getUpdateCheck())) return;
      await api.checkEmulatorUpdates();
      const list = await api.listEmulators();
      setEmulators(list);
      let seen: string[] = [];
      try {
        seen = JSON.parse(localStorage.getItem("xg-updates-seen") ?? "[]");
      } catch {
        seen = [];
      }
      const items = list.filter(
        (e) =>
          e.installed &&
          ((e.updateAvailable && e.hasSource) ||
            e.upstreamInstallable ||
            (e.upstreamVersion && !seen.includes(`${e.id}:${e.upstreamVersion}`))),
      );
      if (items.length > 0) setUpdateItems(items);
    } catch (err) {
      console.error("update check failed", err);
    }
  }, []);

  const closeUpdates = useCallback(() => {
    setUpdateItems((items) => {
      if (items) {
        let seen: string[] = [];
        try {
          seen = JSON.parse(localStorage.getItem("xg-updates-seen") ?? "[]");
        } catch {
          seen = [];
        }
        for (const e of items) {
          if (e.upstreamVersion) seen.push(`${e.id}:${e.upstreamVersion}`);
        }
        localStorage.setItem("xg-updates-seen", JSON.stringify(seen.slice(-200)));
      }
      return null;
    });
  }, []);

  // On startup: show what we have, tell the user if the hub couldn't be
  // created next to the exe, then scan the built-in Games folder.
  useEffect(() => {
    void (async () => {
      await refresh();
      advance(2);
      try {
        if (!(await api.getSetupDone())) setShowSetup(true);
        const hub = await api.hubInfo();
        if (hub.fellBack) {
          showError(
            `Xtra-Gme couldn't write to its own folder, so it is using ${hub.root} instead. Move the app to a normal folder (like Downloads or Documents) to keep everything together.`,
          );
        }
        await api.rescan();
        await refresh();
        advance(3);
        void api.startCoverJob();
        void checkForUpdates();
      } catch (err) {
        showError(String(err));
      } finally {
        advance(LOADING_STEPS);
      }
    })();
  }, [refresh, showError, advance, checkForUpdates]);

  const openFolder = useCallback(
    async (kind: HubFolderKind) => {
      try {
        await api.openFolder(kind);
      } catch (err) {
        showError(String(err));
      }
    },
    [showError],
  );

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
    async (gameId: number, emulator?: string, remember?: boolean) => {
      try {
        const result = await api.launchGame(gameId, emulator, remember);
        const game = games.find((g) => g.id === gameId);
        if (result.needs) {
          // The emulator isn't installed: ask whether to download it.
          if (game) setNeedEmu({ game, need: result.needs });
        } else if (result.choose) {
          // Several emulators can run it: let the user decide.
          if (game) setPickEmu({ game, choose: result.choose });
        } else {
          showInfo("Launching…");
        }
      } catch (err) {
        showError(String(err));
      }
    },
    [games, showError, showInfo],
  );

  const openGame = games.find((g) => g.id === openGameId) ?? null;

  return (
    <div className="app">
      <nav className="nav">
        <span className="brand">Xtra-Gme</span>
        {TABS.map((t) => (
          <button
            key={t.id}
            className={tab === t.id ? "active" : ""}
            onClick={() => setTab(t.id)}
          >
            {t.label}
          </button>
        ))}
        <span className="spacer" />
        <button
          className={`refresh ${refreshing ? "busy" : ""}`}
          onClick={() => void fullRefresh()}
          disabled={refreshing}
          title="Rescan your game folders and reload the library"
        >
          <span className="spin" aria-hidden="true">
            ↻
          </span>
          {refreshing ? "Refreshing…" : "Refresh"}
        </button>
      </nav>

      {notice && (
        <div className={`notice ${notice.kind}`}>
          <span>{notice.text}</span>
          <button onClick={() => setNotice(null)}>Dismiss</button>
        </div>
      )}

      <main className="main">
        {tab === "home" && (
          <HomeView
            actions={gameActions}
            games={games}
            emulators={emulators}
            coverVersion={coverVersion}
            refreshing={refreshing}
            onPlay={play}
            onOpen={setOpenGameId}
            onRefresh={() => void fullRefresh()}
            onOpenGames={() => void openFolder("games")}
            onRunSetup={() => setShowSetup(true)}
            onGoLibrary={() => setTab("library")}
            onGoCustomize={() => setTab("customize")}
            onGoBug={() => setTab("bug")}
            onReorderPinned={(ids) => void saveOrder(api.setPinnedOrder(ids))}
          />
        )}
        {tab === "library" && (
          <LibraryView
            actions={gameActions}
            games={games}
            onOpen={setOpenGameId}
            onPlay={play}
            onGoSettings={() => setTab("settings")}
            onOpenGames={() => void openFolder("games")}
            coverVersion={coverVersion}
            coversAuto={coversAuto}
            onAnswerCovers={(on) => void answerCovers(on)}
            onReorder={(ids) => void saveOrder(api.setLibraryOrder(ids))}
          />
        )}
        {tab === "emulators" && (
          <EmulatorsView
            emulators={emulators}
            onOpenFolder={openFolder}
            onChanged={refresh}
            onError={showError}
            onInfo={showInfo}
          />
        )}
        {tab === "settings" && (
          <SettingsView
            removedGames={removed}
            onRestore={(id) => void restoreGame(id)}
            folders={folders}
            emulators={emulators}
            defaults={defaults}
            onRunSetup={() => setShowSetup(true)}
            onOpenFolder={openFolder}
            onChanged={refresh}
            onError={showError}
            onInfo={showInfo}
          />
        )}
        {tab === "bug" && <BugReportView onError={showError} onInfo={showInfo} />}
        {tab === "customize" && (
          <CustomizeView
            prefs={prefs}
            onChange={updatePrefs}
            onPreviewLoading={previewLoading}
          >
            <CoversSection
              games={games}
              info={coverInfo}
              coversAuto={coversAuto}
              job={coverJob}
              coverVersion={coverVersion}
              onSetAuto={(on) => void answerCovers(on)}
              onChanged={bumpCovers}
              onError={showError}
              onInfo={showInfo}
            />
          </CustomizeView>
        )}
      </main>

      <DropOverlay hovering={hovering} adding={adding} />

      {loading.show && <LoadingScreen step={loading.step} onFinished={finishLoading} />}

      {updateItems && (
        <UpdatesDialog
          items={updateItems}
          onClose={closeUpdates}
          onDone={() => {
            closeUpdates();
            showInfo("Emulators updated.");
            void refresh();
          }}
          onError={showError}
        />
      )}

      {pickEmu && (
        <ChooseEmulatorDialog
          game={pickEmu.game}
          choose={pickEmu.choose}
          onClose={() => setPickEmu(null)}
          onPick={(id, remember) => {
            const gameId = pickEmu.game.id;
            setPickEmu(null);
            void play(gameId, id, remember);
          }}
        />
      )}

      {needEmu && (
        <InstallPrompt
          game={needEmu.game}
          need={needEmu.need}
          onClose={() => setNeedEmu(null)}
          onError={showError}
          onOpenFolder={() => void openFolder("emulators")}
          onInstalled={() => {
            const gameId = needEmu.game.id;
            setNeedEmu(null);
            void refresh().then(() => play(gameId));
          }}
        />
      )}

      <DownloadsButton />

      {showSetup && (
        <SetupDialog
          emulators={emulators}
          onFinished={() => {
            setShowSetup(false);
            void refresh();
          }}
          onChanged={refresh}
          onOpenGames={() => void openFolder("games")}
        />
      )}

      {confirmRemove && (
        <div className="overlay" onClick={() => setConfirmRemove(null)}>
          <div
            className="dialog"
            style={{ width: "min(460px, 100%)" }}
            onClick={(e) => e.stopPropagation()}
          >
            <h2>Remove from library?</h2>
            <p>
              <strong>{confirmRemove.title}</strong> will disappear from your library
              and Home. Its file stays where it is, so nothing is deleted. You can bring
              it back from Settings, with its play time.
            </p>
            <div className="actions">
              <button onClick={() => setConfirmRemove(null)}>Cancel</button>
              <button className="danger" onClick={() => void doRemove()}>
                Remove
              </button>
            </div>
          </div>
        </div>
      )}

      {openGame && (
        <GameDialog
          game={openGame}
          emulators={emulators}
          onClose={() => setOpenGameId(null)}
          onPlay={play}
          onChanged={refresh}
          onError={showError}
          coverVersion={coverVersion}
        />
      )}
    </div>
  );
}
