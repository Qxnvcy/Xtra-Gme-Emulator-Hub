use std::path::{Path, PathBuf};

use crate::error::AppResult;

/// Folder layout of the portable hub:
///
/// ```text
/// <root>\Emulators\<id>\   emulator files
/// <root>\Games\            built-in ROM folder
/// <root>\Data\             library.sqlite3, manifests\, logs\
/// ```
#[derive(Clone, Debug)]
pub struct Paths {
    root: PathBuf,
}

impl Paths {
    pub fn new(root: PathBuf) -> Paths {
        Paths { root }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn emulators(&self) -> PathBuf {
        self.root.join("Emulators")
    }

    pub fn games(&self) -> PathBuf {
        self.root.join("Games")
    }

    fn data(&self) -> PathBuf {
        self.root.join("Data")
    }

    pub fn manifests(&self) -> PathBuf {
        self.data().join("manifests")
    }

    pub fn logs(&self) -> PathBuf {
        self.data().join("logs")
    }

    /// Cover thumbnails (resized copies; originals are never kept).
    pub fn covers(&self) -> PathBuf {
        self.data().join("covers")
    }

    /// Cached game-database files used to identify games for cover art.
    pub fn cover_dats(&self) -> PathBuf {
        self.covers().join("dats")
    }

    /// Temporary download files (deleted after each install attempt).
    pub fn downloads(&self) -> PathBuf {
        self.data().join("downloads")
    }

    /// Temporary extraction area (deleted after each install attempt).
    pub fn staging(&self) -> PathBuf {
        self.data().join("staging")
    }

    pub fn db_file(&self) -> PathBuf {
        self.data().join("library.sqlite3")
    }

    /// Install folder for one emulator. `id` has been validated by the manifest
    /// parser to contain only `a-z 0-9 _ -`, so it cannot escape this folder.
    pub fn emulator_dir(&self, id: &str) -> PathBuf {
        self.emulators().join(id)
    }

    pub fn ensure(&self) -> AppResult<()> {
        for dir in [
            self.root.clone(),
            self.emulators(),
            self.games(),
            self.data(),
            self.manifests(),
            self.logs(),
        ] {
            std::fs::create_dir_all(dir)?;
        }
        Ok(())
    }
}

/// Pick the hub root: the folder the exe lives in, or `fallback` if that
/// folder is not writable (e.g. Program Files). The bool is true on fallback.
pub fn resolve_root(exe_dir: &Path, fallback: PathBuf) -> (PathBuf, bool) {
    if is_writable(exe_dir) {
        (exe_dir.to_path_buf(), false)
    } else {
        (fallback, true)
    }
}

fn is_writable(dir: &Path) -> bool {
    let probe = dir.join(".xtra-gme-write-test");
    match std::fs::write(&probe, b"x") {
        Ok(()) => {
            let _ = std::fs::remove_file(&probe);
            true
        }
        Err(_) => false,
    }
}
