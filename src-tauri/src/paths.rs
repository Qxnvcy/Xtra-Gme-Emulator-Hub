use std::path::PathBuf;

use crate::error::AppResult;

/// Folder layout under `%AppData%/Xtra-Gme/`.
#[derive(Clone, Debug)]
pub struct Paths {
    root: PathBuf,
}

impl Paths {
    pub fn new(root: PathBuf) -> Paths {
        Paths { root }
    }

    pub fn manifests(&self) -> PathBuf {
        self.root.join("manifests")
    }

    pub fn emulators(&self) -> PathBuf {
        self.root.join("emulators")
    }

    /// Install folder for one emulator. `id` has been validated by the manifest
    /// parser to contain only `a-z 0-9 _ -`, so it cannot escape this folder.
    pub fn emulator_dir(&self, id: &str) -> PathBuf {
        self.emulators().join(id)
    }

    pub fn logs(&self) -> PathBuf {
        self.root.join("logs")
    }

    pub fn db_file(&self) -> PathBuf {
        self.root.join("library.sqlite3")
    }

    pub fn ensure(&self) -> AppResult<()> {
        for dir in [self.root.clone(), self.manifests(), self.emulators(), self.logs()] {
            std::fs::create_dir_all(dir)?;
        }
        Ok(())
    }
}
