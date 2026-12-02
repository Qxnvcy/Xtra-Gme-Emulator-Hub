//! Adding games by dragging files onto the window.
//!
//! Dropped files (and folders) are COPIED into the hub's `Games` folder; the
//! originals are never touched. Only game file types that some emulator
//! manifest claims are accepted, so a stray `.exe` or `.zip` is refused with a
//! reason instead of being copied.

use std::collections::{BTreeSet, HashSet};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};
use std::time::{Duration, Instant};

use serde::Serialize;
use walkdir::WalkDir;

use crate::paths::Paths;

/// Most files accepted from a single drop (a folder of 50,000 files is a mistake).
const MAX_FILES: usize = 5000;
const MAX_CUE_BYTES: u64 = 1024 * 1024;

#[derive(Debug, Clone, Serialize)]
pub struct Skipped {
    pub name: String,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct IntakeReport {
    pub copied: Vec<String>,
    pub skipped: Vec<Skipped>,
    /// Full paths (inside Games) of everything copied or already there. Used to
    /// bring back games the user had removed from the library and then re-added.
    #[serde(skip)]
    pub touched: Vec<String>,
}

impl IntakeReport {
    fn skip(&mut self, name: impl Into<String>, reason: impl Into<String>) {
        self.skipped.push(Skipped { name: name.into(), reason: reason.into() });
    }
}

/// A file to consider: where it is, and where it goes relative to `Games`.
struct Cand {
    src: PathBuf,
    rel: PathBuf,
}

fn ext_of(p: &Path) -> Option<String> {
    p.extension()?.to_str().map(|e| e.to_ascii_lowercase())
}

fn display_name(p: &Path) -> String {
    p.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| p.to_string_lossy().into_owned())
}

/// Names a `.cue` sheet points at (`FILE "game.bin" BINARY`), same folder only.
/// A cue/bin set is useless without its bin, so these are copied along with it.
pub fn cue_companions(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for line in text.lines() {
        let l = line.trim();
        if l.len() < 6 || !l[..4].eq_ignore_ascii_case("FILE") {
            continue;
        }
        let rest = l[4..].trim();
        let name = if let Some(stripped) = rest.strip_prefix('"') {
            match stripped.find('"') {
                Some(end) => &stripped[..end],
                None => continue,
            }
        } else {
            rest.split_whitespace().next().unwrap_or("")
        };
        let bad = name.is_empty()
            || name == ".."
            || name.contains(['/', '\\', ':', '\0']);
        if !bad && !out.iter().any(|n: &String| n == name) {
            out.push(name.to_string());
        }
    }
    out
}

/// "Game.iso" -> "Game (2).iso", "Game (3).iso", ...
fn unique_name(dest: &Path) -> PathBuf {
    let stem = dest.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let ext = dest.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
    for n in 2..100 {
        let candidate = dest.with_file_name(format!("{stem} ({n}){ext}"));
        if !candidate.exists() {
            return candidate;
        }
    }
    dest.to_path_buf()
}

fn collect(src: &Path, report: &mut IntakeReport) -> Vec<Cand> {
    let name = display_name(src);
    let meta = match fs::symlink_metadata(src) {
        Ok(m) => m,
        Err(e) => {
            report.skip(name, format!("couldn't be read ({e})"));
            return Vec::new();
        }
    };
    if meta.file_type().is_symlink() {
        report.skip(name, "shortcuts and links aren't supported");
        return Vec::new();
    }
    if meta.is_file() {
        return vec![Cand { src: src.to_path_buf(), rel: PathBuf::from(&name) }];
    }
    if meta.is_dir() {
        let top = PathBuf::from(&name);
        let mut out = Vec::new();
        for entry in WalkDir::new(src).follow_links(false).into_iter().flatten() {
            if entry.file_type().is_file() {
                if out.len() >= MAX_FILES {
                    report.skip(name.clone(), format!("only the first {MAX_FILES} files were considered"));
                    break;
                }
                if let Ok(rel) = entry.path().strip_prefix(src) {
                    out.push(Cand { src: entry.path().to_path_buf(), rel: top.join(rel) });
                }
            }
        }
        return out;
    }
    report.skip(name, "isn't a file or folder");
    Vec::new()
}

