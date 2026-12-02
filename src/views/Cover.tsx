import { useEffect, useState, type CSSProperties } from "react";
import { api } from "../api";
import { systemColor } from "../theme/prefs";
import type { Game } from "../types";

// Covers are fetched lazily, once each, and remembered until something changes.
const cache = new Map<number, string | null>();
const inflight = new Map<number, Promise<string | null>>();

export function invalidateCover(id?: number): void {
  if (id === undefined) {
    cache.clear();
    inflight.clear();
  } else {
    cache.delete(id);
    inflight.delete(id);
  }
}

async function loadCover(id: number): Promise<string | null> {
  if (cache.has(id)) return cache.get(id) ?? null;
  let p = inflight.get(id);
  if (!p) {
    p = api
      .getCover(id)
      .catch(() => null)
      .then((src) => {
        cache.set(id, src);
        inflight.delete(id);
        return src;
      });
    inflight.set(id, p);
  }
  return p;
}

interface Props {
  game: Game;
  /** Changes whenever covers may have changed, so the image reloads. */
  version: number;
  small?: boolean;
  large?: boolean;
}

/** A game's cover image, or a console-colored placeholder if it has none. */
export default function Cover({ game, version, small, large }: Props) {
  const [src, setSrc] = useState<string | null | undefined>(cache.get(game.id));

  useEffect(() => {
    let alive = true;
    void loadCover(game.id).then((s) => {
      if (alive) setSrc(s);
    });
    return () => {
      alive = false;
    };
  }, [game.id, version]);

  const cls = `cover${small ? " small" : ""}${large ? " large" : ""}`;
  if (src) {
    // The whole image is always visible and centered. Any leftover space is
    // filled with a blurred, dimmed copy of the same picture.
    return (
      <div className={`${cls} frame`} style={{ "--bg": `url("${src}")` } as CSSProperties}>
        <img src={src} alt="" loading="lazy" draggable={false} />
      </div>
    );
  }
  const style = { "--sys": systemColor(game.system) } as CSSProperties;
  return (
    <div className={`${cls} ph`} style={style} aria-hidden="true">
      {small ? "" : game.systemName}
    </div>
  );
}
