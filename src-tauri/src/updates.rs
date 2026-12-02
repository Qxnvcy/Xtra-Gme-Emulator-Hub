//! Looks for newer emulator releases. The only thing sent is a public GitHub
//! "latest release" request per installed emulator that is downloaded from
//! GitHub; nothing about the user or their games leaves the machine.
//!
//! When the new release has a file that clearly matches the one the hub
//! installs today, and GitHub publishes that file's SHA-256, the hub can
//! download and verify it itself ("Update now").

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::error::{AppError, AppResult};
use crate::installer;
use crate::state::AppState;

/// The file of a newer release that can be installed, with its checked hash.
#[derive(Debug, Clone, Serialize)]
pub struct AssetPin {
    pub url: String,
    pub name: String,
    pub sha256: String,
    pub size: u64,
}

/// A newer upstream release than the one installed.
#[derive(Debug, Clone, Serialize)]
pub struct Upstream {
    pub tag: String,
    pub url: String,
    /// Present when the hub can install this release itself.
    pub asset: Option<AssetPin>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
    size: u64,
    browser_download_url: String,
    /// "sha256:<hex>", published by GitHub for each uploaded file.
    #[serde(default)]
    digest: Option<String>,
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    html_url: String,
    #[serde(default)]
    assets: Vec<Asset>,
}

/// `https://github.com/{owner}/{repo}/releases/download/{tag}/{file}` -> parts.
fn github_parts(url: &str) -> Option<(String, String, String, String)> {
    let rest = url.strip_prefix("https://github.com/")?;
    let mut it = rest.split('/');
    let owner = it.next()?;
    let repo = it.next()?;
    if it.next()? != "releases" || it.next()? != "download" {
        return None;
    }
    let tag = it.next()?;
    let file = it.next()?;
    if owner.is_empty() || repo.is_empty() || tag.is_empty() || file.is_empty() {
        return None;
    }
    Some((owner.into(), repo.into(), tag.into(), file.into()))
}

fn norm(tag: &str) -> String {
    tag.trim().trim_start_matches(['v', 'V']).to_ascii_lowercase()
}

/// Letters only, lower case: "cemu-2.6-windows-x64.zip" -> "cemuwindowsxzip".
fn skeleton(name: &str) -> String {
    name.chars()
        .filter(|c| c.is_ascii_alphabetic())
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

fn ext(name: &str) -> String {
    name.rsplit('.').next().unwrap_or("").to_ascii_lowercase()
}

/// Find the file in the new release that is "the same download" as the file
/// the hub installs now. Returns None unless it is clear which one.
fn pick_asset<'a>(
    old_file: &str,
    old_tag: &str,
    new_tag: &str,
    assets: &'a [Asset],
) -> Option<&'a Asset> {
    let want_ext = ext(old_file);
    let usable = |a: &&Asset| ext(&a.name) == want_ext && a.digest.as_deref().map_or(false, |d| d.starts_with("sha256:"));

    // 1. The old name with the version swapped for the new one (or unchanged
    //    for projects whose file names carry no version).
    let (o, n) = (norm(old_tag), norm(new_tag));
    let swapped = if o.is_empty() { old_file.to_string() } else { old_file.replace(&o, &n) };
    for cand in [swapped.as_str(), old_file] {
        if let Some(a) = assets.iter().filter(usable).find(|a| a.name.eq_ignore_ascii_case(cand)) {
            return Some(a);
        }
    }

    // 2. Exactly one file with the same letters in its name (so "win64" is
    //    never confused with "win32": those have different digits and, when
    //    both exist, we give up rather than guess).
    let sk = skeleton(old_file);
    let same: Vec<&Asset> = assets
        .iter()
        .filter(usable)
        .filter(|a| skeleton(&a.name) == sk)
        .collect();
    if same.len() == 1 {
        return Some(same[0]);
    }
    None
}

fn pin_of(a: &Asset, owner: &str, repo: &str) -> Option<AssetPin> {
    let hex = a.digest.as_deref()?.strip_prefix("sha256:")?.to_ascii_lowercase();
    if hex.len() != 64 || !hex.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    // Only files from the same project's own release downloads.
    let prefix = format!("https://github.com/{owner}/{repo}/releases/download/");
    if !a.browser_download_url.starts_with(&prefix) {
        return None;
    }
    Some(AssetPin {
        url: a.browser_download_url.clone(),
        name: a.name.clone(),
        sha256: hex,
        size: a.size,
    })
}

