import { useMemo, type CSSProperties } from "react";
import { formatPlaytime } from "../format";
import { systemColor } from "../theme/prefs";
import type { EmulatorInfo, Game, GameActions } from "../types";
import Cover from "./Cover";
import GameCard from "./GameCard";

interface Props {
  actions: GameActions;
  games: Game[];
  emulators: EmulatorInfo[];
  coverVersion: number;
  refreshing: boolean;
  onPlay: (id: number) => void;
  onOpen: (id: number) => void;
  onRefresh: () => void;
  onOpenGames: () => void;
  onRunSetup: () => void;
  onGoLibrary: () => void;
  onGoCustomize: () => void;
}

const sysStyle = (id: string): CSSProperties =>
  ({ "--sys": systemColor(id) }) as CSSProperties;

/** The launcher screen the app opens on. */
export default function HomeView({
  actions,
  games,
  emulators,
  coverVersion,
  refreshing,
  onPlay,
  onOpen,
  onRefresh,
  onOpenGames,
  onRunSetup,
  onGoLibrary,
  onGoCustomize,
}: Props) {
  const played = useMemo(
    () =>
      games
        .filter((g) => g.lastPlayed !== null)
        .sort((a, b) => (b.lastPlayed ?? 0) - (a.lastPlayed ?? 0)),
    [games],
  );
  const hero = played[0] ?? null;
  // Pinned games, in the order they were pinned.
  const pinned = useMemo(
    () =>
      games
        .filter((g) => g.pinnedAt !== null)
        .sort((a, b) => (a.pinnedAt ?? 0) - (b.pinnedAt ?? 0)),
    [games],
  );
  // Recently played, without repeating the hero or anything already pinned.
  const recent = played.filter((g) => g.id !== hero?.id && g.pinnedAt === null).slice(0, 6);
  const installed = emulators.filter((e) => e.installed).length;
  const totalSeconds = games.reduce((n, g) => n + g.playSeconds, 0);

  return (
    <>
      <div className="home-hero">
        {hero ? (
          <>
            <div className="hero-cover" style={sysStyle(hero.system)}>
              <Cover game={hero} version={coverVersion} large />
            </div>
            <div className="hero-info">
              <div className="muted">Continue playing</div>
              <div className="hero-title">{hero.title}</div>
              <div className="muted">
                {hero.systemName} · {formatPlaytime(hero.playSeconds)}
              </div>
              <div className="toolbar" style={{ marginTop: 14, marginBottom: 0 }}>
                <button className="primary" onClick={() => onPlay(hero.id)}>
                  Play
                </button>
                <button onClick={() => onOpen(hero.id)}>Details</button>
              </div>
            </div>
          </>
        ) : (
          <div className="hero-info">
            <div className="hero-title">Welcome to Xtra-Gme</div>
            <p className="muted" style={{ margin: "6px 0 0" }}>
              {games.length === 0
                ? "Put your own game files in the Games folder, then refresh. They'll show up here."
                : "You haven't played anything yet. Pick a game from your library to start."}
            </p>
            <div className="toolbar" style={{ marginTop: 14, marginBottom: 0 }}>
              {games.length === 0 ? (
                <button className="primary" onClick={onOpenGames}>
                  Open Games folder
                </button>
              ) : (
                <button className="primary" onClick={onGoLibrary}>
                  Open Library
                </button>
              )}
            </div>
          </div>
        )}
      </div>

      <div className="stats">
        <div className="stat">
          <b>{games.length}</b>
          <span className="muted">game{games.length === 1 ? "" : "s"} in your library</span>
        </div>
        <div className="stat">
          <b>
            {installed} of {emulators.length}
          </b>
          <span className="muted">emulators installed</span>
        </div>
        <div className="stat">
          <b>{totalSeconds > 0 ? formatPlaytime(totalSeconds) : "—"}</b>
          <span className="muted">total play time</span>
        </div>
      </div>

      {recent.length > 0 && (
        <>
          <h2>Recently played</h2>
          <div className="grid">
            {recent.map((g) => (
              <GameCard
                key={g.id}
                game={g}
                coverVersion={coverVersion}
                actions={actions}
                onOpen={onOpen}
                onPlay={onPlay}
              />
            ))}
          </div>
        </>
      )}

      <h2>Quick actions</h2>
      <div className="toolbar">
        <button className="primary" onClick={onRefresh} disabled={refreshing}>
          {refreshing ? "Refreshing…" : "Refresh library"}
        </button>
        <button onClick={onGoLibrary}>Browse library</button>
        <button onClick={onOpenGames}>Open Games folder</button>
        <button onClick={onRunSetup}>Set up emulators…</button>
        <button onClick={onGoCustomize}>Customize look</button>
      </div>

      {pinned.length > 0 && (
        <>
          <h2>Pinned</h2>
          <div className="grid">
            {pinned.map((g) => (
              <GameCard
                key={g.id}
                game={g}
                coverVersion={coverVersion}
                actions={actions}
                onOpen={onOpen}
                onPlay={onPlay}
              />
            ))}
          </div>
        </>
      )}
    </>
  );
}
