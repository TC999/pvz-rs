//! Acceptance against the real `.v4` mid-level saves written by the C++ build.
//!
//! These files are the missing half of the AGENTS.md §5.2 contract: until now
//! the `.v4` reader had only been checked against hand-assembled bytes.
//! The fixtures are the user's own saves, copied verbatim.

use pvz_core::save::board_save::BoardSave;
use pvz_core::save::v4::{self, ChunkType};

fn fixture(name: &str) -> Vec<u8> {
    let path = format!("{}/tests/fixtures/{}", env!("CARGO_MANIFEST_DIR"), name);
    std::fs::read(&path).unwrap_or_else(|e| panic!("fixture {name}: {e}"))
}

/// Every `.v4` fixture, by file name.
const V4_FILES: &[&str] = &[
    "game1_19.v4",
    "game1_22.v4",
    "game1_24.v4",
    "game1_31.v4",
    "game1_33.v4",
    "game1_51.v4",
    "game1_52.v4",
    "game1_64.v4",
    "game1_65.v4",
    "game1_70.v4",
    "game2_17.v4",
    "game2_33.v4",
    "game2_35.v4",
];

#[test]
fn every_real_v4_file_parses() {
    for name in V4_FILES {
        let raw = fixture(name);
        let parsed = v4::parse_save(&raw)
            .unwrap_or_else(|e| panic!("{name} ({}) failed to parse: {e}", raw.len()));
        assert!(!parsed.chunks.is_empty(), "{name} has no chunks");
    }
}

#[test]
fn real_v4_files_carry_the_board_base_chunk() {
    for name in V4_FILES {
        let raw = fixture(name);
        let parsed = v4::parse_save(&raw).unwrap();
        let types: Vec<u32> = parsed.chunks.iter().map(|c| c.chunk_type).collect();
        assert!(
            types.contains(&(ChunkType::BoardBase as u32)),
            "{name} lacks the board base chunk; got {types:?}"
        );
    }
}

#[test]
fn real_v4_files_load_into_a_board_save() {
    for name in V4_FILES {
        let raw = fixture(name);
        let save =
            BoardSave::from_bytes(&raw).unwrap_or_else(|e| panic!("{name} failed to load: {e}"));
        // the persisted level must be a plausible game mode / level number
        assert!(
            (0..=200).contains(&save.base.level),
            "{name} level {} out of range",
            save.base.level
        );
        assert!(
            save.base.sun_money >= 0,
            "{name} has negative sun {}",
            save.base.sun_money
        );
    }
}

#[test]
fn real_v4_files_round_trip_through_the_writer() {
    // read -> write must preserve the board base state exactly and keep every
    // opaque chunk, so a load/save cycle never loses data a later milestone
    // will own
    for name in V4_FILES {
        let raw = fixture(name);
        let save = BoardSave::from_bytes(&raw).unwrap();
        let written = save.to_bytes();

        let again = BoardSave::from_bytes(&written)
            .unwrap_or_else(|e| panic!("{name} failed to re-load: {e}"));
        assert_eq!(again.base, save.base, "{name} base changed");
        assert_eq!(
            again.raw_chunks.len(),
            save.raw_chunks.len(),
            "{name} lost chunks"
        );

        // and a second write is byte-stable
        assert_eq!(again.to_bytes(), written, "{name} write not stable");
    }
}

#[test]
fn real_v4_chunk_streams_are_well_formed() {
    for name in V4_FILES {
        let raw = fixture(name);
        let parsed = v4::parse_save(&raw).unwrap();
        for chunk in &parsed.chunks {
            assert_eq!(
                chunk.version, 1,
                "{name} chunk {} version",
                chunk.chunk_type
            );
            // the C++ writer always emits exactly one field, id 1
            assert_eq!(
                chunk.fields.len(),
                1,
                "{name} chunk {} has {} fields",
                chunk.chunk_type,
                chunk.fields.len()
            );
            assert_eq!(
                chunk.fields[0].0, 1,
                "{name} chunk {} field id",
                chunk.chunk_type
            );
        }
    }
}

#[test]
fn real_v4_payload_crc_is_valid() {
    // parse_save already verifies the CRC, but assert the header shape too
    for name in V4_FILES {
        let raw = fixture(name);
        assert!(raw.len() > 24, "{name} too small");
        assert_eq!(&raw[..12], b"PVZP_SAVE4\0\0", "{name} magic");
        assert_eq!(
            u32::from_le_bytes(raw[12..16].try_into().unwrap()),
            1,
            "{name} version"
        );
        let size = u32::from_le_bytes(raw[16..20].try_into().unwrap()) as usize;
        assert_eq!(size, raw.len() - 24, "{name} payload size");
        let crc = u32::from_le_bytes(raw[20..24].try_into().unwrap());
        assert_eq!(crc, v4::crc32(&raw[24..]), "{name} CRC");
    }
}
