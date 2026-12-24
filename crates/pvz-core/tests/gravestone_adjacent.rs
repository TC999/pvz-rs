//! The adjacent gravestone gaps: board decor RNG, pool/sky spawners, high
//! ground, whack-a-zombie's live clock and the sleeping/coffee-bean pair.

use pvz_core::board::Board;
use pvz_core::enums::{
    BackgroundType, GameMode, GridSquareType, ParticleEffect, PlantingReason, SeedType,
    ZombieHeight, ZombiePhase, ZombieType,
};
use pvz_core::gameplay::{
    add_plant, spawn_zombies_from_graves, spawn_zombies_from_pool, spawn_zombies_from_sky,
    update_zombie_spawning, GameEvent,
};
use pvz_core::plant::PlantState;
use pvz_core::rng::MTRand;

fn add_grave(board: &mut Board, col: i32, row: i32, counter: i32) {
    let id = board
        .add_a_grave_stone(col, row)
        .expect("a gravestone slot");
    if let Some(item) = board.grid_items.get_at_mut(id.index()) {
        item.grid_item_counter = counter;
    }
}

#[test]
fn board_constructor_draws_each_grid_cels_decor() {
    // ref: Board::Board (Board.cpp:96-112) -- special gravestone is -1 and
    // each square draws Rand(20), Rand(10)-5, Rand(10)-5 in x-major order.
    let board = Board::new(BackgroundType::Background1Day, GameMode::GamemodeAdventure);
    assert_eq!(board.base.special_gravestone_x, -1);
    assert_eq!(board.base.special_gravestone_y, -1);
    let mut rng = MTRand::with_seed(0);
    for col in 0..pvz_core::board::MAX_GRID_SIZE_X {
        for row in 0..pvz_core::board::MAX_GRID_SIZE_Y {
            assert_eq!(
                board.base.grid_cel_look[col][row],
                rng.next_bounded(20) as i32
            );
            assert_eq!(
                board.base.grid_cel_offset[col][row][0],
                rng.next_bounded(10) as i32 - 5
            );
            assert_eq!(
                board.base.grid_cel_offset[col][row][1],
                rng.next_bounded(10) as i32 - 5
            );
        }
    }
}

#[test]
fn pool_graves_rise_as_deep_short_risers() {
    // ref: Board::SpawnZombiesFromPool (4710-4763)
    let mut board = Board::new(BackgroundType::Background3Pool, GameMode::GamemodeAdventure);
    board.base.level = 21;
    board.base.current_wave = 3;
    board.base.num_waves = 5;
    spawn_zombies_from_pool(&mut board);
    let zombies: Vec<_> = board.zombies.iter().map(|(_, z)| z.clone()).collect();
    assert_eq!(zombies.len(), 2, "level 21 spawns two pool risers");
    for zombie in &zombies {
        assert_eq!(zombie.zombie_phase, ZombiePhase::PhaseRisingFromGrave);
        assert_eq!(zombie.phase_counter, 50);
        assert_eq!(zombie.altitude, -150.0);
        assert!(zombie.in_pool);
        assert!((2..=3).contains(&zombie.row));
        let col = ((zombie.pos_x + 25.0 - 40.0) / 80.0) as i32;
        assert!((5..=8).contains(&col), "pool grid columns 5..8, got {col}");
    }

    let mut ice = Board::new(BackgroundType::Background3Pool, GameMode::GamemodeAdventure);
    ice.base.ice_trap_counter = 1;
    spawn_zombies_from_pool(&mut ice);
    assert_eq!(
        ice.zombies.iter().count(),
        0,
        "the ice trap freezes the spawner"
    );
}

#[test]
fn sky_graves_drop_bungees_and_carried_zombies() {
    // ref: Board::SpawnZombiesFromSky (4794-4830), BungeeDropZombie
    // (4782-4792) and Zombie::BungeeDropZombie (1148-1163)
    let mut board = Board::new(BackgroundType::Background5Roof, GameMode::GamemodeAdventure);
    board.base.level = 41;
    board.base.current_wave = 4;
    board.base.num_waves = 5;
    spawn_zombies_from_sky(&mut board);
    let bungees: Vec<_> = board
        .zombies
        .iter()
        .map(|(_, z)| z.clone())
        .filter(|z| z.zombie_type == ZombieType::ZombieBungee)
        .collect();
    assert_eq!(bungees.len(), 2, "level 41 drops two bungees");
    let dropped: Vec<_> = board
        .zombies
        .iter()
        .map(|(_, z)| z.clone())
        .filter(|z| z.zombie_height == ZombieHeight::HeightGettingBungeeDropped)
        .collect();
    assert_eq!(dropped.len(), 2);
    for bungee in &bungees {
        assert_eq!(bungee.zombie_phase, ZombiePhase::PhaseBungeeDiving);
        assert!((4..=8).contains(&bungee.target_col));
        assert!((0..=4).contains(&bungee.row));
        assert_eq!(
            bungee.pos_x,
            board.grid_to_pixel_x(bungee.target_col) as f32
        );
        assert_eq!(
            bungee.pos_y,
            board.pos_y_based_on_row(bungee.pos_x + 40.0, bungee.row)
        );
        assert_ne!(bungee.related_zombie_id, 0);
        let carried = dropped
            .iter()
            .find(|z| {
                z.pos_x == bungee.pos_x - 15.0
                    && z.row == bungee.row
                    && z.render_order == bungee.render_order + 1
            })
            .expect("the dropped zombie sits 15 px left on the same row");
        assert_eq!(carried.pos_y, bungee.pos_y);
    }
}

