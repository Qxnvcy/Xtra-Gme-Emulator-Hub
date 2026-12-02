use std::collections::BTreeMap;
use std::fs::File;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::atomic::Ordering;
use std::time::Instant;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use crate::db::{now, Game};
use crate::error::{AppError, AppResult};
use crate::manifest::Manifest;
use crate::registry::Registry;
use crate::state::AppState;
use crate::systems;

/// Setting: hide the hub window while a game runs and bring it back afterwards.
pub const CLOSE_FLAG: &str = "close_hub_on_launch";

/// Show the hub window and put it in front (from the tray icon, or when a game ends).
pub fn show_main_window(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
    }
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct GameExited {
    game_id: i64,
    exit_code: Option<i32>,
    seconds: i64,
}

/// Expand one launch argument in a single left-to-right pass. Substituted
/// values (ROM path, install dir) are appended verbatim and never re-scanned,
/// so a ROM named "{install_dir}.gba" cannot inject anything. The manifest
/// validator guarantees every brace is a known placeholder.
fn expand_arg(arg: &str, rom: &str, install_dir: &str) -> String {
    let mut out = String::with_capacity(arg.len() + rom.len());
    let mut rest = arg;
    while let Some(i) = rest.find('{') {
        out.push_str(&rest[..i]);
        let tail = &rest[i..];
        if let Some(t) = tail.strip_prefix("{rom}") {
            out.push_str(rom);
            rest = t;
        } else if let Some(t) = tail.strip_prefix("{install_dir}") {
            out.push_str(install_dir);
            rest = t;
        } else {
            out.push('{');
            rest = &tail[1..];
        }
    }
    out.push_str(rest);
    out
}

/// Each template element becomes exactly one process argument. No shell, no
/// string concatenation of a command line.
pub fn expand_args(template: &[String], rom: &str, install_dir: &str) -> Vec<String> {
    template.iter().map(|a| expand_arg(a, rom, install_dir)).collect()
}

/// Pick the emulator for a game: per-game override > per-system default >
/// first installed emulator supporting the system.
pub fn resolve<'a>(
    reg: &'a Registry,
    game: &Game,
    defaults: &BTreeMap<String, String>,
) -> AppResult<&'a Manifest> {
    let system_name = systems::display_name(&game.system);
    let wanted = game
        .emulator_override
        .as_ref()
        .or_else(|| defaults.get(&game.system));

    if let Some(id) = wanted {
        let m = &reg
            .get(id)
            .ok_or_else(|| AppError::msg(format!("emulator '{id}' is no longer registered")))?
            .manifest;
        if !m.systems.contains(&game.system) {
            return Err(AppError::msg(format!(
                "{} does not support {system_name}",
                m.name
            )));
        }
        if !reg.is_installed(m) {
            return Err(AppError::msg(format!(
                "{} is not installed — put its files in {}",
                m.name,
                reg.install_dir(m).display()
            )));
        }
        return Ok(m);
    }

    let candidates = reg.emulators_for(&game.system);
    if candidates.is_empty() {
        return Err(AppError::msg(format!(
            "no emulator is registered for {system_name}"
        )));
    }
    let names: Vec<String> = candidates.iter().map(|m| m.name.clone()).collect();
    match candidates.into_iter().find(|m| reg.is_installed(m)) {
        Some(m) => Ok(m),
        None => Err(AppError::msg(format!(
            "no emulator is installed for {system_name} — install one of: {}",
            names.join(", ")
        ))),
    }
}

