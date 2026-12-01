use std::sync::{Mutex, MutexGuard};

use crate::db::Db;
use crate::error::{AppError, AppResult};
use crate::paths::Paths;
use crate::registry::Registry;

pub struct AppState {
    pub paths: Paths,
    pub db: Mutex<Db>,
    pub registry: Mutex<Registry>,
}

impl AppState {
    pub fn new(paths: Paths, db: Db, registry: Registry) -> AppState {
        AppState {
            paths,
            db: Mutex::new(db),
            registry: Mutex::new(registry),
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
