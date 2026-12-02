use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use std::time::{Duration, Instant};

use serde::Serialize;
use tauri::{Manager, AppHandle, Emitter, State};

use crate::db::{Game, RomFolder};
use crate::error::AppError;
use crate::registry::{Entry, ManifestPreview, Origin, Registry};
use crate::state::AppState;
use crate::{covers, installer, intake, launcher, scanner, systems};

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
    /// Expected download size in bytes, if the manifest says.
    pub download_size: Option<u64>,
    /// Plain-text heads-up from the manifest (e.g. "needs your own BIOS").
    pub notes: Option<String>,
    /// Official page for emulators that can't be downloaded directly.
    pub homepage: Option<String>,
    /// A newer release exists upstream than the one the hub installs.
    pub upstream_version: Option<String>,
    pub upstream_url: Option<String>,
    /// The newer release can be installed from here (a checked download).
    pub upstream_installable: bool,
    /// The manifest has a download address, so the app can install it.
    pub has_source: bool,
    /// A download source is declared but has no pinned SHA-256.
    pub unverified_source: bool,
    /// Version the installer recorded (None if copied in by hand or not installed).
    pub installed_version: Option<String>,
    /// Installed by the installer, and the manifest now lists a different version.
    pub update_available: bool,
    /// Installed, but files were copied in by hand (no installer marker).
    pub manual: bool,
    /// Full paths of required files (BIOS, keys…) that are not present.
    pub missing_requirements: Vec<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstallResult {
    pub emulator: EmulatorInfo,
    /// SHA-256 of what was downloaded (shown so unverified sources can be pinned).
    pub sha256: String,
    pub verified: bool,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct InstallProgress {
    id: String,
    stage: String,
    done: u64,
    total: u64,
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
    let installed = reg.is_installed(m);
    let marker = if installed {
        installer::read_marker(&reg.install_dir(m))
    } else {
        None
    };
    EmulatorInfo {
        download_size: m.source.as_ref().and_then(|s| s.size),
        notes: m.notes.clone(),
        homepage: m.homepage.clone(),
        upstream_version: None,
        upstream_url: None,
        upstream_installable: false,
        has_source: m.source.is_some(),
        installed_version: marker.as_ref().map(|k| k.version.clone()),
        update_available: m.source.is_some()
            && marker.as_ref().map_or(false, |k| k.version != m.version && !k.dynamic),
        manual: installed && marker.is_none(),
        id: m.id.clone(),
        name: m.name.clone(),
        version: m.version.clone(),
        systems: m.systems.clone(),
        system_names: m.systems.iter().map(|s| systems::display_name(s)).collect(),
        installed,
        install_dir: reg.install_dir(m).to_string_lossy().into_owned(),
        exe: m.exe.clone(),
        builtin: e.origin == Origin::Bundled,
        source_url: m.source.as_ref().map(|s| s.url.clone()),
        unverified_source: m.source.as_ref().map_or(false, |s| s.sha256.is_none()),
        missing_requirements: reg
            .missing_requirements(m)
            .iter()
            .map(|f| f.describe())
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

// ------------------------------------------------------------------ hub ---

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HubInfo {
    pub root: String,
    pub emulators_dir: String,
    pub games_dir: String,
    /// The app's own folder wasn't writable; data is under %AppData% instead.
    pub fell_back: bool,
}

#[tauri::command]
pub fn hub_info(state: State<'_, AppState>) -> HubInfo {
    HubInfo {
        root: state.paths.root().to_string_lossy().into_owned(),
        emulators_dir: state.paths.emulators().to_string_lossy().into_owned(),
        games_dir: state.paths.games().to_string_lossy().into_owned(),
        fell_back: state.fell_back,
    }
}

/// Open one of the hub's folders in Explorer. The UI can only name a fixed
/// kind, never a path, so this cannot be used to open arbitrary locations.
#[tauri::command]
pub fn open_folder(state: State<'_, AppState>, kind: String) -> CmdResult<()> {
    let dir = match kind.as_str() {
        "emulators" => state.paths.emulators(),
        "games" => state.paths.games(),
        _ => return Err(AppError::msg("unknown folder")),
    };
    std::fs::create_dir_all(&dir)?;
    std::process::Command::new("explorer.exe")
        .arg(&dir)
        .spawn()
        .map_err(|e| AppError::msg(format!("could not open the folder: {e}")))?;
    Ok(())
}

/// Open an emulator's own folder in Explorer (created if it isn't there yet).
#[tauri::command]
pub fn open_emulator_folder(state: State<'_, AppState>, id: String) -> CmdResult<()> {
    let dir = {
        let reg = state.registry()?;
        let m = &reg
            .get(&id)
            .ok_or_else(|| AppError::msg(format!("unknown emulator '{id}'")))?
            .manifest;
        reg.install_dir(m)
    };
    std::fs::create_dir_all(&dir)?;
    std::process::Command::new("explorer.exe")
        .arg(&dir)
        .spawn()
        .map_err(|e| AppError::msg(format!("could not open the folder: {e}")))?;
    Ok(())
}

/// Open an emulator's official page in the browser. The address comes from the
/// manifest (checked to be https), never from the UI.
#[tauri::command]
pub fn open_emulator_page(state: State<'_, AppState>, id: String) -> CmdResult<()> {
    let url = {
        let reg = state.registry()?;
        reg.get(&id)
            .and_then(|e| e.manifest.homepage.clone())
            .ok_or_else(|| AppError::msg("this emulator has no web page listed"))?
    };
    if !url.starts_with("https://") {
        return Err(AppError::msg("refusing to open a non-https address"));
    }
    std::process::Command::new("explorer.exe")
        .arg(&url)
        .spawn()
        .map_err(|e| AppError::msg(format!("could not open the browser: {e}")))?;
    Ok(())
}

/// Is there a Start-menu shortcut (so the app can be found by name in search)?
#[tauri::command]
pub fn get_start_menu() -> bool {
    crate::shortcut::exists()
}

#[tauri::command]
pub fn set_start_menu(on: bool) -> CmdResult<()> {
    if on {
        let exe = std::env::current_exe()?;
        crate::shortcut::create(&exe)
    } else {
        crate::shortcut::remove()
    }
}

#[tauri::command]
pub fn get_close_on_launch(state: State<'_, AppState>) -> CmdResult<bool> {
    state.db()?.flag(launcher::CLOSE_FLAG)
}

#[tauri::command]
pub fn set_close_on_launch(state: State<'_, AppState>, on: bool) -> CmdResult<()> {
    state.db()?.set_flag(launcher::CLOSE_FLAG, on)
}

/// "Don't show the emulator picker at startup." (A new name from the old
/// one-time flag, so everyone sees the picker again until they tick it.)
const SETUP_FLAG: &str = "hide_emulator_picker";

/// Has the first-launch setup box been completed or skipped?
#[tauri::command]
pub fn get_setup_done(state: State<'_, AppState>) -> CmdResult<bool> {
    state.db()?.flag(SETUP_FLAG)
}

#[tauri::command]
pub fn set_setup_done(state: State<'_, AppState>, done: bool) -> CmdResult<()> {
    state.db()?.set_flag(SETUP_FLAG, done)
}

// ------------------------------------------------------- drag and drop ---

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct DropProgress {
    name: String,
    done: u64,
    total: u64,
}

/// Copy files/folders dropped on the window into the Games folder. Runs on a
/// worker thread and reports progress through `drop-progress` events.
#[tauri::command]
pub async fn add_dropped(
    app: AppHandle,
    state: State<'_, AppState>,
    paths: Vec<String>,
) -> CmdResult<intake::IntakeReport> {
    if paths.is_empty() {
        return Err(AppError::msg("nothing was dropped"));
    }
    if paths.len() > 500 {
        return Err(AppError::msg("too many items were dropped at once"));
    }
    let allowed: BTreeSet<String> = state.registry()?.extension_map().keys().cloned().collect();
    let hub = state.paths.clone();
    let sources: Vec<PathBuf> = paths.into_iter().map(PathBuf::from).collect();

    let report = tauri::async_runtime::spawn_blocking(move || {
        let mut progress = |name: &str, done: u64, total: u64| {
            let _ = app.emit(
                "drop-progress",
                DropProgress { name: name.to_string(), done, total },
            );
        };
        intake::add_to_games(&hub, &allowed, &sources, &mut progress)
    })
    .await
    .map_err(|e| AppError::msg(format!("adding the files failed: {e}")))?;

    // A game the user removed from the library and then dropped in again is back.
    state.db()?.unremove_paths(&report.touched)?;
    Ok(report)
}

// ----------------------------------------------------- pin and remove ---

/// Pin a game to the Home screen, or unpin it.
#[tauri::command]
pub fn set_game_pinned(state: State<'_, AppState>, game_id: i64, pinned: bool) -> CmdResult<()> {
    state.db()?.set_pinned(game_id, pinned)
}

/// Save the order games were dragged into in the Library.
#[tauri::command]
pub fn set_library_order(state: State<'_, AppState>, ids: Vec<i64>) -> CmdResult<()> {
    state.db()?.set_library_order(&ids)
}

/// Save the order pinned games were dragged into on Home.
#[tauri::command]
pub fn set_pinned_order(state: State<'_, AppState>, ids: Vec<i64>) -> CmdResult<()> {
    state.db()?.set_pinned_order(&ids)
}

/// Remove a game from the library. Its file in the Games folder is not touched,
/// and it can be restored from Settings.
#[tauri::command]
pub fn remove_game(state: State<'_, AppState>, game_id: i64) -> CmdResult<()> {
    state.db()?.set_removed(game_id, true)
}

#[tauri::command]
pub fn restore_game(state: State<'_, AppState>, game_id: i64) -> CmdResult<()> {
    state.db()?.set_removed(game_id, false)
}

#[tauri::command]
pub fn list_removed_games(state: State<'_, AppState>) -> CmdResult<Vec<GameView>> {
    let games = state.db()?.list_removed_games()?;
    Ok(games
        .into_iter()
        .map(|g| {
            let system_name = systems::display_name(&g.system);
            GameView { game: g, system_name }
        })
        .collect())
}

// ---------------------------------------------------------------- covers ---

const COVERS_AUTO_KEY: &str = "covers_auto";

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CoverInfo {
    pub game_id: i64,
    /// "custom" (your image), "auto" (downloaded), or "none".
    pub source: String,
    pub hidden: bool,
    /// pending | matched | unmatched | failed
    pub state: String,
    pub matched_name: Option<String>,
}

/// The cover image for a game as a `data:` URL, or None if it has none.
#[tauri::command]
pub fn get_cover(state: State<'_, AppState>, game_id: i64) -> CmdResult<Option<String>> {
    let row = state.db()?.cover_row(game_id)?;
    Ok(row.and_then(|r| covers::cover_data_url(&state.paths, &r)))
}

#[tauri::command]
pub fn list_cover_info(state: State<'_, AppState>) -> CmdResult<Vec<CoverInfo>> {
    let rows = state.db()?.list_cover_rows()?;
    Ok(rows
        .into_iter()
        .map(|r| {
            let source = if r.custom_file.is_some() {
                "custom"
            } else if r.auto_file.is_some() {
                "auto"
            } else {
                "none"
            };
            CoverInfo {
                game_id: r.game_id,
                source: source.to_string(),
                hidden: r.hidden,
                state: r.auto_state,
                matched_name: r.matched_name,
            }
        })
        .collect())
}

/// Use an image file the user picked as a game's cover.
#[tauri::command]
pub fn set_custom_cover(state: State<'_, AppState>, game_id: i64, path: String) -> CmdResult<()> {
    if state.db()?.get_game(game_id)?.is_none() {
        return Err(AppError::msg("game not found"));
    }
    // Decode and resize without holding the database lock.
    let file = covers::make_custom_thumbnail(&state.paths, game_id, Path::new(&path))?;
    state.db()?.set_custom_cover(game_id, Some(&file))
}

/// Drop the user's own image (and un-hide), falling back to the automatic one.
#[tauri::command]
pub fn reset_cover(state: State<'_, AppState>, game_id: i64) -> CmdResult<()> {
    state.db()?.set_custom_cover(game_id, None)?;
    let _ = std::fs::remove_file(state.paths.covers().join(format!("{game_id}-custom.png")));
    Ok(())
}

#[tauri::command]
pub fn set_cover_hidden(state: State<'_, AppState>, game_id: i64, hidden: bool) -> CmdResult<()> {
    state.db()?.set_cover_hidden(game_id, hidden)
}

/// None = never asked; Some(true/false) = the user's answer.
#[tauri::command]
pub fn get_covers_auto(state: State<'_, AppState>) -> CmdResult<Option<bool>> {
    Ok(state
        .db()?
        .setting(COVERS_AUTO_KEY)?
        .map(|v| v == "1"))
}

/// Turn automatic cover download on or off. Turning it on starts a lookup.
#[tauri::command]
pub fn set_covers_auto(app: AppHandle, state: State<'_, AppState>, on: bool) -> CmdResult<()> {
    state
        .db()?
        .set_setting(COVERS_AUTO_KEY, if on { "1" } else { "0" })?;
    if on {
        spawn_cover_job(app);
    }
    Ok(())
}

fn spawn_cover_job(app: AppHandle) {
    std::thread::spawn(move || covers::run_job(&app));
}

/// Look for covers now, if the user has agreed to automatic download.
#[tauri::command]
pub fn start_cover_job(app: AppHandle, state: State<'_, AppState>) -> CmdResult<()> {
    let on = state.db()?.setting(COVERS_AUTO_KEY)?.as_deref() == Some("1");
    if on {
        spawn_cover_job(app);
    }
    Ok(())
}

/// "Look again" for games that had no match: refresh the game databases too.
#[tauri::command]
pub fn retry_covers(app: AppHandle, state: State<'_, AppState>) -> CmdResult<()> {
    state.db()?.requeue_unmatched_covers()?;
    covers::clear_dat_cache(&state.paths);
    let on = state.db()?.setting(COVERS_AUTO_KEY)?.as_deref() == Some("1");
    if on {
        spawn_cover_job(app);
    }
    Ok(())
}

const UI_PREFS_KEY: &str = "ui_prefs";

/// The saved appearance choices as a JSON string ("" if never saved).
#[tauri::command]
pub fn get_ui_prefs(state: State<'_, AppState>) -> CmdResult<String> {
    Ok(state.db()?.setting(UI_PREFS_KEY)?.unwrap_or_default())
}

/// Save appearance choices. Must be a small JSON object; the UI validates the
/// individual values against its own known themes and fonts when loading.
#[tauri::command]
pub fn set_ui_prefs(state: State<'_, AppState>, json: String) -> CmdResult<()> {
    if json.len() > 4096 {
        return Err(AppError::msg("appearance settings are too large"));
    }
    let value: serde_json::Value = serde_json::from_str(&json)?;
    if !value.is_object() {
        return Err(AppError::msg("appearance settings must be a JSON object"));
    }
    state.db()?.set_setting(UI_PREFS_KEY, &json)
}

// ------------------------------------------------------------ emulators ---

#[tauri::command]
pub fn list_emulators(state: State<'_, AppState>) -> CmdResult<Vec<EmulatorInfo>> {
    let reg = state.registry()?;
    let up = state
        .upstream
        .lock()
        .map_err(|_| AppError::msg("internal error: update lock poisoned"))?;
    Ok(reg
        .entries()
        .iter()
        .map(|e| {
            let mut i = info(&reg, e);
            if i.installed {
                if let Some(u) = up.get(&e.manifest.id) {
                    i.upstream_version = Some(u.tag.clone());
                    i.upstream_url = Some(u.url.clone());
                    i.upstream_installable = u.asset.is_some();
                }
            }
            i
        })
        .collect())
}

// ------------------------------------------------------- updates & support ---

/// Setting: look for newer emulator releases when the app starts (on unless
/// switched off).
const UPDATE_OFF_FLAG: &str = "update_check_off";

#[tauri::command]
pub fn get_update_check(state: State<'_, AppState>) -> CmdResult<bool> {
    Ok(!state.db()?.flag(UPDATE_OFF_FLAG)?)
}

#[tauri::command]
pub fn set_update_check(state: State<'_, AppState>, on: bool) -> CmdResult<()> {
    state.db()?.set_flag(UPDATE_OFF_FLAG, !on)
}

/// Ask GitHub whether installed emulators have newer releases. Returns how
/// many do; the details show up in `list_emulators`.
#[tauri::command]
pub async fn check_emulator_updates(app: AppHandle) -> CmdResult<usize> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        crate::updates::check_all(&state)
    })
    .await
    .map_err(|e| AppError::msg(format!("update check failed: {e}")))?
}

