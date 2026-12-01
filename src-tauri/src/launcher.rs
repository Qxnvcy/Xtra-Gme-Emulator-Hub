use std::collections::BTreeMap;
use std::fs::File;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Instant;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use crate::db::{now, Game};
use crate::error::{AppError, AppResult};
use crate::manifest::Manifest;
use crate::registry::Registry;
use crate::state::AppState;
use crate::systems;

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

pub fn launch(app: &AppHandle, game_id: i64) -> AppResult<()> {
    let state = app.state::<AppState>();

    let (game, defaults) = {
        let db = state.db()?;
        let game = db
            .get_game(game_id)?
            .ok_or_else(|| AppError::msg("that game is no longer in the library"))?;
        (game, db.system_defaults()?)
    };

    if !Path::new(&game.path).is_file() {
        return Err(AppError::msg(format!(
            "the game file is missing: {} (rescan your ROM folders)",
            game.path
        )));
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
        let list: Vec<String> = missing.iter().map(|p| p.display().to_string()).collect();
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

    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            let _ = writeln!(log, "[{}] failed to start: {e}", now());
            return Err(AppError::msg(format!(
                "could not start {}: {e}",
                exe.display()
            )));
        }
    };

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
        if let Ok(db) = st.db() {
            let _ = db.record_play(game_id, seconds, now());
        }
        let _ = app2.emit("game-exited", GameExited { game_id, exit_code, seconds });
    });

    Ok(())
}
