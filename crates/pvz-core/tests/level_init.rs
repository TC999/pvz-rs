//! The adventure level: background, lawn, seed bank and wave plan.
//!
//! Every assertion cites the C++ line range it pins. The wave-plan tests use
//! the same deterministic MTRand the board owns, so a change to the pick
//! order shows up here before it shows up in a replay.

use pvz_core::board::{Board, MAX_GRID_SIZE_Y};
use pvz_core::enums::{
    BackgroundType, GameMode, GridSquareType, PlantRowType, SeedType, ZombieType,
};
use pvz_core::level_init::{
    can_zombie_spawn_on_level, init_level, init_zombie_waves, introduced_zombie_type, is_flag_wave,
    num_waves_per_flag, pick_background, row_can_have_zombie_type, InitLevelFacts, WaveFacts,
    ZOMBIE_ALLOWED_LEVELS, ZOMBIE_WAVES,
};

fn facts(mode: GameMode, level: i32, first_time: bool) -> InitLevelFacts {
    InitLevelFacts {
        mode,
        level,
        first_time_adventure: first_time,
        // these fixtures all play a real adventure board
        adventure_mode: mode == GameMode::GamemodeAdventure,
        is_izombie: false,
        is_scary_potter: false,
        is_whack_a_zombie: false,
        packet_upgrades: 0,
        seeds_available: 49,
        can_spawn_yetis: false,
        player_id: 0,
    }
}

fn wave_facts(mode: GameMode, level: i32, first_time: bool) -> WaveFacts {
    WaveFacts {
        mode,
        level,
        first_time_adventure: first_time,
        finished_adventure: !first_time,
        is_mini_boss: mode == GameMode::GamemodeAdventure && matches!(level, 10 | 20 | 30),
        is_whack_a_zombie: mode == GameMode::GamemodeChallengeWhackAZombie
            || (mode == GameMode::GamemodeAdventure && level == 15),
        is_bungee_blitz: mode == GameMode::GamemodeChallengeBungeeBlitz
            || (mode == GameMode::GamemodeAdventure && level == 45),
        is_little_trouble: mode == GameMode::GamemodeChallengeLittleTrouble
            || (mode == GameMode::GamemodeAdventure && level == 25),
        is_wallnut_bowling: mode == GameMode::GamemodeChallengeWallnutBowling
            || mode == GameMode::GamemodeChallengeWallnutBowling2
            || (mode == GameMode::GamemodeAdventure && level == 5),
        is_stormy_night: mode == GameMode::GamemodeChallengeStormyNight
            || (mode == GameMode::GamemodeAdventure && level == 40),
        is_shovel: mode == GameMode::GamemodeChallengeShovel,
        can_spawn_yetis: false,
        saw_yeti: false,
        survival_stage: 0,
    }
}

#[test]
fn the_wave_table_matches_the_cpp() {
    // ref: gZombieWaves (Challenge.h:259-265)
    assert_eq!(ZOMBIE_WAVES.len(), 50);
    assert_eq!(ZOMBIE_WAVES[0], 4, "level 1");
    assert_eq!(ZOMBIE_WAVES[4], 8, "level 5");
    assert_eq!(ZOMBIE_WAVES[9], 20, "level 10");
    assert_eq!(ZOMBIE_WAVES[49], 30, "level 50");
}

#[test]
fn the_allowed_level_table_matches_the_cpp() {
    // ref: gZombieAllowedLevels (Challenge.h:267-485)
    assert_eq!(ZOMBIE_ALLOWED_LEVELS.len(), 33);
    // ZOMBIE_NORMAL is allowed everywhere
    assert!(ZOMBIE_ALLOWED_LEVELS[0].iter().all(|v| *v));
    // ZOMBIE_TRAFFIC_CONE debuts on level 3 and skips level 11
    assert!(!ZOMBIE_ALLOWED_LEVELS[2][0]);
    assert!(!ZOMBIE_ALLOWED_LEVELS[2][1]);
    assert!(ZOMBIE_ALLOWED_LEVELS[2][2]);
    assert!(!ZOMBIE_ALLOWED_LEVELS[2][10], "level 11");
    // ZOMBIE_BOSS never appears as a wave pick
    assert!(ZOMBIE_ALLOWED_LEVELS[25].iter().all(|v| !*v));
}

