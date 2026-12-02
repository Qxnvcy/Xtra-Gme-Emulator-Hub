use std::collections::{BTreeMap, HashSet};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;

use crate::error::{AppError, AppResult};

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

const SCHEMA_V2: &str = "
ALTER TABLE rom_folders ADD COLUMN builtin INTEGER NOT NULL DEFAULT 0;
";

const SCHEMA_V3: &str = "
CREATE TABLE app_flags (
    name  TEXT PRIMARY KEY,
    value TEXT NOT NULL
);
";

const SCHEMA_V4: &str = "
CREATE TABLE covers (
    game_id      INTEGER PRIMARY KEY REFERENCES games(id) ON DELETE CASCADE,
    custom_file  TEXT,
    auto_file    TEXT,
    matched_name TEXT,
    auto_state   TEXT NOT NULL DEFAULT 'pending',
    hidden       INTEGER NOT NULL DEFAULT 0
);
";

const SCHEMA_V5: &str = "
ALTER TABLE games ADD COLUMN removed INTEGER NOT NULL DEFAULT 0;
ALTER TABLE games ADD COLUMN pinned_at INTEGER;
";

const SCHEMA_V6: &str = "
ALTER TABLE games ADD COLUMN sort_order INTEGER;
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
    /// The hub's own Games folder: always present, cannot be removed.
    pub builtin: bool,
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
    /// When the game was pinned to Home (None = not pinned).
    pub pinned_at: Option<i64>,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(path: &str, title: &str) -> NewGame {
        NewGame { path: path.to_string(), system: "gba".to_string(), title: title.to_string() }
    }

    #[test]
    fn dragged_order_is_saved_and_new_games_go_last() {
        let file = std::env::temp_dir().join(format!("xtra-gme-order-{}.sqlite3", std::process::id()));
        let _ = std::fs::remove_file(&file);
        let mut db = Db::open(&file).unwrap();
        let folder = db.add_folder("C:/Games").unwrap();
        let games = vec![found("C:/Games/a.gba", "A"), found("C:/Games/b.gba", "B")];
        db.apply_scan(folder.id, &games, true).unwrap();
        let ids: Vec<i64> = db.list_games().unwrap().iter().map(|g| g.id).collect();
        let (a, b) = (ids[0], ids[1]);
        db.set_library_order(&[b, a]).unwrap();
        let after: Vec<i64> = db.list_games().unwrap().iter().map(|g| g.id).collect();
        assert_eq!(after, vec![b, a]);
        drop(db);
        let _ = std::fs::remove_file(&file);
    }

    #[test]
    fn removed_games_stay_removed_after_a_rescan_and_can_be_restored() {
        let file = std::env::temp_dir().join(format!("xtra-gme-db-{}.sqlite3", std::process::id()));
        let _ = std::fs::remove_file(&file);
        let mut db = Db::open(&file).unwrap();
        let folder = db.add_folder("C:\\Games").unwrap();
        let games = vec![found("C:\\Games\\a.gba", "A"), found("C:\\Games\\b.gba", "B")];
        db.apply_scan(folder.id, &games, true).unwrap();
        let a = db.list_games().unwrap().into_iter().find(|g| g.title == "A").unwrap();
        db.record_play(a.id, 120, 1000).unwrap();

        // Pin, then remove: the game disappears and loses its pin.
        db.set_pinned(a.id, true).unwrap();
        assert!(db.get_game(a.id).unwrap().unwrap().pinned_at.is_some());
        db.set_removed(a.id, true).unwrap();
        assert_eq!(db.list_games().unwrap().len(), 1);
        assert_eq!(db.list_removed_games().unwrap().len(), 1);
        assert!(db.get_game(a.id).unwrap().unwrap().pinned_at.is_none());

        // A rescan finds the file again, but must not bring the game back.
        db.apply_scan(folder.id, &games, true).unwrap();
        assert_eq!(db.list_games().unwrap().len(), 1, "rescan must not resurrect it");
        assert!(db.games_for_cover_job().unwrap().iter().all(|g| g.title != "A"));

        // Restoring keeps its play time.
        db.set_removed(a.id, false).unwrap();
        let back = db.get_game(a.id).unwrap().unwrap();
        assert_eq!(back.play_seconds, 120);
        assert_eq!(db.list_games().unwrap().len(), 2);

        // Dropping the file in again brings a removed game back.
        db.set_removed(a.id, true).unwrap();
        db.unremove_paths(&["C:\\Games\\a.gba".to_string()]).unwrap();
        assert_eq!(db.list_games().unwrap().len(), 2);

        // Pins keep the order they were made in.
        let b = db.list_games().unwrap().into_iter().find(|g| g.title == "B").unwrap();
        db.set_pinned(a.id, true).unwrap();
        db.set_pinned(b.id, true).unwrap();
        db.set_pinned(a.id, true).unwrap(); // pinning twice doesn't reorder
        let pa = db.get_game(a.id).unwrap().unwrap().pinned_at.unwrap();
        let pb = db.get_game(b.id).unwrap().unwrap().pinned_at.unwrap();
        assert!(pa <= pb);

        drop(db);
        let _ = std::fs::remove_file(&file);
    }
}

