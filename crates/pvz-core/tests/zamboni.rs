//! The zamboni (ice car): its speed curve, the ice trail it lays, the plants
//! it flattens and its two deaths.
//!
//! ref: Zombie::UpdateZamboni (Zombie.cpp:4023-4052), CheckForZombieStep
//! (4243-4249), CheckSquish/SquishAllInSquare (6476-6597), ZamboniDeath
//! (6498-6532), TakeBodyDamage (7837-7869), UpdateDeath (9251-9269),
//! Board::UpdateIce (5381-5417), Board::IsIceAt (2679-2686).

use pvz_core::board::{Board, MAX_GRID_SIZE_Y};
use pvz_core::constants::BOARD_ICE_START;
use pvz_core::enums::{
    BackgroundType, DamageFlags, GameMode, ParticleEffect, SeedType, ZombiePhase, ZombieType,
};
use pvz_core::gameplay;
use pvz_core::level_init::{init_level, InitLevelFacts};

fn day_board() -> Board {
    let mut board = Board::new(BackgroundType::Background1Day, GameMode::GamemodeAdventure);
    init_level(
        &mut board,
        &InitLevelFacts {
            mode: GameMode::GamemodeAdventure,
            level: 1,
            first_time_adventure: true,
            adventure_mode: true,
            is_izombie: false,
            is_scary_potter: false,
            is_whack_a_zombie: false,
            packet_upgrades: 0,
            seeds_available: 49,
            can_spawn_yetis: false,
            player_id: 0,
        },
    );
    board
}

fn spawn_zamboni(board: &mut Board, row: i32, pos_x: f32) -> usize {
    let mut zombie =
        gameplay::initialize_zombie(board, ZombieType::ZombieZamboni, row, 1, false);
    zombie.pos_x = pos_x;
    zombie.pos_y = board.pos_y_based_on_row(pos_x, row);
    board.zombies.alloc(zombie).expect("zombie slot").index() as usize
}

#[test]
fn zamboni_speed_curve_and_ice_trail_match_the_cpp() {
    let mut board = day_board();
    board.base.ice_min_x = [BOARD_ICE_START; MAX_GRID_SIZE_Y];
    board.base.ice_timer = [0; MAX_GRID_SIZE_Y];
    let index = spawn_zamboni(&mut board, 2, 600.0);
    let mut z = board.zombies.get_at(index as u32).cloned().unwrap();
    z.pos_x = 600.0;
    z.update_zamboni(&mut board);
    // PvzpAnimateCurveFloat(700, 300, 600, 0.25, 0.05): 0.25 + (0.05 - 0.25) * 0.25
    assert!((z.vel_x - 0.2).abs() < 1e-5, "vel_x = {}", z.vel_x);
    assert_eq!(board.base.ice_min_x[2], 600 + 118);
    assert_eq!(board.base.ice_timer[2], 3000);

    // left of x=400 the curve stops updating the speed
    z.pos_x = 300.0;
    z.vel_x = 0.1;
    z.update_zamboni(&mut board);
    assert_eq!(z.vel_x, 0.1);
    assert_eq!(board.base.ice_min_x[2], 418);

    // flat tyres bleed the speed off 0.0005 per tick
    z.pos_x = 300.0;
    z.vel_x = 0.002;
    z.flat_tires = true;
    z.update_zamboni(&mut board);
    assert!((z.vel_x - 0.0015).abs() < 1e-6, "vel_x = {}", z.vel_x);
    // the ice front still follows the car
    assert_eq!(board.base.ice_min_x[2], 418);
}

#[test]
fn bobsled_bonanza_ice_never_melts() {
    let mut board = day_board();
    board.game_mode = GameMode::GamemodeChallengeBobsledBonanza;
    board.base.ice_min_x = [BOARD_ICE_START; MAX_GRID_SIZE_Y];
    board.base.ice_timer = [0; MAX_GRID_SIZE_Y];
    let index = spawn_zamboni(&mut board, 2, 600.0);
    let mut z = board.zombies.get_at(index as u32).cloned().unwrap();
    z.pos_x = 600.0;
    z.update_zamboni(&mut board);
    assert_eq!(board.base.ice_timer[2], i32::MAX);
}