#[test]
fn roof_stage_graves_route_through_the_sky_spawner() {
    let mut board = Board::new(BackgroundType::Background5Roof, GameMode::GamemodeAdventure);
    board.base.level = 41;
    board.base.current_wave = 4;
    board.base.num_waves = 5;
    spawn_zombies_from_graves(&mut board);
    assert!(board
        .zombies
        .iter()
        .any(|(_, z)| z.zombie_type == ZombieType::ZombieBungee));
}

#[test]
fn high_ground_rise_lifts_particles_and_ends_at_the_high_altitude() {
    // ref: Zombie::RiseFromGrave 8244-8262, UpdateZombieRiseFromGrave 3053-3060
    let mut board = Board::new(BackgroundType::Background1Day, GameMode::GamemodeAdventure);
    board.base.current_wave = 1;
    board.base.num_waves = 2;
    board.set_grid_square_type(5, 1, GridSquareType::GridsquareHighGround);
    add_grave(&mut board, 5, 1, 100);
    board.pending_particles.clear();
    spawn_zombies_from_graves(&mut board);
    let zombie = board
        .zombies
        .iter()
        .map(|(_, z)| z.clone())
        .next()
        .expect("a grave-born zombie");
    assert!(zombie.on_high_ground);
    let pos_x = board.grid_to_pixel_x(5) as f32 - 25.0;
    let pos_y = board.pos_y_based_on_row(pos_x + 40.0, 1);
    let rise = board
        .pending_particles
        .iter()
        .find(|p| p.effect == ParticleEffect::ParticleZombieRise)
        .expect("the dirt burst");
    assert_eq!(rise.x, pos_x + 60.0);
    assert_eq!(rise.y, (pos_y - 30.0) + 110.0 - 30.0);
    for _ in 0..160 {
        board.update(true);
    }
    let zombie = board.zombies.iter().map(|(_, z)| z.clone()).next().unwrap();
    assert_eq!(zombie.zombie_phase, ZombiePhase::PhaseZombieNormal);
    assert_eq!(zombie.altitude, 30.0);
}

#[test]
fn zombie_high_ground_state_moves_altitude_and_height() {
    // ref: Zombie::GetPosYBasedOnRow / IsOnHighGround / CheckForHighGround /
    // UpdateZombieHighGround (Zombie.cpp:6962-6982, 7999-8024, 3296-3320)
    let mut board = Board::new(BackgroundType::Background1Day, GameMode::GamemodeAdventure);
    board.set_grid_square_type(5, 1, GridSquareType::GridsquareHighGround);
    let mut zombie =
        pvz_core::gameplay::initialize_zombie(&mut board, ZombieType::ZombieNormal, 1, 0, false);
    zombie.pos_x = 400.0; // (400 + 75 - 40) / 80 == column 5
    zombie.pos_y = board.grid_to_pixel_y(0, 1) as f32;
    let y = zombie.get_pos_y_based_on_row(&board, 1);
    assert_eq!(y, board.pos_y_based_on_row(440.0, 1));
    assert_eq!(zombie.zombie_height, ZombieHeight::HeightUpToHighGround);
    assert!(zombie.on_high_ground);
    assert!(zombie.is_on_high_ground(&board));
    zombie.update_zombie_high_ground();
    assert_eq!(zombie.altitude, 1.0);
    for _ in 0..29 {
        zombie.update_zombie_high_ground();
    }
    assert_eq!(zombie.altitude, 30.0);
    assert_eq!(zombie.zombie_height, ZombieHeight::HeightZombieNormal);
    zombie.pos_x = 100.0; // column 1 is off the high ground
    zombie.check_for_high_ground(&board);
    assert_eq!(zombie.zombie_height, ZombieHeight::HeightDownOffHighGround);
    for _ in 0..30 {
        zombie.update_zombie_high_ground();
    }
    assert_eq!(zombie.altitude, 0.0);
    assert!(!zombie.on_high_ground);
}

