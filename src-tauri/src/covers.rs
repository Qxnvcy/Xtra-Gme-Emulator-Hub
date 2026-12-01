//! Cover art.
//!
//! Three jobs live here:
//!  1. storing thumbnails (resized copies; originals are never kept),
//!  2. identifying cartridge games by fingerprint against the libretro
//!     "No-Intro" game databases, which gives the exact game *and version/region*,
//!  3. downloading that game's box art, in a background job, once the user has
//!     agreed to it.
//!
//! Disc-based systems (PS1, PS2, GameCube, Wii, PSP) are not identified yet.

use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{Cursor, Read, Seek, SeekFrom};
use std::path::Path;
use std::sync::atomic::Ordering;

use base64::Engine;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use crate::db::CoverRow;
use crate::error::{AppError, AppResult};
use crate::installer;
use crate::paths::Paths;
use crate::state::AppState;

const THUMB_MAX: u32 = 320;
const MAX_IMAGE_FILE_BYTES: u64 = 20 * 1024 * 1024;
const MAX_DOWNLOADED_IMAGE_BYTES: u64 = 8 * 1024 * 1024;
const MAX_DAT_BYTES: u64 = 16 * 1024 * 1024;
/// Stop the job after this many network failures in a row (e.g. offline).
const MAX_CONSECUTIVE_FAILURES: usize = 3;

// ------------------------------------------------------------ thumbnails ---

/// Decode an image (PNG or JPEG), shrink it to card size and save it as PNG.
/// Decoding is bounded so a hostile image can't use unlimited memory.
pub fn save_thumbnail(bytes: &[u8], dest: &Path) -> AppResult<()> {
    let mut reader = image::ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|e| AppError::msg(format!("that image could not be read: {e}")))?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(8192);
    limits.max_image_height = Some(8192);
    limits.max_alloc = Some(256 * 1024 * 1024);
    reader.limits(limits);
    let img = reader
        .decode()
        .map_err(|e| AppError::msg(format!("that image could not be read: {e}")))?;
    let thumb = img.thumbnail(THUMB_MAX, THUMB_MAX);
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp = dest.with_extension("tmp");
    thumb
        .save_with_format(&tmp, image::ImageFormat::Png)
        .map_err(|e| AppError::msg(format!("could not save the cover: {e}")))?;
    fs::rename(&tmp, dest)?;
    Ok(())
}

/// Cover files are only ever named by us, `<game id>-custom.png` or
/// `<game id>-auto.png`; anything else is refused.
fn is_cover_file_name(n: &str) -> bool {
    n.ends_with(".png")
        && !n.contains("..")
        && n.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'.' || b == b'_')
}

/// The cover to show for a game, as a `data:` URL, or None.
pub fn cover_data_url(paths: &Paths, row: &CoverRow) -> Option<String> {
    if row.hidden {
        return None;
    }
    let file = row.custom_file.as_ref().or(row.auto_file.as_ref())?;
    if !is_cover_file_name(file) {
        return None;
    }
    let bytes = fs::read(paths.covers().join(file)).ok()?;
    Some(format!(
        "data:image/png;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(bytes)
    ))
}

/// Make a thumbnail from an image file the user picked. Returns the file name
/// it was saved under.
pub fn make_custom_thumbnail(paths: &Paths, game_id: i64, src: &Path) -> AppResult<String> {
    let meta = fs::metadata(src)?;
    if !meta.is_file() {
        return Err(AppError::msg("choose an image file"));
    }
    if meta.len() > MAX_IMAGE_FILE_BYTES {
        return Err(AppError::msg("that image is larger than 20 MB"));
    }
    let bytes = fs::read(src)?;
    let name = format!("{game_id}-custom.png");
    save_thumbnail(&bytes, &paths.covers().join(&name))?;
    Ok(name)
}

// --------------------------------------------------------------- systems ---

/// Where to find a cartridge system's game database and box art.
pub struct CartSystem {
    /// File name (without .dat) in libretro-database/metadat/no-intro.
    pub dat: &'static str,
    /// Repo name in the libretro-thumbnails GitHub organisation.
    pub repo: &'static str,
}

