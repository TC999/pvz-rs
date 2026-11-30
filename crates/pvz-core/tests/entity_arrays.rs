//! Acceptance for the entity-array TLV framework against real C++ saves.
//!
//! The framework (src/save/entity.rs) parses every entity chunk written by the
//! C++ build: the five DataArray bookkeeping words, then one
//! (raw_id, size, TLV) triple per used slot. These tests pin that structure
//! against the fixtures rather than against our own output.

use pvz_core::save::entity::{walk_fields, GAMEOBJECT_FIELD, PORTABLE_FIELD_TAIL};
use pvz_core::save::v4;

fn fixtures() -> Vec<(String, Vec<u8>)> {
    let dir = format!("{}/tests/fixtures", env!("CARGO_MANIFEST_DIR"));
    let mut names: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.ends_with(".v4"))
        .collect();
    names.sort();
    names
        .into_iter()
        .map(|name| {
            let data = std::fs::read(format!("{dir}/{name}")).unwrap();
            (name, data)
        })
        .collect()
}

/// One decoded slot from an entity chunk.
struct Slot {
    raw_id: u32,
    item_size: usize,
    gameobject: Option<Vec<u8>>,
    tail: Option<Vec<u8>>,
}

fn decode_chunk(payload: &[u8]) -> (Vec<u32>, Vec<Slot>) {
    let mut head = Vec::new();
    for i in 0..5 {
        head.push(u32::from_le_bytes(
            payload[i * 4..i * 4 + 4].try_into().unwrap(),
        ));
    }
    let max_used = head[1];
    let mut pos = 20usize;
    let mut slots = Vec::new();
    for _ in 0..max_used {
        let raw_id = u32::from_le_bytes(payload[pos..pos + 4].try_into().unwrap());
        pos += 4;
        let item_size = u32::from_le_bytes(payload[pos..pos + 4].try_into().unwrap()) as usize;
        pos += 4;
        let item = &payload[pos..pos + item_size];
        pos += item_size;

        let mut gameobject = None;
        let mut tail = None;
        walk_fields(item, |e| match e.id {
            GAMEOBJECT_FIELD => gameobject = Some(e.data.to_vec()),
            PORTABLE_FIELD_TAIL => tail = Some(e.data.to_vec()),
            _ => {}
        });
        slots.push(Slot {
            raw_id,
            item_size,
            gameobject,
            tail,
        });
    }
    assert_eq!(pos, payload.len(), "entity chunk payload fully consumed");
    (head, slots)
}

#[test]
fn every_entity_chunk_decodes_exactly() {
    let mut checked = 0;
    for (name, raw) in fixtures() {
        let parsed = v4::parse_save(&raw).unwrap();
        for chunk in &parsed.chunks {
            if !(2..=7).contains(&chunk.chunk_type) {
                continue;
            }
            let payload = chunk.field(1).unwrap();
            let (head, slots) = decode_chunk(payload);
            let (free_list_head, max_used, size, next_key, max_size) =
                (head[0], head[1], head[2], head[3], head[4]);

            assert_eq!(
                slots.len() as u32,
                max_used,
                "{name} chunk {}",
                chunk.chunk_type
            );
            let live = slots.iter().filter(|s| s.raw_id & 0xFFFF_0000 != 0).count() as u32;
            assert_eq!(
                live, size,
                "{name} chunk {} live != mSize",
                chunk.chunk_type
            );
            checked += 1;

            // documented capacities (Board.cpp DataArrayInitialize calls)
            let expected_max = match chunk.chunk_type {
                2 | 3 | 4 | 5 => 1024,
                6 => 32,
                7 => 128,
                _ => unreachable!(),
            };
            assert_eq!(max_size, expected_max, "{name} chunk {}", chunk.chunk_type);
            let _ = (free_list_head, next_key);
        }
    }
    assert!(checked > 30, "expected many entity chunks, saw {checked}");
}

#[test]
fn dead_slots_carry_no_payload() {
    for (name, raw) in fixtures() {
        let parsed = v4::parse_save(&raw).unwrap();
        for chunk in &parsed.chunks {
            if !(2..=7).contains(&chunk.chunk_type) {
                continue;
            }
            let (_, slots) = decode_chunk(chunk.field(1).unwrap());
            for slot in &slots {
                if slot.raw_id & 0xFFFF_0000 == 0 {
                    assert_eq!(
                        slot.item_size, 0,
                        "{name} chunk {} dead slot {} has a payload",
                        chunk.chunk_type, slot.raw_id
                    );
                }
            }
        }
    }
}

#[test]
fn tail_and_gameobject_widths_are_consistent_per_chunk_type() {
    // measured from the fixtures; each entity type has a fixed tail width
    let expected: &[(u32, usize, usize)] = &[
        (2, 25, 288), // zombies:      GameObject + tail
        (3, 25, 290), // plants
        (4, 25, 102), // projectiles
        (7, 0, 218),  // grid items:   no GameObject base
    ];

    for (name, raw) in fixtures() {
        let parsed = v4::parse_save(&raw).unwrap();
        for chunk in &parsed.chunks {
            let Some((_, want_go, want_tail)) =
                expected.iter().find(|(ct, _, _)| *ct == chunk.chunk_type)
            else {
                continue;
            };
            let (_, slots) = decode_chunk(chunk.field(1).unwrap());
            for slot in &slots {
                let Some(tail) = &slot.tail else { continue };
                assert_eq!(
                    tail.len(),
                    *want_tail,
                    "{name} chunk {} tail width",
                    chunk.chunk_type
                );
                match &slot.gameobject {
                    Some(go) => assert_eq!(
                        go.len(),
                        *want_go,
                        "{name} chunk {} gameobject width",
                        chunk.chunk_type
                    ),
                    None => assert_eq!(
                        *want_go, 0,
                        "{name} chunk {} missing GameObject",
                        chunk.chunk_type
                    ),
                }
            }
        }
    }
}

#[test]
fn data_array_ids_follow_the_generation_contract() {
    // ref: AGENTS.md §5.1 — high 16 bits are a generation starting at 1001
    for (name, raw) in fixtures() {
        let parsed = v4::parse_save(&raw).unwrap();
        for chunk in &parsed.chunks {
            if !(2..=7).contains(&chunk.chunk_type) {
                continue;
            }
            let (head, slots) = decode_chunk(chunk.field(1).unwrap());
            let max_size = head[4];
            for slot in &slots {
                if slot.raw_id & 0xFFFF_0000 == 0 {
                    continue;
                }
                let index = slot.raw_id & 0xFFFF;
                let generation = slot.raw_id >> 16;
                assert!(
                    generation >= 1001,
                    "{name} chunk {} generation",
                    chunk.chunk_type
                );
                assert!(
                    index < max_size,
                    "{name} chunk {} slot index",
                    chunk.chunk_type
                );
            }
        }
    }
}