/// Open the release page of a newer upstream release (a github.com address
/// that came from GitHub's own answer, never from the UI).
#[tauri::command]
pub fn open_release_page(state: State<'_, AppState>, id: String) -> CmdResult<()> {
    let url = state
        .upstream
        .lock()
        .map_err(|_| AppError::msg("internal error: update lock poisoned"))?
        .get(&id)
        .map(|u| u.url.clone())
        .ok_or_else(|| AppError::msg("no newer release is known for that emulator"))?;
    open_https(&url, "https://github.com/")
}

fn open_https(url: &str, must_start_with: &str) -> CmdResult<()> {
    if !url.starts_with(must_start_with) {
        return Err(AppError::msg("refusing to open that address"));
    }
    std::process::Command::new("explorer.exe")
        .arg(url)
        .spawn()
        .map_err(|e| AppError::msg(format!("could not open the browser: {e}")))?;
    Ok(())
}

const ISSUES_BASE: &str = "https://github.com/Qxnvcy/Xtra-Gme-Emulator-Hub/issues";

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    pub version: String,
    pub os: String,
}

/// Version and Windows version, for bug reports. Runs off the UI thread and
/// is remembered, because asking Windows can be slow.
#[tauri::command]
pub async fn get_app_info() -> AppInfo {
    tauri::async_runtime::spawn_blocking(|| {
        static CACHE: std::sync::OnceLock<AppInfo> = std::sync::OnceLock::new();
        CACHE
            .get_or_init(|| {
                let mut os = String::from("Windows");
                let mut cmd = std::process::Command::new("cmd");
                cmd.args(["/C", "ver"]);
                #[cfg(windows)]
                {
                    use std::os::windows::process::CommandExt;
                    cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
                }
                if let Ok(out) = cmd.output() {
                    let t = String::from_utf8_lossy(&out.stdout).trim().to_string();
                    if !t.is_empty() && t.len() < 100 {
                        os = t;
                    }
                }
                AppInfo {
                    version: env!("CARGO_PKG_VERSION").to_string(),
                    os: format!("{os} ({})", std::env::consts::ARCH),
                }
            })
            .clone()
    })
    .await
    .unwrap_or_else(|_| AppInfo {
        version: env!("CARGO_PKG_VERSION").to_string(),
        os: "Windows".to_string(),
    })
}