pub fn cart_system(system: &str) -> Option<CartSystem> {
    let (dat, repo) = match system {
        "nes" => (
            "Nintendo - Nintendo Entertainment System",
            "Nintendo_-_Nintendo_Entertainment_System",
        ),
        "snes" => (
            "Nintendo - Super Nintendo Entertainment System",
            "Nintendo_-_Super_Nintendo_Entertainment_System",
        ),
        "gb" => ("Nintendo - Game Boy", "Nintendo_-_Game_Boy"),
        "gbc" => ("Nintendo - Game Boy Color", "Nintendo_-_Game_Boy_Color"),
        "gba" => ("Nintendo - Game Boy Advance", "Nintendo_-_Game_Boy_Advance"),
        "n64" => ("Nintendo - Nintendo 64", "Nintendo_-_Nintendo_64"),
        "nds" => ("Nintendo - Nintendo DS", "Nintendo_-_Nintendo_DS"),
        "genesis" => ("Sega - Mega Drive - Genesis", "Sega_-_Mega_Drive_-_Genesis"),
        "mastersystem" => (
            "Sega - Master System - Mark III",
            "Sega_-_Master_System_-_Mark_III",
        ),
        _ => return None,
    };
    Some(CartSystem { dat, repo })
}

// ------------------------------------------------------------------- urls ---

/// libretro replaces these characters with `_` in thumbnail file names.
fn sanitize_thumb_name(name: &str) -> String {
    name.chars()
        .map(|c| if "&*/:`<>?\\|".contains(c) { '_' } else { c })
        .collect()
}

fn pct_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len() * 2);
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

fn boxart_url(repo: &str, name: &str) -> String {
    format!(
        "https://raw.githubusercontent.com/libretro-thumbnails/{repo}/master/Named_Boxarts/{}.png",
        pct_encode(&sanitize_thumb_name(name))
    )
}

fn dat_url(dat: &str) -> String {
    format!(
        "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/no-intro/{}.dat",
        pct_encode(dat)
    )
}

// ------------------------------------------------------------ game database ---

/// What we need from a No-Intro DAT: exact-file lookups and title lookups.
#[derive(Default)]
pub struct DatIndex {
    by_hash: HashMap<(u32, u64), String>,
    by_base: HashMap<String, Vec<String>>,
}

fn quoted(line: &str) -> Option<&str> {
    let start = line.find('"')? + 1;
    let end = line.rfind('"')?;
    if end > start {
        Some(&line[start..end])
    } else {
        None
    }
}

fn token_after<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    let mut it = line.split_whitespace();
    while let Some(t) = it.next() {
        if t == key {
            return it.next();
        }
    }
    None
}

/// "Pokemon - Emerald Version (USA, Europe) [!]" -> "pokemonemeraldversion"
fn base_key(name: &str) -> String {
    let head = name.split(" (").next().unwrap_or(name);
    let head = head.split(" [").next().unwrap_or(head);
    head.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(|c| c.to_lowercase())
        .collect()
}

/// Read the clrmamepro-format DAT: `game ( name "..." rom ( ... crc XXXXXXXX ) )`.
pub fn parse_dat(text: &str) -> DatIndex {
    let mut idx = DatIndex::default();
    let mut in_game = false;
    let mut game_name: Option<String> = None;
    for line in text.lines() {
        let l = line.trim();
        if l.starts_with("game (") {
            in_game = true;
            game_name = None;
            continue;
        }
        if l == ")" {
            in_game = false;
            game_name = None;
            continue;
        }
        if !in_game {
            continue;
        }
        if game_name.is_none() && l.starts_with("name \"") {
            if let Some(n) = quoted(l) {
                idx.by_base
                    .entry(base_key(n))
                    .or_default()
                    .push(n.to_string());
                game_name = Some(n.to_string());
            }
            continue;
        }
        if l.starts_with("rom (") {
            if let (Some(name), Some(crc), Some(size)) =
                (&game_name, token_after(l, "crc"), token_after(l, "size"))
            {
                if let (Ok(crc), Ok(size)) = (u32::from_str_radix(crc, 16), size.parse::<u64>()) {
                    idx.by_hash.entry((crc, size)).or_insert_with(|| name.clone());
                }
            }
        }
    }
    idx
}

