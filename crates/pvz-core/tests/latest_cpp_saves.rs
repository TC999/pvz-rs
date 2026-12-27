//! Acceptance against saves written by the current C++ build (2026-12).
//!
//! The original fixtures in `real_v4_saves.rs`/`real_saves.rs` predate the
//! `mZombatarHeadReanimID` zombie-tail field (288 instead of 292 bytes) and
//! the third profile slot. These seven files were copied verbatim from the
//! C++ build's app-data directory
//! (`%APPDATA%/io.github.wszqkzqk/PvZPortable/userdata`) and are the
//! "C++ writes -> Rust reads" half of the M4 interop check:
//! - `game1_30.v4` is a Whack-a-Zombie mid-level save (profile 1),
//! - `game2_30.v4` is the same mode for profile 2,
//! - `game3_0.v4` is an Adventure save for profile 3,
//! - `user1/2/3-latest.dat` and three-profile `users-latest.dat` are the
//!   matching current-format player records.

use pvz_core::save::board_save::BoardSave;
use pvz_core::save::player::PlayerInfo;
use pvz_core::save::profile::ProfileMgr;
use pvz_core::save::v4;

fn fixture(name: &str) -> Vec<u8> {
    let path = format!("{}/tests/fixtures/{}", env!("CARGO_MANIFEST_DIR"), name);
    std::fs::read(&path).unwrap_or_else(|e| panic!("fixture {name}: {e}"))
}

const LATEST_V4: &[&str] = &["game1_30.v4", "game2_30.v4", "game3_0.v4"];

#[test]
fn latest_cpp_v4_files_parse_and_round_trip() {
    for name in LATEST_V4 {
        let raw = fixture(name);
        let parsed = v4::parse_save(&raw).unwrap_or_else(|e| panic!("{name} failed to parse: {e}"));
        assert_eq!(parsed.chunks.len(), 20, "{name}: expected all 20 chunks");
        let save =
            BoardSave::from_bytes(&raw).unwrap_or_else(|e| panic!("{name} failed to load: {e}"));
        assert_eq!(
            save.to_bytes(),
            raw,
            "{name}: read -> write is not byte exact"
        );
    }
}

#[test]
fn latest_cpp_user_files_parse() {
    for name in ["user1-latest.dat", "user2-latest.dat", "user3-latest.dat"] {
        let raw = fixture(name);
        let mut info = PlayerInfo::new();
        info.try_load_details(&raw)
            .unwrap_or_else(|e| panic!("{name} failed to parse: {e}"));
        assert!(info.level >= 1, "{name}: level {}", info.level);
        assert!(info.coins >= 0, "{name}: coins {}", info.coins);
        println!(
            "{name}: len={} level={} coins={} finished={} potted={} zombatar_heads={}",
            raw.len(),
            info.level,
            info.coins,
            info.finished_adventure,
            info.potted_plants.len(),
            info.zombatar_head_count
        );
    }
}

#[test]
fn latest_cpp_user_files_are_stable_after_a_rewrite() {
    // The current C++ reader discards the 20 mini-game flag bytes in the
    // Zombatar tail and the writer re-derives them from mChallengeRecords
    // (PlayerInfo.cpp:167, 202-207). A read/write cycle can therefore
    // legitimately flip those bytes, exactly as the C++ does; everything
    // else must survive and a second write must be byte-stable.
    for name in ["user1-latest.dat", "user2-latest.dat", "user3-latest.dat"] {
        let raw = fixture(name);
        let mut first = PlayerInfo::new();
        first.try_load_details(&raw).unwrap();
        let written = first.save_details();
        assert_eq!(written.len(), raw.len(), "{name}: length changed");

        let mut second = PlayerInfo::new();
        second.try_load_details(&written).unwrap();
        assert_eq!(first.level, second.level, "{name}");
        assert_eq!(first.coins, second.coins, "{name}");
        assert_eq!(
            first.finished_adventure, second.finished_adventure,
            "{name}"
        );
        assert_eq!(first.challenge_records, second.challenge_records, "{name}");
        assert_eq!(first.purchases, second.purchases, "{name}");
        assert_eq!(first.potted_plants, second.potted_plants, "{name}");
        assert_eq!(
            first.earned_achievements, second.earned_achievements,
            "{name}"
        );
        assert_eq!(first.zombatar_data, second.zombatar_data, "{name}");
        assert_eq!(
            second.save_details(),
            written,
            "{name}: second write is not stable"
        );

        // mini-game flags in the rewritten tail must be the derived values
        let flags_start = written.len() - 1 - 20;
        for i in 0..20 {
            let expected = u8::from(second.challenge_records[0x0F + i] > 0);
            assert_eq!(written[flags_start + i], expected, "{name}: flag {i}");
        }
    }
}

#[test]
fn latest_cpp_profile_list_has_three_profiles() {
    let raw = fixture("users-latest.dat");
    let mut mgr = ProfileMgr::new();
    mgr.load(&raw);
    let names: Vec<String> = mgr
        .profiles()
        .keys()
        .map(|k| k.as_str().to_string())
        .collect();
    println!("profiles: {names:?}");
    assert_eq!(mgr.len(), 3);
    assert_eq!(
        mgr.save(),
        raw,
        "users-latest.dat: read -> write is not byte exact"
    );
}
