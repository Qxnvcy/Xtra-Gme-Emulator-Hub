export interface Game {
  id: number;
  path: string;
  folderId: number;
  system: string;
  title: string;
  emulatorOverride: string | null;
  playSeconds: number;
  lastPlayed: number | null;
  /** When the game was pinned to Home, or null if it isn't pinned. */
  pinnedAt: number | null;
  systemName: string;
}

/** What the three-dots menu on a game card can do (implemented in App). */
export interface GameActions {
  /** True if the user chose their own image for this game. */
  hasCustomCover: (gameId: number) => boolean;
  onChangeIcon: (game: Game) => void;
  onResetIcon: (game: Game) => void;
  onTogglePin: (game: Game) => void;
  onRemove: (game: Game) => void;
}

export interface RomFolder {
  id: number;
  path: string;
  builtin: boolean;
}

export interface HubInfo {
  root: string;
  emulatorsDir: string;
  gamesDir: string;
  fellBack: boolean;
}

export type HubFolderKind = "emulators" | "games";

export interface EmulatorInfo {
  id: string;
  name: string;
  version: string;
  systems: string[];
  systemNames: string[];
  installed: boolean;
  installDir: string;
  exe: string;
  builtin: boolean;
  sourceUrl: string | null;
  downloadSize: number | null;
  notes: string | null;
  homepage: string | null;
  /** A newer release exists upstream than the one the hub installs. */
  upstreamVersion: string | null;
  upstreamUrl: string | null;
  /** The newer release can be downloaded and checked by the hub itself. */
  upstreamInstallable: boolean;
  hasSource: boolean;
  unverifiedSource: boolean;
  installedVersion: string | null;
  updateAvailable: boolean;
  manual: boolean;
  missingRequirements: string[];
}

export interface InstallResult {
  emulator: EmulatorInfo;
  sha256: string;
  verified: boolean;
}

export interface InstallProgress {
  id: string;
  stage: "downloading" | "extracting" | "finishing" | string;
  done: number;
  total: number;
}

export interface ManifestSource {
  url: string;
  archive: string;
  sha256: string | null;
  size: number | null;
}

export interface ManifestRequirement {
  file: string;
  folder: string;
  note: string | null;
}

export interface Manifest {
  id: string;
  name: string;
  version: string;
  systems: string[];
  source: ManifestSource | null;
  exe: string;
  launch: string[];
  extensions: Record<string, string[]>;
  requires: ManifestRequirement[];
  create_files: string[];
  notes: string | null;
}

export interface ManifestPreview {
  manifest: Manifest;
  replaces: string | null;
  json: string;
}

export interface ScanReport {
  folderPath: string;
  upserted: number;
  removed: number;
  skippedAmbiguous: number;
  errors: number;
}

export interface GameExited {
  gameId: number;
  exitCode: number | null;
  seconds: number;
}

/** An emulator a game needs but which isn't installed yet. */
export interface NeedEmulator {
  id: string;
  name: string;
  version: string;
  systemName: string;
  downloadSize: number | null;
  /** Can be installed in one click (download address with a pinned hash). */
  canDownload: boolean;
  installDir: string;
}

export interface EmulatorChoice {
  id: string;
  name: string;
  version: string;
  recommended: boolean;
  reason: string;
}

/** Several installed emulators can run this game; the user decides. */
export interface ChooseEmulator {
  system: string;
  systemName: string;
  options: EmulatorChoice[];
}

export interface LaunchResult {
  started: boolean;
  needs: NeedEmulator | null;
  choose: ChooseEmulator | null;
}

export interface IntakeReport {
  copied: string[];
  skipped: { name: string; reason: string }[];
}

export interface DropProgress {
  name: string;
  done: number;
  total: number;
}

export interface CoverInfo {
  gameId: number;
  /** "custom" = your own image, "auto" = downloaded, "none" = no cover. */
  source: "custom" | "auto" | "none";
  hidden: boolean;
  /** pending | matched | unmatched | failed */
  state: string;
  matchedName: string | null;
}

export interface CoverJobEvent {
  running: boolean;
  done: number;
  total: number;
}

export interface Notice {
  kind: "info" | "error";
  text: string;
}

export interface AppInfo {
  version: string;
  os: string;
}