/// Of several versions of one title, prefer a finished USA/World/Europe release.
fn pick_preferred(cands: &[String]) -> Option<String> {
    let skip = ["(Proto", "(Beta", "(Demo", "(Sample", "(Kiosk", "(Unl"];
    let finished: Vec<&String> = cands
        .iter()
        .filter(|n| !skip.iter().any(|s| n.contains(s)))
        .collect();
    let pool: Vec<&String> = if finished.is_empty() { cands.iter().collect() } else { finished };
    for region in ["(USA", "(World", "(Europe", "(Japan"] {
        if let Some(n) = pool.iter().find(|n| n.contains(region)) {
            return Some((*n).clone());
        }
    }
    pool.first().map(|n| (*n).clone())
}

/// Exact fingerprint first (gives the right version); otherwise match by title.
pub fn find_name(idx: &DatIndex, fingerprint: Option<(u32, u64)>, title: &str) -> Option<String> {
    if let Some(key) = fingerprint {
        if let Some(n) = idx.by_hash.get(&key) {
            return Some(n.clone());
        }
    }
    let cands = idx.by_base.get(&base_key(title))?;
    pick_preferred(cands)
}

fn load_dat(paths: &Paths, cs: &CartSystem) -> AppResult<DatIndex> {
    let file = paths.cover_dats().join(format!("{}.dat", cs.repo));
    let text = if file.is_file() {
        fs::read_to_string(&file)?
    } else {
        let bytes = installer::fetch_small(&dat_url(cs.dat), MAX_DAT_BYTES)?
            .ok_or_else(|| AppError::msg("the game database was not found"))?;
        fs::create_dir_all(paths.cover_dats())?;
        fs::write(&file, &bytes)?;
        String::from_utf8_lossy(&bytes).into_owned()
    };
    Ok(parse_dat(&text))
}

/// Forget the cached game databases so the next look-up downloads fresh ones.
pub fn clear_dat_cache(paths: &Paths) {
    let _ = fs::remove_dir_all(paths.cover_dats());
}

// ------------------------------------------------------------ fingerprints ---

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum N64Order {
    Z64,
    V64,
    N64,
}

/// N64 dumps come in three byte orders; the database lists big-endian (.z64).
fn n64_order(head: &[u8]) -> Option<N64Order> {
    match head.get(..4)? {
        [0x80, 0x37, 0x12, 0x40] => Some(N64Order::Z64),
        [0x37, 0x80, 0x40, 0x12] => Some(N64Order::V64),
        [0x40, 0x12, 0x37, 0x80] => Some(N64Order::N64),
        _ => None,
    }
}

fn to_z64(order: N64Order, buf: &mut [u8]) {
    match order {
        N64Order::Z64 => {}
        N64Order::V64 => buf.chunks_exact_mut(2).for_each(|p| p.swap(0, 1)),
        N64Order::N64 => buf.chunks_exact_mut(4).for_each(|w| w.reverse()),
    }
}

fn read_full(f: &mut File, buf: &mut [u8]) -> std::io::Result<usize> {
    let mut filled = 0;
    while filled < buf.len() {
        let n = f.read(&mut buf[filled..])?;
        if n == 0 {
            break;
        }
        filled += n;
    }
    Ok(filled)
}

