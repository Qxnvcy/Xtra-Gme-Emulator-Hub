use std::collections::{BTreeMap, HashSet};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;

use crate::error::AppResult;

const SCHEMA_V1: &str = "
CREATE TABLE rom_folders (
    id   INTEGER PRIMARY KEY,
    path TEXT NOT NULL UNIQUE
);
CREATE TABLE games (
    id                INTEGER PRIMARY KEY,
    path              TEXT NOT NULL UNIQUE,
    folder_id         INTEGER NOT NULL REFERENCES rom_folders(id) ON DELETE CASCADE,
    system            TEXT NOT NULL,
    title             TEXT NOT NULL,
    emulator_override TEXT,
    play_seconds      INTEGER NOT NULL DEFAULT 0,
    last_played       INTEGER,
    added_at          INTEGER NOT NULL
);
CREATE INDEX games_folder ON games(folder_id);
CREATE TABLE system_defaults (
    system      TEXT PRIMARY KEY,
    emulator_id TEXT NOT NULL
);
";

pub fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

#[derive(Debug, Clone, Serialize)]
pub struct RomFolder {
    pub id: i64,
    pub path: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Game {
    pub id: i64,
    pub path: String,
    pub folder_id: i64,
    pub system: String,
    pub title: String,
    pub emulator_override: Option<String>,
    pub play_seconds: i64,
    pub last_played: Option<i64>,
}

#[derive(Debug, Clone)]
pub struct NewGame {
    pub path: String,
    pub system: String,
    pub title: String,
}

#[derive(Debug, Clone, Copy)]
pub struct ScanApplied {
    pub upserted: usize,
    pub removed: usize,
}

pub struct Db {
    conn: Connection,
}

fn row_to_game(r: &rusqlite::Row) -> rusqlite::Result<Game> {
    Ok(Game {
        id: r.get(0)?,
        path: r.get(1)?,
        folder_id: r.get(2)?,
        system: r.get(3)?,
        title: r.get(4)?,
        emulator_override: r.get(5)?,
        play_seconds: r.get(6)?,
        last_played: r.get(7)?,
    })
}

const GAME_COLS: &str =
    "id, path, folder_id, system, title, emulator_override, play_seconds, last_played";

impl Db {
    pub fn open(path: &Path) -> AppResult<Db> {
        let conn = Connection::open(path)?;
        conn.execute_batch("PRAGMA foreign_keys = ON;")?;
        let version: i64 = conn.pragma_query_value(None, "user_version", |r| r.get(0))?;
        if version < 1 {
            conn.execute_batch(&format!(
                "BEGIN; {SCHEMA_V1} PRAGMA user_version = 1; COMMIT;"
            ))?;
        }
        Ok(Db { conn })
    }

    // ---- ROM folders -----------------------------------------------------

    pub fn add_folder(&self, path: &str) -> AppResult<RomFolder> {
        self.conn.execute(
            "INSERT OR IGNORE INTO rom_folders(path) VALUES (?1)",
            params![path],
        )?;
        let id: i64 = self.conn.query_row(
            "SELECT id FROM rom_folders WHERE path = ?1",
            params![path],
            |r| r.get(0),
        )?;
        Ok(RomFolder { id, path: path.to_string() })
    }

    /// Cascades to the folder's games.
    pub fn remove_folder(&self, id: i64) -> AppResult<()> {
        self.conn
            .execute("DELETE FROM rom_folders WHERE id = ?1", params![id])?;
        Ok(())
    }

    pub fn list_folders(&self) -> AppResult<Vec<RomFolder>> {
        let mut st = self
            .conn
            .prepare("SELECT id, path FROM rom_folders ORDER BY path")?;
        let rows = st.query_map([], |r| Ok(RomFolder { id: r.get(0)?, path: r.get(1)? }))?;
        let out = rows.collect::<Result<Vec<_>, _>>()?;
        Ok(out)
    }

    // ---- games -----------------------------------------------------------