#[test]
fn the_background_follows_the_adventure_areas() {
    // ref: PickBackground (847-880)
    assert_eq!(
        pick_background(GameMode::GamemodeAdventure, 1, false),
        BackgroundType::Background1Day
    );
    assert_eq!(
        pick_background(GameMode::GamemodeAdventure, 11, false),
        BackgroundType::Background2Night
    );
    assert_eq!(
        pick_background(GameMode::GamemodeAdventure, 21, false),
        BackgroundType::Background3Pool
    );
    assert_eq!(
        pick_background(GameMode::GamemodeAdventure, 35, true),
        BackgroundType::Background2Night,
        "scary potter runs at night"
    );
    assert_eq!(
        pick_background(GameMode::GamemodeAdventure, 41, false),
        BackgroundType::Background5Roof
    );
    assert_eq!(
        pick_background(GameMode::GamemodeAdventure, 50, false),
        BackgroundType::Background6Boss
    );
}

#[test]
fn level_one_starts_with_most_rows_unsodded() {
    // ref: 996-1010 -- level 1 leaves rows 0/1/3/4 dirt
    let mut board = Board::new(BackgroundType::Background1Day, GameMode::GamemodeAdventure);
    init_level(&mut board, &facts(GameMode::GamemodeAdventure, 1, true));
    assert_eq!(board.plant_row(0), PlantRowType::PlantrowDirt);
    assert_eq!(board.plant_row(1), PlantRowType::PlantrowDirt);
    assert_eq!(board.plant_row(2), PlantRowType::PlantrowNormal);
    assert_eq!(board.plant_row(3), PlantRowType::PlantrowDirt);
    assert_eq!(board.plant_row(4), PlantRowType::PlantrowDirt);
    // ref: 1049-1066 -- the dirt rows are not plantable
    assert_eq!(
        board.base.grid_square_type[0][0],
        GridSquareType::GridsquareDirt
    );
    assert_eq!(
        board.base.grid_square_type[0][2],
        GridSquareType::GridsquareGrass
    );
}

#[test]
fn a_later_level_uses_the_whole_lawn() {
    let mut board = Board::new(BackgroundType::Background1Day, GameMode::GamemodeAdventure);
    init_level(&mut board, &facts(GameMode::GamemodeAdventure, 6, true));
    for row in 0..5 {
        assert_eq!(
            board.plant_row(row),
            PlantRowType::PlantrowNormal,
            "row {row}"
        );
    }
    assert_eq!(
        board.plant_row(5),
        PlantRowType::PlantrowDirt,
        "the bottom row stays dirt"
    );
}

#[test]
fn the_first_level_opens_with_150_sun() {
    // ref: 1352-1359
    let mut board = Board::new(BackgroundType::Background1Day, GameMode::GamemodeAdventure);
    init_level(&mut board, &facts(GameMode::GamemodeAdventure, 1, true));
    assert_eq!(board.base.sun_money, 150);
}

#[test]
fn a_replayed_level_opens_with_50_sun() {
    // ref: 1356-1359 -- every level past the first starts at 50
    let mut board = Board::new(BackgroundType::Background1Day, GameMode::GamemodeAdventure);
    init_level(&mut board, &facts(GameMode::GamemodeAdventure, 2, true));
    assert_eq!(board.base.sun_money, 50);
}

#[test]
fn the_wave_count_comes_from_the_table() {
    // ref: PickZombieWaves (582)
    let mut board = Board::new(BackgroundType::Background1Day, GameMode::GamemodeAdventure);
    board.base.level = 1;
    init_zombie_waves(
        &mut board,
        &wave_facts(GameMode::GamemodeAdventure, 1, true),
    );
    assert_eq!(board.base.num_waves, 4);

    let mut board = Board::new(BackgroundType::Background1Day, GameMode::GamemodeAdventure);
    board.base.level = 10;
    init_zombie_waves(
        &mut board,
        &wave_facts(GameMode::GamemodeAdventure, 10, true),
    );
    assert_eq!(board.base.num_waves, 20);
}

#[test]
fn a_replay_of_a_finished_adventure_gets_more_waves() {
    // ref: 583-586 -- a non-mini-boss replay lifts the count to 20 or +10
    let mut board = Board::new(BackgroundType::Background1Day, GameMode::GamemodeAdventure);
    board.base.level = 1;
    init_zombie_waves(
        &mut board,
        &wave_facts(GameMode::GamemodeAdventure, 1, false),
    );
    assert_eq!(board.base.num_waves, 20, "4 -> 20 because it was under 10");

    let mut board = Board::new(BackgroundType::Background1Day, GameMode::GamemodeAdventure);
    board.base.level = 7;
    init_zombie_waves(
        &mut board,
        &wave_facts(GameMode::GamemodeAdventure, 7, false),
    );
    assert_eq!(board.base.num_waves, 30, "20 -> 30");
}