/// CRC32 and size of the game data in the form the database lists it:
/// copier/iNES headers removed, N64 put in big-endian order.
pub fn fingerprint(path: &Path, system: &str) -> AppResult<Option<(u32, u64)>> {
    let mut f = File::open(path)?;
    let len = f.metadata()?.len();
    let mut head = [0u8; 16];
    let head_len = read_full(&mut f, &mut head)?;

    let mut skip = 0u64;
    let mut order: Option<N64Order> = None;
    match system {
        "nes" => {
            if head_len == 16 && &head[..4] == b"NES\x1A" {
                skip = 16 + if head[6] & 0x04 != 0 { 512 } else { 0 };
            }
        }
        "snes" => {
            if len % 1024 == 512 {
                skip = 512;
            }
        }
        "n64" => order = n64_order(&head[..head_len]),
        _ => {}
    }
    if len <= skip {
        return Ok(None);
    }

    f.seek(SeekFrom::Start(skip))?;
    let mut hasher = crc32fast::Hasher::new();
    let mut total = 0u64;
    // A multiple of 4 so N64 words never straddle two reads.
    let mut buf = vec![0u8; 1024 * 1024];
    loop {
        let n = read_full(&mut f, &mut buf)?;
        if n == 0 {
            break;
        }
        if let Some(o) = order {
            to_z64(o, &mut buf[..n]);
        }
        hasher.update(&buf[..n]);
        total += n as u64;
        if n < buf.len() {
            break;
        }
    }
    Ok(Some((hasher.finalize(), total)))
}

