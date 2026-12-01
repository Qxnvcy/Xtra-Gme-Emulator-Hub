import { invoke } from "@tauri-apps/api/core";
import type {
  EmulatorInfo,
  Game,
  HubFolderKind,
  HubInfo,
  InstallResult,
  ManifestPreview,
  RomFolder,
  ScanReport,
} from "./types";

// One typed wrapper per Tauri command. Errors arrive as plain strings.
export const api = {
  getSetupDone: () => invoke<boolean>("get_setup_done"),
  setSetupDone: (done: boolean) => invoke<void>("set_setup_done", { done }),
  hubInfo: () => invoke<HubInfo>("hub_info"),
  openFolder: (kind: HubFolderKind) => invoke<void>("open_folder", { kind }),
  listGames: () => invoke<Game[]>("list_games"),
  listEmulators: () => invoke<EmulatorInfo[]>("list_emulators"),
  installEmulator: (id: string, allowUnverified: boolean) =>
    invoke<InstallResult>("install_emulator", { id, allowUnverified }),
  uninstallEmulator: (id: string) =>
    invoke<void>("uninstall_emulator", { id }),
  previewManifest: (path: string) =>
    invoke<ManifestPreview>("preview_manifest", { path }),
  importManifest: (json: string) =>
    invoke<EmulatorInfo>("import_manifest", { json }),
  removeUserManifest: (id: string) =>
    invoke<void>("remove_user_manifest", { id }),
  listFolders: () => invoke<RomFolder[]>("list_folders"),
  addFolder: (path: string) => invoke<RomFolder>("add_folder", { path }),
  removeFolder: (id: number) => invoke<void>("remove_folder", { id }),
  rescan: () => invoke<ScanReport[]>("rescan"),
  setGameEmulator: (gameId: number, emulatorId: string | null) =>
    invoke<void>("set_game_emulator", { gameId, emulatorId }),
  getSystemDefaults: () =>
    invoke<Record<string, string>>("get_system_defaults"),
  setSystemDefault: (system: string, emulatorId: string | null) =>
    invoke<void>("set_system_default", { system, emulatorId }),
  launchGame: (gameId: number) => invoke<void>("launch_game", { gameId }),
  readGameLog: (gameId: number) => invoke<string>("read_game_log", { gameId }),
};
