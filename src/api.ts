import { invoke } from "@tauri-apps/api/core";
import type {
  AppInfo,
  CoverInfo,
  EmulatorInfo,
  Game,
  HubFolderKind,
  HubInfo,
  InstallResult,
  IntakeReport,
  LaunchResult,
  ManifestPreview,
  RomFolder,
  ScanReport,
} from "./types";

// One typed wrapper per Tauri command. Errors arrive as plain strings.
export const api = {
  setGamePinned: (gameId: number, pinned: boolean) =>
    invoke<void>("set_game_pinned", { gameId, pinned }),
  setLibraryOrder: (ids: number[]) => invoke<void>("set_library_order", { ids }),
  setPinnedOrder: (ids: number[]) => invoke<void>("set_pinned_order", { ids }),
  removeGame: (gameId: number) => invoke<void>("remove_game", { gameId }),
  restoreGame: (gameId: number) => invoke<void>("restore_game", { gameId }),
  listRemovedGames: () => invoke<Game[]>("list_removed_games"),
  addDropped: (paths: string[]) => invoke<IntakeReport>("add_dropped", { paths }),
  getCover: (gameId: number) => invoke<string | null>("get_cover", { gameId }),
  listCoverInfo: () => invoke<CoverInfo[]>("list_cover_info"),
  setCustomCover: (gameId: number, path: string) =>
    invoke<void>("set_custom_cover", { gameId, path }),
  resetCover: (gameId: number) => invoke<void>("reset_cover", { gameId }),
  setCoverHidden: (gameId: number, hidden: boolean) =>
    invoke<void>("set_cover_hidden", { gameId, hidden }),
  getCoversAuto: () => invoke<boolean | null>("get_covers_auto"),
  setCoversAuto: (on: boolean) => invoke<void>("set_covers_auto", { on }),
  startCoverJob: () => invoke<void>("start_cover_job"),
  retryCovers: () => invoke<void>("retry_covers"),
  getUiPrefs: () => invoke<string>("get_ui_prefs"),
  setUiPrefs: (json: string) => invoke<void>("set_ui_prefs", { json }),
  getStartMenu: () => invoke<boolean>("get_start_menu"),
  setStartMenu: (on: boolean) => invoke<void>("set_start_menu", { on }),
  getCloseOnLaunch: () => invoke<boolean>("get_close_on_launch"),
  setCloseOnLaunch: (on: boolean) => invoke<void>("set_close_on_launch", { on }),
  getSetupDone: () => invoke<boolean>("get_setup_done"),
  setSetupDone: (done: boolean) => invoke<void>("set_setup_done", { done }),
  hubInfo: () => invoke<HubInfo>("hub_info"),
  openEmulatorFolder: (id: string) => invoke<void>("open_emulator_folder", { id }),
  openEmulatorPage: (id: string) => invoke<void>("open_emulator_page", { id }),
  checkEmulatorUpdates: () => invoke<number>("check_emulator_updates"),
  openReleasePage: (id: string) => invoke<void>("open_release_page", { id }),
  getUpdateCheck: () => invoke<boolean>("get_update_check"),
  setUpdateCheck: (on: boolean) => invoke<void>("set_update_check", { on }),
  getAppInfo: () => invoke<AppInfo>("get_app_info"),
  openBugReport: (title: string, body: string) =>
    invoke<void>("open_bug_report", { title, body }),
  openIssuesPage: () => invoke<void>("open_issues_page"),
  openFolder: (kind: HubFolderKind) => invoke<void>("open_folder", { kind }),
  listGames: () => invoke<Game[]>("list_games"),
  listEmulators: () => invoke<EmulatorInfo[]>("list_emulators"),
  installEmulator: (id: string, allowUnverified: boolean, upstream?: boolean) =>
    invoke<InstallResult>("install_emulator", {
      id,
      allowUnverified,
      upstream: upstream ?? false,
    }),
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
  launchGame: (gameId: number, emulator?: string, remember?: boolean) =>
    invoke<LaunchResult>("launch_game", { gameId, emulator: emulator ?? null, remember: remember ?? false }),
  readGameLog: (gameId: number) => invoke<string>("read_game_log", { gameId }),
};
