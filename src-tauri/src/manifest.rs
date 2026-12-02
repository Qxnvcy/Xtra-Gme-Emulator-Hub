use std::collections::BTreeMap;
use std::path::{Component, Path};

use serde::{Deserialize, Serialize};

use crate::error::{AppError, AppResult};

pub const MAX_MANIFEST_BYTES: u64 = 256 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Source {
    pub url: String,
    /// "zip" or "7z". The installer (Stage 2) decides how to extract.
    pub archive: String,
    #[serde(default)]
    pub sha256: Option<String>,
    /// Expected download size in bytes. Shown in the setup box, and a download
    /// that grows past it is stopped early.
    #[serde(default)]
    pub size: Option<u64>,
}

/// A file the emulator needs (BIOS, firmware, keys). We never ship these;
/// we only check they exist before launching.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Requirement {
    /// Bare file name, e.g. "scph5501.bin", or a pattern with `*` such as
    /// "*.bin" when any file of that kind will do.
    pub file: String,
    /// Folder relative to the emulator's install folder ("" = the install folder itself).
    pub folder: String,
    #[serde(default)]
    pub note: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    pub id: String,
    pub name: String,
    pub version: String,
    pub systems: Vec<String>,
    #[serde(default)]
    pub source: Option<Source>,
    /// Executable path relative to the install folder, e.g. "mGBA.exe".
    pub exe: String,
    /// Argument template. Each element is ONE argument. Placeholders:
    /// `{rom}` (full ROM path) and `{install_dir}`.
    pub launch: Vec<String>,
    /// system id -> accepted file extensions (lowercase, no dot).
    pub extensions: BTreeMap<String, Vec<String>>,
    #[serde(default)]
    pub requires: Vec<Requirement>,
    /// Empty files created in the install folder after installing, e.g.
    /// "portable.txt" to switch an emulator into portable mode.
    #[serde(default)]
    pub create_files: Vec<String>,
    /// Plain-text heads-up shown during setup, e.g. "Needs your own BIOS".
    #[serde(default)]
    pub notes: Option<String>,
    /// Official page to get the emulator from when it has no direct download
    /// (shown as a "Get it" button that opens the user's browser).
    #[serde(default)]
    pub homepage: Option<String>,
}

fn bad<T>(m: impl Into<String>) -> AppResult<T> {
    Err(AppError::msg(format!("invalid manifest: {}", m.into())))
}

fn is_id(s: &str, max: usize) -> bool {
    !s.is_empty()
        && s.len() <= max
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-')
}

/// True for a non-empty, purely relative path with no `..`, no root, no drive
/// letter / stream separator. Blocks path traversal out of the install folder.
pub fn is_safe_relative(p: &str) -> bool {
    if p.is_empty() || p.contains(':') || p.contains('\0') {
        return false;
    }
    let path = Path::new(p);
    if path.is_absolute() || path.has_root() {
        return false;
    }
    path.components().all(|c| matches!(c, Component::Normal(_)))
}

/// Case-insensitive match of `name` against `pattern`, where `*` matches any
/// run of characters (including none). Used for `requires.file` such as
/// `*.bin`, so any BIOS dump in a folder satisfies a requirement.
pub fn glob_match(pattern: &str, name: &str) -> bool {
    let p: Vec<char> = pattern.to_lowercase().chars().collect();
    let n: Vec<char> = name.to_lowercase().chars().collect();
    let (mut pi, mut ni) = (0usize, 0usize);
    let mut star: Option<usize> = None;
    let mut mark = 0usize;
    while ni < n.len() {
        if pi < p.len() && p[pi] == '*' {
            star = Some(pi);
            mark = ni;
            pi += 1;
        } else if pi < p.len() && p[pi] == n[ni] {
            pi += 1;
            ni += 1;
        } else if let Some(s) = star {
            pi = s + 1;
            mark += 1;
            ni = mark;
        } else {
            return false;
        }
    }
    while pi < p.len() && p[pi] == '*' {
        pi += 1;
    }
    pi == p.len()
}

/// Every `{` or `}` in a launch argument must belong to a known placeholder.
/// Mirrors exactly how `launcher::expand_args` reads the template.
fn template_ok(arg: &str) -> bool {
    let mut rest = arg;
    while let Some(i) = rest.find(|c| c == '{' || c == '}') {
        let tail = &rest[i..];
        if let Some(t) = tail.strip_prefix("{rom}") {
            rest = t;
        } else if let Some(t) = tail.strip_prefix("{install_dir}") {
            rest = t;
        } else {
            return false;
        }
    }
    true
}