#[test]
fn pool_grave_rise_queues_seaweed_and_splash() {
    // ref: Zombie::RiseFromGrave 8197-8242 and Zombie::PoolSplash 6897-6918
    let mut board = Board::new(BackgroundType::Background3Pool, GameMode::GamemodeAdventure);
    board.base.level = 21;
    board.base.current_wave = 2;
    board.base.num_waves = 4;
    board.pending_particles.clear();
    board.pending_sounds.clear();
    spawn_zombies_from_graves(&mut board);
    let zombies: Vec<_> = board.zombies.iter().map(|(_, z)| z.clone()).collect();
    assert_eq!(zombies.len(), 2);
    let seaweed = board
        .pending_particles
        .iter()
        .filter(|p| p.effect == ParticleEffect::ParticleZombieSeaweed)
        .count();
    assert_eq!(seaweed, 6, "three seaweed systems per rising zombie");
    assert!(board
        .pending_particles
        .iter()
        .filter(|p| p.effect == ParticleEffect::ParticleZombieSeaweed)
        .all(|p| p.x == 0.0 && p.y == 0.0 && p.render_order == 0));
    // ref: RiseFromGrave 8211-8239 -- every seaweed system is attached to a
    // body track (head/cone/bucket, outer arm, ducky tube), not left at (0,0)
    let tracks: Vec<_> = board
        .pending_particles
        .iter()
        .filter(|p| p.effect == ParticleEffect::ParticleZombieSeaweed)
        .map(|p| p.track.expect("seaweed rides a body track"))
        .collect();
    assert!(tracks.iter().any(|t| t.track == "Zombie_outerarm_upper"
        && t.offset_x == 5.0
        && t.offset_y == 5.0));
    assert!(tracks.iter().any(|t| t.track == "Zombie_duckytube"
        && t.offset_x == 77.0
        && t.offset_y == 20.0));
    assert!(tracks
        .iter()
        .any(|t| matches!(t.track, "anim_head1" | "anim_cone" | "anim_bucket")));
    assert_eq!(
        board
            .pending_sounds
            .iter()
            .filter(|s| **s == "FOLEY_PLANT_WATER")
            .count(),
        2
    );
    for zombie in &zombies {
        let cpp_pos_y = zombie.pos_y - 30.0;
        assert!(board.pending_particles.iter().any(|p| {
            p.effect == ParticleEffect::ParticlePlantingPool
                && p.x == zombie.pos_x + 23.0 + 37.0
                && p.y == cpp_pos_y + 78.0 + 42.0
                && p.render_order == zombie.render_order + 1
        }));
    }
}

#[test]
fn whack_runtime_ticks_place_graves_and_spawn_rising_zombies() {
    // ref: Challenge::WhackAZombieSpawning (2534-2649) and
    // Board::UpdateZombieSpawning's Challenge::UpdateZombieSpawning gate
    let mut board = Board::new(
        BackgroundType::Background1Day,
        GameMode::GamemodeChallengeWhackAZombie,
    );
    board.first_time_adventure = false;
    board.base.level = 0;
    board.base.current_wave = 1;
    board.base.num_waves = 4;
    board.base.zombie_countdown = 101;
    board.challenge.challenge_state_counter = 5;
    add_grave(&mut board, 5, 1, 100);
    let mut events: Vec<GameEvent> = Vec::new();
    update_zombie_spawning(&mut board, &mut events);
    assert_eq!(board.base.zombie_countdown, 100);
    assert_eq!(
        board.get_grave_stones_count(),
        5,
        "topped up to five graves"
    );

    board.base.zombie_countdown = 1000;
    board.challenge.challenge_state_counter = 1;
    update_zombie_spawning(&mut board, &mut events);
    let spawned: Vec<_> = board.zombies.iter().map(|(_, z)| z.clone()).collect();
    assert!(
        !spawned.is_empty(),
        "state counter zero spawns from the graves"
    );
    for zombie in &spawned {
        assert_eq!(zombie.zombie_phase, ZombiePhase::PhaseRisingFromGrave);
        assert_eq!(zombie.phase_counter, 50);
        assert!(zombie.vel_x >= 0.5 && zombie.vel_x <= 3.0);
        assert!(board
            .get_grave_stone_at(((zombie.pos_x + 25.0 - 40.0) / 80.0) as i32, zombie.row)
            .is_some());
    }
    assert!((100..=200).contains(&board.challenge.challenge_state_counter));
}

