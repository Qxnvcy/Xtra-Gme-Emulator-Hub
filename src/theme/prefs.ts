import "./fonts";

export type ThemeId = "simple" | "neon" | "classic" | "lcd" | "dreamcast";
export type FontId =
  | "plain"
  | "press-start"
  | "silkscreen"
  | "pixelify"
  | "vt323"
  | "orbitron"
  | "audiowide";
/** "auto" means: use whichever font the chosen theme was designed with. */
export type FontChoice = "auto" | FontId;

export interface UiPrefs {
  theme: ThemeId;
  font: FontChoice;
  /** Colour-code consoles on cards, chips and the setup list. */
  consoleColors: boolean;
  /** Scanlines and glow, on the themes that have them. */
  crtEffects: boolean;
  /** Short "press start" splash when the app opens. */
  bootAnimation: boolean;
}

export const DEFAULT_PREFS: UiPrefs = {
  theme: "simple",
  font: "auto",
  consoleColors: false,
  crtEffects: true,
  bootAnimation: true,
};

export interface ThemeInfo {
  id: ThemeId;
  name: string;
  blurb: string;
  /** The font this theme was designed with. */
  font: FontId;
  /** Four colours shown on the picker tile: background, panel, accent, button. */
  swatch: [string, string, string, string];
}

export const THEMES: ThemeInfo[] = [
  {
    id: "simple",
    name: "Simple",
    blurb: "The original clean, dark look.",
    font: "plain",
    swatch: ["#12141f", "#232842", "#78c8ff", "#78c8ff"],
  },
  {
    id: "neon",
    name: "Arcade neon",
    blurb: "Neon cyan and magenta with scanlines and glow.",
    font: "press-start",
    swatch: ["#0a0a1c", "#16163e", "#00f0ff", "#ff2bd6"],
  },
  {
    id: "classic",
    name: "Classic console",
    blurb: "Beveled grey plastic with red and blue buttons.",
    font: "silkscreen",
    swatch: ["#8d8fa6", "#e7e8f2", "#2a2f9e", "#d62e2e"],
  },
  {
    id: "lcd",
    name: "Handheld LCD",
    blurb: "Four shades of Game Boy green.",
    font: "pixelify",
    swatch: ["#9bbc0f", "#8bac0f", "#306230", "#0f380f"],
  },
  {
    id: "dreamcast",
    name: "PS1 / Dreamcast",
    blurb: "Glassy blue panels with a soft glow.",
    font: "orbitron",
    swatch: ["#071a40", "#2a4a82", "#9fd0ff", "#5aa2ff"],
  },
];

export interface FontInfo {
  id: FontId;
  name: string;
  blurb: string;
  family: string;
  /** Pixel fonts are drawn much larger or smaller than normal text. */
  scale: number;
}

export const FONTS: FontInfo[] = [
  {
    id: "plain",
    name: "Plain",
    blurb: "Windows' own font. Easiest to read.",
    family: '"Segoe UI", system-ui, sans-serif',
    scale: 1,
  },
  {
    id: "press-start",
    name: "Press Start 2P",
    blurb: "Classic 8-bit. Very chunky.",
    family: '"Press Start 2P", monospace',
    scale: 0.62,
  },
  {
    id: "silkscreen",
    name: "Silkscreen",
    blurb: "Clean pixel letters.",
    family: '"Silkscreen", monospace',
    scale: 0.9,
  },
  {
    id: "pixelify",
    name: "Pixelify Sans",
    blurb: "Modern pixel font, very readable.",
    family: '"Pixelify Sans", monospace',
    scale: 1.05,
  },
  {
    id: "vt323",
    name: "VT323",
    blurb: "Old terminal monitor.",
    family: '"VT323", monospace',
    scale: 1.3,
  },
  {
    id: "orbitron",
    name: "Orbitron",
    blurb: "Sleek sci-fi console look.",
    family: '"Orbitron", sans-serif',
    scale: 0.88,
  },
  {
    id: "audiowide",
    name: "Audiowide",
    blurb: "80s arcade cabinet.",
    family: '"Audiowide", sans-serif',
    scale: 0.92,
  },
];

const THEME_IDS = new Set<string>(THEMES.map((t) => t.id));
const FONT_IDS = new Set<string>(["auto", ...FONTS.map((f) => f.id)]);

const themeInfo = (id: ThemeId): ThemeInfo =>
  THEMES.find((t) => t.id === id) ?? THEMES[0];

export const fontInfo = (id: FontId): FontInfo =>
  FONTS.find((f) => f.id === id) ?? FONTS[0];

/** The font that will actually be used for a given choice and theme. */
export function effectiveFont(prefs: UiPrefs): FontInfo {
  const id = prefs.font === "auto" ? themeInfo(prefs.theme).font : prefs.font;
  return fontInfo(id);
}

/** Read saved preferences, ignoring anything that isn't a known value. */
export function parsePrefs(json: string): UiPrefs {
  try {
    const raw = JSON.parse(json) as Record<string, unknown>;
    return {
      theme:
        typeof raw.theme === "string" && THEME_IDS.has(raw.theme)
          ? (raw.theme as ThemeId)
          : DEFAULT_PREFS.theme,
      font:
        typeof raw.font === "string" && FONT_IDS.has(raw.font)
          ? (raw.font as FontChoice)
          : DEFAULT_PREFS.font,
      consoleColors:
        typeof raw.consoleColors === "boolean"
          ? raw.consoleColors
          : DEFAULT_PREFS.consoleColors,
      crtEffects:
        typeof raw.crtEffects === "boolean" ? raw.crtEffects : DEFAULT_PREFS.crtEffects,
      bootAnimation:
        typeof raw.bootAnimation === "boolean"
          ? raw.bootAnimation
          : DEFAULT_PREFS.bootAnimation,
    };
  } catch {
    return { ...DEFAULT_PREFS };
  }
}

/** Push the choices onto the page; the CSS does the rest. */
export function applyPrefs(prefs: UiPrefs): void {
  const root = document.documentElement;
  root.dataset.theme = prefs.theme;
  root.dataset.crt = prefs.crtEffects ? "on" : "off";
  root.dataset.consoleColors = prefs.consoleColors ? "on" : "off";
  const f = effectiveFont(prefs);
  root.style.setProperty("--font-display", f.family);
  root.style.setProperty("--ds", String(f.scale));
}

export function prefersReducedMotion(): boolean {
  return window.matchMedia?.("(prefers-reduced-motion: reduce)").matches ?? false;
}

const SYSTEM_COLORS: Record<string, string> = {
  nes: "#d83a3a",
  snes: "#8a7fc9",
  gb: "#8bac0f",
  gbc: "#c05cf0",
  gba: "#6a5acd",
  n64: "#3aa655",
  nds: "#aab4c0",
  "3ds": "#26c6da",
  gamecube: "#7a5af5",
  wii: "#5bc0de",
  ps1: "#a0a0a8",
  ps2: "#2f55c8",
  ps3: "#6b7280",
  psp: "#4b5563",
  genesis: "#1d6ed8",
  mastersystem: "#e11d48",
  xbox: "#16a34a",
  xbox360: "#65a30d",
  wiiu: "#0ea5e9",
  atari2600: "#d97706",
};

/** Accent colour for a console; unknown (custom) systems get a neutral grey. */
export function systemColor(id: string): string {
  return SYSTEM_COLORS[id] ?? "#8a8fa8";
}
