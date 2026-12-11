//! Cross-implementation acceptance for the `.v4` mid-level save.
//!
//! The golden bytes below are assembled by hand from the C++ writer
//! (`SaveGame.cpp:2793-2829` for the file, `2014-2039` for a chunk,
//! `1054-1060` for the blob layer, `1719-1750` for the board base), so this
//! file is the "C++ writes → Rust reads" half of the AGENTS.md §5.2
//! acceptance. The reverse direction is checked by re-serialising and
//! comparing the payload byte for byte.

use pvz_core::board::Board;
use pvz_core::enums::{
    BackgroundType, CoinMotion, CoinType, GameMode, GridSquareType, PlantRowType, SeedType,
};
use pvz_core::lawn_mower::LawnMower;
use pvz_core::plant::{Plant, PlantState};
use pvz_core::save::board_base::{BoardBase, BoardFieldId};
use pvz_core::save::board_save::BoardSave;
use pvz_core::save::v4::{self, ChunkType};

/// Little-endian append helpers, mirroring `AppendU32LE`/`AppendBytes`.
fn push_u32(out: &mut Vec<u8>, value: u32) {
    out.extend_from_slice(&value.to_le_bytes());
}

/// ref: AppendFieldWithSync (SaveGame.cpp:1010-1026) — id, size, payload.
fn push_field(out: &mut Vec<u8>, id: u32, payload: &[u8]) {
    push_u32(out, id);
    push_u32(out, payload.len() as u32);
    out.extend_from_slice(payload);
}

/// ref: WriteTLVBlob (SaveGame.cpp:1054-1060)
fn push_blob(out: &mut Vec<u8>, blob: &[u8]) {
    push_u32(out, blob.len() as u32);
    out.extend_from_slice(blob);
}

/// ref: WriteChunkV4 (SaveGame.cpp:2014-2039) — the chunk body is
/// `version` followed by exactly one TLV entry with id 1.
fn push_chunk(payload: &mut Vec<u8>, chunk_type: u32, inner: &[u8]) {
    let mut body = Vec::new();
    push_u32(&mut body, 1); // SAVE4_CHUNK_VERSION
    push_u32(&mut body, 1); // TLV field id
    push_u32(&mut body, inner.len() as u32); // TLV field size
    body.extend_from_slice(inner);

    push_u32(payload, chunk_type);
    push_u32(payload, body.len() as u32);
    payload.extend_from_slice(&body);
}

/// ref: LawnSaveGame (SaveGame.cpp:2817-2828)
fn wrap_file(payload: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(b"PVZP_SAVE4\0\0");
    push_u32(&mut out, 1); // SAVE_FILE_V4_VERSION
    push_u32(&mut out, payload.len() as u32);
    push_u32(&mut out, v4::crc32(payload));
    out.extend_from_slice(payload);
    out
}

/// A minimal board-base payload carrying only PAUSED and LEVEL, the way a
/// future/older writer with a short table would emit it.
fn hand_built_board_base() -> Vec<u8> {
    let mut fields = Vec::new();
    push_field(&mut fields, BoardFieldId::Paused as u32, &[1u8]);
    push_field(
        &mut fields,
        BoardFieldId::Level as u32,
        &42i32.to_le_bytes(),
    );
    push_field(
        &mut fields,
        BoardFieldId::SunMoney as u32,
        &150i32.to_le_bytes(),
    );

    let mut body = Vec::new();
    push_blob(&mut body, &fields);
    body
}

#[test]
fn reads_a_hand_built_cpp_file() {
    let mut payload = Vec::new();
    push_chunk(
        &mut payload,
        ChunkType::BoardBase as u32,
        &hand_built_board_base(),
    );
    let file = wrap_file(&payload);

    let save = BoardSave::from_bytes(&file).expect("C++-shaped file must load");
    assert!(save.base.paused);
    assert_eq!(save.base.level, 42);
    assert_eq!(save.base.sun_money, 150);
    // fields the file did not carry keep their defaults
    assert_eq!(save.base.background, BackgroundType::Background1Day);
    assert_eq!(save.base.grid_cel_fog[0][0], 0);
}

