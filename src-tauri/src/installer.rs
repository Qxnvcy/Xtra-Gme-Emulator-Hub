//! Downloads, verifies, and installs an emulator described by a manifest.
//!
//! Order matters for safety: download -> verify SHA-256 -> extract into a
//! staging folder -> check the exe is there -> merge into the install folder.
//! Nothing from the archive is ever executed by this module.

use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::Path;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::db::now;
use crate::error::{AppError, AppResult};
use crate::extract;
use crate::manifest::{Manifest, Source};
use crate::paths::Paths;

const MAX_DOWNLOAD_BYTES: u64 = 4 * 1024 * 1024 * 1024;
const MAX_REDIRECTS: usize = 5;

/// Written into an emulator's folder by the installer. Its absence means the
/// files were copied in by hand ("manual").
pub const MARKER_FILE: &str = ".xtra-gme.json";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Marker {
    pub version: String,
    pub sha256: String,
    pub url: String,
    pub installed_at: i64,
    /// Installed from an upstream release the hub found itself (not the
    /// version in the hub's manifest).
    #[serde(default)]
    pub dynamic: bool,
}

pub fn read_marker(install_dir: &Path) -> Option<Marker> {
    let text = fs::read_to_string(install_dir.join(MARKER_FILE)).ok()?;
    serde_json::from_str(&text).ok()
}

fn write_marker(install_dir: &Path, marker: &Marker) -> AppResult<()> {
    fs::write(
        install_dir.join(MARKER_FILE),
        serde_json::to_string_pretty(marker)?,
    )?;
    Ok(())
}

/// Remember that this install came from an upstream release found at runtime.
pub fn mark_dynamic(install_dir: &Path) -> AppResult<()> {
    if let Some(mut m) = read_marker(install_dir) {
        m.dynamic = true;
        write_marker(install_dir, &m)?;
    }
    Ok(())
}

