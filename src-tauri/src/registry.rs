use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::error::{AppError, AppResult};
use crate::manifest::{self, Manifest, MAX_MANIFEST_BYTES};
use crate::paths::Paths;

/// Manifests shipped inside the exe. Adding a bundled emulator = add a file in
/// `manifests/` and a line here.
const BUNDLED: &[(&str, &str)] = &[
    ("ares.json", include_str!("../../manifests/ares.json")),
    ("azahar.json", include_str!("../../manifests/azahar.json")),
    ("cemu.json", include_str!("../../manifests/cemu.json")),
    ("dolphin.json", include_str!("../../manifests/dolphin.json")),
    ("duckstation.json", include_str!("../../manifests/duckstation.json")),
    ("melonds.json", include_str!("../../manifests/melonds.json")),
    ("mesen2.json", include_str!("../../manifests/mesen2.json")),
    ("mgba.json", include_str!("../../manifests/mgba.json")),
    ("pcsx2.json", include_str!("../../manifests/pcsx2.json")),
    ("ppsspp.json", include_str!("../../manifests/ppsspp.json")),
    ("project64.json", include_str!("../../manifests/project64.json")),
    ("rmg.json", include_str!("../../manifests/rmg.json")),
    ("rpcs3.json", include_str!("../../manifests/rpcs3.json")),
    ("snes9x.json", include_str!("../../manifests/snes9x.json")),
    ("stella.json", include_str!("../../manifests/stella.json")),
    ("xemu.json", include_str!("../../manifests/xemu.json")),
    ("xenia.json", include_str!("../../manifests/xenia.json")),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    Bundled,
    User,
}

/// A required file that isn't there yet.
#[derive(Debug, Clone)]
pub struct MissingFile {
    pub path: PathBuf,
    pub note: Option<String>,
}

