use std::collections::HashSet;
use std::sync::atomic::AtomicBool;
use std::sync::{Mutex, MutexGuard};

use crate::db::Db;
use crate::error::{AppError, AppResult};
use crate::paths::Paths;
use crate::registry::Registry;

pub struct AppState {
    pub paths: Paths,
    pub db: Mutex<Db>,
    pub registry: Mutex<Registry>,
    /// The hub folder wasn't writable, so data lives under %AppData% instead.
    pub fell_back: bool,
    /// Emulator ids with an install/update running right now.
    pub installing: Mutex<HashSet<String>>,
    /// A cover-art lookup job is running.
    pub cover_job: AtomicBool,
}

impl AppState {
    pub fn new(paths: Paths, db: Db, registry: Registry, fell_back: bool) -> AppState {
        AppState {
            paths,
            db: Mutex::new(db),
            registry: Mutex::new(registry),
            fell_back,
            installing: Mutex::new(HashSet::new()),
            cover_job: AtomicBool::new(false),
        }
    }

    pub fn db(&self) -> AppResult<MutexGuard<'_, Db>> {
        self.db
            .lock()
            .map_err(|_| AppError::msg("internal error: database lock poisoned"))
    }

    pub fn registry(&self) -> AppResult<MutexGuard<'_, Registry>> {
        self.registry
            .lock()
            .map_err(|_| AppError::msg("internal error: registry lock poisoned"))
    }
}
