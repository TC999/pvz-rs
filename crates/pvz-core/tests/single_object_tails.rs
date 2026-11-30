//! The single-object chunks (cursor, seed bank, challenge, music, ...) must
//! round-trip byte-exactly against the C++ written fixtures.

use pvz_core::save::datasync::DataSync;
use pvz_core::save::tails::{
    ChallengeTail, CursorObjectTail, CursorPreviewTail, MessageWidgetTail, MusicTail, SeedBankTail,
    SeedPacketTail,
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

/// The tail payload of a single-object chunk (field 100 of field 1).
fn single_tail(name: &str, chunk_type: u32) -> Option<Vec<u8>> {
    let path = format!("{}/tests/fixtures/{}", env!("CARGO_MANIFEST_DIR"), name);
    let raw = std::fs::read(&path).unwrap();
    let parsed = v4::parse_save(&raw).unwrap();
    let chunk = parsed.chunks.iter().find(|c| c.chunk_type == chunk_type)?;
    let payload = chunk.field(1).unwrap();
    // payload is a WriteTLVBlob: u32 length then the field stream
    let len = u32::from_le_bytes(payload[0..4].try_into().unwrap()) as usize;
    let fields = &payload[4..4 + len];
    let mut p = 0usize;
    while p + 8 <= fields.len() {
        let fid = u32::from_le_bytes(fields[p..p + 4].try_into().unwrap());
        let flen = u32::from_le_bytes(fields[p + 4..p + 8].try_into().unwrap()) as usize;
        p += 8;
        if fid == 100 {
            return Some(fields[p..p + flen].to_vec());
        }
        p += flen;
    }
    None
}

fn check_single<T, F>(chunk_type: u32, mut sync_fn: F)
where
    T: Default + Clone,
    F: FnMut(&mut T, &mut DataSync<'_>) -> Result<(), pvz_core::save::datasync::DataError>,
{
    let mut checked = 0;
    for name in fixture_names() {
        let Some(payload) = single_tail(&name, chunk_type) else {
            continue;
        };
        if payload.is_empty() {
            continue;
        }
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
    assert!(checked > 0, "chunk {chunk_type} had no payloads to check");
}

#[test]
fn cursor_object_tail_round_trips() {
    check_single(14, |t: &mut CursorObjectTail, s| t.sync(s));
}

#[test]
fn cursor_preview_tail_round_trips() {
    check_single(15, |t: &mut CursorPreviewTail, s| t.sync(s));
}

#[test]
fn advice_message_tail_round_trips() {
    check_single(16, |t: &mut MessageWidgetTail, s| t.sync(s));
}

#[test]
fn seed_bank_tail_round_trips() {
    check_single(17, |t: &mut SeedBankTail, s| t.sync(s));
}

#[test]
fn challenge_tail_round_trips() {
    check_single(19, |t: &mut ChallengeTail, s| t.sync(s));
}

#[test]
fn music_tail_round_trips() {
    check_single(20, |t: &mut MusicTail, s| t.sync(s));
}

#[test]
fn seed_packet_tails_round_trip() {
    // chunk 18 is a fixed SEEDBANK_MAX array of (GameObject, tail) pairs, not
    // a DataArray; walk it directly.
    let mut checked = 0;
    for name in fixture_names() {
        let path = format!("{}/tests/fixtures/{}", env!("CARGO_MANIFEST_DIR"), name);
        let raw = std::fs::read(&path).unwrap();
        let parsed = v4::parse_save(&raw).unwrap();
        let Some(chunk) = parsed.chunks.iter().find(|c| c.chunk_type == 18) else {
            continue;
        };
        let payload = chunk.field(1).unwrap();
        let count = u32::from_le_bytes(payload[0..4].try_into().unwrap());
        let mut pos = 4usize;
        for _ in 0..count {
            let item_size = u32::from_le_bytes(payload[pos..pos + 4].try_into().unwrap()) as usize;
            pos += 4;
            let item = &payload[pos..pos + item_size];
            pos += item_size;
            let mut p = 0usize;
            while p + 8 <= item.len() {
                let fid = u32::from_le_bytes(item[p..p + 4].try_into().unwrap());
                let flen = u32::from_le_bytes(item[p + 4..p + 8].try_into().unwrap()) as usize;
                p += 8;
                if fid == 100 {
                    let tail = &item[p..p + flen];
                    let mut value = SeedPacketTail::default();
                    let mut reader = DataSync::reader(tail);
                    value.sync(&mut reader).unwrap();
                    assert_eq!(reader.remaining(), 0, "{name} seed packet tail");
                    let mut out = Vec::new();
                    {
                        let mut writer = DataSync::writer(&mut out);
                        value.sync(&mut writer).unwrap();
                    }
                    assert_eq!(out, tail, "{name} seed packet re-encode");
                    checked += 1;
                }
                p += flen;
            }
        }
        assert_eq!(pos, payload.len(), "{name} seed packet chunk consumed");
    }
    assert!(checked > 0, "no seed packet tails found");
}