#[test]
fn a_rust_written_file_has_the_cpp_layout() {
    let mut board = Board::new(
        BackgroundType::Background2Night,
        GameMode::GamemodeAdventure,
    );
    board.base.level = 7;
    board.base.sun_money = 25;
    board.base.plant_row[0] = PlantRowType::PlantrowPool;

    let bytes = BoardSave::capture_from(&board).to_bytes();

    // header: magic, version, payload size, CRC
    assert_eq!(&bytes[..12], b"PVZP_SAVE4\0\0");
    assert_eq!(&bytes[12..16], &1u32.to_le_bytes());
    let payload_size = u32::from_le_bytes(bytes[16..20].try_into().unwrap()) as usize;
    let crc = u32::from_le_bytes(bytes[20..24].try_into().unwrap());
    assert_eq!(payload_size, bytes.len() - 24);
    assert_eq!(crc, v4::crc32(&bytes[24..]));

    // the chunk stream starts with the board base chunk
    let payload = &bytes[24..];
    let chunk_type = u32::from_le_bytes(payload[0..4].try_into().unwrap());
    assert_eq!(chunk_type, ChunkType::BoardBase as u32);

    // and the chunk body is version + one TLV entry (id = 1, size, payload),
    // exactly as WriteChunkV4 emits it (SaveGame.cpp:2029-2032)
    let body_len = u32::from_le_bytes(payload[4..8].try_into().unwrap()) as usize;
    let body = &payload[8..8 + body_len];
    assert_eq!(&body[0..4], &1u32.to_le_bytes()); // SAVE4_CHUNK_VERSION
    assert_eq!(&body[4..8], &1u32.to_le_bytes()); // TLV field id = 1
    let blob_len = u32::from_le_bytes(body[8..12].try_into().unwrap()) as usize;
    assert_eq!(blob_len, body_len - 12);

    // the payload is itself a WriteTLVBlob: u32 length, then the field
    // stream, whose first entry is PAUSED
    let blob = &body[12..12 + blob_len];
    let inner_len = u32::from_le_bytes(blob[0..4].try_into().unwrap()) as usize;
    assert_eq!(inner_len, blob_len - 4);
    let inner = &blob[4..4 + inner_len];
    assert_eq!(
        u32::from_le_bytes(inner[0..4].try_into().unwrap()),
        BoardFieldId::Paused as u32
    );
    // the PAUSED field is a 1-byte bool, and it comes first
    let paused_size = u32::from_le_bytes(inner[4..8].try_into().unwrap());
    assert_eq!(paused_size, 1);
}

#[test]
fn rust_written_file_reloads_into_an_equivalent_board() {
    let mut board = Board::new(BackgroundType::Background4Fog, GameMode::GamemodeAdventure);
    board.base.level = 33;
    board.base.sun_money = 900;
    board.base.grid_square_type[4][2] = GridSquareType::GridsquarePool;
    board.base.plant_row[3] = PlantRowType::PlantrowPool;
    board.base.help_index = pvz_core::enums::AdviceType::AdviceSurviveFlags;
    board.base.game_id = 0x0123_4567_89AB_CDEF;

    let bytes = BoardSave::capture_from(&board).to_bytes();
    let save = BoardSave::from_bytes(&bytes).unwrap();

    let mut loaded = Board::new(BackgroundType::Background1Day, GameMode::GamemodeAdventure);
    save.apply_to(&mut loaded);

    assert_eq!(loaded.base, board.base);
    // the derived stage flags come from the persisted background
    assert!(loaded.stage.is_night);
    assert!(loaded.stage.has_pool);
}

