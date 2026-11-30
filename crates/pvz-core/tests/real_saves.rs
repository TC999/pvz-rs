//! Acceptance against the original PopCap save files in `tests/fixtures/`.
//!
//! `user1-original.dat` (888 B) and `users-original.dat` (19 B) were written by
//! the original game, not by this port, so they are a genuine cross-check for
//! the AGENTS.md §5.3 user-file contract ("C++ writes -> Rust reads").
//!
//! SHA-256 of `user1-original.dat`:
//!   102770761C22CDD18FC2839DD3B5A684BC513A47FCF3D26ACF6EE394DD74B1A9
//!
//! Source: the user supplied these as their own original-game profile.

use pvz_core::save::player::{PlayerInfo, PURCHASE_COUNT_OFFSET, USER_FILE_VERSION};
use pvz_core::save::profile::{ProfileMgr, PROFILE_FILE_VERSION};

fn fixture(name: &str) -> Vec<u8> {
    let path = format!("{}/tests/fixtures/{}", env!("CARGO_MANIFEST_DIR"), name);
    std::fs::read(&path).unwrap_or_else(|e| panic!("fixture {name}: {e}"))
}

fn user1() -> Vec<u8> {
    fixture("user1-original.dat")
}

fn users() -> Vec<u8> {
    fixture("users-original.dat")
}

#[test]
fn reads_the_original_profile_record() {
    let raw = user1();
    assert_eq!(raw.len(), 888);

    let mut info = PlayerInfo::new();
    info.try_load_details(&raw)
        .expect("original user1.dat must parse");

    // real values from a played save, not hand-made
    assert_eq!(info.level, 1);
    assert_eq!(info.coins, 80000);
    assert_eq!(info.finished_adventure, 2);

    // adventure completions 5/10, then per-mode 1s
    assert_eq!(info.challenge_records[0], 5);
    assert_eq!(info.challenge_records[4], 5);
    assert_eq!(info.challenge_records[5], 10);
    assert_eq!(info.challenge_records[9], 10);
    assert_eq!(info.challenge_records[10], 0);
    assert_eq!(info.challenge_records[15], 1);
    assert_eq!(info.challenge_records[48], 0);
    // survival stage counter: PURCHASE_COUNT_OFFSET + stages played
    assert_eq!(info.challenge_records[49], PURCHASE_COUNT_OFFSET);

    // store counters above PURCHASE_COUNT_OFFSET, and plain purchase flags
    assert_eq!(info.purchases[14], PURCHASE_COUNT_OFFSET + 20);
    assert_eq!(info.purchases[21], 4);
    assert_eq!(info.purchases[0], 1);

    assert_eq!(info.play_time_active_player, 0);
    assert_eq!(info.play_time_inactive_player, 0);

    // a 100%-completed profile: every achievement earned
    assert!(
        info.earned_achievements.iter().all(|e| *e),
        "all twenty achievements should be earned"
    );
    // mShownAchievements is re-derived from them on load
    assert_eq!(info.shown_achievements, info.earned_achievements);

    assert_eq!(info.potted_plants.len(), 0);
    assert_eq!(info.zombatar_accepted, 1);
    assert_eq!(info.zombatar_head_count, 0);
    assert!(info.zombatar_data.is_empty());
    assert_eq!(info.zombatar_created_before, 0);
}

#[test]
fn original_mini_game_flag_block_is_all_zero() {
    // The 0x14 flag bytes at 865..885 are zero even though challenge records
    // 15..45 mark those mini-games complete. PvZ-Portable re-derives these
    // flags from mChallengeRecords on save (PlayerInfo.cpp:201-208), so a
    // read -> write cycle legitimately fills them in. They are read-and-
    // discarded, so this never changes behaviour; it is recorded here so the
    // difference from an original file is explicit rather than surprising.
    let raw = user1();
    let flags = &raw[865..885];
    assert!(flags.iter().all(|b| *b == 0), "original writes zeros");

    let mut info = PlayerInfo::new();
    info.try_load_details(&raw).unwrap();
    let resaved = info.save_details();
    // our writer fills the block from challenge_records[0x0F..0x0F+20]
    assert!(
        resaved[865..885].iter().any(|b| *b == 1),
        "the port derives the flags from the challenge records"
    );
    // and those flags are discarded on the next load, so the state is stable
    let mut again = PlayerInfo::new();
    again.try_load_details(&resaved).unwrap();
    assert_eq!(again.challenge_records, info.challenge_records);
}

