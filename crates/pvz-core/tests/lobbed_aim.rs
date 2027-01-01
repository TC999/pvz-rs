//! Lobbed plants (cabbage / kernel / melon / winter melon) aim their shot at
//! the target zombie.
//!
//! ref: Plant::Fire (Plant.cpp:4681-4723) -- the C++ computes aRangeX from
//! ZombieTargetLeadX(50) - originX - 30 and aRangeY from the target rect's top
//! minus originY, clamps aRangeX to at least 40, then sets
//! vel_x = aRangeX / 120, vel_z = aRangeY / 120 - 7 and acc_z = 0.115. The
//! port used to fire every lobby at the fixed screen column 700 with vel_z = -7,
//! so the arc landed at the same place regardless of where the zombie stood.

use pvz_core::board::Board;
use pvz_core::enums::{BackgroundType, GameMode, ProjectileMotion, ProjectileType, SeedType};
use pvz_core::plant::Plant;
use pvz_core::plant_table::PlantWeapon;
use pvz_core::zombie::Zombie;

fn lawn() -> Board {
    Board::new(BackgroundType::Background1Day, GameMode::GamemodeAdventure)
}

fn zombie(x: f32, row: i32) -> Zombie {
    Zombie {
        pos_x: x,
        pos_y: (row * 100 + 80) as f32,
        row,
        vel_x: -0.5,
        ..Zombie::default()
    }
}

fn fired_lob(board: &mut Board, seed: SeedType, plant_x: i32, plant_y: i32, target: Option<usize>) -> pvz_core::projectile::Projectile {
    let mut plant = Plant::new(seed, 2, 2, plant_x, plant_y);
    plant.fire(board, 2, PlantWeapon::Primary, target);
    board
        .projectiles
        .iter()
        .map(|(_, p)| p.clone())
        .last()
        .expect("the shot was added to the board")
}

#[test]
fn a_cabbagepult_lobs_at_the_target_zombie() {
    let mut board = lawn();
    let zid = board.zombies.alloc(zombie(640.0, 2)).unwrap();
    let target = zid.index() as usize;
    // cabbage muzzle: (x + 5, y - 12) // ref: 4553-4653
    let (plant_x, plant_y) = (100, 280);
    let origin_x = (plant_x + 5) as f32;
    let origin_y = (plant_y - 12) as f32;
    let shot = fired_lob(&mut board, SeedType::SeedCabbagepult, plant_x, plant_y, Some(target));

    let zombie = board.zombies.get_at(zid.index()).unwrap();
    let expected_range_x = zombie.zombie_target_lead_x(50.0) - origin_x - 30.0;
    let expected_range_y = zombie.rect().y as f32 - origin_y;

    assert_eq!(shot.projectile_type, ProjectileType::ProjectileCabbage);
    assert_eq!(shot.motion_type, ProjectileMotion::MotionLobbed);
    assert_eq!(shot.vel_y, 0.0);
    assert!(
        (shot.vel_x - expected_range_x / 120.0).abs() < 1e-4,
        "vel_x {} expected {}",
        shot.vel_x,
        expected_range_x / 120.0
    );
    assert!(
        (shot.vel_z - (expected_range_y / 120.0 - 7.0)).abs() < 1e-4,
        "vel_z {} expected {}",
        shot.vel_z,
        expected_range_y / 120.0 - 7.0
    );
    assert_eq!(shot.acc_z, 0.115);
}

#[test]
fn a_lob_without_a_target_falls_back_to_the_700_column() {
    // ref: 4708-4712 -- no target: rangeX = 700 - originX, rangeY = 0
    let mut board = lawn();
    let (plant_x, plant_y) = (100, 280);
    let shot = fired_lob(&mut board, SeedType::SeedMelonpult, plant_x, plant_y, None);
    // melon muzzle: (x + 25, y - 46)
    let origin_x = (plant_x + 25) as f32;
    assert_eq!(shot.motion_type, ProjectileMotion::MotionLobbed);
    assert!(
        (shot.vel_x - (700.0 - origin_x) / 120.0).abs() < 1e-4,
        "vel_x {}",
        shot.vel_x
    );
    assert!((shot.vel_z - -7.0).abs() < 1e-4, "vel_z {}", shot.vel_z);
}

#[test]
fn a_lob_range_is_clamped_to_at_least_40_px() {
    // ref: 4713-4716 -- a target behind the muzzle still flies 40 px
    let mut board = lawn();
    let zid = board.zombies.alloc(zombie(60.0, 2)).unwrap();
    let shot = fired_lob(
        &mut board,
        SeedType::SeedKernelpult,
        100,
        280,
        Some(zid.index() as usize),
    );
    // kernel muzzle: (x + 19, y - 37)
    assert!((shot.vel_x - 40.0 / 120.0).abs() < 1e-4, "vel_x {}", shot.vel_x);
}

#[test]
fn a_lobbed_shot_rises_then_falls() {
    // The arc lives in pos_z: vel_y is 0, pos_z starts at vel_z < 0 (up on
    // screen) and acc_z pulls it down until it falls through the ground.
    let mut board = lawn();
    let zid = board.zombies.alloc(zombie(640.0, 2)).unwrap();
    let mut shot = fired_lob(
        &mut board,
        SeedType::SeedCabbagepult,
        100,
        280,
        Some(zid.index() as usize),
    );
    let base_y = shot.pos_y;
    let mut lowest_z = 0.0f32;
    let mut seen_fall = false;
    let mut last_z = shot.pos_z;
    for _ in 0..140 {
        shot.update_motion(&mut board);
        lowest_z = lowest_z.min(shot.pos_z);
        if shot.pos_z > last_z {
            seen_fall = true;
        }
        last_z = shot.pos_z;
    }
    assert!(lowest_z < -50.0, "the shot climbs, lowest z {lowest_z}");
    assert!(seen_fall, "the shot comes back down");
    assert_eq!(shot.pos_y, base_y, "vel_y is zero, so pos_y never moves");
}
