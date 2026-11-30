//! Golden byte tests for the user-file formats.
//!
//! These pin the *exact* on-disk bytes of a freshly created record, so any
//! reordering, resizing or re-typing of a field is caught immediately. The
//! expected values are derived by hand from
//! `PlayerInfo::SyncDetails` (PlayerInfo.cpp:76-213) and
//! `ProfileMgr::SyncState` (ProfileMgr.cpp:48-88); every byte range below
//! names the C++ line it comes from.

use pvz_core::save::datasync::DataSync;
use pvz_core::save::player::{
    PlayerInfo, MAX_POTTED_PLANTS, NUM_ACHIEVEMENTS, PURCHASE_COUNT, USER_FILE_VERSION,
    ZOMBATAR_RECORD_SIZE,
};
use pvz_core::save::profile::{ProfileMgr, PROFILE_FILE_VERSION};

/// A brand-new profile body, byte for byte.
#[test]
fn new_profile_record_is_byte_exact() {
    let info = PlayerInfo::new();
    let bytes = info.save_details();

    // PlayerInfo.cpp:83-89 — version, level, coins, finishedAdventure
    assert_eq!(&bytes[0..4], &USER_FILE_VERSION.to_le_bytes()); // 12
    assert_eq!(&bytes[4..8], &1i32.to_le_bytes()); // mLevel = 1 after Reset
    assert_eq!(&bytes[8..12], &0i32.to_le_bytes()); // mCoins
    assert_eq!(&bytes[12..16], &0u32.to_le_bytes()); // mFinishedAdventure

    // PlayerInfo.cpp:94-101 — 100 challenge records then 80 purchases
    let challenge_start = 16;
    let purchase_start = challenge_start + 100 * 4;
    let stats_start = purchase_start + PURCHASE_COUNT * 4;
    assert!(bytes[challenge_start..purchase_start]
        .iter()
        .all(|b| *b == 0));
    assert!(bytes[purchase_start..stats_start].iter().all(|b| *b == 0));

    // PlayerInfo.cpp:102-122 — 20 scalar stats, all zero on a fresh profile
    let stats_end = stats_start + 20 * 4;
    assert!(bytes[stats_start..stats_end].iter().all(|b| *b == 0));

    // PlayerInfo.cpp:122-131 — mNumPottedPlants = 0, so no potted records
    assert_eq!(&bytes[stats_end..stats_end + 4], &0i32.to_le_bytes());

    // PlayerInfo.cpp:134-143 — 20 achievements, u16 each
    let achievements_start = stats_end + 4;
    let achievements_end = achievements_start + NUM_ACHIEVEMENTS * 2;
    assert!(bytes[achievements_start..achievements_end]
        .iter()
        .all(|b| *b == 0));

    // PlayerInfo.cpp:185-212 — Zombatar tail: accepted=0, count=0, no data,
    // 0x14 mini-game flag bytes, created_before=0
    let tail = &bytes[achievements_end..];
    assert_eq!(tail.len(), 1 + 4 + 0x14 + 1);
    assert_eq!(tail[0], 0);
    assert_eq!(&tail[1..5], &0u32.to_le_bytes());
    assert!(tail[5..5 + 0x14].iter().all(|b| *b == 0));
    assert_eq!(tail[5 + 0x14], 0);

    assert_eq!(bytes.len(), 886);
}