/// Called with (stage, done, total). Stages: "downloading", "extracting", "finishing".
pub type ProgressFn<'a> = &'a mut dyn FnMut(&'static str, u64, u64);

pub struct InstallOutcome {
    /// SHA-256 of the file that was downloaded.
    pub sha256: String,
    /// True when it matched a hash pinned in the manifest.
    pub verified: bool,
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Resolve a redirect target. Only https is ever followed.
fn resolve_location(current: &str, location: &str) -> AppResult<String> {
    if location.starts_with("https://") {
        return Ok(location.to_string());
    }
    if location.starts_with("http://") {
        return Err(AppError::msg(
            "download blocked: the server tried to redirect to an unencrypted (http) address",
        ));
    }
    if location.starts_with('/') && !location.starts_with("//") {
        // Same-host relative redirect: keep scheme + host from the current URL.
        let after_scheme = &current["https://".len()..];
        let host_end = after_scheme.find('/').unwrap_or(after_scheme.len());
        return Ok(format!("https://{}{}", &after_scheme[..host_end], location));
    }
    Err(AppError::msg("download blocked: unsupported redirect"))
}

/// GET `url`, following up to 5 redirects, refusing anything that isn't https.
/// An HTTP error status comes back as `Ok(Err(status))` so callers can treat a
/// 404 differently from a network failure.
fn open_https_status(url: &str) -> AppResult<Result<ureq::Response, u16>> {
    let agent = ureq::AgentBuilder::new()
        .redirects(0)
        .timeout_connect(Duration::from_secs(20))
        .timeout_read(Duration::from_secs(60))
        .user_agent("Xtra-Gme-Emulator-Hub")
        .build();
    let mut current = url.to_string();
    for _ in 0..=MAX_REDIRECTS {
        if !current.starts_with("https://") {
            return Err(AppError::msg(
                "download blocked: only https:// addresses are allowed",
            ));
        }
        let resp = match agent.get(&current).call() {
            Ok(r) => r,
            Err(ureq::Error::Status(code, _)) => return Ok(Err(code)),
            Err(e) => return Err(AppError::msg(format!("download failed: {e}"))),
        };
        if (300..400).contains(&resp.status()) {
            let loc = resp
                .header("location")
                .ok_or_else(|| AppError::msg("the server sent a redirect with no destination"))?
                .to_string();
            current = resolve_location(&current, &loc)?;
            continue;
        }
        return Ok(Ok(resp));
    }
    Err(AppError::msg("download blocked: too many redirects"))
}

fn open_https(url: &str) -> AppResult<ureq::Response> {
    match open_https_status(url)? {
        Ok(r) => Ok(r),
        Err(code) => Err(AppError::msg(format!(
            "the download server answered with HTTP {code}. The link in the manifest may be out of date"
        ))),
    }
}

/// Download a small file into memory (https only, same redirect rules as the
/// installer). `Ok(None)` means the server said 404. Anything bigger than
/// `max_bytes` is refused.
pub fn fetch_small(url: &str, max_bytes: u64) -> AppResult<Option<Vec<u8>>> {
    let resp = match open_https_status(url)? {
        Ok(r) => r,
        Err(404) => return Ok(None),
        Err(code) => {
            return Err(AppError::msg(format!("the server answered with HTTP {code}")))
        }
    };
    let mut body = Vec::new();
    resp.into_reader()
        .take(max_bytes + 1)
        .read_to_end(&mut body)
        .map_err(|e| AppError::msg(format!("the download was interrupted: {e}")))?;
    if body.len() as u64 > max_bytes {
        return Err(AppError::msg("the file is larger than allowed, so it was refused"));
    }
    Ok(Some(body))
}

/// Stream `url` into `dest`, hashing as it goes. If `expected` is given the
/// hash must match, otherwise this returns an error and the caller deletes
/// the file. Returns the SHA-256 (lowercase hex) of what was downloaded.
pub fn download(
    url: &str,
    dest: &Path,
    expected: Option<&str>,
    expected_size: Option<u64>,
    progress: ProgressFn,
) -> AppResult<String> {
    let resp = open_https(url)?;
    let total = resp
        .header("content-length")
        .and_then(|v| v.parse::<u64>().ok())
        .unwrap_or(0);
    // If the manifest says how big the file should be, anything clearly bigger
    // is the wrong file: refuse early instead of downloading it all.
    let limit = expected_size
        .map(|s| s.saturating_add(1024 * 1024))
        .unwrap_or(MAX_DOWNLOAD_BYTES)
        .min(MAX_DOWNLOAD_BYTES);
    if total > limit {
        return Err(AppError::msg(
            "the download is larger than the manifest says it should be, so it was refused",
        ));
    }
    let mut reader = resp.into_reader();
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut out = File::create(dest)?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 64 * 1024];
    let mut done = 0u64;
    let mut last_emit: Option<Instant> = None;
    loop {
        let n = reader
            .read(&mut buf)
            .map_err(|e| AppError::msg(format!("the download was interrupted: {e}")))?;
        if n == 0 {
            break;
        }
        done += n as u64;
        if done > limit {
            return Err(AppError::msg(
                "the download grew larger than expected, so it was stopped",
            ));
        }
        hasher.update(&buf[..n]);
        out.write_all(&buf[..n])?;
        if last_emit.map_or(true, |t| t.elapsed() >= Duration::from_millis(100)) {
            progress("downloading", done, total);
            last_emit = Some(Instant::now());
        }
    }
    out.flush()?;
    progress("downloading", done, total.max(done));

    let digest = hex(&hasher.finalize());
    if let Some(exp) = expected {
        if !digest.eq_ignore_ascii_case(exp) {
            return Err(AppError::msg(format!(
                "the download does not match the expected SHA-256, so it was thrown away. Expected {exp}, got {digest}"
            )));
        }
    }
    Ok(digest)
}

fn install_inner(
    paths: &Paths,
    m: &Manifest,
    src: &Source,
    part: &Path,
    staging: &Path,
    progress: ProgressFn,
) -> AppResult<String> {
    let sha256 = download(
        &src.url,
        part,
        src.sha256.as_deref(),
        src.size,
        &mut *progress,
    )?;

    progress("extracting", 0, 0);
    extract::extract_archive(part, &src.archive, staging)?;
    let root = extract::content_root(staging, &m.exe)?;

    progress("finishing", 0, 0);
    let dest = paths.emulator_dir(&m.id);
    extract::merge_copy(&root, &dest)?;
    for f in &m.create_files {
        let p = dest.join(f);
        if let Some(parent) = p.parent() {
            fs::create_dir_all(parent)?;
        }
        if !p.exists() {
            File::create(&p)?;
        }
    }
    if !dest.join(&m.exe).is_file() {
        return Err(AppError::msg(format!(
            "{} was not found after installing",
            m.exe
        )));
    }
    write_marker(
        &dest,
        &Marker {
            version: m.version.clone(),
            sha256: sha256.clone(),
            url: src.url.clone(),
            installed_at: now(),
            dynamic: false,
        },
    )?;
    Ok(sha256)
}

/// Install or update an emulator from its manifest's `source`.
pub fn install(
    paths: &Paths,
    m: &Manifest,
    allow_unverified: bool,
    progress: ProgressFn,
) -> AppResult<InstallOutcome> {
    let src = m.source.as_ref().ok_or_else(|| {
        AppError::msg("this emulator has no download address. Copy its files into its folder instead")
    })?;
    let verified = src.sha256.is_some();
    if !verified && !allow_unverified {
        return Err(AppError::msg(
            "this download has no SHA-256 to check it against. Confirm that you trust the source to install it",
        ));
    }

    let part = paths.downloads().join(format!("{}.part", m.id));
    let staging = paths.staging().join(&m.id);
    let _ = fs::remove_file(&part);
    let _ = fs::remove_dir_all(&staging);

    let result = install_inner(paths, m, src, &part, &staging, progress);

    // Always clean up, whether it worked or not.
    let _ = fs::remove_file(&part);
    let _ = fs::remove_dir_all(&staging);

    result.map(|sha256| InstallOutcome { sha256, verified })
}

/// Delete an emulator's folder (and with it any saves/settings inside) and
/// leave an empty folder behind so the user can still see where it goes.
pub fn uninstall(paths: &Paths, id: &str) -> AppResult<()> {
    let dir = paths.emulator_dir(id);
    if dir.parent() != Some(paths.emulators().as_path()) {
        return Err(AppError::msg("refusing to remove a folder outside Emulators"));
    }
    if dir.exists() {
        fs::remove_dir_all(&dir).map_err(|e| {
            AppError::msg(format!(
                "could not remove {}: {e}. If the emulator is running, close it and try again",
                dir.display()
            ))
        })?;
    }
    fs::create_dir_all(&dir)?;
    Ok(())
}
