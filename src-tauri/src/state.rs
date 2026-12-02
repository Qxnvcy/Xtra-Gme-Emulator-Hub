use std::collections::{BTreeMap, HashSet};
use std::sync::atomic::{AtomicBool, AtomicUsize};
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
    /// The system-tray icon exists, so hiding the window is safe.
    pub tray_ok: AtomicBool,
    /// Games running that the hub window was hidden for.
    pub hidden_for: AtomicUsize,
    /// Title of the game that is running right now (only one at a time).
    pub running: Mutex<Option<String>>,
    /// Emulators with a newer upstream release than the hub installs (by id).
    pub upstream: Mutex<BTreeMap<String, crate::updates::Upstream>>,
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
            tray_ok: AtomicBool::new(false),
            hidden_for: AtomicUsize::new(0),
            running: Mutex::new(None),
            upstream: Mutex::new(BTreeMap::new()),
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