impl Manifest {
    pub fn validate(&self) -> AppResult<()> {
        if !is_id(&self.id, 64) {
            return bad("id must be 1-64 characters of a-z, 0-9, '_' or '-'");
        }
        if self.name.trim().is_empty() || self.name.len() > 100 {
            return bad("name is required (max 100 characters)");
        }
        if self.version.trim().is_empty() || self.version.len() > 40 {
            return bad("version is required (max 40 characters)");
        }
        if let Some(h) = &self.homepage {
            if !h.starts_with("https://")
                || h.len() > 300
                || h.chars().any(|c| c.is_whitespace() || c.is_control())
            {
                return bad("homepage must be an https:// address (max 300 characters, no spaces)");
            }
        }
        if self.systems.is_empty() {
            return bad("systems must list at least one system");
        }
        for s in &self.systems {
            if !is_id(s, 32) {
                return bad(format!("system id '{s}' is not valid"));
            }
        }
        for (sys, exts) in &self.extensions {
            if !self.systems.contains(sys) {
                return bad(format!("extensions lists '{sys}', which is not in systems"));
            }
            for e in exts {
                let ok = !e.is_empty()
                    && e.len() <= 10
                    && e.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit());
                if !ok {
                    return bad(format!(
                        "extension '{e}' must be lowercase letters/digits without a dot"
                    ));
                }
            }
        }
        for s in &self.systems {
            if self.extensions.get(s).map_or(true, |v| v.is_empty()) {
                return bad(format!("system '{s}' has no file extensions"));
            }
        }
        if !is_safe_relative(&self.exe) || !self.exe.to_ascii_lowercase().ends_with(".exe") {
            return bad("exe must be a relative path inside the install folder ending in .exe");
        }
        if self.launch.is_empty() || self.launch.len() > 32 {
            return bad("launch must have between 1 and 32 arguments");
        }
        let mut has_rom = false;
        for a in &self.launch {
            if a.contains('\0') || a.len() > 1024 {
                return bad("a launch argument is invalid");
            }
            if !template_ok(a) {
                return bad(format!(
                    "launch argument '{a}' contains a brace that is not {{rom}} or {{install_dir}}"
                ));
            }
            if a.contains("{rom}") {
                has_rom = true;
            }
        }
        if !has_rom {
            return bad("launch must contain {rom} so the game path is passed to the emulator");
        }
        if let Some(src) = &self.source {
            if !src.url.starts_with("https://")
                || src.url.len() > 2048
                || src.url.chars().any(|c| c.is_control() || c == ' ')
            {
                return bad("source.url must be an https:// URL");
            }
            if src.archive != "zip" && src.archive != "7z" {
                return bad("source.archive must be \"zip\" or \"7z\"");
            }
            if let Some(h) = &src.sha256 {
                if h.len() != 64 || !h.bytes().all(|b| b.is_ascii_hexdigit()) {
                    return bad("source.sha256 must be 64 hex characters");
                }
            }
            if let Some(s) = src.size {
                if s == 0 || s > 4 * 1024 * 1024 * 1024 {
                    return bad("source.size must be between 1 byte and 4 GB");
                }
            }
        }
        for r in &self.requires {
            let name_ok = !r.file.is_empty()
                && r.file != "."
                && r.file != ".."
                && !r.file.contains(['/', '\\', ':', '\0', '?']);
            if !name_ok {
                return bad(format!(
                    "requires.file '{}' must be a bare file name (a * wildcard is allowed)",
                    r.file
                ));
            }
            if !r.folder.is_empty() && !is_safe_relative(&r.folder) {
                return bad(format!(
                    "requires.folder '{}' must be a relative path inside the install folder",
                    r.folder
                ));
            }
        }
        if let Some(n) = &self.notes {
            if n.len() > 400 || n.chars().any(|c| c.is_control()) {
                return bad("notes must be plain text of at most 400 characters");
            }
        }
        if self.create_files.len() > 16 {
            return bad("create_files can list at most 16 files");
        }
        for f in &self.create_files {
            if !is_safe_relative(f) {
                return bad(format!(
                    "create_files entry '{f}' must be a relative path inside the install folder"
                ));
            }
        }
        Ok(())
    }
}

/// Parse and fully validate manifest JSON. This is the ONLY way a manifest
/// enters the app, whether bundled, dropped in the folder, or imported.
pub fn parse(text: &str) -> AppResult<Manifest> {
    if text.len() as u64 > MAX_MANIFEST_BYTES {
        return bad("file is larger than 256 KB");
    }
    // Windows editors sometimes prepend a UTF-8 BOM, which serde_json rejects.
    let text = text.trim_start_matches('\u{feff}');
    let m: Manifest = serde_json::from_str(text)?;
    m.validate()?;
    Ok(m)
}
