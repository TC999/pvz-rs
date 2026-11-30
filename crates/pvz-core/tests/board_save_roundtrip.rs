//! A full load/save cycle must reproduce the C++ written file byte for byte.
//!
//! This is the strongest available check short of running the C++ build: every
//! chunk is parsed into typed structures and re-serialised, so any field width,
//! order or header mistake shows up as a byte diff.

use pvz_core::save::board_save::BoardSave;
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

#[test]
fn full_round_trip_reproduces_every_real_file() {
    for name in fixture_names() {
        let path = format!("{}/tests/fixtures/{}", env!("CARGO_MANIFEST_DIR"), name);
        let raw = std::fs::read(&path).unwrap();

        let save =
            BoardSave::from_bytes(&raw).unwrap_or_else(|e| panic!("{name}: load failed: {e}"));
        let written = save.to_bytes();

        if written != raw {
            let parsed_orig = v4::parse_save(&raw).unwrap();
            let parsed_new = v4::parse_save(&written).unwrap();
            for (a, b) in parsed_orig.chunks.iter().zip(parsed_new.chunks.iter()) {
                let ao = a.field(1).unwrap_or(&[]);
                let bo = b.field(1).unwrap_or(&[]);
                if ao != bo {
                    panic!(
                        "{name}: chunk {} differs (orig {} bytes, new {} bytes)",
                        a.chunk_type,
                        ao.len(),
                        bo.len()
                    );
                }
            }
            panic!(
                "{name}: byte diff (orig {} bytes, new {} bytes)",
                raw.len(),
                written.len()
            );
        }
    }
}

#[test]
fn entity_chunks_are_typed_after_load() {
    let path = format!("{}/tests/fixtures/game1_31.v4", env!("CARGO_MANIFEST_DIR"));
    let raw = std::fs::read(&path).unwrap();
    let save = BoardSave::from_bytes(&raw).unwrap();

    // real counts observed in this save
    assert_eq!(save.plants.header.size, 47);
    assert_eq!(save.zombies.header.size, 8);
    assert_eq!(save.projectiles.header.size, 7);
    assert_eq!(save.grid_items.header.size, 1);

    // plant/projectile/zombie arrays hold more slots than live objects:
    // dead slots are preserved so the chunk keeps its exact length
    assert_eq!(
        save.plants.slots.len() as u32,
        save.plants.header.max_used_count
    );
    assert!(save.plants.slots.len() <= save.plants.header.max_used_count as usize);
    assert_eq!(
        save.plants.slots.iter().filter(|s| s.is_live()).count() as u32,
        save.plants.header.size
    );

    // plants carry a GameObject base, grid items do not
    for slot in save.plants.slots.iter().filter(|s| s.is_live()) {
        assert!(slot.game_object.is_some());
    }
    for slot in save.grid_items.slots.iter().filter(|s| s.is_live()) {
        assert!(slot.game_object.is_none());
    }

    // every live plant tail decoded to a plausible seed type
    for slot in save.plants.slots.iter().filter(|s| s.is_live()) {
        let tail = slot.tail.as_ref().expect("live slot must carry a tail");
        assert!(
            (-1..=73).contains(&tail.seed_type),
            "plant seed {} out of range",
            tail.seed_type
        );
        assert!(tail.plant_health >= 0);
    }

    // single-object chunks decoded too
    assert!(save.seed_bank.is_some());
    assert!(save.challenge.is_some());
    assert!(save.music.is_some());
    assert_eq!(save.seed_packets.len(), 10);
    let _ = save.cursor;
    let _ = save.cursor_preview;
    let _ = save.advice;
}

#[test]
fn opaque_chunks_are_still_preserved() {
    // chunks 8-13 have no translated body yet; they must survive untouched
    let path = format!("{}/tests/fixtures/game2_35.v4", env!("CARGO_MANIFEST_DIR"));
    let raw = std::fs::read(&path).unwrap();
    let save = BoardSave::from_bytes(&raw).unwrap();
    assert!(!save.raw_chunks.is_empty(), "expected opaque chunks");
    // re-reading our own output keeps them
    let back = BoardSave::from_bytes(&save.to_bytes()).unwrap();
    assert_eq!(back.raw_chunks, save.raw_chunks);
}

#[test]
fn board_state_matches_the_saved_values() {
    let path = format!("{}/tests/fixtures/game1_31.v4", env!("CARGO_MANIFEST_DIR"));
    let raw = std::fs::read(&path).unwrap();
    let save = BoardSave::from_bytes(&raw).unwrap();
    assert_eq!(save.base.sun_money, 9000);
    assert_eq!(save.base.current_wave, 7);
    assert_eq!(save.base.num_waves, 10);
}