/// An emulator the game needs but which isn't installed, for the "download it?" prompt.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NeedEmulator {
    pub id: String,
    pub name: String,
    pub version: String,
    pub system_name: String,
    pub download_size: Option<u64>,
    /// Has a download address with a pinned SHA-256, so it can be installed in one click.
    pub can_download: bool,
    pub install_dir: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LaunchResult {
    pub started: bool,
    pub needs: Option<NeedEmulator>,
    /// Several installed emulators can run this game and none was chosen yet.
    pub choose: Option<ChooseEmulator>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EmulatorChoice {
    pub id: String,
    pub name: String,
    pub version: String,
    pub recommended: bool,
    pub reason: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChooseEmulator {
    pub system: String,
    pub system_name: String,
    pub options: Vec<EmulatorChoice>,
}

/// If more than one installed emulator can run this game and the user hasn't
/// picked one (per game or per system), list them with a recommendation: the
/// bundled, hash-verified ones first, then the rest in registry order.
fn choices(
    reg: &Registry,
    game: &Game,
    defaults: &BTreeMap<String, String>,
) -> Option<ChooseEmulator> {
    if game.emulator_override.is_some() || defaults.contains_key(&game.system) {
        return None;
    }
    let mut found: Vec<(&Manifest, bool, bool)> = reg
        .emulators_for(&game.system)
        .into_iter()
        .filter(|m| reg.is_installed(m))
        .map(|m| {
            let bundled = reg
                .get(&m.id)
                .map_or(false, |e| matches!(e.origin, crate::registry::Origin::Bundled));
            let verified = m.source.as_ref().map_or(false, |s| s.sha256.is_some());
            (m, bundled, verified)
        })
        .collect();
    if found.len() < 2 {
        return None;
    }
    found.sort_by_key(|(_, bundled, verified)| (!*bundled, !*verified));
    let options = found
        .iter()
        .enumerate()
        .map(|(i, (m, bundled, verified))| EmulatorChoice {
            id: m.id.clone(),
            name: m.name.clone(),
            version: m.version.clone(),
            recommended: i == 0,
            reason: match (bundled, verified) {
                (true, true) => "Ships with Xtra-Gme and its download is checked".to_string(),
                (true, false) => "Ships with Xtra-Gme".to_string(),
                _ => "Added by you".to_string(),
            },
        })
        .collect();
    Some(ChooseEmulator {
        system: game.system.clone(),
        system_name: systems::display_name(&game.system),
        options,
    })
}

/// If the emulator this game would use isn't installed, say which one to offer.
/// An explicit per-game or per-system choice is respected; otherwise the first
/// emulator for the system that can be downloaded with a pinned hash.
fn missing_emulator(
    reg: &Registry,
    game: &Game,
    defaults: &BTreeMap<String, String>,
) -> Option<NeedEmulator> {
    let wanted = game
        .emulator_override
        .as_ref()
        .or_else(|| defaults.get(&game.system));
    let target: Option<&Manifest> = if let Some(id) = wanted {
        reg.get(id)
            .map(|e| &e.manifest)
            .filter(|m| m.systems.contains(&game.system) && !reg.is_installed(m))
    } else {
        let c = reg.emulators_for(&game.system);
        if c.is_empty() || c.iter().any(|m| reg.is_installed(m)) {
            None
        } else {
            c.iter()
                .find(|m| m.source.as_ref().map_or(false, |s| s.sha256.is_some()))
                .copied()
                .or_else(|| c.first().copied())
        }
    };
    target.map(|m| NeedEmulator {
        id: m.id.clone(),
        name: m.name.clone(),
        version: m.version.clone(),
        system_name: systems::display_name(&game.system),
        download_size: m.source.as_ref().and_then(|s| s.size),
        can_download: m.source.as_ref().map_or(false, |s| s.sha256.is_some()),
        install_dir: reg.install_dir(m).to_string_lossy().into_owned(),
    })
}

fn already_running(title: &str) -> AppError {
    AppError::msg(format!(
        "{title} is already running. Only one game can be played at a time. Close it first."
    ))
}

pub fn launch(
    app: &AppHandle,
    game_id: i64,
    emulator: Option<String>,
    remember: bool,
) -> AppResult<LaunchResult> {
    let state = app.state::<AppState>();

    let (mut game, defaults) = {
        let db = state.db()?;
        let game = db
            .get_game(game_id)?
            .ok_or_else(|| AppError::msg("that game is no longer in the library"))?;
        (game, db.system_defaults()?)
    };

    // Only one game at a time.
    if let Some(title) = state.running.lock().ok().and_then(|r| r.clone()) {
        return Err(already_running(&title));
    }

    if !Path::new(&game.path).is_file() {
        return Err(AppError::msg(format!(
            "the game file is missing: {} (rescan your ROM folders)",
            game.path
        )));
    }

    // The user picked an emulator for this launch (and maybe for the whole system).
    let picked = emulator.is_some();
    if let Some(id) = emulator {
        {
            let reg = state.registry()?;
            let m = &reg
                .get(&id)
                .ok_or_else(|| AppError::msg(format!("unknown emulator '{id}'")))?
                .manifest;
            if !m.systems.contains(&game.system) {
                return Err(AppError::msg(format!(
                    "{} does not support {}",
                    m.name,
                    systems::display_name(&game.system)
                )));
            }
        }
        if remember {
            state.db()?.set_system_default(&game.system, Some(&id))?;
        }
        game.emulator_override = Some(id);
    }

    // No emulator installed for this game: don't fail, let the UI offer to download it.
    if let Some(need) = {
        let reg = state.registry()?;
        missing_emulator(&reg, &game, &defaults)
    } {
        return Ok(LaunchResult { started: false, needs: Some(need), choose: None });
    }

    // Several installed emulators and no choice yet: let the user decide.
    if !picked {
        if let Some(choose) = {
            let reg = state.registry()?;
            choices(&reg, &game, &defaults)
        } {
            return Ok(LaunchResult { started: false, needs: None, choose: Some(choose) });
        }
    }

    let (manifest, exe, install_dir, missing) = {
        let reg = state.registry()?;
        let m = resolve(&reg, &game, &defaults)?;
        (
            m.clone(),
            reg.exe_path(m),
            reg.install_dir(m),
            reg.missing_requirements(m),
        )
    };

    if !missing.is_empty() {
        let list: Vec<String> = missing.iter().map(|f| f.describe()).collect();
        return Err(AppError::msg(format!(
            "{} needs files that are missing. Place them at: {}",
            manifest.name,
            list.join("; ")
        )));
    }

    let install_str = install_dir.to_string_lossy().into_owned();
    let args = expand_args(&manifest.launch, &game.path, &install_str);

    let log_path = state.paths.logs().join(format!("game-{}.log", game.id));
    let mut log = File::create(&log_path)?;
    writeln!(log, "[{}] launching {} with args {:?}", now(), exe.display(), args)?;
    let out = log.try_clone()?;
    let err = log.try_clone()?;

    let mut cmd = Command::new(&exe);
    cmd.args(&args)
        .current_dir(&install_dir)
        .stdin(Stdio::null())
        .stdout(Stdio::from(out))
        .stderr(Stdio::from(err));
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }

    // Claim the single "running" slot right before starting, so two quick
    // clicks can't both get through.
    {
        let mut slot = state
            .running
            .lock()
            .map_err(|_| AppError::msg("internal error: running lock poisoned"))?;
        if let Some(title) = slot.as_ref() {
            return Err(already_running(title));
        }
        *slot = Some(game.title.clone());
    }

    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            if let Ok(mut slot) = state.running.lock() {
                *slot = None;
            }
            let _ = writeln!(log, "[{}] failed to start: {e}", now());
            return Err(AppError::msg(format!(
                "could not start {}: {e}",
                exe.display()
            )));
        }
    };

    // Optionally close the hub window while the game runs. The hub keeps
    // running in the background (system tray) and brings the window back when
    // the game ends. Without a tray icon the window is only minimized, so it
    // can never be lost.
    let close_hub = state.db()?.flag(CLOSE_FLAG).unwrap_or(false);
    let tray = state.tray_ok.load(Ordering::SeqCst);
    if close_hub {
        state.hidden_for.fetch_add(1, Ordering::SeqCst);
        if let Some(w) = app.get_webview_window("main") {
            let _ = if tray { w.hide() } else { w.minimize() };
        }
    }

    let started = Instant::now();
    let app2 = app.clone();
    std::thread::spawn(move || {
        let status = child.wait();
        let seconds = started.elapsed().as_secs() as i64;
        let exit_code = status.as_ref().ok().and_then(|s| s.code());
        match &status {
            Ok(s) => {
                let _ = writeln!(log, "[{}] exited ({s}) after {seconds}s", now());
            }
            Err(e) => {
                let _ = writeln!(log, "[{}] could not wait for process: {e}", now());
            }
        }
        let st = app2.state::<AppState>();
        if let Ok(mut slot) = st.running.lock() {
            *slot = None;
        }
        if let Ok(db) = st.db() {
            let _ = db.record_play(game_id, seconds, now());
        }
        // Bring the hub window back once the last game it was hidden for ends.
        if close_hub && st.hidden_for.fetch_sub(1, Ordering::SeqCst) == 1 {
            show_main_window(&app2);
        }
        let _ = app2.emit("game-exited", GameExited { game_id, exit_code, seconds });
    });

    Ok(LaunchResult { started: true, needs: None, choose: None })
}