fn copy_file(
    src: &Path,
    dst: &Path,
    done: &mut u64,
    total: u64,
    name: &str,
    progress: &mut dyn FnMut(&str, u64, u64),
) -> std::io::Result<()> {
    if let Some(parent) = dst.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut r = File::open(src)?;
    let mut w = File::create(dst)?;
    let mut buf = vec![0u8; 1024 * 1024];
    let mut last: Option<Instant> = None;
    loop {
        let n = r.read(&mut buf)?;
        if n == 0 {
            break;
        }
        w.write_all(&buf[..n])?;
        *done += n as u64;
        if last.map_or(true, |t| t.elapsed() >= Duration::from_millis(100)) {
            progress(name, *done, total);
            last = Some(Instant::now());
        }
    }
    w.flush()?;
    progress(name, *done, total);
    Ok(())
}

/// Copy dropped files/folders into `Games`. `allowed` is the set of file
/// extensions some emulator manifest claims.
pub fn add_to_games(
    paths: &Paths,
    allowed: &BTreeSet<String>,
    sources: &[PathBuf],
    progress: &mut dyn FnMut(&str, u64, u64),
) -> IntakeReport {
    let mut report = IntakeReport::default();
    let games = paths.games();
    let games_canon = fs::canonicalize(&games).unwrap_or_else(|_| games.clone());

    let mut cands: Vec<Cand> = Vec::new();
    for s in sources {
        if !s.is_absolute() {
            report.skip(display_name(s), "wasn't given as a full path");
            continue;
        }
        cands.extend(collect(s, &mut report));
    }

    // A .cue sheet brings along the .bin file(s) it names.
    let mut companions: HashSet<PathBuf> = HashSet::new();
    let mut extra: Vec<Cand> = Vec::new();
    for c in &cands {
        if ext_of(&c.src).as_deref() != Some("cue") {
            continue;
        }
        let small = fs::metadata(&c.src).map(|m| m.len() <= MAX_CUE_BYTES).unwrap_or(false);
        let Ok(bytes) = (if small { fs::read(&c.src) } else { Err(std::io::ErrorKind::InvalidInput.into()) }) else {
            continue;
        };
        for name in cue_companions(&String::from_utf8_lossy(&bytes)) {
            let src = c.src.with_file_name(&name);
            if src.is_file() {
                companions.insert(src.clone());
                extra.push(Cand { src, rel: c.rel.with_file_name(&name) });
            }
        }
    }

    // Decide what is allowed in.
    let mut plan: Vec<Cand> = Vec::new();
    let mut seen: HashSet<PathBuf> = HashSet::new();
    for c in cands.into_iter().chain(extra) {
        if !seen.insert(c.src.clone()) {
            continue;
        }
        let name = display_name(&c.src);
        let ext = ext_of(&c.src);
        let ok = ext.as_deref().map_or(false, |e| allowed.contains(e)) || companions.contains(&c.src);
        if !ok {
            let reason = if ext.as_deref() == Some("bin") {
                "needs its .cue sheet. Drop the .cue along with it"
            } else {
                "isn't a game file type Xtra-Gme recognizes"
            };
            report.skip(name, reason);
            continue;
        }
        if !c.rel.components().all(|x| matches!(x, Component::Normal(_))) {
            report.skip(name, "has an unsafe path");
            continue;
        }
        if let Ok(canon) = fs::canonicalize(&c.src) {
            if canon.starts_with(&games_canon) {
                report.skip(name, "is already in your Games folder");
                continue;
            }
        }
        plan.push(c);
    }

    let sizes: Vec<u64> = plan
        .iter()
        .map(|c| fs::metadata(&c.src).map(|m| m.len()).unwrap_or(0))
        .collect();
    let total: u64 = sizes.iter().sum();
    let mut done = 0u64;

    for (c, size) in plan.into_iter().zip(sizes) {
        let name = display_name(&c.src);
        let mut dest = games.join(&c.rel);
        if dest.exists() {
            if fs::metadata(&dest).map(|m| m.len()).ok() == Some(size) {
                report.touched.push(dest.to_string_lossy().into_owned());
                report.skip(name, "is already in your Games folder");
                done += size;
                continue;
            }
            dest = unique_name(&dest);
        }
        match copy_file(&c.src, &dest, &mut done, total, &name, progress) {
            Ok(()) => {
                report.touched.push(dest.to_string_lossy().into_owned());
                report.copied.push(name);
            }
            Err(e) => {
                let _ = fs::remove_file(&dest);
                report.skip(name, format!("couldn't be copied ({e})"));
            }
        }
    }
    report
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cue_sheet_names_its_bin_files() {
        let cue = "FILE \"Game (Track 1).bin\" BINARY\r\n  TRACK 01 MODE2/2352\r\nFILE Track02.bin BINARY\r\nFILE \"../evil.bin\" BINARY\r\nFILE \"sub/x.bin\" BINARY\r\n";
        assert_eq!(
            cue_companions(cue),
            vec!["Game (Track 1).bin".to_string(), "Track02.bin".to_string()]
        );
    }

    #[test]
    fn dropped_games_are_copied_and_everything_else_is_refused() {
        let base = std::env::temp_dir().join(format!("xtra-gme-drop-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let hub = base.join("hub");
        let src = base.join("src");
        fs::create_dir_all(&src).unwrap();
        let paths = Paths::new(hub.clone());
        paths.ensure().unwrap();

        let gba = src.join("Pixel Quest.gba");
        let note = src.join("notes.txt");
        let exe = src.join("setup.exe");
        let cue = src.join("Racer.cue");
        let bin = src.join("Racer (Track 1).bin");
        let lone_bin = src.join("Lonely.bin");
        fs::write(&gba, vec![1u8; 2048]).unwrap();
        fs::write(&note, b"hi").unwrap();
        fs::write(&exe, b"MZ").unwrap();
        fs::write(&cue, "FILE \"Racer (Track 1).bin\" BINARY\n  TRACK 01 MODE2/2352\n").unwrap();
        fs::write(&bin, vec![2u8; 4096]).unwrap();
        fs::write(&lone_bin, vec![3u8; 16]).unwrap();
        let folder = src.join("Collection");
        fs::create_dir_all(folder.join("sub")).unwrap();
        fs::write(folder.join("sub").join("Deep.gba"), vec![4u8; 512]).unwrap();
        fs::write(folder.join("readme.md"), b"x").unwrap();

        let allowed: BTreeSet<String> = ["gba", "cue", "iso"].iter().map(|s| s.to_string()).collect();
        let mut seen_progress = false;
        let mut progress = |_: &str, _: u64, _: u64| seen_progress = true;
        let report = add_to_games(
            &paths,
            &allowed,
            &[gba.clone(), note, exe, cue, lone_bin, folder, src.join("missing.gba")],
            &mut progress,
        );

        let games = paths.games();
        assert!(games.join("Pixel Quest.gba").is_file());
        assert!(games.join("Racer.cue").is_file());
        assert!(games.join("Racer (Track 1).bin").is_file(), "the cue's bin comes along");
        assert!(games.join("Collection").join("sub").join("Deep.gba").is_file());
        assert!(!games.join("Collection").join("readme.md").exists());
        assert!(!games.join("notes.txt").exists());
        assert!(!games.join("setup.exe").exists());
        assert!(!games.join("Lonely.bin").exists());
        assert!(seen_progress);
        // Originals are never moved.
        assert!(gba.is_file());

        let skipped: Vec<&str> = report.skipped.iter().map(|s| s.name.as_str()).collect();
        for want in ["notes.txt", "setup.exe", "Lonely.bin", "readme.md", "missing.gba"] {
            assert!(skipped.contains(&want), "{want} should be skipped, got {skipped:?}");
        }
        assert_eq!(report.copied.len(), 4, "copied: {:?}", report.copied);

        // Dropping the same game again does nothing; a different file with the
        // same name gets a numbered copy.
        let again = add_to_games(&paths, &allowed, &[gba.clone()], &mut |_, _, _| {});
        assert!(again.copied.is_empty());
        fs::write(&gba, vec![9u8; 100]).unwrap();
        let renamed = add_to_games(&paths, &allowed, &[gba], &mut |_, _, _| {});
        assert_eq!(renamed.copied.len(), 1);
        assert!(games.join("Pixel Quest (2).gba").is_file());

        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn duplicate_names_get_a_number() {
        let dir = std::env::temp_dir().join(format!("xtra-gme-intake-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("Game.iso"), b"x").unwrap();
        assert_eq!(unique_name(&dir.join("Game.iso")), dir.join("Game (2).iso"));
        fs::write(dir.join("Game (2).iso"), b"x").unwrap();
        assert_eq!(unique_name(&dir.join("Game.iso")), dir.join("Game (3).iso"));
        let _ = fs::remove_dir_all(&dir);
    }
}