impl MissingFile {
    /// "C:\...\bios\*.bin (Place your own BIOS dump here)"
    pub fn describe(&self) -> String {
        match &self.note {
            Some(n) => format!("{} ({n})", self.path.display()),
            None => self.path.display().to_string(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct Entry {
    pub manifest: Manifest,
    pub origin: Origin,
    /// The file a user manifest was loaded from (None for bundled).
    pub file: Option<PathBuf>,
}

/// What the UI shows before the user confirms an import. `json` is the exact
/// text that will be written if they confirm.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ManifestPreview {
    pub manifest: Manifest,
    /// Name of an existing emulator with the same id that this would replace.
    pub replaces: Option<String>,
    pub json: String,
}

pub struct Registry {
    paths: Paths,
    entries: Vec<Entry>,
    pub load_errors: Vec<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A broken bundled manifest would otherwise fail silently at startup.
    #[test]
    fn every_bundled_manifest_is_valid_and_pinned() {
        let mut ids = BTreeSet::new();
        for (name, text) in BUNDLED {
            let m = manifest::parse(text).unwrap_or_else(|e| panic!("{name}: {e}"));
            assert!(ids.insert(m.id.clone()), "{name}: duplicate id {}", m.id);
            // Emulators with no download (installed by hand) have nothing to pin.
            if let Some(src) = m.source.as_ref() {
                assert!(src.sha256.is_some(), "{name}: bundled downloads must pin sha256");
            }
        }
    }
}

fn read_manifest_file(p: &Path) -> AppResult<Manifest> {
    let meta = std::fs::metadata(p)?;
    if meta.len() > MAX_MANIFEST_BYTES {
        return Err(AppError::msg("manifest file is larger than 256 KB"));
    }
    let text = std::fs::read_to_string(p)?;
    manifest::parse(&text)
}

impl Registry {
    pub fn load(paths: &Paths) -> Registry {
        let mut r = Registry {
            paths: paths.clone(),
            entries: Vec::new(),
            load_errors: Vec::new(),
        };
        r.reload();
        r
    }

    pub fn reload(&mut self) {
        let mut by_id: BTreeMap<String, Entry> = BTreeMap::new();
        let mut errors: Vec<String> = Vec::new();

        for (name, text) in BUNDLED {
            match manifest::parse(text) {
                Ok(m) => {
                    by_id.insert(
                        m.id.clone(),
                        Entry { manifest: m, origin: Origin::Bundled, file: None },
                    );
                }
                Err(e) => errors.push(format!("bundled {name}: {e}")),
            }
        }

        if let Ok(rd) = std::fs::read_dir(self.paths.manifests()) {
            for ent in rd.flatten() {
                let p = ent.path();
                let is_json = p
                    .extension()
                    .and_then(|e| e.to_str())
                    .map_or(false, |e| e.eq_ignore_ascii_case("json"));
                if !is_json {
                    continue;
                }
                match read_manifest_file(&p) {
                    Ok(m) => {
                        by_id.insert(
                            m.id.clone(),
                            Entry { manifest: m, origin: Origin::User, file: Some(p.clone()) },
                        );
                    }
                    Err(e) => errors.push(format!("{}: {e}", p.display())),
                }
            }
        }

        let mut entries: Vec<Entry> = by_id.into_values().collect();
        entries.sort_by_key(|e| e.manifest.name.to_lowercase());
        self.entries = entries;
        self.load_errors = errors;
        self.ensure_install_dirs();
    }

    /// Create `Emulators\<id>\` for every known emulator so the user can see
    /// exactly where each one's files go.
    fn ensure_install_dirs(&self) {
        for e in &self.entries {
            let _ = std::fs::create_dir_all(self.install_dir(&e.manifest));
        }
    }

    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    pub fn get(&self, id: &str) -> Option<&Entry> {
        self.entries.iter().find(|e| e.manifest.id == id)
    }

    pub fn emulators_for(&self, system: &str) -> Vec<&Manifest> {
        self.entries
            .iter()
            .map(|e| &e.manifest)
            .filter(|m| m.systems.iter().any(|s| s == system))
            .collect()
    }

    pub fn install_dir(&self, m: &Manifest) -> PathBuf {
        self.paths.emulator_dir(&m.id)
    }

    pub fn exe_path(&self, m: &Manifest) -> PathBuf {
        self.install_dir(m).join(&m.exe)
    }

    pub fn is_installed(&self, m: &Manifest) -> bool {
        self.exe_path(m).is_file()
    }

    /// Required files (BIOS, keys, firmware) that are not present. A `*`
    /// pattern is satisfied by any one matching file in the folder.
    pub fn missing_requirements(&self, m: &Manifest) -> Vec<MissingFile> {
        let dir = self.install_dir(m);
        let mut missing = Vec::new();
        for r in &m.requires {
            let folder = dir.join(&r.folder);
            let present = if r.file.contains('*') {
                std::fs::read_dir(&folder).map_or(false, |rd| {
                    rd.flatten().any(|e| {
                        e.file_type().map_or(false, |t| t.is_file())
                            && e.file_name()
                                .to_str()
                                .map_or(false, |n| manifest::glob_match(&r.file, n))
                    })
                })
            } else {
                folder.join(&r.file).is_file()
            };
            if !present {
                missing.push(MissingFile {
                    path: folder.join(&r.file),
                    note: r.note.clone(),
                });
            }
        }
        missing
    }

    /// file extension -> set of system ids that claim it. One system = the file
    /// can be classified; several = ambiguous (Stage 1 skips these).
    pub fn extension_map(&self) -> BTreeMap<String, BTreeSet<String>> {
        let mut map: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for e in &self.entries {
            for (system, exts) in &e.manifest.extensions {
                for x in exts {
                    map.entry(x.clone()).or_default().insert(system.clone());
                }
            }
        }
        map
    }

    pub fn preview(&self, src: &Path) -> AppResult<ManifestPreview> {
        let manifest = read_manifest_file(src)?;
        let replaces = self.get(&manifest.id).map(|e| e.manifest.name.clone());
        let json = serde_json::to_string_pretty(&manifest)?;
        Ok(ManifestPreview { manifest, replaces, json })
    }

    /// Writes exactly what the user confirmed (re-validated). The caller passes
    /// the `json` from `preview`, so nothing can change between confirm and write.
    pub fn import_json(&mut self, json: &str) -> AppResult<Manifest> {
        let m = manifest::parse(json)?;
        let dest = self.paths.manifests().join(format!("{}.json", m.id));
        std::fs::write(&dest, serde_json::to_string_pretty(&m)?)?;
        self.reload();
        Ok(m)
    }

    /// Removes a user-added manifest file. Does not touch installed emulator files.
    pub fn remove_user(&mut self, id: &str) -> AppResult<()> {
        let file = {
            let entry = self
                .get(id)
                .ok_or_else(|| AppError::msg("no such emulator"))?;
            if entry.origin != Origin::User {
                return Err(AppError::msg("built-in emulators cannot be removed"));
            }
            entry.file.clone()
        };
        if let Some(f) = file {
            std::fs::remove_file(f)?;
        }
        self.reload();
        Ok(())
    }
}