#[test]
fn a_live_board_saves_its_entities_and_the_seed_bank() {
    // ref: LawnSaveGame (SaveGame.cpp:2793-2815) -- the C++ writes the live
    // object graph, not just the board-base fields. Writing only the base (what
    // the port used to do) produced a save whose fourteen entity/widget chunks
    // were empty, so resuming a level lost every plant, zombie, coin, mower and
    // the whole seed bank.
    let mut board = Board::new(BackgroundType::Background1Day, GameMode::GamemodeAdventure);
    board.base.level = 9;

    let mut pea = Plant::new(SeedType::SeedPeashooter, 2, 3, 400, 280);
    pea.state = PlantState::Ready;
    pea.plant_health = 300;
    pea.plant_max_health = 300;
    pea.launch_counter = 77;
    pea.shooting_counter = 5;
    let plant_id = board.plants.alloc(pea).expect("room for a plant");

    board
        .add_coin_at(200, 300, CoinType::CoinSun, CoinMotion::CoinMotionFromPlant)
        .expect("the sun exists");

    let mut mower = LawnMower::default();
    mower.row = 1;
    mower.pos_x = 10.0;
    let _ = board.lawn_mowers.alloc(mower);

    board.seed_bank.num_packets = 2;
    board.seed_packets[0].packet_type = SeedType::SeedSunflower;
    board.seed_packets[0].refresh_counter = 42;
    board.seed_packets[0].active = true;

    let bytes = BoardSave::capture_from(&board).to_bytes();
    let save = BoardSave::from_bytes(&bytes).expect("our own file loads");
    assert_eq!(save.plants.header.size, 1, "one live plant slot");
    assert_eq!(save.coins.header.size, 1, "one live coin slot");
    assert_eq!(save.mowers.header.size, 1, "one live mower slot");

    let mut loaded = Board::new(BackgroundType::Background2Night, GameMode::GamemodeAdventure);
    save.apply_to(&mut loaded);

    let plant = loaded.plants.get_at(0).expect("the peashooter came back");
    assert_eq!(plant.seed_type, SeedType::SeedPeashooter);
    assert_eq!(plant.row, 2);
    assert_eq!(plant.plant_col, 3);
    assert_eq!((plant.x, plant.y), (400, 280));
    assert_eq!(plant.state, PlantState::Ready);
    assert_eq!(plant.plant_health, 300);
    assert_eq!(plant.launch_counter, 77);
    assert_eq!(plant.shooting_counter, 5);
    // the slot ids survive too, so a handle held by another entity still works
    assert!(loaded.plants.try_get(plant_id).is_some());
    assert_eq!(loaded.plants.next_key(), board.plants.next_key());

    let coin = loaded.coins.get_at(0).expect("the sun came back");
    assert_eq!(coin.coin_type, CoinType::CoinSun);
    assert_eq!(coin.coin_motion, CoinMotion::CoinMotionFromPlant);
    assert_eq!(coin.pos_x, 200.0);

    let mower = loaded.lawn_mowers.get_at(0).expect("the mower came back");
    assert_eq!(mower.row, 1);
    assert_eq!(mower.pos_x, 10.0);

    assert_eq!(loaded.seed_bank.num_packets, 2);
    assert_eq!(loaded.seed_packets[0].packet_type, SeedType::SeedSunflower);
    assert_eq!(loaded.seed_packets[0].refresh_counter, 42);
    assert!(loaded.seed_packets[0].active);
}