#[test]
fn the_first_level_has_no_flag_wave() {
    // ref: IsFlagWave (527-528) -- level 1 of a first run never flags
    assert!(!is_flag_wave(true, 1, 4, 3));
    // ref: 530-531 -- otherwise every 10th wave (or the last of a short run)
    assert!(is_flag_wave(true, 2, 6, 5));
    assert!(is_flag_wave(false, 20, 20, 9));
    assert!(!is_flag_wave(false, 20, 20, 8));
}

#[test]
fn a_short_first_run_flags_its_last_wave() {
    // ref: GetNumWavesPerFlag (520-523)
    assert_eq!(num_waves_per_flag(true, 4), 4);
    assert!(is_flag_wave(true, 2, 4, 3));
    assert_eq!(num_waves_per_flag(false, 4), 10);
}

#[test]
fn the_wave_plan_only_uses_allowed_zombies() {
    // ref: 611-767 -- every slot the picker writes must be a type the level allows
    let mut board = Board::new(BackgroundType::Background1Day, GameMode::GamemodeAdventure);
    board.base.level = 3;
    init_zombie_waves(
        &mut board,
        &wave_facts(GameMode::GamemodeAdventure, 3, true),
    );
    for wave in 0..board.base.num_waves {
        for (index, raw) in board.base.zombies_in_wave[wave as usize].iter().enumerate() {
            let raw = *raw;
            if raw == u32::MAX {
                break;
            }
            let zombie = ZombieType::try_from(raw as i32).expect("a real zombie type");
            // ref: 651-664 -- the flag zombie is placed directly by the flag
            // wave, never through the allowed-set picker (its pick weight is 0)
            if zombie == ZombieType::ZombieFlag {
                continue;
            }
            assert!(
                can_zombie_spawn_on_level(zombie, 3, false),
                "wave {wave} slot {index} picked {zombie:?}"
            );
        }
    }
}

#[test]
fn the_first_level_only_has_plain_zombies() {
    // ref: gZombieAllowedLevels -- level 1 only allows ZOMBIE_NORMAL
    let mut board = Board::new(BackgroundType::Background1Day, GameMode::GamemodeAdventure);
    board.base.level = 1;
    init_zombie_waves(
        &mut board,
        &wave_facts(GameMode::GamemodeAdventure, 1, true),
    );
    for wave in 0..board.base.num_waves {
        for raw in board.base.zombies_in_wave[wave as usize].iter() {
            if *raw == u32::MAX {
                break;
            }
            assert_eq!(
                ZombieType::try_from(*raw as i32).unwrap(),
                ZombieType::ZombieNormal
            );
        }
    }
}

#[test]
fn every_wave_of_a_normal_level_has_at_least_one_zombie() {
    // ref: 633-649 -- the wave budget starts at wave/3 + 1, so no wave is empty
    let mut board = Board::new(BackgroundType::Background1Day, GameMode::GamemodeAdventure);
    board.base.level = 8;
    init_zombie_waves(
        &mut board,
        &wave_facts(GameMode::GamemodeAdventure, 8, true),
    );
    for wave in 0..board.base.num_waves {
        assert_ne!(
            board.base.zombies_in_wave[wave as usize][0],
            u32::MAX,
            "wave {wave} is empty"
        );
    }
}

#[test]
fn the_debut_zombie_shows_up_on_its_level() {
    // ref: GetIntroducedZombieType (2353-2369)
    assert_eq!(introduced_zombie_type(1, false), None);
    assert_eq!(
        introduced_zombie_type(3, false),
        Some(ZombieType::ZombieTrafficCone)
    );
    assert_eq!(
        introduced_zombie_type(8, false),
        Some(ZombieType::ZombiePail)
    );
}

#[test]
fn the_first_wave_countdown_matches_the_cpp() {
    // ref: InitZombieWaves (1200-1211)
    let mut board = Board::new(BackgroundType::Background1Day, GameMode::GamemodeAdventure);
    board.base.level = 3;
    init_zombie_waves(
        &mut board,
        &wave_facts(GameMode::GamemodeAdventure, 3, true),
    );
    assert_eq!(board.base.zombie_countdown, 1800);
    assert_eq!(board.base.zombie_countdown_start, 1800);
    assert_eq!(board.base.current_wave, 0);
    assert_eq!(board.base.zombie_health_to_next_wave, -1);
}