// -------------------------------------------------------------- the job ---

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct CoverJobEvent {
    running: bool,
    done: usize,
    total: usize,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct CoversUpdated {
    game_id: i64,
}

/// Look up covers for every game that still needs one. Runs on its own thread
/// (the caller spawns it). Only one job runs at a time.
pub fn run_job(app: &AppHandle) {
    let state = app.state::<AppState>();
    if state.cover_job.swap(true, Ordering::SeqCst) {
        return;
    }
    let _ = job_inner(app, &state);
    state.cover_job.store(false, Ordering::SeqCst);
    let _ = app.emit(
        "covers-job",
        CoverJobEvent { running: false, done: 0, total: 0 },
    );
}

fn job_inner(app: &AppHandle, state: &AppState) -> AppResult<()> {
    let games = state.db()?.games_for_cover_job()?;
    let work: Vec<_> = games
        .iter()
        .filter(|g| cart_system(&g.system).is_some())
        .collect();
    let total = work.len();
    if total == 0 {
        return Ok(());
    }
    let _ = app.emit("covers-job", CoverJobEvent { running: true, done: 0, total });

    let mut indexes: HashMap<&'static str, Option<DatIndex>> = HashMap::new();
    let mut failures_in_a_row = 0usize;

    for (i, g) in work.iter().enumerate() {
        let Some(cs) = cart_system(&g.system) else { continue };
        if !indexes.contains_key(cs.repo) {
            indexes.insert(cs.repo, load_dat(&state.paths, &cs).ok());
        }
        let Some(idx) = indexes.get(cs.repo).and_then(|o| o.as_ref()) else {
            // No database (offline?): leave it to try again next time.
            state.db()?.set_auto_cover(g.id, "failed", None, None)?;
            failures_in_a_row += 1;
            if failures_in_a_row >= MAX_CONSECUTIVE_FAILURES {
                break;
            }
            continue;
        };

        let fp = fingerprint(Path::new(&g.path), &g.system).ok().flatten();
        let (state_name, file, matched) = match find_name(idx, fp, &g.title) {
            None => ("unmatched", None, None),
            Some(name) => {
                match installer::fetch_small(&boxart_url(cs.repo, &name), MAX_DOWNLOADED_IMAGE_BYTES) {
                    Ok(Some(bytes)) => {
                        failures_in_a_row = 0;
                        let file_name = format!("{}-auto.png", g.id);
                        match save_thumbnail(&bytes, &state.paths.covers().join(&file_name)) {
                            Ok(()) => ("matched", Some(file_name), Some(name)),
                            Err(_) => ("unmatched", None, Some(name)),
                        }
                    }
                    // The game is known but has no box art in the collection.
                    Ok(None) => {
                        failures_in_a_row = 0;
                        ("unmatched", None, Some(name))
                    }
                    Err(_) => {
                        failures_in_a_row += 1;
                        ("failed", None, None)
                    }
                }
            }
        };
        state
            .db()?
            .set_auto_cover(g.id, state_name, file.as_deref(), matched.as_deref())?;
        let _ = app.emit("covers-updated", CoversUpdated { game_id: g.id });
        let _ = app.emit(
            "covers-job",
            CoverJobEvent { running: true, done: i + 1, total },
        );
        if failures_in_a_row >= MAX_CONSECUTIVE_FAILURES {
            break;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE_DAT: &str = r#"clrmamepro (
	name "Nintendo - Game Boy Advance"
	version "2026.11.14"
)

game (
	name "007 - Everything or Nothing (Japan)"
	region "Japan"
	rom ( name "007 - Everything or Nothing (Japan).gba" size 8388608 crc CAF2E99F md5 55354D9E3BC9C1FA682B5110E5ED1544 sha1 6E4E9BE9A07580EF267BE9C2EA1BD0730B3BE44A serial "BJBJ" )
)
game (
	name "007 - Everything or Nothing (USA, Europe) (En,Fr,De)"
	rom ( name "007 - Everything or Nothing (USA, Europe) (En,Fr,De).gba" size 8388608 crc 9D4F1E18 md5 B63B2244EDC2385AE1EAB9C8EE448C6F sha1 FC6163F99B71B05C10686A0D29010B31274E1DC4 )
)
game (
	name "007 - Everything or Nothing (Europe) (Beta)"
	rom ( name "x.gba" size 8388608 crc 11111111 )
)
"#;

    #[test]
    fn dat_lookup_by_hash_gives_the_exact_version() {
        let idx = parse_dat(SAMPLE_DAT);
        assert_eq!(
            find_name(&idx, Some((0xCAF2E99F, 8388608)), "whatever.gba").as_deref(),
            Some("007 - Everything or Nothing (Japan)")
        );
    }

    #[test]
    fn dat_lookup_by_title_prefers_a_finished_usa_release() {
        let idx = parse_dat(SAMPLE_DAT);
        assert_eq!(
            find_name(&idx, None, "007 - Everything or Nothing [!]").as_deref(),
            Some("007 - Everything or Nothing (USA, Europe) (En,Fr,De)")
        );
        assert_eq!(find_name(&idx, None, "No Such Game"), None);
    }

    #[test]
    fn n64_byte_orders_normalise_to_big_endian() {
        assert_eq!(n64_order(&[0x80, 0x37, 0x12, 0x40]), Some(N64Order::Z64));
        assert_eq!(n64_order(&[0x37, 0x80, 0x40, 0x12]), Some(N64Order::V64));
        assert_eq!(n64_order(&[0x40, 0x12, 0x37, 0x80]), Some(N64Order::N64));
        assert_eq!(n64_order(&[1, 2, 3, 4]), None);
        let mut v64 = [0x37, 0x80, 0x40, 0x12];
        to_z64(N64Order::V64, &mut v64);
        assert_eq!(v64, [0x80, 0x37, 0x12, 0x40]);
        let mut n64 = [0x40, 0x12, 0x37, 0x80];
        to_z64(N64Order::N64, &mut n64);
        assert_eq!(n64, [0x80, 0x37, 0x12, 0x40]);
    }

    #[test]
    fn thumbnail_urls_follow_libretros_naming() {
        assert_eq!(sanitize_thumb_name("A & B: C/D?"), "A _ B_ C_D_");
        assert_eq!(
            boxart_url("Nintendo_-_Game_Boy_Advance", "Pokemon - Emerald Version (USA, Europe)"),
            "https://raw.githubusercontent.com/libretro-thumbnails/Nintendo_-_Game_Boy_Advance/master/Named_Boxarts/Pokemon%20-%20Emerald%20Version%20%28USA%2C%20Europe%29.png"
        );
    }

    fn temp_file(name: &str, bytes: &[u8]) -> std::path::PathBuf {
        let p = std::env::temp_dir().join(format!("xtra-gme-test-{}-{name}", std::process::id()));
        fs::write(&p, bytes).unwrap();
        p
    }

    fn crc(data: &[u8]) -> u32 {
        let mut h = crc32fast::Hasher::new();
        h.update(data);
        h.finalize()
    }

    #[test]
    fn fingerprint_strips_headers_and_fixes_n64_byte_order() {
        let body: Vec<u8> = (0..64u8).collect();

        // NES: a 16-byte iNES header is not part of the fingerprint.
        let mut nes = b"NES\x1A\x01\x01\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00".to_vec();
        nes.extend_from_slice(&body);
        let p = temp_file("a.nes", &nes);
        assert_eq!(fingerprint(&p, "nes").unwrap(), Some((crc(&body), 64)));
        let _ = fs::remove_file(p);

        // SNES: a 512-byte copier header (file size % 1024 == 512) is skipped.
        let snes_body = vec![7u8; 1024];
        let mut snes = vec![0u8; 512];
        snes.extend_from_slice(&snes_body);
        let p = temp_file("a.smc", &snes);
        assert_eq!(fingerprint(&p, "snes").unwrap(), Some((crc(&snes_body), 1024)));
        let _ = fs::remove_file(p);

        // N64: a byte-swapped (.v64) dump hashes the same as the big-endian (.z64) one.
        let z64 = [0x80, 0x37, 0x12, 0x40, 1, 2, 3, 4, 5, 6, 7, 8];
        let mut v64 = z64;
        v64.chunks_exact_mut(2).for_each(|p| p.swap(0, 1));
        let mut n64 = z64;
        n64.chunks_exact_mut(4).for_each(|w| w.reverse());
        let want = Some((crc(&z64), 12));
        for (tag, bytes) in [("z", z64), ("v", v64), ("n", n64)] {
            let p = temp_file(&format!("{tag}.n64"), &bytes);
            assert_eq!(fingerprint(&p, "n64").unwrap(), want, "{tag}64 order");
            let _ = fs::remove_file(p);
        }

        // Everything else: the whole file.
        let p = temp_file("a.gba", &body);
        assert_eq!(fingerprint(&p, "gba").unwrap(), Some((crc(&body), 64)));
        let _ = fs::remove_file(p);
    }

    /// Run by hand against real downloaded files:
    /// XTRA_TEST_DAT=<.dat> XTRA_TEST_PNG=<.png> cargo test real_data -- --ignored --nocapture
    #[test]
    #[ignore]
    fn real_data_parses_and_resizes() {
        let dat = std::env::var("XTRA_TEST_DAT").expect("set XTRA_TEST_DAT");
        let png = std::env::var("XTRA_TEST_PNG").expect("set XTRA_TEST_PNG");
        let idx = parse_dat(&fs::read_to_string(dat).unwrap());
        println!("hash entries: {}, distinct titles: {}", idx.by_hash.len(), idx.by_base.len());
        assert!(idx.by_hash.len() > 1000);
        let name = find_name(&idx, None, "Pokemon - Emerald Version").unwrap();
        println!("title match: {name}");
        assert!(name.starts_with("Pokemon - Emerald Version"));
        let out = std::env::temp_dir().join("xtra-gme-real-thumb.png");
        save_thumbnail(&fs::read(png).unwrap(), &out).unwrap();
        let img = image::open(&out).unwrap();
        println!(
            "thumbnail {}x{}, {} bytes",
            img.width(),
            img.height(),
            fs::metadata(&out).unwrap().len()
        );
        assert!(img.width() <= 320 && img.height() <= 320);
        let _ = fs::remove_file(out);
    }

    #[test]
    fn cover_file_names_are_locked_down() {
        assert!(is_cover_file_name("12-custom.png"));
        assert!(is_cover_file_name("7-auto.png"));
        assert!(!is_cover_file_name("../x.png"));
        assert!(!is_cover_file_name("a/b.png"));
        assert!(!is_cover_file_name("x.exe"));
    }
}