#[test]
fn every_board_field_survives_a_full_file_round_trip() {
    // populate every field with a distinctive non-default value, save through
    // the whole container, load back, and compare the structs
    let mut base = BoardBase::new();
    for (index, id) in BoardFieldId::ALL.iter().enumerate() {
        let seed = index as i32 + 1;
        match id {
            BoardFieldId::Paused => base.paused = true,
            BoardFieldId::GridSquareType => {
                base.grid_square_type[0][0] = GridSquareType::GridsquarePool
            }
            BoardFieldId::GridCelLook => base.grid_cel_look[0][0] = seed,
            BoardFieldId::GridCelOffset => base.grid_cel_offset[0][0][0] = seed,
            BoardFieldId::GridCelFog => base.grid_cel_fog[0][1] = seed,
            BoardFieldId::EnableGravestones => base.enable_gravestones = true,
            BoardFieldId::SpecialGravestoneX => base.special_gravestone_x = seed,
            BoardFieldId::SpecialGravestoneY => base.special_gravestone_y = seed,
            BoardFieldId::FogOffset => base.fog_offset = seed as f32 * 0.5,
            BoardFieldId::FogBlownCountdown => base.fog_blown_countdown = seed,
            BoardFieldId::PlantRow => base.plant_row[0] = PlantRowType::PlantrowPool,
            BoardFieldId::WaveRowGotLawnMowered => base.wave_row_got_lawn_mowered[0] = seed,
            BoardFieldId::BonusLawnMowersRemaining => base.bonus_lawn_mowers_remaining = seed,
            BoardFieldId::IceMinX => base.ice_min_x[0] = seed,
            BoardFieldId::IceTimer => base.ice_timer[0] = seed,
            BoardFieldId::IceParticleId => base.ice_particle_id[0] = seed as u32,
            BoardFieldId::RowPickingArray => {
                base.row_picking_array[0].item = seed;
                base.row_picking_array[0].weight = 0.5;
            }
            BoardFieldId::ZombiesInWave => {
                base.zombies_in_wave[0][0] = pvz_core::enums::ZombieType::ZombieFlag as u32
            }
            BoardFieldId::ZombieAllowed => base.zombie_allowed[0] = true,
            BoardFieldId::SunCountdown => base.sun_countdown = seed,
            BoardFieldId::NumSunsFallen => base.num_suns_fallen = seed,
            BoardFieldId::ShakeCounter => base.shake_counter = seed,
            BoardFieldId::ShakeAmountX => base.shake_amount_x = seed,
            BoardFieldId::ShakeAmountY => base.shake_amount_y = seed,
            BoardFieldId::Background => base.background = BackgroundType::Background6Boss,
            BoardFieldId::Level => base.level = seed,
            BoardFieldId::SodPosition => base.sod_position = seed,
            BoardFieldId::PrevMouseX => base.prev_mouse_x = seed,
            BoardFieldId::PrevMouseY => base.prev_mouse_y = seed,
            BoardFieldId::SunMoney => base.sun_money = seed,
            BoardFieldId::NumWaves => base.num_waves = seed,
            BoardFieldId::MainCounter => base.main_counter = seed as u32,
            BoardFieldId::EffectCounter => base.effect_counter = seed as u32,
            BoardFieldId::DrawCount => base.draw_count = seed as u32,
            BoardFieldId::RiseFromGraveCounter => base.rise_from_grave_counter = seed,
            BoardFieldId::OutOfMoneyCounter => base.out_of_money_counter = seed,
            BoardFieldId::CurrentWave => base.current_wave = seed,
            BoardFieldId::TotalSpawnedWaves => base.total_spawned_waves = seed,
            BoardFieldId::TutorialState => {
                base.tutorial_state = pvz_core::enums::TutorialState::TutorialLevel1Completed
            }
            BoardFieldId::TutorialParticleId => base.tutorial_particle_id = seed as u32,
            BoardFieldId::TutorialTimer => base.tutorial_timer = seed,
            BoardFieldId::LastBungeeWave => base.last_bungee_wave = seed,
            BoardFieldId::ZombieHealthToNextWave => base.zombie_health_to_next_wave = seed,
            BoardFieldId::ZombieHealthWaveStart => base.zombie_health_wave_start = seed,
            BoardFieldId::ZombieCountdown => base.zombie_countdown = seed,
            BoardFieldId::ZombieCountdownStart => base.zombie_countdown_start = seed,
            BoardFieldId::HugeWaveCountdown => base.huge_wave_countdown = seed,
            BoardFieldId::HelpDisplayed => base.help_displayed[0] = true,
            BoardFieldId::HelpIndex => {
                base.help_index = pvz_core::enums::AdviceType::AdviceSurviveFlags
            }
            BoardFieldId::FinalBossKilled => base.final_boss_killed = true,
            BoardFieldId::ShowShovel => base.show_shovel = true,
            BoardFieldId::CoinBankFadeCount => base.coin_bank_fade_count = seed,
            BoardFieldId::DebugTextMode => {
                base.debug_text_mode = pvz_core::enums::DebugTextMode::DebugTextMusic
            }
            BoardFieldId::LevelComplete => base.level_complete = true,
            BoardFieldId::BoardFadeOutCounter => base.board_fade_out_counter = seed,
            BoardFieldId::NextSurvivalStageCounter => base.next_survival_stage_counter = seed,
            BoardFieldId::ScoreNextMowerCounter => base.score_next_mower_counter = seed,
            BoardFieldId::LevelAwardSpawned => base.level_award_spawned = true,
            BoardFieldId::ProgressMeterWidth => base.progress_meter_width = seed,
            BoardFieldId::FlagRaiseCounter => base.flag_raise_counter = seed,
            BoardFieldId::IceTrapCounter => base.ice_trap_counter = seed,
            BoardFieldId::BoardRandSeed => base.board_rand_seed = seed,
            BoardFieldId::PoolSparklyParticleId => base.pool_sparkly_particle_id = seed as u32,
            BoardFieldId::FwooshId => base.fwoosh_id[0][0] = seed as u32,
            BoardFieldId::FwooshCountdown => base.fwoosh_countdown = seed,
            BoardFieldId::TimeStopCounter => base.time_stop_counter = seed,
            BoardFieldId::DroppedFirstCoin => base.dropped_first_coin = true,
            BoardFieldId::FinalWaveSoundCounter => base.final_wave_sound_counter = seed,
            BoardFieldId::CobCannonCursorDelayCounter => {
                base.cob_cannon_cursor_delay_counter = seed
            }
            BoardFieldId::CobCannonMouseX => base.cob_cannon_mouse_x = seed,
            BoardFieldId::CobCannonMouseY => base.cob_cannon_mouse_y = seed,
            BoardFieldId::KilledYeti => base.killed_yeti = true,
            BoardFieldId::MustacheMode => base.mustache_mode = true,
            BoardFieldId::SuperMowerMode => base.super_mower_mode = true,
            BoardFieldId::FutureMode => base.future_mode = true,
            BoardFieldId::PinataMode => base.pinata_mode = true,
            BoardFieldId::DanceMode => base.dance_mode = true,
            BoardFieldId::DaisyMode => base.daisy_mode = true,
            BoardFieldId::SukhbirMode => base.sukhbir_mode = true,
            BoardFieldId::PrevBoardResult => {
                base.prev_board_result = pvz_core::enums::BoardResult::BoardresultLost
            }
            BoardFieldId::TriggeredLawnMowers => base.triggered_lawn_mowers = seed,
            BoardFieldId::PlayTimeActiveLevel => base.play_time_active_level = seed as u32,
            BoardFieldId::PlayTimeInactiveLevel => base.play_time_inactive_level = seed as u32,
            BoardFieldId::MaxSunPlants => base.max_sun_plants = seed,
            BoardFieldId::StartDrawTime => base.start_draw_time = seed as i64 * 1000,
            BoardFieldId::IntervalDrawTime => base.interval_draw_time = seed as i64,
            BoardFieldId::IntervalDrawCountStart => base.interval_draw_count_start = seed as u32,
            BoardFieldId::MinFps => base.min_fps = 30.0,
            BoardFieldId::PreloadTime => base.preload_time = seed,
            BoardFieldId::GameId => base.game_id = seed as i64,
            BoardFieldId::GravesCleared => base.graves_cleared = seed as u32,
            BoardFieldId::PlantsEaten => base.plants_eaten = seed as u32,
            BoardFieldId::PlantsShoveled => base.plants_shoveled = seed as u32,
            BoardFieldId::PeaShooterUsed => base.pea_shooter_used = true,
            BoardFieldId::CatapultPlantsUsed => base.catapult_plants_used = true,
            BoardFieldId::MushroomAndCoffeeBeansOnly => base.mushroom_and_coffee_beans_only = true,
            BoardFieldId::MushroomsUsed => base.mushrooms_used = true,
            BoardFieldId::LevelCoinsCollected => base.level_coins_collected = seed as u32,
            BoardFieldId::GargantuarsKillsByCornCob => {
                base.gargantuars_kills_by_corn_cob = seed as u32
            }
            BoardFieldId::CoinsCollected => base.coins_collected = seed as u32,
            BoardFieldId::DiamondsCollected => base.diamonds_collected = seed as u32,
            BoardFieldId::PottedPlantsCollected => base.potted_plants_collected = seed as u32,
            BoardFieldId::ChocolateCollected => base.chocolate_collected = seed as u32,
        }
    }

    let save = BoardSave::new(base.clone());
    let back = BoardSave::from_bytes(&save.to_bytes()).unwrap();
    assert_eq!(back.base, base);
    // and a second write reproduces the identical file
    assert_eq!(back.to_bytes(), save.to_bytes());
}

#[test]
fn truncated_or_wrong_version_files_are_rejected() {
    let bytes = BoardSave::new(BoardBase::new()).to_bytes();

    // wrong magic
    let mut bad = bytes.clone();
    bad[0] = b'X';
    assert!(BoardSave::from_bytes(&bad).is_err());

    // wrong format version
    let mut bad = bytes.clone();
    bad[12..16].copy_from_slice(&2u32.to_le_bytes());
    assert!(BoardSave::from_bytes(&bad).is_err());

    // truncated payload
    assert!(BoardSave::from_bytes(&bytes[..bytes.len() - 8]).is_err());
}
