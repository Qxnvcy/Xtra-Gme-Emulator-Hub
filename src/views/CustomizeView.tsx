import type { ReactNode } from "react";
import {
  DEFAULT_PREFS,
  FONTS,
  THEMES,
  effectiveFont,
  fontInfo,
  type FontChoice,
  type UiPrefs,
} from "../theme/prefs";

interface Props {
  prefs: UiPrefs;
  onChange: (patch: Partial<UiPrefs>) => void;
  onPreviewLoading: () => void;
  /** Extra sections (the game covers manager) shown after the extras. */
  children?: ReactNode;
}

export default function CustomizeView({ prefs, onChange, onPreviewLoading, children }: Props) {
  const themeFont = fontInfo(THEMES.find((t) => t.id === prefs.theme)?.font ?? "plain");
  const active = effectiveFont(prefs);

  const fontRows: { choice: FontChoice; name: string; blurb: string; family: string; scale: number }[] = [
    {
      choice: "auto",
      name: "Match the theme",
      blurb: `Uses ${themeFont.name} with this theme.`,
      family: themeFont.family,
      scale: themeFont.scale,
    },
    ...FONTS.map((f) => ({
      choice: f.id as FontChoice,
      name: f.name,
      blurb: f.blurb,
      family: f.family,
      scale: f.scale,
    })),
  ];

  return (
    <>
      <h2>Theme</h2>
      <p className="muted">Pick a look. It applies right away and is remembered.</p>
      <div className="tiles">
        {THEMES.map((t) => (
          <button
            key={t.id}
            className={`tile ${prefs.theme === t.id ? "on" : ""}`}
            onClick={() => onChange({ theme: t.id })}
            aria-pressed={prefs.theme === t.id}
          >
            <span className="swatch">
              {t.swatch.map((c, i) => (
                <span key={i} style={{ background: c }} />
              ))}
            </span>
            <strong>{t.name}</strong>
            <span className="muted" style={{ fontFamily: "var(--font-body)", textTransform: "none", letterSpacing: 0 }}>
              {t.blurb}
            </span>
          </button>
        ))}
      </div>

      <h2>Font for titles and buttons</h2>
      <p className="muted">
        Body text always stays a plain, easy-to-read font. Currently using{" "}
        <strong>{active.name}</strong>.
      </p>
      {fontRows.map((f) => (
        <button
          key={f.choice}
          className={`fontrow ${prefs.font === f.choice ? "on" : ""}`}
          onClick={() => onChange({ font: f.choice })}
          aria-pressed={prefs.font === f.choice}
        >
          <span>
            <strong style={{ fontFamily: "var(--font-body)", textTransform: "none", letterSpacing: 0 }}>
              {f.name}
            </strong>
            <br />
            <span className="muted" style={{ fontFamily: "var(--font-body)", textTransform: "none", letterSpacing: 0 }}>
              {f.blurb}
            </span>
          </span>
          <span
            className="sample"
            style={{
              fontFamily: f.family,
              fontSize: `max(11px, ${(20 * f.scale).toFixed(1)}px)`,
              textTransform: "none",
              letterSpacing: 0,
            }}
          >
            Xtra-Gme PLAY
          </span>
        </button>
      ))}

      <h2>Extras</h2>
      <label className="switchrow">
        <input
          type="checkbox"
          checked={prefs.consoleColors}
          onChange={(e) => onChange({ consoleColors: e.target.checked })}
        />
        <span>
          <strong>Color-code consoles</strong>
          <br />
          <span className="muted">
            Game cards, filters and the setup list get a stripe in each console's
            color (NES red, GBA indigo, PS1 grey, and so on).
          </span>
        </span>
      </label>
      <label className="switchrow">
        <input
          type="checkbox"
          checked={prefs.crtEffects}
          onChange={(e) => onChange({ crtEffects: e.target.checked })}
        />
        <span>
          <strong>Scanlines and glow</strong>
          <br />
          <span className="muted">
            CRT-style lines and soft glow on the themes that have them (Arcade
            neon, Handheld LCD, PS1 / Dreamcast). Turn off for easier reading.
          </span>
        </span>
      </label>
      <label className="switchrow">
        <input
          type="checkbox"
          checked={prefs.bootAnimation}
          onChange={(e) => onChange({ bootAnimation: e.target.checked })}
        />
        <span>
          <strong>Loading screen</strong>
          <br />
          <span className="muted">
            Shows a loading screen with a progress bar while the app opens, then
            fades into Home. Click or press any key to skip it. It's skipped
            automatically if Windows is set to reduce motion.
          </span>
        </span>
      </label>
      <div className="toolbar">
        <button onClick={onPreviewLoading}>Preview loading screen</button>
        <button onClick={() => onChange({ ...DEFAULT_PREFS })}>Reset appearance to defaults</button>
      </div>

      {children}
    </>
  );
}