#[test]
fn whack_siren_plays_before_the_last_wave() {
    // ref: Board::NextWaveComing (5214-5233) -- the whack branch tests
    // mCurrentWave == mNumWaves - 1 instead of IsFlagWave.
    let mut board = Board::new(
        BackgroundType::Background1Day,
        GameMode::GamemodeChallengeWhackAZombie,
    );
    board.base.current_wave = 2;
    board.base.num_waves = 4;
    board.base.zombie_countdown = 6;
    board.challenge.challenge_state_counter = 500;
    let mut events = Vec::new();
    update_zombie_spawning(&mut board, &mut events);
    assert!(events.is_empty());
    board.base.current_wave = 3;
    board.base.zombie_countdown = 6;
    update_zombie_spawning(&mut board, &mut events);
    // ref: Board.cpp:5216-5222 -- the last wave also raises the FINAL WAVE
    // banner; whack-a-zombie is not one of the excluded modes
    assert_eq!(
        events,
        vec![GameEvent::FinalWaveBanner, GameEvent::FlagWave]
    );
}

#[test]
fn sleeping_shroom_takes_coffee_but_not_an_awake_plant() {
    // ref: Board::CanPlantAt (2727-2741), PlantInitialize (186-187)
    let mut day = Board::new(BackgroundType::Background1Day, GameMode::GamemodeAdventure);
    let puff = add_plant(&mut day, 3, 2, SeedType::SeedPuffshroom, SeedType::SeedNone).unwrap();
    assert!(day.plants.get_at(puff as u32).unwrap().is_asleep);
    assert_eq!(
        day.can_plant_at(3, 2, SeedType::SeedInstantCoffee),
        PlantingReason::PlantingOk
    );
    let sunflower = add_plant(&mut day, 4, 2, SeedType::SeedSunflower, SeedType::SeedNone).unwrap();
    assert!(!day.plants.get_at(sunflower as u32).unwrap().is_asleep);
    assert_eq!(
        day.can_plant_at(4, 2, SeedType::SeedInstantCoffee),
        PlantingReason::PlantingNeedsSleeping
    );
    assert_eq!(
        day.can_plant_at(5, 2, SeedType::SeedInstantCoffee),
        PlantingReason::PlantingNeedsSleeping
    );
    let mut night = Board::new(
        BackgroundType::Background2Night,
        GameMode::GamemodeAdventure,
    );
    let puff = add_plant(
        &mut night,
        3,
        2,
        SeedType::SeedPuffshroom,
        SeedType::SeedNone,
    )
    .unwrap();
    assert!(!night.plants.get_at(puff as u32).unwrap().is_asleep);
    assert_eq!(
        night.can_plant_at(3, 2, SeedType::SeedInstantCoffee),
        PlantingReason::PlantingNeedsSleeping
    );
}

#[test]
fn coffee_bean_wakes_the_shroom_and_crumbles_away() {
    // ref: Plant::UpdateAbilities 2528-2542, DoSpecial 4387-4400,
    // UpdateCoffeeBean 1634-1644
    let mut board = Board::new(BackgroundType::Background1Day, GameMode::GamemodeAdventure);
    let puff = add_plant(
        &mut board,
        3,
        2,
        SeedType::SeedPuffshroom,
        SeedType::SeedNone,
    )
    .unwrap();
    let coffee = add_plant(
        &mut board,
        3,
        2,
        SeedType::SeedInstantCoffee,
        SeedType::SeedNone,
    )
    .unwrap();
    for _ in 0..100 {
        board.update(true);
    }
    let shroom = board.plants.get_at(puff as u32).unwrap();
    assert_eq!(shroom.wake_up_counter, 100);
    assert!(shroom.is_asleep);
    assert_eq!(
        board.plants.get_at(coffee as u32).unwrap().state,
        PlantState::DoingSpecial
    );
    assert!(board.pending_sounds.contains(&"FOLEY_COFFEE"));
    for _ in 0..40 {
        board.update(true);
    }
    let shroom = board.plants.get_at(puff as u32).unwrap();
    assert_eq!(shroom.wake_up_counter, 60);
    assert!(shroom.is_asleep);
    assert!(board.pending_sounds.contains(&"FOLEY_WAKEUP"));
    for _ in 0..70 {
        board.update(true);
    }
    let shroom = board.plants.get_at(puff as u32).unwrap();
    assert_eq!(shroom.wake_up_counter, 0);
    assert!(!shroom.is_asleep, "the coffee bean woke the shroom");
    assert!(board
        .plants
        .iter()
        .all(|(_, p)| p.seed_type != SeedType::SeedInstantCoffee));
}
