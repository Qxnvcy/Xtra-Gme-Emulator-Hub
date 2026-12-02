import type { CSSProperties } from "react";
import { formatPlaytime } from "../format";
import { systemColor } from "../theme/prefs";
import type { Game, GameActions } from "../types";
import Cover from "./Cover";
import GameMenu from "./GameMenu";

interface Props {
  game: Game;
  coverVersion: number;
  actions: GameActions;
  onOpen: (id: number) => void;
  onPlay: (id: number) => void;
  /** Show the play-time line (the Library does; Home's compact rows don't). */
  showPlaytime?: boolean;
}

/** One game: title, cover, console, play button, and its three-dots menu. */
export default function GameCard({
  game,
  coverVersion,
  actions,
  onOpen,
  onPlay,
  showPlaytime,
}: Props) {
  const style = { "--sys": systemColor(game.system) } as CSSProperties;
  return (
    <div
      className="card"
      data-sys={game.system}
      style={style}
      onClick={() => onOpen(game.id)}
    >
      <GameMenu game={game} actions={actions} />
      <div className="card-title">
        {game.pinnedAt !== null && (
          <span className="pin" title="Pinned to Home" aria-label="Pinned to Home">
            ★{" "}
          </span>
        )}
        {game.title}
      </div>
      <Cover game={game} version={coverVersion} />
      <div className="card-sub">{game.systemName}</div>
      {showPlaytime && <div className="card-sub">{formatPlaytime(game.playSeconds)}</div>}
      <button
        className="primary"
        onClick={(e) => {
          e.stopPropagation();
          onPlay(game.id);
        }}
      >
        Play
      </button>
    </div>
  );
}
