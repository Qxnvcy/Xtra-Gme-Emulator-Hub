export interface Game {
  id: number;
  path: string;
  folderId: number;
  system: string;
  title: string;
  emulatorOverride: string | null;
  playSeconds: number;
  lastPlayed: number | null;
  systemName: string;
}

export interface RomFolder {
  id: number;
  path: string;
}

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
  unverifiedSource: boolean;
  missingRequirements: string[];
}

export interface ManifestSource {
  url: string;
  archive: string;
  sha256: string | null;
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

export interface Notice {
  kind: "info" | "error";
  text: string;
}