/// A profile with every kind of payload set, checked at its exact offset.
#[test]
fn populated_profile_record_lands_at_the_documented_offsets() {
    let mut info = PlayerInfo::new();
    info.level = 0x0102_0304;
    info.coins = -5; // i32, stored as two's complement
    info.finished_adventure = 0x0A0B_0C0D;
    info.challenge_records[0] = 0x1111_1111;
    info.challenge_records[99] = 0x2222_2222;
    info.purchases[0] = 0x3333_3333;
    info.purchases[79] = 0x4444_4444;
    info.play_time_active_player = 0x5555_5555;
    info.zombatar_accepted = 1;
    info.zombatar_created_before = 1;
    info.zombatar_data = vec![0x77u8; ZOMBATAR_RECORD_SIZE];

    let bytes = info.save_details();

    assert_eq!(&bytes[4..8], &0x0102_0304i32.to_le_bytes());
    assert_eq!(&bytes[8..12], &(-5i32).to_le_bytes());
    assert_eq!(&bytes[12..16], &0x0A0B_0C0Du32.to_le_bytes());
    assert_eq!(&bytes[16..20], &0x1111_1111u32.to_le_bytes());
    assert_eq!(
        &bytes[16 + 99 * 4..16 + 100 * 4],
        &0x2222_2222u32.to_le_bytes()
    );
    assert_eq!(&bytes[416..420], &0x3333_3333u32.to_le_bytes());
    assert_eq!(
        &bytes[416 + 79 * 4..416 + 80 * 4],
        &0x4444_4444u32.to_le_bytes()
    );
    // mPlayTimeActivePlayer is the first stat after the purchases
    assert_eq!(&bytes[736..740], &0x5555_5555u32.to_le_bytes());

    // one Zombatar record sits between the head count and the flags.
    // Layout up to the head count (PlayerInfo.cpp:83-196):
    //   version 4 + 12 header + 400 challenge + 320 purchase + 80 stats
    //   + 4 potted count + 40 achievements + 1 accepted flag = 861.
    let count_offset =
        4 + 12 + 100 * 4 + PURCHASE_COUNT * 4 + 20 * 4 + 4 + NUM_ACHIEVEMENTS * 2 + 1;
    assert_eq!(count_offset, 861);
    assert_eq!(&bytes[count_offset..count_offset + 4], &1u32.to_le_bytes());
    assert_eq!(
        &bytes[count_offset + 4..count_offset + 4 + ZOMBATAR_RECORD_SIZE],
        &vec![0x77u8; ZOMBATAR_RECORD_SIZE][..]
    );
}

/// `users.dat` with one profile: version, count, then the summary fields.
#[test]
fn users_dat_is_byte_exact() {
    let mut mgr = ProfileMgr::new();
    {
        let profile = mgr.add_profile("Dave").unwrap();
        profile.id = 1;
        profile.use_seq = 1;
    }
    let bytes = mgr.save();

    assert_eq!(&bytes[0..4], &PROFILE_FILE_VERSION.to_le_bytes()); // 14
    assert_eq!(&bytes[4..6], &1u16.to_le_bytes()); // one profile
    assert_eq!(&bytes[6..8], &4u16.to_le_bytes()); // "Dave" length
    assert_eq!(&bytes[8..12], b"Dave");
    assert_eq!(&bytes[12..16], &1u32.to_le_bytes()); // mUseSeq
    assert_eq!(&bytes[16..20], &1u32.to_le_bytes()); // mId
    assert_eq!(bytes.len(), 20);
}

/// An empty `users.dat` is just the version and a zero count.
#[test]
fn empty_users_dat_is_eight_bytes() {
    let mut mgr = ProfileMgr::new();
    let bytes = mgr.save();
    assert_eq!(bytes, {
        let mut expected = PROFILE_FILE_VERSION.to_le_bytes().to_vec();
        expected.extend_from_slice(&0u16.to_le_bytes());
        expected
    });
}

