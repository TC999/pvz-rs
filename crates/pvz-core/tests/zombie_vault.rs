//! The pole vaulter's vault: the C++ jumps over the first plant in
//! vaulting range instead of eating it (Zombie.cpp:1707-1795).

use pvz_core::board::Board;
use pvz_core::enums::{BackgroundType, GameMode, SeedType, ZombiePhase, ZombieType};
use pvz_core::gameplay;
use pvz_core::rect::Rect;

fn board_with_plant(row: i32, seed: SeedType) -> (Board, f32) {
    let mut board = Board::new(BackgroundType::Background1Day, GameMode::GamemodeAdventure);
    board.base.level = 6;
    board.first_time_adventure = false;
    let index = gameplay::add_plant(&mut board, 3, row, seed, SeedType::SeedNone)
        .expect("the plant goes in");
    let plant_x = board
        .plants
        .get_at(index as u32)
        .map(|plant| plant.x as f32)
        .expect("the plant is there");
    (board, plant_x)
}

fn spawn_polevaulter(board: &mut Board, row: i32, pos_x: f32) {
    let mut zombie =
        gameplay::initialize_zombie(board, ZombieType::ZombiePolevaulter, row, 1, false);
    zombie.pos_x = pos_x;
    zombie.pos_y = board.pos_y_based_on_row(pos_x, row);
    zombie.zombie_phase = ZombiePhase::PhasePolevaulterPreVault;
    zombie.has_object = true;
    zombie.zombie_attack_rect = Rect::new(-29, 0, 70, 115);
    let _ = board.zombies.alloc(zombie);
}

#[test]
fn the_pole_vaulter_jumps_over_a_wall_nut() {
    let (mut board, plant_x) = board_with_plant(2, SeedType::SeedWallnut);
    // stand just right of the plant, inside the vaulting rect
    spawn_polevaulter(&mut board, 2, plant_x + 60.0);

    // the plant survives and the zombie ends up on its left
    for _ in 0..400 {
        board.update(true);
        let zombie = board.zombies.iter().next().map(|(_, z)| z.clone()).unwrap();
        if zombie.zombie_phase == ZombiePhase::PhasePolevaulterPostVault {
            break;
        }
    }
    let zombie = board.zombies.iter().next().map(|(_, z)| z.clone()).unwrap();
    assert_eq!(
        zombie.zombie_phase,
        ZombiePhase::PhasePolevaulterPostVault,
        "the vault ends in the post-vault walk"
    );
    assert!(
        zombie.pos_x < plant_x,
        "the zombie lands past the plant (x={} plant={})",
        zombie.pos_x,
        plant_x
    );
    assert!(!zombie.has_object, "the pole is left behind");
    assert_eq!(
        board.plants.iter().next().map(|(_, p)| p.plant_health),
        Some(4000),
        "the wall-nut is vaulted, not eaten"
    );
}

#[test]
fn a_tall_nut_stops_the_vault() {
    let (mut board, plant_x) = board_with_plant(2, SeedType::SeedTallnut);
    spawn_polevaulter(&mut board, 2, plant_x + 60.0);
    for _ in 0..400 {
        board.update(true);
        let zombie = board.zombies.iter().next().map(|(_, z)| z.clone()).unwrap();
        if zombie.zombie_phase == ZombiePhase::PhasePolevaulterPostVault {
            break;
        }
    }
    let zombie = board.zombies.iter().next().map(|(_, z)| z.clone()).unwrap();
    assert_eq!(zombie.zombie_phase, ZombiePhase::PhasePolevaulterPostVault);
    assert!(
        zombie.pos_x >= plant_x - 1.0,
        "the tall-nut stops the zombie at its own column (x={} plant={})",
        zombie.pos_x,
        plant_x
    );
    assert_eq!(
        board.plants.iter().next().map(|(_, p)| p.plant_health),
        Some(8000),
        "the tall-nut is not eaten during the bonk"
    );
}
fn collect_vault_sounds(seed: SeedType) -> Vec<&'static str> {
    let (mut board, plant_x) = board_with_plant(2, seed);
    spawn_polevaulter(&mut board, 2, plant_x + 60.0);
    let mut sounds = Vec::new();
    for _ in 0..400 {
        board.pending_sounds.clear();
        board.update(true);
        sounds.extend(board.pending_sounds.iter().copied());
        let zombie = board.zombies.iter().next().map(|(_, z)| z.clone()).unwrap();
        if zombie.zombie_phase == ZombiePhase::PhasePolevaulterPostVault {
            break;
        }
    }
    sounds
}

#[test]
fn the_vault_plays_grassstep_and_polevault_foley() {
    // ref: UpdateZombiePolevaulter (Zombie.cpp:1770-1777) -- the 0.2 and 0.4
    // anim timed events fire FOLEY_GRASSSTEP and FOLEY_POLEVAULT
    let sounds = collect_vault_sounds(SeedType::SeedWallnut);
    assert!(sounds.contains(&"FOLEY_GRASSSTEP"), "{sounds:?}");
    assert!(sounds.contains(&"FOLEY_POLEVAULT"), "{sounds:?}");
    assert!(!sounds.contains(&"FOLEY_BONK"), "{sounds:?}");
}

#[test]
fn a_tall_nut_bonk_plays_the_bonk_foley() {
    // ref: 1753-1761 -- the tall-nut stops the vault with FOLEY_BONK
    let sounds = collect_vault_sounds(SeedType::SeedTallnut);
    assert!(sounds.contains(&"FOLEY_BONK"), "{sounds:?}");
}