fn percent_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len() * 3);
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// Open GitHub's "new issue" page with the title and text filled in. The user
/// reads it and presses submit on GitHub themselves.
#[tauri::command]
pub fn open_bug_report(title: String, body: String) -> CmdResult<()> {
    let title: String = title.chars().take(200).collect();
    let body: String = body.chars().take(5000).collect();
    let url = format!(
        "{ISSUES_BASE}/new?title={}&body={}",
        percent_encode(&title),
        percent_encode(&body)
    );
    open_https(&url, ISSUES_BASE)
}

#[tauri::command]
pub fn open_issues_page() -> CmdResult<()> {
    open_https(ISSUES_BASE, ISSUES_BASE)
}

/// Download and install (or update) an emulator from its manifest. Runs on a
/// worker thread and reports progress through `install-progress` events.
#[tauri::command]
pub async fn install_emulator(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    allow_unverified: bool,
    upstream: Option<bool>,
) -> CmdResult<InstallResult> {
    let mut manifest = {
        let reg = state.registry()?;
        reg.get(&id)
            .ok_or_else(|| AppError::msg(format!("unknown emulator '{id}'")))?
            .manifest
            .clone()
    };
    // "Update to the newer upstream release": swap in the download that was
    // found (and its SHA-256 from GitHub) for the one in the manifest.
    let from_upstream = upstream.unwrap_or(false);
    if from_upstream {
        let up = state
            .upstream
            .lock()
            .map_err(|_| AppError::msg("internal error: update lock poisoned"))?
            .get(&id)
            .cloned()
            .ok_or_else(|| AppError::msg("no newer release is known for that emulator"))?;
        let pin = up
            .asset
            .ok_or_else(|| AppError::msg("that release can't be installed automatically"))?;
        let archive = manifest
            .source
            .as_ref()
            .map(|s| s.archive.clone())
            .ok_or_else(|| AppError::msg("this emulator has no download"))?;
        manifest.version = up.tag.chars().take(40).collect();
        manifest.source = Some(crate::manifest::Source {
            url: pin.url,
            archive,
            sha256: Some(pin.sha256),
            size: Some(pin.size),
        });
    }
    let paths = state.paths.clone();

    {
        let mut busy = state
            .installing
            .lock()
            .map_err(|_| AppError::msg("internal error: install lock poisoned"))?;
        if !busy.insert(id.clone()) {
            return Err(AppError::msg("that emulator is already being installed"));
        }
    }

    let id_for_events = id.clone();
    let joined = tauri::async_runtime::spawn_blocking(move || {
        let mut last: Option<Instant> = None;
        let mut progress = |stage: &'static str, done: u64, total: u64| {
            let finished = total > 0 && done >= total;
            let due = last.map_or(true, |t| t.elapsed() >= Duration::from_millis(100));
            if stage == "downloading" && !finished && !due {
                return;
            }
            last = Some(Instant::now());
            let _ = app.emit(
                "install-progress",
                InstallProgress {
                    id: id_for_events.clone(),
                    stage: stage.to_string(),
                    done,
                    total,
                },
            );
        };
        let out = installer::install(&paths, &manifest, allow_unverified, &mut progress)?;
        if from_upstream {
            installer::mark_dynamic(&paths.emulator_dir(&manifest.id))?;
        }
        Ok::<_, AppError>(out)
    })
    .await;

    if let Ok(mut busy) = state.installing.lock() {
        busy.remove(&id);
    }
    let outcome = joined.map_err(|e| AppError::msg(format!("install task failed: {e}")))??;
    if from_upstream {
        if let Ok(mut up) = state.upstream.lock() {
            up.remove(&id);
        }
    }

    let reg = state.registry()?;
    let entry = reg
        .get(&id)
        .ok_or_else(|| AppError::msg("emulator disappeared after installing"))?;
    Ok(InstallResult {
        emulator: info(&reg, entry),
        sha256: outcome.sha256,
        verified: outcome.verified,
    })
}

/// Delete an emulator's folder. The UI confirms first; saves and settings that
/// live inside the folder are deleted with it.
#[tauri::command]
pub fn uninstall_emulator(state: State<'_, AppState>, id: String) -> CmdResult<()> {
    {
        let reg = state.registry()?;
        if reg.get(&id).is_none() {
            return Err(AppError::msg(format!("unknown emulator '{id}'")));
        }
    }
    installer::uninstall(&state.paths, &id)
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
pub fn launch_game(
    app: AppHandle,
    game_id: i64,
    emulator: Option<String>,
    remember: Option<bool>,
) -> CmdResult<launcher::LaunchResult> {
    launcher::launch(&app, game_id, emulator, remember.unwrap_or(false))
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