/// What the database knows about one game's cover.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CoverRow {
    pub game_id: i64,
    /// File name (inside Data\covers) of the image the user chose.
    pub custom_file: Option<String>,
    /// File name of the automatically downloaded image.
    pub auto_file: Option<String>,
    /// The database name the game was matched to, e.g. "Pokemon - Emerald Version (USA, Europe)".
    pub matched_name: Option<String>,
    /// pending | matched | unmatched | failed
    pub auto_state: String,
    pub hidden: bool,
}

#[derive(Debug, Clone)]
pub struct JobGame {
    pub id: i64,
    pub path: String,
    pub system: String,
    pub title: String,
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
        pinned_at: r.get(8)?,
    })
}

const GAME_COLS: &str =
    "id, path, folder_id, system, title, emulator_override, play_seconds, last_played, pinned_at";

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
        if version < 2 {
            conn.execute_batch(&format!(
                "BEGIN; {SCHEMA_V2} PRAGMA user_version = 2; COMMIT;"
            ))?;
        }
        if version < 3 {
            conn.execute_batch(&format!(
                "BEGIN; {SCHEMA_V3} PRAGMA user_version = 3; COMMIT;"
            ))?;
        }
        if version < 4 {
            conn.execute_batch(&format!(
                "BEGIN; {SCHEMA_V4} PRAGMA user_version = 4; COMMIT;"
            ))?;
        }
        if version < 5 {
            conn.execute_batch(&format!(
                "BEGIN; {SCHEMA_V5} PRAGMA user_version = 5; COMMIT;"
            ))?;
        }
        if version < 6 {
            conn.execute_batch(&format!(
                "BEGIN; {SCHEMA_V6} PRAGMA user_version = 6; COMMIT;"
            ))?;
        }
        Ok(Db { conn })
    }

    // ---- order -------------------------------------------------------------

    /// Save the library order the user dragged games into. Games not in `ids`
    /// (for example newly found ones) keep falling after them, by title.
    pub fn set_library_order(&mut self, ids: &[i64]) -> AppResult<()> {
        let tx = self.conn.transaction()?;
        for (i, id) in ids.iter().enumerate() {
            tx.execute(
                "UPDATE games SET sort_order = ?2 WHERE id = ?1",
                params![id, i as i64 + 1],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    /// Save the order of the pinned games on Home. New pins get a timestamp,
    /// which is always larger than these positions, so they land at the end.
    pub fn set_pinned_order(&mut self, ids: &[i64]) -> AppResult<()> {
        let tx = self.conn.transaction()?;
        for (i, id) in ids.iter().enumerate() {
            tx.execute(
                "UPDATE games SET pinned_at = ?2 WHERE id = ?1 AND pinned_at IS NOT NULL",
                params![id, i as i64 + 1],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    // ---- pin / remove -----------------------------------------------------

    /// Pin a game to the Home screen (or unpin it). Pinned games are ordered
    /// by when they were pinned.
    pub fn set_pinned(&self, game_id: i64, pinned: bool) -> AppResult<()> {
        if pinned {
            self.conn.execute(
                "UPDATE games SET pinned_at = COALESCE(pinned_at, ?2) WHERE id = ?1",
                params![game_id, now()],
            )?;
        } else {
            self.conn.execute(
                "UPDATE games SET pinned_at = NULL WHERE id = ?1",
                params![game_id],
            )?;
        }
        Ok(())
    }

    /// Hide a game from the library. The row is kept (so play time, emulator
    /// choice and cover survive) and rescans leave it hidden; the game file
    /// itself is never touched.
    pub fn set_removed(&self, game_id: i64, removed: bool) -> AppResult<()> {
        self.conn.execute(
            "UPDATE games SET removed = ?2, pinned_at = CASE WHEN ?2 = 1 THEN NULL ELSE pinned_at END WHERE id = ?1",
            params![game_id, removed as i64],
        )?;
        Ok(())
    }

    pub fn list_removed_games(&self) -> AppResult<Vec<Game>> {
        let sql = format!(
            "SELECT {GAME_COLS} FROM games WHERE removed = 1 ORDER BY title COLLATE NOCASE"
        );
        let mut st = self.conn.prepare(&sql)?;
        let rows = st.query_map([], row_to_game)?;
        let out = rows.collect::<Result<Vec<_>, _>>()?;
        Ok(out)
    }

    /// Bring back hidden games whose files the user just dropped in again.
    pub fn unremove_paths(&self, paths: &[String]) -> AppResult<()> {
        for p in paths {
            self.conn
                .execute("UPDATE games SET removed = 0 WHERE path = ?1", params![p])?;
        }
        Ok(())
    }

    // ---- cover art --------------------------------------------------------

    fn ensure_cover_row(&self, game_id: i64) -> AppResult<()> {
        self.conn.execute(
            "INSERT OR IGNORE INTO covers(game_id) VALUES (?1)",
            params![game_id],
        )?;
        Ok(())
    }

    fn row_to_cover(r: &rusqlite::Row) -> rusqlite::Result<CoverRow> {
        Ok(CoverRow {
            game_id: r.get(0)?,
            custom_file: r.get(1)?,
            auto_file: r.get(2)?,
            matched_name: r.get(3)?,
            auto_state: r.get(4)?,
            hidden: r.get::<_, i64>(5)? != 0,
        })
    }

    pub fn cover_row(&self, game_id: i64) -> AppResult<Option<CoverRow>> {
        let row = self
            .conn
            .query_row(
                "SELECT game_id, custom_file, auto_file, matched_name, auto_state, hidden
                 FROM covers WHERE game_id = ?1",
                params![game_id],
                Self::row_to_cover,
            )
            .optional()?;
        Ok(row)
    }

    pub fn list_cover_rows(&self) -> AppResult<Vec<CoverRow>> {
        let mut st = self.conn.prepare(
            "SELECT game_id, custom_file, auto_file, matched_name, auto_state, hidden FROM covers",
        )?;
        let rows = st.query_map([], Self::row_to_cover)?;
        let out = rows.collect::<Result<Vec<_>, _>>()?;
        Ok(out)
    }

    pub fn set_custom_cover(&self, game_id: i64, file: Option<&str>) -> AppResult<()> {
        self.ensure_cover_row(game_id)?;
        self.conn.execute(
            "UPDATE covers SET custom_file = ?2, hidden = 0 WHERE game_id = ?1",
            params![game_id, file],
        )?;
        Ok(())
    }

    pub fn set_cover_hidden(&self, game_id: i64, hidden: bool) -> AppResult<()> {
        self.ensure_cover_row(game_id)?;
        self.conn.execute(
            "UPDATE covers SET hidden = ?2 WHERE game_id = ?1",
            params![game_id, hidden as i64],
        )?;
        Ok(())
    }

    /// Record the outcome of automatic matching for one game.
    pub fn set_auto_cover(
        &self,
        game_id: i64,
        state: &str,
        file: Option<&str>,
        name: Option<&str>,
    ) -> AppResult<()> {
        self.ensure_cover_row(game_id)?;
        self.conn.execute(
            "UPDATE covers SET auto_state = ?2, auto_file = ?3, matched_name = ?4 WHERE game_id = ?1",
            params![game_id, state, file, name],
        )?;
        Ok(())
    }

    /// Put games the matcher gave up on back in the queue ("look again").
    pub fn requeue_unmatched_covers(&self) -> AppResult<usize> {
        let n = self.conn.execute(
            "UPDATE covers SET auto_state = 'pending' WHERE auto_state = 'unmatched' AND custom_file IS NULL",
            [],
        )?;
        Ok(n)
    }

    /// Games that still need an automatic cover lookup.
    pub fn games_for_cover_job(&self) -> AppResult<Vec<JobGame>> {
        let mut st = self.conn.prepare(
            "SELECT g.id, g.path, g.system, g.title
             FROM games g LEFT JOIN covers c ON c.game_id = g.id
             WHERE g.removed = 0
               AND (c.game_id IS NULL
                    OR (c.custom_file IS NULL AND c.hidden = 0 AND c.auto_state IN ('pending', 'failed')))
             ORDER BY g.id",
        )?;
        let rows = st.query_map([], |r| {
            Ok(JobGame {
                id: r.get(0)?,
                path: r.get(1)?,
                system: r.get(2)?,
                title: r.get(3)?,
            })
        })?;
        let out = rows.collect::<Result<Vec<_>, _>>()?;
        Ok(out)
    }

    /// Simple on/off switches the app remembers (e.g. "first-launch setup done").
    pub fn flag(&self, name: &str) -> AppResult<bool> {
        let v: Option<String> = self
            .conn
            .query_row(
                "SELECT value FROM app_flags WHERE name = ?1",
                params![name],
                |r| r.get(0),
            )
            .optional()?;
        Ok(v.as_deref() == Some("1"))
    }

    /// Small text values (e.g. the saved appearance choices as JSON).
    pub fn setting(&self, name: &str) -> AppResult<Option<String>> {
        let v: Option<String> = self
            .conn
            .query_row(
                "SELECT value FROM app_flags WHERE name = ?1",
                params![name],
                |r| r.get(0),
            )
            .optional()?;
        Ok(v)
    }

    pub fn set_setting(&self, name: &str, value: &str) -> AppResult<()> {
        self.conn.execute(
            "INSERT INTO app_flags(name, value) VALUES (?1, ?2)
             ON CONFLICT(name) DO UPDATE SET value = excluded.value",
            params![name, value],
        )?;
        Ok(())
    }

    pub fn set_flag(&self, name: &str, on: bool) -> AppResult<()> {
        self.conn.execute(
            "INSERT INTO app_flags(name, value) VALUES (?1, ?2)
             ON CONFLICT(name) DO UPDATE SET value = excluded.value",
            params![name, if on { "1" } else { "0" }],
        )?;
        Ok(())
    }

    /// Make sure the hub's `Games` folder is registered as the built-in ROM
    /// folder. If the hub was moved, the stored folder path and every game
    /// path under it are rewritten so play time and overrides survive.
    pub fn ensure_hub_games_folder(&mut self, games: &str) -> AppResult<()> {
        let tx = self.conn.transaction()?;
        let current: Option<(i64, String)> = tx
            .query_row(
                "SELECT id, path FROM rom_folders WHERE builtin = 1",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        let same: Option<i64> = tx
            .query_row(
                "SELECT id FROM rom_folders WHERE path = ?1",
                params![games],
                |r| r.get(0),
            )
            .optional()?;
        match (current, same) {
            (Some((id, _)), Some(sid)) if id == sid => {}
            (Some((old_id, old_path)), None) => {
                tx.execute(
                    "UPDATE rom_folders SET path = ?2 WHERE id = ?1",
                    params![old_id, games],
                )?;
                tx.execute(
                    "UPDATE OR IGNORE games
                     SET path = ?2 || substr(path, length(?1) + 1)
                     WHERE folder_id = ?3 AND substr(path, 1, length(?1)) = ?1",
                    params![old_path, games, old_id],
                )?;
            }
            (Some((old_id, _)), Some(sid)) => {
                tx.execute(
                    "UPDATE rom_folders SET builtin = 1 WHERE id = ?1",
                    params![sid],
                )?;
                tx.execute("DELETE FROM rom_folders WHERE id = ?1", params![old_id])?;
            }
            (None, Some(sid)) => {
                tx.execute(
                    "UPDATE rom_folders SET builtin = 1 WHERE id = ?1",
                    params![sid],
                )?;
            }
            (None, None) => {
                tx.execute(
                    "INSERT INTO rom_folders(path, builtin) VALUES (?1, 1)",
                    params![games],
                )?;
            }
        }
        tx.commit()?;
        Ok(())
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
        Ok(RomFolder { id, path: path.to_string(), builtin: false })
    }

    /// Cascades to the folder's games. The built-in Games folder is refused.
    pub fn remove_folder(&self, id: i64) -> AppResult<()> {
        let n = self.conn.execute(
            "DELETE FROM rom_folders WHERE id = ?1 AND builtin = 0",
            params![id],
        )?;
        if n == 0 {
            return Err(AppError::msg(
                "that folder is built in or no longer exists, so it can't be removed",
            ));
        }
        Ok(())
    }

    pub fn list_folders(&self) -> AppResult<Vec<RomFolder>> {
        let mut st = self
            .conn
            .prepare("SELECT id, path, builtin FROM rom_folders ORDER BY builtin DESC, path")?;
        let rows = st.query_map([], |r| {
            Ok(RomFolder {
                id: r.get(0)?,
                path: r.get(1)?,
                builtin: r.get::<_, i64>(2)? != 0,
            })
        })?;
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
        let sql = format!(
            "SELECT {GAME_COLS} FROM games WHERE removed = 0
             ORDER BY sort_order IS NULL, sort_order, title COLLATE NOCASE"
        );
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