/// Ask GitHub about every installed, GitHub-hosted emulator and remember which
/// ones have a newer release than the one installed. Returns how many do.
pub fn check_all(state: &AppState) -> AppResult<usize> {
    // Gather the work first so no lock is held during network calls.
    // (id, owner, repo, installed tag, manifest file name)
    let work: Vec<(String, String, String, String, String)> = {
        let reg = state.registry()?;
        reg.entries()
            .iter()
            .filter(|e| reg.is_installed(&e.manifest))
            .filter_map(|e| {
                let src = e.manifest.source.as_ref()?;
                let (o, r, tag, file) = github_parts(&src.url)?;
                // What is installed now: a runtime-installed release records
                // its own tag; otherwise it is the manifest's.
                let installed = installer::read_marker(&reg.install_dir(&e.manifest))
                    .filter(|m| m.dynamic)
                    .map(|m| m.version)
                    .unwrap_or(tag);
                Some((e.manifest.id.clone(), o, r, installed, file))
            })
            .collect()
    };

    let mut found: BTreeMap<String, Upstream> = BTreeMap::new();
    for (id, owner, repo, installed, file) in work {
        let url = format!("https://api.github.com/repos/{owner}/{repo}/releases/latest");
        // A failed or rate-limited lookup just means "unknown" for that one.
        let Ok(Some(bytes)) = installer::fetch_small(&url, 4 * 1024 * 1024) else {
            continue;
        };
        let Ok(rel) = serde_json::from_slice::<Release>(&bytes) else {
            continue;
        };
        if !rel.html_url.starts_with("https://github.com/") {
            continue;
        }
        if norm(&rel.tag_name) == norm(&installed) {
            continue;
        }
        let asset = pick_asset(&file, &installed, &rel.tag_name, &rel.assets)
            .and_then(|a| pin_of(a, &owner, &repo));
        found.insert(id, Upstream { tag: rel.tag_name, url: rel.html_url, asset });
    }

    let n = found.len();
    *state
        .upstream
        .lock()
        .map_err(|_| AppError::msg("internal error: update lock poisoned"))? = found;
    Ok(n)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn asset(name: &str, digest: bool) -> Asset {
        Asset {
            name: name.into(),
            size: 10,
            browser_download_url: format!("https://github.com/o/r/releases/download/t/{name}"),
            digest: digest.then(|| format!("sha256:{}", "a".repeat(64))),
        }
    }

    #[test]
    fn parses_github_download_urls() {
        let p = github_parts(
            "https://github.com/cemu-project/Cemu/releases/download/v2.6/cemu-2.6-windows-x64.zip",
        )
        .unwrap();
        assert_eq!(
            p,
            ("cemu-project".into(), "Cemu".into(), "v2.6".into(), "cemu-2.6-windows-x64.zip".into())
        );
        assert!(github_parts("https://example.com/a/b/releases/download/v1/x.zip").is_none());
        assert!(github_parts("https://github.com/a/b/archive/v1.zip").is_none());
        assert_eq!(norm("V2.6"), norm("2.6"));
    }

    #[test]
    fn picks_the_matching_file_and_refuses_to_guess() {
        let assets = vec![
            asset("cemu-2.7-windows-x64.zip", true),
            asset("cemu-2.7-ubuntu-22.04-x64.zip", true),
            asset("Cemu-2.7-x86_64.AppImage", true),
        ];
        let a = pick_asset("cemu-2.6-windows-x64.zip", "v2.6", "v2.7", &assets).unwrap();
        assert_eq!(a.name, "cemu-2.7-windows-x64.zip");

        // No published hash: not installable.
        let no_hash = vec![asset("cemu-2.7-windows-x64.zip", false)];
        assert!(pick_asset("cemu-2.6-windows-x64.zip", "v2.6", "v2.7", &no_hash).is_none());

        // Two equally good candidates: give up.
        let two = vec![asset("tool-9-win32.zip", true), asset("tool-9-win64.zip", true)];
        assert!(pick_asset("tool-8-win-x.zip", "8", "9", &two).is_none());

        // File name with no version in it stays the same.
        let same = vec![asset("xenia_canary_windows_.zip", true)];
        assert!(pick_asset("xenia_canary_windows_.zip", "abc", "def", &same).is_some());
    }

    #[test]
    fn pins_only_hashes_and_project_urls() {
        assert!(pin_of(&asset("a.zip", true), "o", "r").is_some());
        assert!(pin_of(&asset("a.zip", false), "o", "r").is_none());
        assert!(pin_of(&asset("a.zip", true), "other", "r").is_none());
    }
}
