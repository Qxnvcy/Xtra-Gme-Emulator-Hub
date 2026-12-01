import { useMemo, useState } from "react";
import type { Game } from "../types";
import { formatPlaytime } from "../format";

interface Props {
  games: Game[];
  onOpen: (id: number) => void;
  onPlay: (id: number) => void;
  onGoSettings: () => void;
  onOpenGames: () => void;
}

export default function LibraryView({
  games,
  onOpen,
  onPlay,
  onGoSettings,
  onOpenGames,
}: Props) {
  const [system, setSystem] = useState<string>("all");
  const [query, setQuery] = useState("");

  const systems = useMemo(() => {
    const m = new Map<string, string>();
    games.forEach((g) => m.set(g.system, g.systemName));
    return [...m.entries()].sort((a, b) => a[1].localeCompare(b[1]));
  }, [games]);

  const shown = useMemo(() => {
    const q = query.trim().toLowerCase();
    return games.filter(
      (g) =>
        (system === "all" || g.system === system) &&
        g.title.toLowerCase().includes(q),
    );
  }, [games, system, query]);

  if (games.length === 0) {
    return (
      <div className="empty">
        <h2>No games yet</h2>
        <p>
          Drop your game files into the Games folder, or add another ROM folder
          in Settings. They'll show up here after a scan.
        </p>
        <div className="toolbar" style={{ justifyContent: "center" }}>
          <button className="primary" onClick={onOpenGames}>
            Open Games folder
          </button>
          <button onClick={onGoSettings}>Go to Settings</button>
        </div>
      </div>
    );
  }

  return (
    <>
      <div className="toolbar">
        <input
          placeholder="Search games…"
          value={query}
          onChange={(e) => setQuery(e.target.value)}
        />
        <button
          className={`chip ${system === "all" ? "active" : ""}`}
          onClick={() => setSystem("all")}
        >
          All ({games.length})
        </button>
        {systems.map(([id, name]) => (
          <button
            key={id}
            className={`chip ${system === id ? "active" : ""}`}
            onClick={() => setSystem(id)}
          >
            {name}
          </button>
        ))}
      </div>

      <div className="grid">
        {shown.map((g) => (
          <div key={g.id} className="card" onClick={() => onOpen(g.id)}>
            <div className="card-title">{g.title}</div>
            <div className="card-sub">{g.systemName}</div>
            <div className="card-sub">{formatPlaytime(g.playSeconds)}</div>
            <button
              className="primary"
              onClick={(e) => {
                e.stopPropagation();
                onPlay(g.id);
              }}
            >
              Play
            </button>
          </div>
        ))}
      </div>
      {shown.length === 0 && <p className="muted">No games match.</p>}
    </>
  );
}
