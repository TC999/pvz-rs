//! End-to-end tests against the real PvZ music files inside main.pak.
//!
//! These only run when main.pak is present (repo root, or the PVZ_MAIN_PAK
//! environment variable overrides the path); otherwise they skip. main.pak is
//! a user asset and is never committed. It is read in place; extracted MO3
//! data is never written to disk.

use std::fs;
use std::path::PathBuf;

use pvz_mo3::parse_module;

const XOR: u8 = 0xF7;
const ENC_MO3: [u8; 3] = [b'M' ^ XOR, b'O' ^ XOR, b'3' ^ XOR];

fn pak_path() -> Option<PathBuf> {
    if let Ok(p) = std::env::var("PVZ_MAIN_PAK") {
        let p = PathBuf::from(p);
        return p.exists().then_some(p);
    }
    let p = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../main.pak");
    p.exists().then_some(p)
}

fn find_sub(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}

fn find_mo3_starts(raw: &[u8]) -> Vec<usize> {
    let mut out = Vec::new();
    let mut i = 0usize;
    while let Some(rel) = find_sub(&raw[i..], &ENC_MO3) {
        let off = i + rel;
        let ver = raw[off + 3] ^ XOR;
        if ver <= 5 {
            let ms = u32::from_le_bytes([
                raw[off + 4] ^ XOR,
                raw[off + 5] ^ XOR,
                raw[off + 6] ^ XOR,
                raw[off + 7] ^ XOR,
            ]);
            if ms > 422 && ms < 0x2000_0000 {
                out.push(off);
            }
        }
        i = off + 1;
    }
    out.sort_unstable();
    out
}

fn mo3_sizes(raw: &[u8]) -> Vec<(String, usize)> {
    let pre = raw.len().min(4 * 1024 * 1024);
    let mut d: Vec<u8> = raw[..pre].to_vec();
    for b in d.iter_mut() {
        *b ^= XOR;
    }
    let mut off = 8usize;
    let mut sizes = Vec::new();
    for _ in 0..100_000 {
        if off + 2 > d.len() {
            break;
        }
        let flags = d[off];
        let nw = d[off + 1] as usize;
        off += 2;
        let name = String::from_utf8_lossy(&d[off..off + nw]).into_owned();
        off += nw;
        let size = i32::from_le_bytes([d[off], d[off + 1], d[off + 2], d[off + 3]]) as usize;
        off += 12;
        if name.to_ascii_lowercase().ends_with(".mo3") {
            sizes.push((name, size));
        }
        if flags & 0x80 != 0 {
            break;
        }
    }
    sizes
}

fn extract_mo3(raw: &[u8], start: usize, size: usize) -> Vec<u8> {
    let mut out = raw[start..start + size].to_vec();
    for b in out.iter_mut() {
        *b ^= XOR;
    }
    out
}

#[test]
fn parse_real_mainmusic_mo3() {
    let Some(path) = pak_path() else {
        eprintln!("skip: main.pak not found");
        return;
    };
    let raw = fs::read(path).unwrap();
    let starts = find_mo3_starts(&raw);
    let sizes = mo3_sizes(&raw);
    let mainmusic = sizes
        .iter()
        .find(|(n, _)| n.to_ascii_lowercase().contains("mainmusic.mo3"));
    let hihats = sizes
        .iter()
        .find(|(n, _)| n.to_ascii_lowercase().contains("mainmusic_hihats.mo3"));
    let (Some(mainmusic), Some(hihats)) = (mainmusic, hihats) else {
        eprintln!("skip: mo3 records not found in pak directory");
        return;
    };

    let mainmusic_start = *starts.first().unwrap();
    let mainmusic_data = extract_mo3(&raw, mainmusic_start, mainmusic.1);
    let m = parse_module(&mainmusic_data).expect("parse mainmusic.mo3");
    assert_eq!(m.mod_type, pvz_mo3::ModType::Xm);
    assert_eq!(m.num_channels, 30);
    assert!(m.patterns.len() >= 30);
    assert!(m.instruments.len() >= 50);
    assert_eq!(m.samples.len(), 199);
    let decoded = m.samples[1..].iter().filter(|s| s.data.is_some()).count();
    assert!(decoded >= 195, "only {decoded}/198 samples decoded");

    let hihats_start = mainmusic_start + mainmusic.1;
    let hihats_data = extract_mo3(&raw, hihats_start, hihats.1);
    let h = parse_module(&hihats_data).expect("parse mainmusic_hihats.mo3");
    assert_eq!(h.samples.len(), 57);
    let nonzero = h.samples[1..].iter().filter(|s| s.length > 0).count();
    let nonzero_decoded = h.samples[1..]
        .iter()
        .filter(|s| s.length > 0 && s.data.is_some())
        .count();
    assert_eq!(
        nonzero_decoded, nonzero,
        "hihats: {nonzero_decoded}/{nonzero} non-empty samples decoded"
    );
    // hihats are MP3-compressed; at least a few must be.
    assert!(nonzero >= 9, "expected several MP3 samples, got {nonzero}");
}
