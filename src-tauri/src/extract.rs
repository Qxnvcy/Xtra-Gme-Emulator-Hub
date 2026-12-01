//! Safe archive extraction (zip and 7z).
//!
//! Archives are untrusted. Every entry path is validated before anything is
//! written, symlinks are rejected, and entry count / unpacked size are capped.
//! Files are only ever written under the destination folder.

use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use crate::error::{AppError, AppResult};

const MAX_ENTRIES: usize = 200_000;
const MAX_TOTAL_BYTES: u64 = 8 * 1024 * 1024 * 1024;

const RESERVED_NAMES: [&str; 22] = [
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

fn is_safe_component(p: &str) -> bool {
    if p.is_empty() || p == ".." {
        return false;
    }
    // ':' blocks drive letters ("C:") and NTFS alternate data streams.
    if p.contains(':')
        || p
            .chars()
            .any(|c| c.is_control() || matches!(c, '<' | '>' | '"' | '|' | '?' | '*'))
    {
        return false;
    }
    // Windows silently strips trailing dots/spaces, which can alias other names.
    if p.ends_with('.') || p.ends_with(' ') {
        return false;
    }
    let stem = p.split('.').next().unwrap_or("").to_ascii_uppercase();
    !RESERVED_NAMES.contains(&stem.as_str())
}

/// Turn an archive entry name into a relative path that is guaranteed to stay
/// inside the destination folder, or `None` if the name is unsafe.
///
/// Accepts `/` or `\` separators and a trailing slash (directory entries).
/// Rejects absolute paths, `..`, drive letters, stream separators, empty
/// components, control characters, and reserved Windows device names.
pub fn safe_entry_path(name: &str) -> Option<PathBuf> {
    if name.is_empty() || name.contains('\0') {
        return None;
    }
    let norm = name.replace('\\', "/");
    let trimmed = norm.strip_suffix('/').unwrap_or(&norm);
    let mut out = PathBuf::new();
    for part in trimmed.split('/') {
        if part == "." {
            continue;
        }
        if !is_safe_component(part) {
            return None;
        }
        out.push(part);
    }
    if out.as_os_str().is_empty() {
        None
    } else {
        Some(out)
    }
}

#[derive(Default)]
struct Limits {
    entries: usize,
    bytes: u64,
}

impl Limits {
    fn add_entry(&mut self) -> AppResult<()> {
        self.entries += 1;
        if self.entries > MAX_ENTRIES {
            return Err(AppError::msg("the archive has too many files, so it was not installed"));
        }
        Ok(())
    }

    fn add_bytes(&mut self, n: u64) -> AppResult<()> {
        self.bytes += n;
        if self.bytes > MAX_TOTAL_BYTES {
            return Err(AppError::msg(
                "the archive unpacks to more than 8 GB, so it was not installed",
            ));
        }
        Ok(())
    }
}

fn unsafe_path_error(name: &str) -> AppError {
    AppError::msg(format!(
        "the archive contains an unsafe path ({name:?}), so nothing was installed"
    ))
}

fn symlink_error(name: &str) -> AppError {
    AppError::msg(format!(
        "the archive contains a link ({name:?}), which isn't allowed, so nothing was installed"
    ))
}

/// Write one file entry under `dest`. `rel` has already passed `safe_entry_path`.
fn write_entry(
    dest: &Path,
    rel: &Path,
    reader: &mut dyn Read,
    limits: &mut Limits,
) -> AppResult<()> {
    let target = dest.join(rel);
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut out = File::create(&target)?;
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        let n = reader
            .read(&mut buf)
            .map_err(|e| AppError::msg(format!("could not unpack the archive: {e}")))?;
        if n == 0 {
            break;
        }
        limits.add_bytes(n as u64)?;
        out.write_all(&buf[..n])?;
    }
    Ok(())
}

pub fn extract_archive(archive: &Path, kind: &str, dest: &Path) -> AppResult<()> {
    fs::create_dir_all(dest)?;
    match kind {
        "zip" => extract_zip(archive, dest),
        "7z" => extract_7z(archive, dest),
        other => Err(AppError::msg(format!("unsupported archive type '{other}'"))),
    }
}

fn extract_zip(archive: &Path, dest: &Path) -> AppResult<()> {
    let file = File::open(archive)?;
    let mut zip = zip::ZipArchive::new(file)
        .map_err(|e| AppError::msg(format!("the download is not a valid zip file: {e}")))?;
    let mut limits = Limits::default();
    for i in 0..zip.len() {
        let mut entry = zip
            .by_index(i)
            .map_err(|e| AppError::msg(format!("could not read the zip file: {e}")))?;
        limits.add_entry()?;
        let name = entry.name().to_string();
        let rel = safe_entry_path(&name).ok_or_else(|| unsafe_path_error(&name))?;
        if let Some(mode) = entry.unix_mode() {
            if mode & 0o170000 == 0o120000 {
                return Err(symlink_error(&name));
            }
        }
        if entry.is_dir() {
            fs::create_dir_all(dest.join(&rel))?;
            continue;
        }
        write_entry(dest, &rel, &mut entry, &mut limits)?;
    }
    Ok(())
}