    /// Upsert everything found in one folder. Existing rows keep their play
    /// stats and emulator override. When `prune` is true, rows for files that
    /// are no longer present are deleted (callers pass false if the scan hit
    /// read errors, so a flaky drive can never wipe the library).
    pub fn apply_scan(
        &mut self,
        folder_id: i64,
        found: &[NewGame],
        prune: bool,
    ) -> AppResult<ScanApplied> {
        let stamp = now();
        let tx = self.conn.transaction()?;
        {
            let mut up = tx.prepare(
                "INSERT INTO games(path, folder_id, system, title, added_at)
                 VALUES (?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT(path) DO UPDATE SET
                     folder_id = excluded.folder_id,
                     system    = excluded.system,
                     title     = excluded.title",
            )?;
            for g in found {
                up.execute(params![g.path, folder_id, g.system, g.title, stamp])?;
            }
        }
        let mut removed = 0usize;
        if prune {
            let keep: HashSet<&str> = found.iter().map(|g| g.path.as_str()).collect();
            let existing: Vec<(i64, String)> = {
                let mut st = tx.prepare("SELECT id, path FROM games WHERE folder_id = ?1")?;
                let rows = st.query_map(params![folder_id], |r| {
                    Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))
                })?;
                let v = rows.collect::<Result<Vec<_>, _>>()?;
                v
            };
            for (id, path) in existing {
                if !keep.contains(path.as_str()) {
                    tx.execute("DELETE FROM games WHERE id = ?1", params![id])?;
                    removed += 1;
                }
            }
        }
        tx.commit()?;
        Ok(ScanApplied { upserted: found.len(), removed })
    }

    pub fn list_games(&self) -> AppResult<Vec<Game>> {
        let sql = format!("SELECT {GAME_COLS} FROM games ORDER BY title COLLATE NOCASE");
        let mut st = self.conn.prepare(&sql)?;
        let rows = st.query_map([], row_to_game)?;
        let out = rows.collect::<Result<Vec<_>, _>>()?;
        Ok(out)
    }

    pub fn get_game(&self, id: i64) -> AppResult<Option<Game>> {
        let sql = format!("SELECT {GAME_COLS} FROM games WHERE id = ?1");
        let g = self
            .conn
            .query_row(&sql, params![id], row_to_game)
            .optional()?;
        Ok(g)
    }

    pub fn set_game_emulator(&self, id: i64, emulator_id: Option<&str>) -> AppResult<()> {
        self.conn.execute(
            "UPDATE games SET emulator_override = ?2 WHERE id = ?1",
            params![id, emulator_id],
        )?;
        Ok(())
    }

    pub fn record_play(&self, id: i64, seconds: i64, played_at: i64) -> AppResult<()> {
        self.conn.execute(
            "UPDATE games SET play_seconds = play_seconds + ?2, last_played = ?3 WHERE id = ?1",
            params![id, seconds, played_at],
        )?;
        Ok(())
    }

    // ---- per-system defaults --------------------------------------------

    pub fn system_defaults(&self) -> AppResult<BTreeMap<String, String>> {
        let mut st = self
            .conn
            .prepare("SELECT system, emulator_id FROM system_defaults")?;
        let rows = st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
        let out = rows.collect::<Result<BTreeMap<_, _>, _>>()?;
        Ok(out)
    }

    pub fn set_system_default(&self, system: &str, emulator_id: Option<&str>) -> AppResult<()> {
        match emulator_id {
            Some(id) => {
                self.conn.execute(
                    "INSERT INTO system_defaults(system, emulator_id) VALUES (?1, ?2)
                     ON CONFLICT(system) DO UPDATE SET emulator_id = excluded.emulator_id",
                    params![system, id],
                )?;
            }
            None => {
                self.conn.execute(
                    "DELETE FROM system_defaults WHERE system = ?1",
                    params![system],
                )?;
            }
        }
        Ok(())
    }

    /// Called when an emulator's manifest is removed so nothing points at it.
    pub fn clear_emulator_references(&self, emulator_id: &str) -> AppResult<()> {
        self.conn.execute(
            "UPDATE games SET emulator_override = NULL WHERE emulator_override = ?1",
            params![emulator_id],
        )?;
        self.conn.execute(
            "DELETE FROM system_defaults WHERE emulator_id = ?1",
            params![emulator_id],
        )?;
        Ok(())
    }
}
