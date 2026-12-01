import { useMemo, useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { api } from "../api";
import type { CoverInfo, CoverJobEvent, Game } from "../types";
import Cover, { invalidateCover } from "./Cover";

/** Consoles the app can identify and fetch box art for on its own (so far). */
const AUTO_SYSTEMS = new Set([
  "nes",
  "snes",
  "gb",
  "gbc",
  "gba",
  "n64",
  "nds",
  "genesis",
  "mastersystem",
]);

interface Props {
  games: Game[];
  info: Record<number, CoverInfo>;
  coversAuto: boolean | null;
  job: CoverJobEvent | null;
  coverVersion: number;
  onSetAuto: (on: boolean) => void;
  onChanged: () => void;
  onError: (msg: string) => void;
  onInfo: (msg: string) => void;
}

function describe(g: Game, i: CoverInfo | undefined, auto: boolean | null): string {
  if (i?.hidden) return "Cover hidden";
  if (i?.source === "custom") return "Your image";
  if (i?.source === "auto") return `Automatic: ${i.matchedName ?? "matched"}`;
  if (!AUTO_SYSTEMS.has(g.system)) {
    return "Automatic covers aren't available for this console yet. Choose your own image.";
  }
  if (i?.state === "unmatched") {
    return i.matchedName
      ? `Recognized as "${i.matchedName}", but no box art exists for it`
      : "Couldn't identify this game";
  }
  if (i?.state === "failed") return "Couldn't reach the server. Will try again.";
  return auto ? "Looking for a cover…" : "No cover yet";
}

export default function CoversSection({
  games,
  info,
  coversAuto,
  job,
  coverVersion,
  onSetAuto,
  onChanged,
  onError,
  onInfo,
}: Props) {
  const [query, setQuery] = useState("");
  const [limit, setLimit] = useState(30);

  const shown = useMemo(() => {
    const q = query.trim().toLowerCase();
    return games.filter((g) => g.title.toLowerCase().includes(q));
  }, [games, query]);

  const choose = async (g: Game) => {
    try {
      const path = await open({
        multiple: false,
        directory: false,
        filters: [{ name: "Images", extensions: ["png", "jpg", "jpeg"] }],
      });
      if (typeof path !== "string") return;
      await api.setCustomCover(g.id, path);
      invalidateCover(g.id);
      onChanged();
    } catch (err) {
      onError(String(err));
    }
  };

  const reset = async (g: Game) => {
    try {
      await api.resetCover(g.id);
      invalidateCover(g.id);
      onChanged();
    } catch (err) {
      onError(String(err));
    }
  };

  const toggleHidden = async (g: Game, hidden: boolean) => {
    try {
      await api.setCoverHidden(g.id, hidden);
      invalidateCover(g.id);
      onChanged();
    } catch (err) {
      onError(String(err));
    }
  };

  const lookAgain = async () => {
    try {
      await api.retryCovers();
      onInfo("Looking again for games without a cover…");
    } catch (err) {
      onError(String(err));
    }
  };

  const lookNow = async () => {
    try {
      await api.startCoverJob();
      onInfo("Looking for covers…");
    } catch (err) {
      onError(String(err));
    }
  };

  return (
    <>
      <h2>Game covers</h2>
      <label className="switchrow">
        <input
          type="checkbox"
          checked={coversAuto === true}
          onChange={(e) => onSetAuto(e.target.checked)}
        />
        <span>
          <strong>Download cover art automatically</strong>
          <br />
          <span className="muted">
            Each cartridge game (NES, SNES, Game Boy family, GBA, N64, DS, Genesis,
            Master System) is identified from its file, which gives the exact
            version and region, and its box art is fetched from libretro's public
            collection on GitHub. This sends game names to GitHub. PlayStation,
            GameCube, Wii and PSP games aren't identified yet; give those your own
            image below.
          </span>
        </span>
      </label>
      <div className="toolbar">
        <button onClick={() => void lookNow()} disabled={coversAuto !== true}>
          Look for missing covers now
        </button>
        <button onClick={() => void lookAgain()} disabled={coversAuto !== true}>
          Look again for games with no match
        </button>
        {job?.running && (
          <span className="muted">
            Finding covers… {job.done} of {job.total}
          </span>
        )}
      </div>

      {games.length === 0 ? (
        <p className="muted">Add games to the library to manage their covers here.</p>
      ) : (
        <>
          <div className="toolbar">
            <input
              placeholder="Search games…"
              value={query}
              onChange={(e) => {
                setQuery(e.target.value);
                setLimit(30);
              }}
            />
            <span className="muted">
              {shown.length} game{shown.length === 1 ? "" : "s"}
            </span>
          </div>
          {shown.slice(0, limit).map((g) => {
            const i = info[g.id];
            return (
              <div key={g.id} className="coverrow">
                <Cover game={g} version={coverVersion} small />
                <div className="info">
                  <strong>{g.title}</strong>
                  <div className="muted">
                    {g.systemName} · {describe(g, i, coversAuto)}
                  </div>
                </div>
                <div className="btns">
                  <button onClick={() => void choose(g)}>Choose image…</button>
                  {(i?.source === "custom" || i?.hidden) && (
                    <button onClick={() => void reset(g)}>Reset</button>
                  )}
                  {i?.hidden ? (
                    <button onClick={() => void toggleHidden(g, false)}>Show cover</button>
                  ) : (
                    i?.source !== "none" &&
                    i !== undefined && (
                      <button onClick={() => void toggleHidden(g, true)}>Hide cover</button>
                    )
                  )}
                </div>
              </div>
            );
          })}
          {shown.length > limit && (
            <div className="toolbar">
              <button onClick={() => setLimit((l) => l + 30)}>
                Show more ({shown.length - limit} left)
              </button>
            </div>
          )}
        </>
      )}
    </>
  );
}
