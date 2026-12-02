//! A Start-menu shortcut, so the app can be found by typing its name in
//! Windows search. It goes in the current user's Start Menu folder (no admin
//! rights) and is opt-in from Settings; unticking the setting removes it.

use std::path::{Path, PathBuf};
use std::process::Command;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

use crate::error::{AppError, AppResult};

const NAME: &str = "Xtra-Gme-Emulator-Hub";

fn link_path() -> Option<PathBuf> {
    let appdata = std::env::var_os("APPDATA")?;
    Some(
        PathBuf::from(appdata)
            .join("Microsoft")
            .join("Windows")
            .join("Start Menu")
            .join("Programs")
            .join(format!("{NAME}.lnk")),
    )
}

pub fn exists() -> bool {
    link_path().map_or(false, |p| p.is_file())
}

/// Create (or re-point) the shortcut at `exe`. The paths reach PowerShell
/// through environment variables, never spliced into the script text.
pub fn create(exe: &Path) -> AppResult<()> {
    let link = link_path().ok_or_else(|| AppError::msg("couldn't find your Start menu folder"))?;
    if let Some(dir) = link.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let work = exe.parent().unwrap_or(exe);
    let script = "$s = (New-Object -ComObject WScript.Shell).CreateShortcut($env:XG_LINK); \
                  $s.TargetPath = $env:XG_TARGET; $s.WorkingDirectory = $env:XG_DIR; \
                  $s.Description = 'Xtra-Gme-Emulator-Hub'; $s.Save()";
    let mut cmd = Command::new("powershell.exe");
    cmd.args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", script])
        .env("XG_LINK", &link)
        .env("XG_TARGET", exe)
        .env("XG_DIR", work);
    #[cfg(windows)]
    cmd.creation_flags(0x0800_0000); // no console window
    let status = cmd
        .status()
        .map_err(|e| AppError::msg(format!("couldn't create the shortcut: {e}")))?;
    if !status.success() || !link.is_file() {
        return Err(AppError::msg("couldn't create the Start menu shortcut"));
    }
    Ok(())
}

pub fn remove() -> AppResult<()> {
    if let Some(p) = link_path() {
        if p.is_file() {
            std::fs::remove_file(p)?;
        }
    }
    Ok(())
}
