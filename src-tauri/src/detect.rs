//! Header-based detection for disc images whose file extension is claimed by
//! more than one system (for example `.iso`).
//!
//! Only reads a few KB from the file. Understands plain 2048-byte-sector ISOs:
//! GameCube and Wii (magic numbers), PlayStation 2 and 1 (`SYSTEM.CNF`), and
//! PSP (`PSP_GAME` folder). Anything else (`.chd`, raw `.bin/.cue`, …) returns
//! `None` and is skipped by the scanner rather than guessed.

use std::collections::BTreeSet;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

const SECTOR: u64 = 2048;

enum IsoKind {
    Ps1,
    Ps2,
    Ps3,
    Psp,
}

fn be_u32(b: &[u8]) -> u32 {
    u32::from_be_bytes([b[0], b[1], b[2], b[3]])
}

fn le_u32(b: &[u8]) -> u32 {
    u32::from_le_bytes([b[0], b[1], b[2], b[3]])
}

fn read_at(f: &mut File, offset: u64, len: usize) -> Option<Vec<u8>> {
    f.seek(SeekFrom::Start(offset)).ok()?;
    let mut buf = vec![0u8; len];
    f.read_exact(&mut buf).ok()?;
    Some(buf)
}

/// GameCube discs carry 0xC2339F3D at offset 0x1C, Wii discs 0x5D1C9EA3 at 0x18.
fn push_nintendo_disc(head: &[u8], out: &mut Vec<&'static str>) {
    if head.len() < 0x20 {
        return;
    }
    if be_u32(&head[0x1C..0x20]) == 0xC233_9F3D {
        out.push("gamecube");
    }
    if be_u32(&head[0x18..0x1C]) == 0x5D1C_9EA3 {
        out.push("wii");
    }
}

/// Look inside an ISO 9660 image's root directory.
fn iso_kind(f: &mut File) -> Option<IsoKind> {
    // Primary volume descriptor: sector 16, type 1, magic "CD001".
    let pvd = read_at(f, 16 * SECTOR, SECTOR as usize)?;
    if pvd[0] != 1 || &pvd[1..6] != b"CD001" {
        return None;
    }
    // Root directory record sits at offset 156 of the descriptor.
    let root = &pvd[156..156 + 34];
    let lba = le_u32(&root[2..6]) as u64;
    let len = le_u32(&root[10..14]) as usize;
    if len == 0 || len > 256 * 1024 {
        return None;
    }
    let dir = read_at(f, lba * SECTOR, len)?;

    let mut off = 0usize;
    let mut has_psp_game = false;
    let mut has_ps3_game = false;
    let mut system_cnf: Option<(u64, usize)> = None;
    while off < dir.len() {
        let rec_len = dir[off] as usize;
        if rec_len == 0 {
            // Records never straddle a sector; skip to the next one.
            off = (off / SECTOR as usize + 1) * SECTOR as usize;
            continue;
        }
        if rec_len < 34 || off + rec_len > dir.len() {
            break;
        }
        let rec = &dir[off..off + rec_len];
        let name_len = rec[32] as usize;
        if 33 + name_len > rec.len() {
            break;
        }
        let raw = String::from_utf8_lossy(&rec[33..33 + name_len]).to_ascii_uppercase();
        let name = raw.split(';').next().unwrap_or("").to_string();
        let is_dir = rec[25] & 0x02 != 0;
        if is_dir && name == "PSP_GAME" {
            has_psp_game = true;
        }
        if is_dir && name == "PS3_GAME" {
            has_ps3_game = true;
        }
        if !is_dir && name == "SYSTEM.CNF" {
            system_cnf = Some((le_u32(&rec[2..6]) as u64, le_u32(&rec[10..14]) as usize));
        }
        off += rec_len;
    }

    if has_psp_game {
        return Some(IsoKind::Psp);
    }
    if has_ps3_game {
        return Some(IsoKind::Ps3);
    }
    let (cnf_lba, cnf_len) = system_cnf?;
    if cnf_len == 0 || cnf_len > 4096 {
        return None;
    }
    let text = String::from_utf8_lossy(&read_at(f, cnf_lba * SECTOR, cnf_len)?).to_ascii_uppercase();
    if text.lines().any(|l| l.trim_start().starts_with("BOOT2")) {
        return Some(IsoKind::Ps2);
    }
    if text.lines().any(|l| l.trim_start().starts_with("BOOT")) {
        return Some(IsoKind::Ps1);
    }
    None
}

/// Decide which of `candidates` (system ids that claim this extension) a disc
/// image belongs to. Returns `Some` only when exactly one candidate matches.
pub fn classify_disc(path: &Path, candidates: &BTreeSet<String>) -> Option<String> {
    let mut f = File::open(path).ok()?;
    let mut matches: Vec<&'static str> = Vec::new();

    if let Some(head) = read_at(&mut f, 0, 0x20) {
        // Plain GameCube / Wii disc image.
        push_nintendo_disc(&head, &mut matches);
        // RVZ and WIA containers keep a copy of the original disc header at
        // offset 0x58 (right after the 0x48-byte file header and the 16-byte
        // start of the disc record).
        if &head[..4] == b"RVZ\x01" || &head[..4] == b"WIA\x01" {
            if let Some(inner) = read_at(&mut f, 0x58, 0x20) {
                push_nintendo_disc(&inner, &mut matches);
            }
        }
    }
    match iso_kind(&mut f) {
        Some(IsoKind::Ps2) => matches.push("ps2"),
        Some(IsoKind::Ps1) => matches.push("ps1"),
        Some(IsoKind::Ps3) => matches.push("ps3"),
        Some(IsoKind::Psp) => matches.push("psp"),
        None => {}
    }
    // Original Xbox "xiso" images use their own file system (XDVDFS), not
    // ISO 9660. Its volume descriptor sits at sector 32.
    if read_at(&mut f, 32 * SECTOR, 20).as_deref() == Some(b"MICROSOFT*XBOX*MEDIA".as_slice()) {
        matches.push("xbox");
    }

    // Xbox 360 disc images keep the same XDVDFS volume descriptor, but inside
    // the game partition at one of the known XGD offsets.
    for base in [0x0FD9_0000u64, 0x0209_0000, 0x1830_0000] {
        if read_at(&mut f, base + 32 * SECTOR, 20).as_deref()
            == Some(b"MICROSOFT*XBOX*MEDIA".as_slice())
        {
            matches.push("xbox360");
            break;
        }
    }

    let hits: Vec<&&str> = matches.iter().filter(|s| candidates.contains(**s)).collect();
    if hits.len() == 1 {
        Some((*hits[0]).to_string())
    } else {
        None
    }
}