#[test]
fn zamboni_moves_on_every_tick_not_only_walk_frames() {
    let mut board = day_board();
    let mut z =
        gameplay::initialize_zombie(&mut board, ZombieType::ZombieZamboni, 2, 1, false);
    z.pos_x = 500.0;
    z.vel_x = 0.25;
    z.anim_ticks_per_frame = 12;
    z.anim_counter = 4 * 12; // frame 4, not a walk frame
    let x0 = z.pos_x;
    z.update_zombie_walking();
    assert!((z.pos_x - (x0 - 0.25)).abs() < 1e-5, "pos_x = {}", z.pos_x);
}

#[test]
fn zamboni_flattens_the_plant_it_drives_over() {
    let mut board = day_board();
    let plant_index = gameplay::add_plant(&mut board, 3, 2, SeedType::SeedSunflower, SeedType::SeedNone)
        .expect("plant goes in");
    let plant_x = board.plants.get_at(plant_index as u32).unwrap().x;
    let zombie =
        gameplay::initialize_zombie(&mut board, ZombieType::ZombieZamboni, 2, 1, false);
    let mut zombie = zombie;
    zombie.pos_x = plant_x as f32;
    zombie.pos_y = board.pos_y_based_on_row(zombie.pos_x, 2);
    board.zombie_check_squish_drive_over(&zombie);
    let plant = board.plants.get_at(plant_index as u32).unwrap();
    assert!(plant.squished, "the sunflower is flattened");
    assert_eq!(plant.disappear_countdown, 500);
    assert_eq!(board.base.plants_eaten, 1);
    assert!(board.pending_sounds.contains(&"FOLEY_SQUISH"));
}

#[test]
fn zamboni_does_not_flatten_spikeweed() {
    let mut board = day_board();
    let plant_index =
        gameplay::add_plant(&mut board, 3, 2, SeedType::SeedSpikeweed, SeedType::SeedNone)
            .expect("plant goes in");
    let plant_x = board.plants.get_at(plant_index as u32).unwrap().x;
    let mut zombie =
        gameplay::initialize_zombie(&mut board, ZombieType::ZombieZamboni, 2, 1, false);
    zombie.pos_x = plant_x as f32;
    zombie.pos_y = board.pos_y_based_on_row(zombie.pos_x, 2);
    board.zombie_check_squish_drive_over(&zombie);
    let plant = board.plants.get_at(plant_index as u32).unwrap();
    assert!(!plant.squished, "the spikeweed is skipped");
    assert_eq!(board.base.plants_eaten, 0);
}

#[test]
fn a_squished_plant_stops_acting_and_disappears() {
    let mut board = day_board();
    let plant_index = gameplay::add_plant(&mut board, 3, 2, SeedType::SeedSunflower, SeedType::SeedNone)
        .expect("plant goes in");
    let mut plant = board.plants.get_at(plant_index as u32).cloned().unwrap();
    plant.squish(&mut board);
    assert!(plant.squished);
    assert_eq!(plant.disappear_countdown, 500);
    plant.disappear_countdown = 1;
    plant.update(&mut board);
    assert!(!plant.dead, "still flat while the counter reaches zero");
    plant.update(&mut board);
    assert!(plant.dead, "the flattened plant is gone below zero");
}

#[test]
fn a_spike_hit_pops_the_tyres_and_explodes_after_the_wheelie() {
    let mut board = day_board();
    let index = spawn_zamboni(&mut board, 2, 500.0);
    let spike = 1 << DamageFlags::DamageSpike as u32;
    board.damage_zombie(index, 1800, spike);
    let z = board.zombies.get_at(index as u32).unwrap();
    assert!(z.flat_tires, "the tyres pop");
    assert_eq!(z.zombie_phase, ZombiePhase::PhaseZombieDying);
    assert_eq!(z.phase_counter, 280);
    assert_eq!(z.vel_x, 0.0);
    assert!(board.pending_sounds.contains(&"FOLEY_TIRE_POP"));
    assert!(board
        .pending_particles
        .iter()
        .any(|p| p.effect == ParticleEffect::ParticleZamboniTire));
    assert!(!z.dead, "the wheelie plays before the explosion");

    for _ in 0..280 {
        board.update(true);
    }
    let z = board.zombies.get_at(index as u32).expect("still in its slot");
    assert!(z.dead, "DieWithLoot at the end of the wheelie");
    assert!(board
        .pending_particles
        .iter()
        .any(|p| p.effect == ParticleEffect::ParticleZamboniExplosion
            || p.effect == ParticleEffect::ParticleZamboniExplosion2));
    assert!(board.pending_sounds.contains(&"FOLEY_EXPLOSION"));
}

