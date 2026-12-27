//! Every entity tail must decode a real record byte-exactly.
//!
//! For each chunk type this walks the fixtures, feeds each tail payload to the
//! translated struct, and asserts that (a) the reader consumes the payload
//! exactly and (b) writing it back reproduces the input bytes. That pair is
//! the practical definition of wire compatibility.

use pvz_core::save::datasync::DataSync;
use pvz_core::save::tails::{
    CoinTail, GridItemTail, LawnMowerTail, PlantTail, ProjectileTail, ZombieTail,
};
use pvz_core::save::v4;

fn fixture_names() -> Vec<String> {
    let dir = format!("{}/tests/fixtures", env!("CARGO_MANIFEST_DIR"));
    let mut names: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.ends_with(".v4"))
        .collect();
    names.sort();
    names
}

/// Collect every tail payload (field 100) of the given chunk type.
fn tail_payloads(name: &str, chunk_type: u32) -> Vec<Vec<u8>> {
    let path = format!("{}/tests/fixtures/{}", env!("CARGO_MANIFEST_DIR"), name);
    let raw = std::fs::read(&path).unwrap();
    let parsed = v4::parse_save(&raw).unwrap();
    let Some(chunk) = parsed.chunks.iter().find(|c| c.chunk_type == chunk_type) else {
        return Vec::new();
    };
    let payload = chunk.field(1).unwrap();
    let max_used = u32::from_le_bytes(payload[4..8].try_into().unwrap());
    let mut pos = 20usize;
    let mut out = Vec::new();
    for _ in 0..max_used {
        pos += 4;
        let item_size = u32::from_le_bytes(payload[pos..pos + 4].try_into().unwrap()) as usize;
        pos += 4;
        if item_size > 0 {
            let item = &payload[pos..pos + item_size];
            let mut p = 0usize;
            while p + 8 <= item.len() {
                let fid = u32::from_le_bytes(item[p..p + 4].try_into().unwrap());
                let flen = u32::from_le_bytes(item[p + 4..p + 8].try_into().unwrap()) as usize;
                p += 8;
                if fid == 100 {
                    out.push(item[p..p + flen].to_vec());
                }
                p += flen;
            }
        }
        pos += item_size;
    }
    out
}

/// Decode every payload for one chunk type, asserting exact consumption and
/// byte-identical re-encoding.
fn check_tails<T, F>(chunk_type: u32, mut sync_fn: F)
where
    T: Default + Clone,
    F: FnMut(&mut T, &mut DataSync<'_>) -> Result<(), pvz_core::save::datasync::DataError>,
{
    let mut checked = 0;
    for name in fixture_names() {
        for payload in tail_payloads(&name, chunk_type) {
            let mut value = T::default();
            let mut reader = DataSync::reader(&payload);
            sync_fn(&mut value, &mut reader)
                .unwrap_or_else(|e| panic!("{name} chunk {chunk_type}: decode failed: {e}"));
            assert_eq!(
                reader.remaining(),
                0,
                "{name} chunk {chunk_type}: {} of {} bytes left",
                reader.remaining(),
                payload.len()
            );

            let mut out = Vec::new();
            {
                let mut writer = DataSync::writer(&mut out);
                sync_fn(&mut value, &mut writer).unwrap();
            }
            assert_eq!(out, payload, "{name} chunk {chunk_type}: re-encode differs");
            checked += 1;
        }
    }
    assert!(checked > 0, "chunk {chunk_type} had no payloads to check");
}

#[test]
fn zombie_tails_decode_and_reencode() {
    check_tails(2, |t: &mut ZombieTail, s| t.sync(s));
}

#[test]
fn plant_tails_decode_and_reencode() {
    check_tails(3, |t: &mut PlantTail, s| t.sync(s));
}

#[test]
fn projectile_tails_decode_and_reencode() {
    check_tails(4, |t: &mut ProjectileTail, s| t.sync(s));
}

#[test]
fn grid_item_tails_decode_and_reencode() {
    check_tails(7, |t: &mut GridItemTail, s| t.sync(s));
}

#[test]
fn coin_tails_decode_and_reencode() {
    check_tails(5, |t: &mut CoinTail, s| t.sync(s));
}

#[test]
fn lawn_mower_tails_decode_and_reencode() {
    check_tails(6, |t: &mut LawnMowerTail, s| t.sync(s));
}

#[test]
fn tail_widths_are_exactly_as_measured() {
    // guard against a field being added or dropped without updating the
    // measured widths documented on each struct
    for name in fixture_names() {
        for payload in tail_payloads(&name, 2) {
            // 288 = pre-Zombatar fixtures; 292 = current C++ (adds
            // mZombatarHeadReanimID, SaveGame.cpp:851).
            assert!(
                payload.len() == 288 || payload.len() == 292,
                "{name} zombie tail width {}",
                payload.len()
            );
        }
        for payload in tail_payloads(&name, 3) {
            assert_eq!(payload.len(), 290, "{name} plant tail");
        }
        for payload in tail_payloads(&name, 4) {
            assert_eq!(payload.len(), 102, "{name} projectile tail");
        }
        for payload in tail_payloads(&name, 7) {
            assert_eq!(payload.len(), 218, "{name} grid item tail");
        }
    }
}
