import { useEffect, useRef, useState } from "react";

/** Number of startup steps the app reports (see App.tsx). */
export const LOADING_STEPS = 4;
const MIN_VISIBLE_MS = 1200;
const BLOCKS = 20;
const LABELS = [
  "Starting up",
  "Loading your library",
  "Scanning your game folders",
  "Looking for covers",
  "Ready",
];

interface Props {
  /** How many startup steps have finished (0 to LOADING_STEPS). */
  step: number;
  onFinished: () => void;
}

/**
 * Shown while the app starts. The bar follows the real startup work and eases
 * toward each step so it never looks stuck. Click or press any key to skip.
 */
export default function LoadingScreen({ step, onFinished }: Props) {
  const startedAt = useRef(performance.now());
  const [shown, setShown] = useState(0);
  const [fading, setFading] = useState(false);
  const done = step >= LOADING_STEPS;

  // Ease the bar toward where the real work has got to.
  useEffect(() => {
    const id = window.setInterval(() => {
      setShown((s) => {
        const target = done ? 1 : Math.min((step + 0.85) / LOADING_STEPS, 0.97);
        if (s >= target) return s;
        return Math.min(target, s + (done ? 0.04 : 0.03));
      });
    }, 50);
    return () => window.clearInterval(id);
  }, [step, done]);

  // Once everything is loaded, hold briefly (so it never just flashes), then fade out.
  useEffect(() => {
    if (!done || shown < 1) return;
    const wait = Math.max(0, MIN_VISIBLE_MS - (performance.now() - startedAt.current));
    const fadeTimer = window.setTimeout(() => setFading(true), wait + 150);
    const endTimer = window.setTimeout(onFinished, wait + 150 + 320);
    return () => {
      window.clearTimeout(fadeTimer);
      window.clearTimeout(endTimer);
    };
  }, [done, shown, onFinished]);

  // Skip with any key, and never trap the user if something hangs.
  useEffect(() => {
    const skip = () => onFinished();
    window.addEventListener("keydown", skip);
    const safety = window.setTimeout(onFinished, 20000);
    return () => {
      window.removeEventListener("keydown", skip);
      window.clearTimeout(safety);
    };
  }, [onFinished]);

  const percent = Math.round(shown * 100);
  const filled = Math.round(shown * BLOCKS);

  return (
    <div
      className={`boot ${fading ? "fade" : ""}`}
      onClick={onFinished}
      role="progressbar"
      aria-label="Loading"
      aria-valuemin={0}
      aria-valuemax={100}
      aria-valuenow={percent}
    >
      <div className="logo">XTRA-GME</div>
      <div className="loadwrap">
        <div className="loadbar" aria-hidden="true">
          {Array.from({ length: BLOCKS }, (_, i) => (
            <span key={i} className={i < filled ? "on" : ""} />
          ))}
        </div>
        <div className="loadtext">
          <span>
            {LABELS[Math.min(step, LOADING_STEPS)]}
            {done ? "" : "…"}
          </span>
          <span>{percent}%</span>
        </div>
      </div>
    </div>
  );
}