#[test]
fn a_normal_kill_blows_the_car_up_at_once() {
    let mut board = day_board();
    let index = spawn_zamboni(&mut board, 2, 500.0);
    board.damage_zombie(index, 1800, 0);
    let z = board.zombies.get_at(index as u32).unwrap();
    assert!(z.dead, "DieWithLoot on the spot");
    assert!(!z.flat_tires);
    assert!(board
        .pending_particles
        .iter()
        .any(|p| p.effect == ParticleEffect::ParticleZamboniExplosion));
    assert!(board.pending_sounds.contains(&"FOLEY_EXPLOSION"));
}

#[test]
fn spikeweed_takes_the_zamboni_down() {
    let mut board = day_board();
    let plant_index =
        gameplay::add_plant(&mut board, 3, 2, SeedType::SeedSpikeweed, SeedType::SeedNone)
            .expect("plant goes in");
    let plant_x = board.plants.get_at(plant_index as u32).unwrap().x;
    let zombie_index = spawn_zamboni(&mut board, 2, plant_x as f32);
    let mut plant = board.plants.get_at(plant_index as u32).cloned().unwrap();
    for _ in 0..120 {
        plant.update(&mut board);
        if board
            .zombies
            .get_at(zombie_index as u32)
            .is_some_and(|z| z.flat_tires)
        {
            break;
        }
    }
    let z = board.zombies.get_at(zombie_index as u32).unwrap();
    assert!(z.flat_tires, "the spikes take off the tyres");
    assert_eq!(z.zombie_phase, ZombiePhase::PhaseZombieDying);
    assert!(plant.dead, "the spikeweed is used up by the car");
}

#[test]
fn spikeweed_popped_tyres_explode_after_the_wheelie() {
    let mut board = day_board();
    let plant_index =
        gameplay::add_plant(&mut board, 3, 2, SeedType::SeedSpikeweed, SeedType::SeedNone)
            .expect("plant goes in");
    let plant_x = board.plants.get_at(plant_index as u32).unwrap().x;
    let zombie_index = spawn_zamboni(&mut board, 2, plant_x as f32);
    let mut popped = false;
    for _ in 0..120 {
        board.update(true);
        if board
            .zombies
            .get_at(zombie_index as u32)
            .is_some_and(|z| z.flat_tires)
        {
            popped = true;
            break;
        }
    }
    assert!(popped, "the spikeweed pops the tyres");
    let mut exploded = false;
    for _ in 0..400 {
        board.update(true);
        if board
            .pending_particles
            .iter()
            .any(|p| matches!(
                p.effect,
                ParticleEffect::ParticleZamboniExplosion
                    | ParticleEffect::ParticleZamboniExplosion2
            ))
        {
            exploded = true;
            break;
        }
    }
    assert!(
        exploded,
        "the flat-tyred zamboni still explodes after the wheelie"
    );
}

#[test]
fn ice_blocks_planting_and_melts_on_the_board_clock() {
    let mut board = day_board();
    board.base.ice_timer[2] = 3000;
    board.base.ice_min_x[2] = board.grid_to_pixel_x(5);
    assert!(board.is_ice_at(5, 2));
    assert!(!board.is_ice_at(4, 2));
    assert_eq!(
        board.can_plant_at(5, 2, SeedType::SeedPeashooter),
        pvz_core::enums::PlantingReason::PlantingNotHere
    );
    assert_eq!(
        board.can_plant_at(4, 2, SeedType::SeedPeashooter),
        pvz_core::enums::PlantingReason::PlantingOk
    );

    board.base.ice_timer[2] = 1;
    board.update(true);
    assert_eq!(board.base.ice_timer[2], 0);
    assert_eq!(board.base.ice_min_x[2], BOARD_ICE_START);
}

#[test]
fn a_low_health_zamboni_comes_apart_on_its_own() {
    let mut board = day_board();
    let index = spawn_zamboni(&mut board, 2, 500.0);
    board.zombies.get_at_mut(index as u32).unwrap().body_health = 1;
    let mut died = false;
    for _ in 0..200 {
        board.update(true);
        if board
            .zombies
            .get_at(index as u32)
            .is_some_and(|z| z.dead)
        {
            died = true;
            break;
        }
    }
    assert!(died, "the low-health self-damage tick kills the car");
}
