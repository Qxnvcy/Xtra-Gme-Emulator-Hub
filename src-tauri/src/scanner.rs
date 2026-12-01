use std::collections::{BTreeMap, BTreeSet};

use walkdir::WalkDir;

use crate::db::NewGame;
use crate::detect;

pub struct Discovery {
    pub games: Vec<NewGame>,
    /// Files whose extension belongs to more than one system and whose header
    /// didn't identify exactly one (see `detect`). Skipped, never guessed.
    pub skipped_ambiguous: usize,
    pub errors: usize,
}

/// Walk `folder` and classify files using the manifests' extension map.
/// Pure filesystem work: takes no locks and never touches the database.
pub fn discover(ext_map: &BTreeMap<String, BTreeSet<String>>, folder: &str) -> Discovery {
    let mut d = Discovery { games: Vec::new(), skipped_ambiguous: 0, errors: 0 };

    for entry in WalkDir::new(folder).follow_links(false) {
        let entry = match entry {
            Ok(e) => e,
            Err(_) => {
                d.errors += 1;
                continue;
            }
        };
        if !entry.file_type().is_file() {
            continue;
        }
        let path = entry.path();
        let ext = match path.extension().and_then(|e| e.to_str()) {
            Some(e) => e.to_ascii_lowercase(),
            None => continue,
        };
        let Some(systems) = ext_map.get(&ext) else {
            continue;
        };
        // Several systems claim this extension: look inside the file.
        let detected = if systems.len() > 1 {
            match detect::classify_disc(path, systems) {
                Some(s) => Some(s),
                None => {
                    d.skipped_ambiguous += 1;
                    continue;
                }
            }
        } else {
            None
        };
        // Paths that are not valid UTF-8 cannot be stored or passed back
        // reliably; count them rather than mangle them.
        let Some(path_str) = path.to_str() else {
            d.errors += 1;
            continue;
        };
        let title = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or(path_str)
            .to_string();
        d.games.push(NewGame {
            path: path_str.to_string(),
            system: detected
                .unwrap_or_else(|| systems.iter().next().cloned().unwrap_or_default()),
            title,
        });
    }
    d
}