#[test]
fn level_two_waits_twice_as_long() {
    // ref: 1200-1203 -- the second level of a first run doubles the wait
    let mut board = Board::new(BackgroundType::Background1Day, GameMode::GamemodeAdventure);
    board.base.level = 2;
    init_zombie_waves(
        &mut board,
        &wave_facts(GameMode::GamemodeAdventure, 2, true),
    );
    // ZOMBIE_COUNTDOWN (2500) doubled
    assert_eq!(board.base.zombie_countdown, 5000);
}

#[test]
fn the_seed_bank_starts_with_the_levels_packet_count() {
    // ref: 1376-1385 -- GetNumSeedsInBank decides the bank width
    let mut board = Board::new(BackgroundType::Background1Day, GameMode::GamemodeAdventure);
    init_level(&mut board, &facts(GameMode::GamemodeAdventure, 8, true));
    // level 8, nothing bought: 6 packets
    assert_eq!(board.seed_bank.num_packets, 6);
    assert_eq!(board.seed_bank.width, 446);
    // ref: GetSeedPacketPositionX (8705-8714)
    assert_eq!(board.seed_packets[0].x, 85);
    assert_eq!(board.seed_packets[1].x, 85 + 59);
}

#[test]
fn a_conveyor_level_gets_ten_packets() {
    // ref: GetNumSeedsInBank (8562-8622) -- level 5 is a conveyor level
    let mut board = Board::new(BackgroundType::Background1Day, GameMode::GamemodeAdventure);
    init_level(&mut board, &facts(GameMode::GamemodeAdventure, 5, true));
    assert!(board.has_conveyor_belt_seed_bank());
    assert_eq!(board.seed_bank.num_packets, 10);
    assert_eq!(board.seed_bank.width, 446 + 153);
}

#[test]
fn a_chooser_level_leaves_the_packets_empty() {
    // ref: 1506-1514 -- the bank only fills itself when there is no chooser
    let mut board = Board::new(BackgroundType::Background1Day, GameMode::GamemodeAdventure);
    init_level(&mut board, &facts(GameMode::GamemodeAdventure, 8, true));
    for packet in board
        .seed_packets
        .iter()
        .take(board.seed_bank.num_packets as usize)
    {
        assert_eq!(packet.packet_type, SeedType::SeedNone);
    }
}

#[test]
fn the_row_picker_never_returns_a_dirt_row() {
    // ref: RowCanHaveZombies (5808-5814)
    let mut board = Board::new(BackgroundType::Background1Day, GameMode::GamemodeAdventure);
    init_level(&mut board, &facts(GameMode::GamemodeAdventure, 6, true));
    board.base.current_wave = 6;
    for _ in 0..20 {
        let row =
            pvz_core::level_init::pick_row_for_new_zombie(&mut board, ZombieType::ZombieNormal);
        assert_ne!(board.plant_row(row), PlantRowType::PlantrowDirt);
        assert!(row_can_have_zombie_type(
            &board,
            row,
            ZombieType::ZombieNormal
        ));
    }
}

#[test]
fn a_pool_board_keeps_land_zombies_out_of_the_water() {
    // ref: RowCanHaveZombieType (2502-2525) + ZombieTypeCanGoInPool
    // (Zombie.cpp:8277-8291). A normal zombie *can* enter the pool (it gets the
    // ducky tube on the pool row), so past the wave-5 gate the pool row
    // accepts it; a Gargantuar cannot swim and is kept out entirely.
    let mut board = Board::new(BackgroundType::Background3Pool, GameMode::GamemodeAdventure);
    init_level(&mut board, &facts(GameMode::GamemodeAdventure, 22, true));
    board.base.current_wave = 6;
    assert_eq!(board.plant_row(2), PlantRowType::PlantrowPool);
    assert!(row_can_have_zombie_type(
        &board,
        2,
        ZombieType::ZombieNormal
    ));
    assert!(!row_can_have_zombie_type(
        &board,
        2,
        ZombieType::ZombieGargantuar
    ));
    assert!(row_can_have_zombie_type(
        &board,
        2,
        ZombieType::ZombieSnorkel
    ));
    assert!(!row_can_have_zombie_type(
        &board,
        0,
        ZombieType::ZombieSnorkel
    ));
}

#[test]
fn the_grid_has_six_rows() {
    let mut board = Board::new(BackgroundType::Background1Day, GameMode::GamemodeAdventure);
    init_level(&mut board, &facts(GameMode::GamemodeAdventure, 3, true));
    assert_eq!(MAX_GRID_SIZE_Y, 6);
}