#[test]
fn original_record_has_two_trailing_padding_bytes() {
    // Deviation, documented in the M4 report: the original game appends two
    // zero bytes that neither SaveGame.cpp nor PlayerInfo.cpp reads.
    // PvZ-Portable writes exactly the schema width, so a read -> write cycle
    // of an original file shrinks it by 2 bytes starting at offset 886.
    let raw = user1();
    let mut info = PlayerInfo::new();
    info.try_load_details(&raw).unwrap();
    let resaved = info.save_details();

    assert_eq!(resaved.len(), 886, "the port writes the schema width");
    assert_eq!(raw.len() - resaved.len(), 2, "the original pads by 2");
    assert_eq!(&raw[886..], &[0u8, 0u8], "the padding is zeros");

    // everything before the padding is byte-identical except the re-derived
    // mini-game flag block (865..885), which is covered by its own test
    let mut differences = Vec::new();
    for i in 0..resaved.len() {
        if raw[i] != resaved[i] {
            differences.push(i);
        }
    }
    assert!(
        differences.iter().all(|i| (865..885).contains(i)),
        "only the mini-game flag block may differ, got {differences:?}"
    );

    // re-reading our own output is byte-stable
    let mut round_trip = PlayerInfo::new();
    round_trip.try_load_details(&resaved).unwrap();
    assert_eq!(round_trip.save_details(), resaved);
}

#[test]
fn header_fields_match_the_documented_values() {
    let raw = user1();
    assert_eq!(
        u32::from_le_bytes(raw[0..4].try_into().unwrap()),
        USER_FILE_VERSION as u32
    );
    assert_eq!(u32::from_le_bytes(raw[4..8].try_into().unwrap()), 1); // level
    assert_eq!(u32::from_le_bytes(raw[8..12].try_into().unwrap()), 80000); // coins
    assert_eq!(u32::from_le_bytes(raw[12..16].try_into().unwrap()), 2); // finishedAdventure

    // mNumPottedPlants at 816, the achievements block starts at 820
    assert_eq!(u32::from_le_bytes(raw[816..820].try_into().unwrap()), 0);
    for i in 0..20 {
        let v = u16::from_le_bytes(raw[820 + i * 2..822 + i * 2].try_into().unwrap());
        assert_eq!(v, 1, "achievement {i}");
    }
    assert_eq!(raw[860], 1); // mZombatarAccepted
    assert_eq!(u32::from_le_bytes(raw[861..865].try_into().unwrap()), 0); // head count
    assert_eq!(raw[885], 0); // mZombatarCreatedBefore
}

#[test]
fn reads_the_original_profile_list() {
    let raw = users();
    assert_eq!(raw.len(), 19);
    assert_eq!(
        u32::from_le_bytes(raw[0..4].try_into().unwrap()),
        PROFILE_FILE_VERSION as u32
    );
    assert_eq!(u16::from_le_bytes(raw[4..6].try_into().unwrap()), 1); // one profile
    assert_eq!(u16::from_le_bytes(raw[6..8].try_into().unwrap()), 3); // "PvZ"
    assert_eq!(&raw[8..11], b"PvZ");
    assert_eq!(u32::from_le_bytes(raw[11..15].try_into().unwrap()), 1); // useSeq
    assert_eq!(u32::from_le_bytes(raw[15..19].try_into().unwrap()), 1); // id

    let mut mgr = ProfileMgr::new();
    mgr.load(&raw);
    assert_eq!(mgr.len(), 1);
    let profile = mgr.profiles().values().next().unwrap();
    assert_eq!(profile.name, "PvZ");
    assert_eq!(profile.use_seq, 1);
    assert_eq!(profile.id, 1);
}

#[test]
fn original_profile_list_round_trips_byte_for_byte() {
    // unlike user*.dat, users.dat has no padding divergence: a load followed
    // by a save reproduces the original bytes exactly
    let raw = users();
    let mut mgr = ProfileMgr::new();
    mgr.load(&raw);
    assert_eq!(mgr.save(), raw);
}

#[test]
fn the_record_is_self_consistent_after_a_full_cycle() {
    // load the original, dump, reload, and confirm every observable field
    // survives both directions (the practical definition of compatibility)
    let raw = user1();
    let mut first = PlayerInfo::new();
    first.try_load_details(&raw).unwrap();
    let written = first.save_details();

    let mut second = PlayerInfo::new();
    second.try_load_details(&written).unwrap();

    assert_eq!(first.level, second.level);
    assert_eq!(first.coins, second.coins);
    assert_eq!(first.finished_adventure, second.finished_adventure);
    assert_eq!(first.challenge_records, second.challenge_records);
    assert_eq!(first.purchases, second.purchases);
    assert_eq!(first.earned_achievements, second.earned_achievements);
    assert_eq!(first.shown_achievements, second.shown_achievements);
    assert_eq!(first.potted_plants, second.potted_plants);
    assert_eq!(first.zombatar_accepted, second.zombatar_accepted);
    assert_eq!(first.zombatar_data, second.zombatar_data);
    assert_eq!(second.save_details(), written);
}
