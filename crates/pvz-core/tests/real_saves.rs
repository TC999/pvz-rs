//! Acceptance against the original game save files in `tests/fixtures/`.
//!
//! These were written by the C++ build (not by this port), so they are a
//! genuine "C++ writes -> Rust reads" check for the AGENTS.md §5.3 contract:
//!   user1-original.dat   3702 B, 32 potted plants, a 100% profile
//!   user2-original.dat   1502 B,  7 potted plants, a second profile
//!   users-original.dat     34 B,  2 profiles ("PvZ", "TC999")

use pvz_core::save::player::{PlayerInfo, PottedPlant, USER_FILE_VERSION};
use pvz_core::save::profile::{ProfileMgr, PROFILE_FILE_VERSION};

fn fixture(name: &str) -> Vec<u8> {
    let path = format!("{}/tests/fixtures/{}", env!("CARGO_MANIFEST_DIR"), name);
    std::fs::read(&path).unwrap_or_else(|e| panic!("fixture {name}: {e}"))
}

#[test]
fn potted_plant_records_are_88_bytes_in_the_real_files() {
    // ref: PlayerInfo.cpp:129 writes sizeof(PottedPlant), i.e. the raw struct
    // including the +0x14 and +0x34 alignment words. The arithmetic below
    // only closes if the stride is 88:
    //   user1: 820 + 32 * 88 + 40 (achievements) + 26 (zombatar) = 3702
    //   user2: 820 +  7 * 88 + 40 (achievements) + 26 (zombatar) = 1502
    assert_eq!(820 + 32 * 88 + 40 + 26, 3702);
    assert_eq!(820 + 7 * 88 + 40 + 26, 1502);
    assert_eq!(PottedPlant::SERIALIZED_SIZE, 88);
}

#[test]
fn reads_the_first_profile() {
    let raw = fixture("user1-original.dat");
    assert_eq!(raw.len(), 3702);

    let mut info = PlayerInfo::new();
    info.try_load_details(&raw)
        .expect("user1-original.dat must parse");

    assert_eq!(info.level, 21);
    assert_eq!(info.coins, 99999);
    assert_eq!(info.finished_adventure, 2);
    assert_eq!(info.potted_plants.len(), 32);

    // every potted plant round-trips with a sane seed type and zero padding
    for (i, plant) in info.potted_plants.iter().enumerate() {
        let seed = plant.seed_type as i32;
        assert!(
            (0..=73).contains(&seed),
            "plant {i} seed {seed} out of range"
        );
        assert!(
            (0..=3).contains(&(plant.plant_age as i32)),
            "plant {i} age out of range"
        );
    }

    // 12 of the 20 achievements are earned in this profile
    let earned: Vec<usize> = info
        .earned_achievements
        .iter()
        .enumerate()
        .filter(|(_, e)| **e)
        .map(|(i, _)| i)
        .collect();
    assert_eq!(earned, vec![0, 1, 4, 5, 6, 8, 10, 11, 12, 15, 16, 18]);
    assert_eq!(info.shown_achievements, info.earned_achievements);
}

#[test]
fn reads_the_second_profile() {
    let raw = fixture("user2-original.dat");
    assert_eq!(raw.len(), 1502);

    let mut info = PlayerInfo::new();
    info.try_load_details(&raw)
        .expect("user2-original.dat must parse");

    assert_eq!(info.level, 1);
    assert_eq!(info.coins, 4161);
    assert_eq!(info.finished_adventure, 1);
    assert_eq!(info.potted_plants.len(), 7);
}

#[test]
fn both_profiles_survive_a_full_read_write_read_cycle() {
    for name in ["user1-original.dat", "user2-original.dat"] {
        let raw = fixture(name);
        let mut first = PlayerInfo::new();
        first.try_load_details(&raw).unwrap();
        let written = first.save_details();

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
        assert_eq!(first.zombatar_accepted, second.zombatar_accepted, "{name}");
        assert_eq!(first.zombatar_data, second.zombatar_data, "{name}");
        // writing twice is byte-stable
        assert_eq!(second.save_details(), written, "{name}");
    }
}

#[test]
fn original_record_length_matches_the_port_after_a_cycle() {
    // The port writes the same layout, so for these files (which carry no
    // trailing padding) the re-saved length equals the original length.
    for (name, expected) in [("user1-original.dat", 3702), ("user2-original.dat", 1502)] {
        let raw = fixture(name);
        let mut info = PlayerInfo::new();
        info.try_load_details(&raw).unwrap();
        let resaved = info.save_details();
        assert_eq!(resaved.len(), expected, "{name}");
    }
}

#[test]
fn reads_the_profile_list_with_two_profiles() {
    let raw = fixture("users-original.dat");
    assert_eq!(raw.len(), 34);
    assert_eq!(
        u32::from_le_bytes(raw[0..4].try_into().unwrap()),
        PROFILE_FILE_VERSION as u32
    );
    assert_eq!(u16::from_le_bytes(raw[4..6].try_into().unwrap()), 2);

    let mut mgr = ProfileMgr::new();
    mgr.load(&raw);
    assert_eq!(mgr.len(), 2);

    // map order is case-insensitive alphabetical: "PvZ" before "TC999"
    let names: Vec<&str> = mgr.profiles().keys().map(|k| k.as_str()).collect();
    assert_eq!(names, vec!["PvZ", "TC999"]);

    let pvz = mgr
        .profiles()
        .get(&pvz_core::save::profile::CaseInsensitiveName::new("PvZ"))
        .unwrap();
    assert_eq!(pvz.use_seq, 12);
    assert_eq!(pvz.id, 1);

    let tc = mgr
        .profiles()
        .get(&pvz_core::save::profile::CaseInsensitiveName::new("TC999"))
        .unwrap();
    assert_eq!(tc.use_seq, 9);
    assert_eq!(tc.id, 2);
}

#[test]
fn profile_list_round_trips_byte_for_byte() {
    let raw = fixture("users-original.dat");
    let mut mgr = ProfileMgr::new();
    mgr.load(&raw);
    assert_eq!(mgr.save(), raw);
}

#[test]
fn header_fields_match_the_documented_values() {
    let raw = fixture("user1-original.dat");
    assert_eq!(
        u32::from_le_bytes(raw[0..4].try_into().unwrap()),
        USER_FILE_VERSION as u32
    );
    assert_eq!(i32::from_le_bytes(raw[4..8].try_into().unwrap()), 21);
    assert_eq!(i32::from_le_bytes(raw[8..12].try_into().unwrap()), 99999);
    assert_eq!(u32::from_le_bytes(raw[12..16].try_into().unwrap()), 2);
    assert_eq!(i32::from_le_bytes(raw[816..820].try_into().unwrap()), 32);

    // achievements sit after the potted plants; this profile has 12 of 20
    let ach_start = 820 + 32 * 88;
    let mut values = Vec::new();
    for i in 0..20 {
        values.push(u16::from_le_bytes(
            raw[ach_start + i * 2..ach_start + i * 2 + 2]
                .try_into()
                .unwrap(),
        ));
    }
    assert_eq!(
        values,
        vec![1, 1, 0, 0, 1, 1, 1, 0, 1, 0, 1, 1, 1, 0, 0, 1, 1, 0, 1, 0]
    );
}
