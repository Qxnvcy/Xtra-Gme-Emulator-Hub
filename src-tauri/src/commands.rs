use std::collections::BTreeMap;
use std::path::Path;

use serde::Serialize;
use tauri::{AppHandle, State};

use crate::db::{Game, RomFolder};
use crate::error::AppError;
use crate::registry::{Entry, ManifestPreview, Origin, Registry};
use crate::state::AppState;
use crate::{launcher, scanner, systems};

type CmdResult<T> = Result<T, AppError>;

// ---------------------------------------------------------------- DTOs ----

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EmulatorInfo {
    pub id: String,
    pub name: String,
    pub version: String,
    pub systems: Vec<String>,
    pub system_names: Vec<String>,
    pub installed: bool,
    pub install_dir: String,
    pub exe: String,
    pub builtin: bool,
    pub source_url: Option<String>,
    /// A download source is declared but has no pinned SHA-256.
    pub unverified_source: bool,
    /// Full paths of required files (BIOS, keys…) that are not present.
    pub missing_requirements: Vec<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GameView {
    #[serde(flatten)]
    pub game: Game,
    pub system_name: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanReport {
    pub folder_path: String,
    pub upserted: usize,
    pub removed: usize,
    pub skipped_ambiguous: usize,
    pub errors: usize,
}

fn info(reg: &Registry, e: &Entry) -> EmulatorInfo {
    let m = &e.manifest;
    EmulatorInfo {
        id: m.id.clone(),
        name: m.name.clone(),
        version: m.version.clone(),
        systems: m.systems.clone(),
        system_names: m.systems.iter().map(|s| systems::display_name(s)).collect(),
        installed: reg.is_installed(m),
        install_dir: reg.install_dir(m).to_string_lossy().into_owned(),
        exe: m.exe.clone(),
        builtin: e.origin == Origin::Bundled,
        source_url: m.source.as_ref().map(|s| s.url.clone()),
        unverified_source: m.source.as_ref().map_or(false, |s| s.sha256.is_none()),
        missing_requirements: reg
            .missing_requirements(m)
            .iter()
            .map(|p| p.to_string_lossy().into_owned())
            .collect(),
    }
}

/// Fail unless `emulator_id` is registered and supports `system`.
fn check_supports(state: &AppState, emulator_id: &str, system: &str) -> CmdResult<()> {
    let reg = state.registry()?;
    let entry = reg
        .get(emulator_id)
        .ok_or_else(|| AppError::msg(format!("unknown emulator '{emulator_id}'")))?;
    if !entry.manifest.systems.iter().any(|s| s == system) {
        return Err(AppError::msg(format!(
            "{} does not support {}",
            entry.manifest.name,
            systems::display_name(system)
        )));
    }
    Ok(())
}

// ------------------------------------------------------------ emulators ---

#[tauri::command]
pub fn list_emulators(state: State<'_, AppState>) -> CmdResult<Vec<EmulatorInfo>> {
    let reg = state.registry()?;
    Ok(reg.entries().iter().map(|e| info(&reg, e)).collect())
}

/// Parse and validate a manifest file WITHOUT installing it. The UI shows the
/// result and asks for confirmation.
#[tauri::command]
pub fn preview_manifest(state: State<'_, AppState>, path: String) -> CmdResult<ManifestPreview> {
    state.registry()?.preview(Path::new(&path))
}

/// Imports exactly the JSON the user confirmed (from `preview_manifest`).
#[tauri::command]
pub fn import_manifest(state: State<'_, AppState>, json: String) -> CmdResult<EmulatorInfo> {
    let mut reg = state.registry()?;
    let m = reg.import_json(&json)?;
    let entry = reg
        .get(&m.id)
        .ok_or_else(|| AppError::msg("import failed: manifest not found after writing"))?;
    Ok(info(&reg, entry))
}

#[tauri::command]
pub fn remove_user_manifest(state: State<'_, AppState>, id: String) -> CmdResult<()> {
    let still_registered = {
        let mut reg = state.registry()?;
        reg.remove_user(&id)?;
        reg.get(&id).is_some()
    };
    if !still_registered {
        state.db()?.clear_emulator_references(&id)?;
    }
    Ok(())
}

// -------------------------------------------------------------- library ---

#[tauri::command]
pub fn list_folders(state: State<'_, AppState>) -> CmdResult<Vec<RomFolder>> {
    state.db()?.list_folders()
}

#[tauri::command]
pub fn add_folder(state: State<'_, AppState>, path: String) -> CmdResult<RomFolder> {
    let p = Path::new(&path);
    if !p.is_absolute() || !p.is_dir() {
        return Err(AppError::msg("choose an existing folder"));
    }
    state.db()?.add_folder(&path)
}

#[tauri::command]
pub fn remove_folder(state: State<'_, AppState>, id: i64) -> CmdResult<()> {
    state.db()?.remove_folder(id)
}

/// Scan every ROM folder. The folder walk runs on a worker thread and holds no
/// locks; the database is only locked briefly to write results.
#[tauri::command]
pub async fn rescan(state: State<'_, AppState>) -> CmdResult<Vec<ScanReport>> {
    let ext_map = state.registry()?.extension_map();
    let folders = state.db()?.list_folders()?;
    let mut reports = Vec::new();

    for f in folders {
        // An unplugged drive or deleted folder must never wipe its games.
        if !Path::new(&f.path).is_dir() {
            reports.push(ScanReport {
                folder_path: f.path,
                upserted: 0,
                removed: 0,
                skipped_ambiguous: 0,
                errors: 1,
            });
            continue;
        }
        let map = ext_map.clone();
        let path = f.path.clone();
        let found = tauri::async_runtime::spawn_blocking(move || scanner::discover(&map, &path))
            .await
            .map_err(|e| AppError::msg(format!("scan task failed: {e}")))?;
        // Only prune games that vanished when the walk had no read errors.
        let prune = found.errors == 0;
        let applied = state.db()?.apply_scan(f.id, &found.games, prune)?;
        reports.push(ScanReport {
            folder_path: f.path,
            upserted: applied.upserted,
            removed: applied.removed,
            skipped_ambiguous: found.skipped_ambiguous,
            errors: found.errors,
        });
    }
    Ok(reports)
}

#[tauri::command]
pub fn list_games(state: State<'_, AppState>) -> CmdResult<Vec<GameView>> {
    let games = state.db()?.list_games()?;
    Ok(games
        .into_iter()
        .map(|g| {
            let system_name = systems::display_name(&g.system);
            GameView { game: g, system_name }
        })
        .collect())
}

#[tauri::command]
pub fn set_game_emulator(
    state: State<'_, AppState>,
    game_id: i64,
    emulator_id: Option<String>,
) -> CmdResult<()> {
    let game = state
        .db()?
        .get_game(game_id)?
        .ok_or_else(|| AppError::msg("game not found"))?;
    if let Some(id) = &emulator_id {
        check_supports(&state, id, &game.system)?;
    }
    state.db()?.set_game_emulator(game_id, emulator_id.as_deref())
}

#[tauri::command]
pub fn get_system_defaults(state: State<'_, AppState>) -> CmdResult<BTreeMap<String, String>> {
    state.db()?.system_defaults()
}

#[tauri::command]
pub fn set_system_default(
    state: State<'_, AppState>,
    system: String,
    emulator_id: Option<String>,
) -> CmdResult<()> {
    if let Some(id) = &emulator_id {
        check_supports(&state, id, &system)?;
    }
    state.db()?.set_system_default(&system, emulator_id.as_deref())
}

// --------------------------------------------------------------- launch ---

#[tauri::command]
pub fn launch_game(app: AppHandle, game_id: i64) -> CmdResult<()> {
    launcher::launch(&app, game_id)
}

/// Last 64 KB of the game's log, for the game detail screen.
#[tauri::command]
pub fn read_game_log(state: State<'_, AppState>, game_id: i64) -> CmdResult<String> {
    let path = state.paths.logs().join(format!("game-{game_id}.log"));
    if !path.is_file() {
        return Ok("No log yet. Launch the game once to create one.".to_string());
    }
    let bytes = std::fs::read(&path)?;
    let start = bytes.len().saturating_sub(64 * 1024);
    Ok(String::from_utf8_lossy(&bytes[start..]).into_owned())
}
