//! Byte-level equivalence between the Rust BoardBase writer and the C++ one.
//!
//! The table below was extracted verbatim from `game1_19.v4`, a save written
//! by the C++ build. It pins all 103 field widths and the total blob size, so
//! any change in an array extent, scalar type or field order fails here.

use pvz_core::save::board_base::{BoardBase, BoardFieldId};
use pvz_core::save::datasync::DataSync;

/// `(field id, payload bytes)` for every field, as written by the C++ build.
const CPP_FIELD_WIDTHS: &[(u32, usize)] = &[
    (1, 1),
    (2, 216),
    (3, 216),
    (4, 432),
    (5, 252),
    (6, 1),
    (7, 4),
    (8, 4),
    (9, 4),
    (10, 4),
    (11, 24),
    (12, 24),
    (13, 4),
    (14, 24),
    (15, 24),
    (16, 24),
    (17, 96),
    (18, 20000),
    (19, 100),
    (20, 4),
    (21, 4),
    (22, 4),
    (23, 4),
    (24, 4),
    (25, 4),
    (26, 4),
    (27, 4),
    (28, 4),
    (29, 4),
    (30, 4),
    (31, 4),
    (32, 4),
    (33, 4),
    (34, 4),
    (35, 4),
    (36, 4),
    (37, 4),
    (38, 4),
    (39, 4),
    (40, 4),
    (41, 4),
    (42, 4),
    (43, 4),
    (44, 4),
    (45, 4),
    (46, 4),
    (47, 4),
    (48, 66),
    (49, 4),
    (50, 1),
    (51, 1),
    (52, 4),
    (53, 4),
    (54, 1),
    (55, 4),
    (56, 4),
    (57, 4),
    (58, 1),
    (59, 4),
    (60, 4),
    (61, 4),
    (62, 4),
    (63, 4),
    (64, 288),
    (65, 4),
    (66, 4),
    (67, 1),
    (68, 4),
    (69, 4),
    (70, 4),
    (71, 4),
    (72, 1),
    (73, 1),
    (74, 1),
    (75, 1),
    (76, 1),
    (77, 1),
    (78, 1),
    (79, 1),
    (80, 4),
    (81, 4),
    (82, 4),
    (83, 4),
    (84, 4),
    (85, 8),
    (86, 8),
    (87, 4),
    (88, 4),
    (89, 4),
    (90, 8),
    (91, 4),
    (92, 4),
    (93, 4),
    (94, 1),
    (95, 1),
    (96, 1),
    (97, 1),
    (98, 4),
    (99, 4),
    (100, 4),
    (101, 4),
    (102, 4),
    (103, 4),
];

fn write_board_base() -> Vec<u8> {
    let mut base = BoardBase::new();
    let mut out = Vec::new();
    {
        let mut sync = DataSync::writer(&mut out);
        base.sync(&mut sync).unwrap();
    }
    // strip the WriteTLVBlob length prefix
    let mut reader = DataSync::reader(&out);
    let mut size = 0u32;
    reader.sync_u32(&mut size).unwrap();
    let mut blob = vec![0u8; size as usize];
    reader.sync_bytes(&mut blob).unwrap();
    blob
}

fn parse_fields(blob: &[u8]) -> Vec<(u32, usize)> {
    let mut out = Vec::new();
    let mut p = 0usize;
    while p + 8 <= blob.len() {
        let id = u32::from_le_bytes(blob[p..p + 4].try_into().unwrap());
        let len = u32::from_le_bytes(blob[p + 4..p + 8].try_into().unwrap()) as usize;
        p += 8;
        out.push((id, len));
        p += len;
    }
    assert_eq!(p, blob.len(), "field stream must consume the blob exactly");
    out
}

#[test]
fn every_field_width_matches_the_cpp_writer() {
    let blob = write_board_base();
    let mine = parse_fields(&blob);
    assert_eq!(mine.len(), BoardFieldId::COUNT);
    assert_eq!(mine, CPP_FIELD_WIDTHS.to_vec());
}

#[test]
fn board_base_blob_size_matches_the_cpp_writer() {
    // 22921 bytes of field stream, as observed in game1_19.v4
    assert_eq!(write_board_base().len(), 22921);
}

#[test]
fn field_ids_are_written_in_ascending_order() {
    let ids: Vec<u32> = parse_fields(&write_board_base())
        .into_iter()
        .map(|(id, _)| id)
        .collect();
    assert_eq!(ids, (1..=BoardFieldId::COUNT as u32).collect::<Vec<_>>());
}