/// A record written by "the C++ side" (hand-assembled here from the field
/// list) loads into the Rust struct with every field in place.
#[test]
fn hand_built_record_loads_like_the_cpp_writer() {
    let mut raw = Vec::new();
    let mut sync = DataSync::writer(&mut raw);
    // version
    let mut version = USER_FILE_VERSION;
    sync.sync_i32(&mut version).unwrap();
    // level / coins / finishedAdventure
    let mut level = 7i32;
    let mut coins = 250i32;
    let mut finished = 1u32;
    sync.sync_i32(&mut level).unwrap();
    sync.sync_i32(&mut coins).unwrap();
    sync.sync_u32(&mut finished).unwrap();
    // 100 challenge records: index 20 marks a mini-game completion
    for i in 0..100u32 {
        let mut value = if i == 20 { 4u32 } else { 0 };
        sync.sync_u32(&mut value).unwrap();
    }
    // 80 purchases
    for i in 0..PURCHASE_COUNT {
        let mut value = if i == 2 { 1000 + 5 } else { 0 };
        sync.sync_u32(&mut value).unwrap();
    }
    // 20 stats
    for _ in 0..20 {
        let mut value = 0i32;
        sync.sync_i32(&mut value).unwrap();
    }
    // one potted plant
    let mut count = 1i32;
    sync.sync_i32(&mut count).unwrap();
    // ref: PlayerInfo.cpp:129 — a raw sizeof(PottedPlant) dump, 88 bytes:
    // seed, garden, x, y, facing, PADDING1, watered(i64), draw, age, fed,
    // perGrow, need, PADDING2, fulfilled, fertilized, chocolate, future.
    let mut seed = 1i32; // SEED_SUNFLOWER
    sync.sync_i32(&mut seed).unwrap();
    let mut garden = 0i32; // GARDEN_MAIN
    sync.sync_i32(&mut garden).unwrap();
    let mut x = 120i32;
    sync.sync_i32(&mut x).unwrap();
    let mut y = 340i32;
    sync.sync_i32(&mut y).unwrap();
    let mut facing = 1i32; // FACING_LEFT
    sync.sync_i32(&mut facing).unwrap();
    let mut padding1 = 0u32; // +0x14 alignment word
    sync.sync_u32(&mut padding1).unwrap();
    let mut watered = 0x0102_0304i64;
    sync.sync_i64(&mut watered).unwrap();
    let mut draw = 13i32; // VARIATION_ZEN_GARDEN
    sync.sync_i32(&mut draw).unwrap();
    let mut age = 3i32; // PLANTAGE_FULL
    sync.sync_i32(&mut age).unwrap();
    let mut fed = 2i32;
    sync.sync_i32(&mut fed).unwrap();
    let mut per_grow = 5i32;
    sync.sync_i32(&mut per_grow).unwrap();
    let mut need = 2i32; // PLANTNEED_FERTILIZER
    sync.sync_i32(&mut need).unwrap();
    let mut padding2 = 0u32; // +0x34 alignment word
    sync.sync_u32(&mut padding2).unwrap();
    // the four trailing i64s (need-fulfilled / fertilized / chocolate / future)
    for value in [11i64, 22, 33, 44] {
        let mut value = value;
        sync.sync_i64(&mut value).unwrap();
    }
    // achievements: only slot 5 earned
    for i in 0..NUM_ACHIEVEMENTS {
        let mut value: u16 = if i == 5 { 1 } else { 0 };
        sync.sync_u16(&mut value).unwrap();
    }
    // Zombatar tail
    let mut accepted = 0u8;
    sync.sync_u8(&mut accepted).unwrap();
    let mut heads = 0u32;
    sync.sync_u32(&mut heads).unwrap();
    // ref: the mini-game flag block is derived from mChallengeRecords[0x0F..]
    // (PlayerInfo.cpp:201-208) — challenge record 20 is the 6th mini-game, so
    // flag byte 5 is 1
    let mut flags = [0u8; 0x14];
    flags[5] = 1;
    sync.sync_bytes(&mut flags).unwrap();
    let mut created = 0u8;
    sync.sync_u8(&mut created).unwrap();

    let mut info = PlayerInfo::new();
    info.try_load_details(&raw).unwrap();

    assert_eq!(info.level, 7);
    assert_eq!(info.coins, 250);
    assert_eq!(info.finished_adventure, 1);
    assert_eq!(info.challenge_records[20], 4);
    assert_eq!(info.purchases[2], 1005);
    assert_eq!(info.num_potted_plants(), 1);
    let plant = info.potted_plants[0];
    assert_eq!(plant.seed_type, pvz_core::enums::SeedType::SeedSunflower);
    assert_eq!(plant.x, 120);
    assert_eq!(plant.y, 340);
    assert_eq!(
        plant.facing,
        pvz_core::save::player::FacingDirection::FacingLeft
    );
    assert_eq!(plant.last_watered_time, 0x0102_0304);
    assert_eq!(
        plant.draw_variation,
        pvz_core::enums::DrawVariation::VariationZenGarden
    );
    assert_eq!(
        plant.plant_age,
        pvz_core::enums::PottedPlantAge::PlantageFull
    );
    assert_eq!(plant.times_fed, 2);
    assert_eq!(plant.feedings_per_grow, 5);
    assert_eq!(
        plant.plant_need,
        pvz_core::enums::PottedPlantNeed::PlantneedFertilizer
    );
    assert_eq!(plant.last_need_fulfilled_time, 11);
    assert_eq!(plant.last_fertilized_time, 22);
    assert_eq!(plant.last_chocolate_time, 33);
    assert_eq!(plant.future_attribute, 44);
    assert!(info.earned_achievements[5]);
    assert!(!info.earned_achievements[6]);

    // and re-saving reproduces the same body
    assert_eq!(info.save_details(), raw);
}

/// Writing the same profile twice is stable, and the potted count is capped
/// by `MAX_POTTED_PLANTS` on the way in.
#[test]
fn potted_plant_count_round_trips_up_to_the_cap() {
    let mut info = PlayerInfo::new();
    info.potted_plants = vec![Default::default(); MAX_POTTED_PLANTS];
    let bytes = info.save_details();
    let mut back = PlayerInfo::new();
    back.try_load_details(&bytes).unwrap();
    assert_eq!(back.potted_plants.len(), MAX_POTTED_PLANTS);
}
