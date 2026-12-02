import { useEffect, useRef, useState, type ReactNode } from "react";
import type { Game } from "../types";

interface Props {
  items: Game[];
  /** Dragging is only allowed when the whole list is on screen. */
  enabled: boolean;
  onReorder: (ids: number[]) => void;
  render: (game: Game) => ReactNode;
}

const MOVE_BEFORE_DRAG = 6; // pixels, so a normal click never starts a drag

/**
 * A grid of games that can be rearranged by dragging. It uses pointer events
 * (not the browser's drag and drop, which the window's file-drop handling
 * takes over), and shuffles the cards live as you drag.
 */
export default function SortableGrid({ items, enabled, onReorder, render }: Props) {
  const [order, setOrder] = useState<number[] | null>(null);
  const [dragId, setDragId] = useState<number | null>(null);
  const orderRef = useRef<number[] | null>(null);
  const justDragged = useRef(false);

  // A fresh list from the app (after saving) replaces the local order.
  useEffect(() => {
    setOrder(null);
    orderRef.current = null;
  }, [items]);

  const ids = order ?? items.map((g) => g.id);
  const byId = new Map(items.map((g) => [g.id, g]));

  const onPointerDown = (e: React.PointerEvent, id: number) => {
    if (!enabled || e.button !== 0) return;
    const t = e.target as HTMLElement;
    if (t.closest("button, a, input, select, textarea, .gmenu")) return;

    const el = e.currentTarget as HTMLElement;
    let ghost: HTMLElement | null = null;
    let offX = 0;
    let offY = 0;
    const startX = e.clientX;
    const startY = e.clientY;
    let dragging = false;
    let current = items.map((g) => g.id);

    const move = (ev: PointerEvent) => {
      if (!dragging) {
        if (Math.hypot(ev.clientX - startX, ev.clientY - startY) < MOVE_BEFORE_DRAG) return;
        dragging = true;
        setDragId(id);
        document.body.classList.add("reordering");
        // Pick the card up: a copy that follows the pointer.
        const r = el.getBoundingClientRect();
        offX = startX - r.left;
        offY = startY - r.top;
        ghost = el.cloneNode(true) as HTMLElement;
        ghost.classList.add("drag-ghost");
        ghost.style.width = `${r.width}px`;
        ghost.style.height = `${r.height}px`;
        document.body.appendChild(ghost);
      }
      if (ghost) {
        ghost.style.left = `${ev.clientX - offX}px`;
        ghost.style.top = `${ev.clientY - offY}px`;
      }
      const over = document
        .elementFromPoint(ev.clientX, ev.clientY)
        ?.closest<HTMLElement>("[data-gid]");
      const overId = over ? Number(over.dataset.gid) : NaN;
      if (!Number.isFinite(overId) || overId === id) return;
      const from = current.indexOf(id);
      const to = current.indexOf(overId);
      if (from < 0 || to < 0) return;
      const next = current.slice();
      next.splice(from, 1);
      next.splice(to, 0, id);
      current = next;
      orderRef.current = next;
      setOrder(next);
    };

    const up = () => {
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", up);
      window.removeEventListener("pointercancel", up);
      document.body.classList.remove("reordering");
      ghost?.remove();
      if (dragging) {
        justDragged.current = true;
        window.setTimeout(() => (justDragged.current = false), 0);
        setDragId(null);
        const saved = orderRef.current;
        if (saved) onReorder(saved);
      }
    };

    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", up);
    window.addEventListener("pointercancel", up);
  };

  return (
    <div className="grid">
      {ids.map((id) => {
        const g = byId.get(id);
        if (!g) return null;
        return (
          <div
            key={id}
            data-gid={id}
            className={`sortable${enabled ? " can-drag" : ""}${dragId === id ? " dragging" : ""}`}
            onPointerDown={(e) => onPointerDown(e, id)}
            onClickCapture={(e) => {
              if (justDragged.current) {
                e.stopPropagation();
                e.preventDefault();
              }
            }}
          >
            {render(g)}
          </div>
        );
      })}
    </div>
  );
}
