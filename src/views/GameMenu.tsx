import { useEffect, useRef, useState, type MouseEvent } from "react";
import type { Game, GameActions } from "../types";

interface Props {
  game: Game;
  actions: GameActions;
}

/** The three-dots button on a game card, and the menu it opens. */
export default function GameMenu({ game, actions }: Props) {
  const [open, setOpen] = useState(false);
  const ref = useRef<HTMLDivElement>(null);

  // Close on a click elsewhere, or Escape.
  useEffect(() => {
    if (!open) return;
    const onDown = (e: globalThis.MouseEvent) => {
      if (!ref.current?.contains(e.target as Node)) setOpen(false);
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") setOpen(false);
    };
    document.addEventListener("mousedown", onDown);
    document.addEventListener("keydown", onKey);
    return () => {
      document.removeEventListener("mousedown", onDown);
      document.removeEventListener("keydown", onKey);
    };
  }, [open]);

  // Menu clicks must not also open the game's details.
  const run = (fn: () => void) => (e: MouseEvent) => {
    e.stopPropagation();
    setOpen(false);
    fn();
  };

  const pinned = game.pinnedAt !== null;

  return (
    <div className="gmenu" ref={ref} onClick={(e) => e.stopPropagation()}>
      <button
        className="kebab"
        aria-haspopup="menu"
        aria-expanded={open}
        aria-label={`Options for ${game.title}`}
        title="More options"
        onClick={() => setOpen((o) => !o)}
      >
        <svg width="16" height="16" viewBox="0 0 16 16" aria-hidden="true">
          <circle cx="8" cy="3" r="1.7" fill="currentColor" />
          <circle cx="8" cy="8" r="1.7" fill="currentColor" />
          <circle cx="8" cy="13" r="1.7" fill="currentColor" />
        </svg>
      </button>
      {open && (
        <div className="menu" role="menu">
          <button role="menuitem" onClick={run(() => actions.onChangeIcon(game))}>
            Change icon…
          </button>
          {actions.hasCustomCover(game.id) && (
            <button role="menuitem" onClick={run(() => actions.onResetIcon(game))}>
              Use automatic icon
            </button>
          )}
          <button role="menuitem" onClick={run(() => actions.onTogglePin(game))}>
            {pinned ? "Unpin from Home" : "Pin to Home"}
          </button>
          <button
            role="menuitem"
            className="danger"
            onClick={run(() => actions.onRemove(game))}
          >
            Remove from library…
          </button>
        </div>
      )}
    </div>
  );
}