fn handle_7z_entry(
    entry: &sevenz_rust2::SevenZArchiveEntry,
    reader: &mut dyn Read,
    dest: &Path,
    limits: &mut Limits,
) -> AppResult<()> {
    limits.add_entry()?;
    let name = entry.name().to_string();
    let rel = safe_entry_path(&name).ok_or_else(|| unsafe_path_error(&name))?;
    let attrs = entry.windows_attributes();
    let is_reparse_point = attrs & 0x400 != 0;
    let is_unix_symlink = attrs & 0x8000 != 0 && ((attrs >> 16) & 0o170000) == 0o120000;
    if is_reparse_point || is_unix_symlink {
        return Err(symlink_error(&name));
    }
    if entry.is_directory() {
        fs::create_dir_all(dest.join(&rel))?;
        return Ok(());
    }
    write_entry(dest, &rel, reader, limits)
}

fn extract_7z(archive: &Path, dest: &Path) -> AppResult<()> {
    let mut limits = Limits::default();
    // We supply our own per-entry handler. The library's default one joins the
    // raw entry name onto the destination with no traversal check.
    sevenz_rust2::decompress_file_with_extract_fn(archive, dest, |entry, reader, _ignored| {
        handle_7z_entry(entry, reader, dest, &mut limits)
            .map(|()| true)
            .map_err(|e| sevenz_rust2::Error::other(e.to_string()))
    })
    .map_err(|e| AppError::msg(format!("could not unpack the 7z archive: {e}")))
}

/// Folder inside `staging` that holds the emulator's files: the staging folder
/// itself if `exe` is directly in it, or its single top-level folder (archives
/// like `mGBA-0.10.5-win64/mGBA.exe`) if that's where `exe` is.
pub fn content_root(staging: &Path, exe: &str) -> AppResult<PathBuf> {
    if staging.join(exe).is_file() {
        return Ok(staging.to_path_buf());
    }
    let mut dirs = Vec::new();
    for ent in fs::read_dir(staging)? {
        let ent = ent?;
        if ent.file_type()?.is_dir() {
            dirs.push(ent.path());
        }
    }
    if dirs.len() == 1 && dirs[0].join(exe).is_file() {
        return Ok(dirs.remove(0));
    }
    Err(AppError::msg(format!(
        "the downloaded archive doesn't contain {exe}, so nothing was installed"
    )))
}

/// Copy `from` into `to`, overwriting files that already exist and never
/// deleting anything (so saves and settings in `to` survive an update).
pub fn merge_copy(from: &Path, to: &Path) -> AppResult<()> {
    fs::create_dir_all(to)?;
    for ent in fs::read_dir(from)? {
        let ent = ent?;
        let src = ent.path();
        let dst = to.join(ent.file_name());
        let ft = ent.file_type()?;
        if ft.is_dir() {
            merge_copy(&src, &dst)?;
        } else if ft.is_file() {
            fs::copy(&src, &dst).map_err(|e| {
                AppError::msg(format!(
                    "could not write {}: {e}. If the emulator is running, close it and try again",
                    dst.display()
                ))
            })?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_normal_paths() {
        assert_eq!(safe_entry_path("mGBA.exe"), Some(PathBuf::from("mGBA.exe")));
        assert_eq!(
            safe_entry_path("mGBA-0.10.5-win64/shaders/a.shader"),
            Some(PathBuf::from("mGBA-0.10.5-win64").join("shaders").join("a.shader"))
        );
        // Directory entries end in a slash; backslashes are treated as separators.
        assert_eq!(safe_entry_path("licenses/"), Some(PathBuf::from("licenses")));
        assert_eq!(
            safe_entry_path("a\\b.txt"),
            Some(PathBuf::from("a").join("b.txt"))
        );
        // "./" prefixes are harmless.
        assert_eq!(safe_entry_path("./x.txt"), Some(PathBuf::from("x.txt")));
    }

    #[test]
    fn rejects_traversal_and_absolute_paths() {
        for bad in [
            "../evil.txt",
            "a/../../evil.txt",
            "a/..",
            "..",
            "/etc/passwd",
            "\\windows\\system32\\x.dll",
            "C:\\Windows\\x.dll",
            "C:/Windows/x.dll",
            "c:evil.txt",
            "\\\\server\\share\\x.txt",
            "",
            "/",
            ".",
        ] {
            assert_eq!(safe_entry_path(bad), None, "should reject {bad:?}");
        }
    }

    #[test]
    fn rejects_streams_devices_and_odd_names() {
        for bad in [
            "file.txt:hidden",
            "CON",
            "con.txt",
            "dir/NUL.txt",
            "dir/COM1",
            "lpt9.log",
            "evil.",
            "evil ",
            "a//b",
            "a\0b",
            "a/b*c",
            "a/b?c",
            "a/<b>",
        ] {
            assert_eq!(safe_entry_path(bad), None, "should reject {bad:?}");
        }
    }

    #[test]
    fn does_not_overblock_lookalike_names() {
        // Only the exact reserved stems are blocked, not names that merely contain them.
        assert!(safe_entry_path("console.exe").is_some());
        assert!(safe_entry_path("com10.txt").is_some());
        assert!(safe_entry_path("auxiliary/readme.txt").is_some());
    }
}
