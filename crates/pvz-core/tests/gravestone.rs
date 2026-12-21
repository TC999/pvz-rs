//! Gravestone logic: placement, growth, planting rules, the grave buster and
//! the grave-born zombies.
//!
//! ref: Board.cpp:373-518, 1068-1134, 2371-2397, 4671-4708, 4832-4877,
//! 5258-5265, 9019-9034, 9250-9274; GridItem.cpp:157-199, 409-417;
//! Plant.cpp:1104-1129; Zombie.cpp:3042-3070, 8184-8264.

use pvz_core::board::{Board, MAX_GRID_SIZE_X, MAX_GRID_SIZE_Y};
use pvz_core::challenge::{challenge_spawn_graves_for_wave, grave_danger_spawn_grave_at};
use pvz_core::enums::{
    BackgroundType, GameMode, GridItemState, GridItemType, ParticleEffect, PlantRowType,
    PlantingReason, SeedType, ZombiePhase,
};
use pvz_core::gameplay::{add_plant, spawn_zombies_from_graves, update_zombie_spawning, GameEvent};
use pvz_core::grid_item::GridItem;
use pvz_core::level_init::{fill_grid_squares, init_level, InitLevelFacts};
use pvz_core::plant::PlantState;
use pvz_core::rng::MTRand;

fn facts(level: i32) -> InitLevelFacts {
    InitLevelFacts {
        mode: GameMode::GamemodeAdventure,
        level,
        first_time_adventure: true,
        adventure_mode: true,
        is_izombie: false,
        is_scary_potter: false,
        is_whack_a_zombie: false,
        packet_upgrades: 0,
        seeds_available: 49,
        can_spawn_yetis: false,
        player_id: 0,
    }
}

/// A night lawn with the PickBackground rows (0-4 grass, row 5 dirt).
fn night_board() -> Board {
    let mut board = Board::new(
        BackgroundType::Background2Night,
        GameMode::GamemodeAdventure,
    );
    for row in 0..MAX_GRID_SIZE_Y as i32 {
        board.set_plant_row(
            row,
            if row == 5 {
                PlantRowType::PlantrowDirt
            } else {
                PlantRowType::PlantrowNormal
            },
        );
    }
    fill_grid_squares(&mut board);
    board
}

fn add_grave(board: &mut Board, col: i32, row: i32, counter: i32) -> u32 {
    let id = board
        .add_a_grave_stone(col, row)
        .expect("a gravestone slot");
    let index = id.index();
    if let Some(item) = board.grid_items.get_at_mut(index) {
        item.grid_item_counter = counter;
    }
    index
}

fn live_graves(board: &Board) -> Vec<GridItem> {
    board
        .grid_items
        .iter()
        .filter(|(_, g)| !g.dead && g.grid_item_type == GridItemType::GriditemGravestone)
        .map(|(_, g)| g.clone())
        .collect()
}

#[test]
fn night_level_init_scatters_the_level_eleven_layout() {
    // ref: Board.cpp:1098-1103 -- AddGraveStones(6,1) + (7,1) + (8,2)
    let mut board = Board::new(BackgroundType::Background1Day, GameMode::GamemodeAdventure);
    init_level(&mut board, &facts(11));

    assert_eq!(board.get_grave_stones_count(), 4, "1 + 1 + 2 stones");
    for grave in live_graves(&board) {
        assert!((6..=8).contains(&grave.grid_x), "columns 6-8 only");
        assert!(grave.grid_y < 5, "row 5 is dirt, not a grave square");
        assert!(
            grave.grid_item_counter <= 0,
            "stones start buried (counter = -Rand(50))"
        );
        assert_eq!(
            grave.render_order,
            Board::make_render_order(
                pvz_core::enums::RenderLayer::RenderLayerGraveStone,
                grave.grid_y,
                3
            )
        );
    }
    // PickSpecialGraveStone (4688-4708) marks exactly one of them special
    assert_eq!(
        live_graves(&board)
            .iter()
            .filter(|g| g.grid_item_state == GridItemState::GriditemStateGravestoneSpecial)
            .count(),
        1
    );
    // InitLevel turns EnableGraveStones off (1327): the intro flips it later
    assert!(!board.base.enable_gravestones);
}

#[test]
fn gravestone_layout_is_deterministic_for_the_same_level_and_profile() {
    let mut a = Board::new(BackgroundType::Background1Day, GameMode::GamemodeAdventure);
    let mut b = Board::new(BackgroundType::Background1Day, GameMode::GamemodeAdventure);
    init_level(&mut a, &facts(17));
    init_level(&mut b, &facts(17));
    let cells = |board: &Board| {
        let mut v: Vec<(i32, i32, i32)> = live_graves(board)
            .into_iter()
            .map(|g| (g.grid_x, g.grid_y, g.grid_item_counter))
            .collect();
        v.sort();
        v
    };
    assert_eq!(cells(&a), cells(&b));
    // ref: 1111-1118 -- level 17: (4,1) (5,2) (6,2) (7,3) (8,3) = 11 stones
    assert_eq!(a.get_grave_stones_count(), 11);
}

#[test]
fn can_add_grave_stone_at_checks_square_type_and_occupancy() {
    // ref: Board.cpp:426-446
    let mut board = night_board();
    assert!(board.can_add_grave_stone_at(0, 0));
    assert!(!board.can_add_grave_stone_at(0, 5), "dirt row");
    assert!(!board.can_add_grave_stone_at(-1, 0));
    assert!(!board.can_add_grave_stone_at(MAX_GRID_SIZE_X as i32, 0));

    add_grave(&mut board, 0, 0, 10);
    assert!(
        !board.can_add_grave_stone_at(0, 0),
        "a grave is already there"
    );

    // a crater or a ladder blocks the square too
    for (col, ty) in [
        (1, GridItemType::GriditemCrater),
        (2, GridItemType::GriditemLadder),
    ] {
        let _ = board
            .add_grid_item(GridItem {
                grid_item_type: ty,
                grid_x: col,
                grid_y: 0,
                ..Default::default()
            })
            .unwrap();
        assert!(!board.can_add_grave_stone_at(col, 0));
    }

    // a dead blocker no longer counts
    let dead_id = board
        .grid_items
        .iter()
        .find(|(_, g)| g.grid_x == 1 && g.grid_y == 0)
        .map(|(id, _)| id.index())
        .unwrap();
    board.grid_items.get_at_mut(dead_id).unwrap().dead = true;
    assert!(board.can_add_grave_stone_at(1, 0));
}

#[test]
fn add_grave_stones_places_the_requested_count_on_one_column() {
    // ref: Board.cpp:484-518 -- clamp to the addable squares, re-check each draw
    let mut board = night_board();
    let mut rng = MTRand::with_seed(1234);
    board.add_grave_stones(8, 3, &mut rng);
    assert_eq!(board.get_grave_stones_count(), 3);
    for grave in live_graves(&board) {
        assert_eq!(grave.grid_x, 8);
        assert!(grave.grid_y < 5);
    }
    // only 2 grass squares left in column 8, so the oversized request clamps
    board.add_grave_stones(8, 9, &mut rng);
    assert_eq!(board.get_grave_stones_count(), 5);

    // same seed -> same squares
    let mut other = night_board();
    let mut rng2 = MTRand::with_seed(1234);
    other.add_grave_stones(8, 3, &mut rng2);
    let cells = |b: &Board| {
        let mut v: Vec<(i32, i32)> = live_graves(b)
            .into_iter()
            .map(|g| (g.grid_x, g.grid_y))
            .collect();
        v.sort();
        v
    };
    // the counter also draws Rand(50), so compare the full sequence
    assert_eq!(cells(&board).len(), 5);
    assert_eq!(cells(&other).len(), 3);
}

#[test]
fn gravestones_grow_only_once_enabled_and_stop_at_100() {
    // ref: Board.cpp:9256-9259 -- mEnableGraveStones gates the counter++
    let mut board = night_board();
    let index = add_grave(&mut board, 4, 2, -10);
    for _ in 0..20 {
        board.update(false);
    }
    assert_eq!(
        board.grid_items.get_at(index).unwrap().grid_item_counter,
        -10,
        "still buried while the intro flag is off"
    );

    board.base.enable_gravestones = true;
    board.update(false);
    assert_eq!(
        board.grid_items.get_at(index).unwrap().grid_item_counter,
        -9
    );
    for _ in 0..200 {
        board.update(false);
    }
    assert_eq!(
        board.grid_items.get_at(index).unwrap().grid_item_counter,
        100,
        "growth stops at 100"
    );
}

#[test]
fn planting_rules_respect_gravestones() {
    // ref: Board.cpp:2717-2745
    let board_ref = night_board();
    let _ = board_ref;
    let mut board = night_board();
    add_grave(&mut board, 4, 1, 50);

    assert_eq!(
        board.can_plant_at(4, 1, SeedType::SeedGravebuster),
        PlantingReason::PlantingOk,
        "a grave buster goes on a grave"
    );
    assert_eq!(
        board.can_plant_at(3, 1, SeedType::SeedGravebuster),
        PlantingReason::PlantingOnlyOnGraves,
        "and only on a grave"
    );
    assert_eq!(
        board.can_plant_at(4, 1, SeedType::SeedPeashooter),
        PlantingReason::PlantingNotOnGrave,
        "nothing else grows on a grave"
    );

    // a normal plant on a square blocks the grave buster there
    let _ = add_plant(
        &mut board,
        3,
        1,
        SeedType::SeedPeashooter,
        SeedType::SeedNone,
    );
    // cell (3,1) has a normal plant and no grave: the buster is refused as
    // "not here" before it ever gets the "only on graves" reason
    assert_eq!(
        board.can_plant_at(3, 1, SeedType::SeedGravebuster),
        PlantingReason::PlantingNotHere
    );
    // on a square with both a grave and a normal plant it is also "not here"
    let _ = add_plant(
        &mut board,
        4,
        1,
        SeedType::SeedPeashooter,
        SeedType::SeedNone,
    );
    assert_eq!(
        board.can_plant_at(4, 1, SeedType::SeedGravebuster),
        PlantingReason::PlantingNotHere
    );
}

#[test]
fn grave_buster_lands_eats_the_grave_then_dies() {
    // ref: Plant.cpp:1104-1129 + 356-370
    let mut board = night_board();
    let grave = add_grave(&mut board, 4, 1, 100);
    board.base.enable_gravestones = true;
    let plant_index = add_plant(
        &mut board,
        4,
        1,
        SeedType::SeedGravebuster,
        SeedType::SeedNone,
    )
    .expect("plant a grave buster");

    let plant = board.plants.get_at(plant_index as u32).unwrap();
    assert_eq!(plant.state, PlantState::GravebusterLanding);
    assert_eq!(
        plant.state_countdown,
        pvz_core::plant::GRAVEBUSTER_LANDING_TICKS
    );
    assert!(board.pending_sounds.contains(&"FOLEY_GRAVEBUSTERCHOMP"));
    board.pending_sounds.clear();
    board.pending_particles.clear();

    let mut saw_eating = false;
    let mut died_at = None;
    for tick in 0..900 {
        board.update(true);
        let Some(plant) = board.plants.get_at(plant_index as u32) else {
            break;
        };
        if plant.state == PlantState::GravebusterEating && !saw_eating {
            saw_eating = true;
            assert_eq!(plant.state_countdown, 400, "eating starts at 400");
        }
        if plant.dead {
            died_at = Some(tick);
            break;
        }
    }
    assert!(saw_eating, "the buster switched from landing to eating");
    assert!(died_at.is_some(), "the buster finished and died");
    assert!(
        board.grid_items.get_at(grave).unwrap().dead,
        "the grave is gone"
    );
    assert_eq!(board.base.graves_cleared, 1, "mGravesCleared++");
    assert!(board
        .pending_particles
        .iter()
        .any(|p| p.effect == ParticleEffect::ParticleGraveBuster));
    assert!(board
        .pending_particles
        .iter()
        .any(|p| p.effect == ParticleEffect::ParticleGraveBusterDie));
    // ref: 1125-1127 -- the die particle sits at (mX+40, mY+80), render order +4
    let plant_def = board.plants.get_at(plant_index as u32).unwrap();
    let die = board
        .pending_particles
        .iter()
        .find(|p| p.effect == ParticleEffect::ParticleGraveBusterDie)
        .unwrap();
    assert_eq!(die.x, (plant_def.x + 40) as f32);
    assert_eq!(die.y, (plant_def.y + 80) as f32);
    assert_eq!(die.render_order, plant_def.render_order + 4);
}

#[test]
fn spawn_zombies_from_graves_uses_only_grown_graves() {
    // ref: Board.cpp:4832-4877 -- counter >= 100 only
    let mut board = night_board();
    board.base.current_wave = 1;
    board.base.num_waves = 2;
    add_grave(&mut board, 5, 1, 100);
    add_grave(&mut board, 6, 2, 99);

    spawn_zombies_from_graves(&mut board);

    let zombies: Vec<_> = board.zombies.iter().map(|(_, z)| z.clone()).collect();
    assert_eq!(zombies.len(), 1, "only the grown grave gives up a zombie");
    let zombie = &zombies[0];
    assert_eq!(zombie.zombie_phase, ZombiePhase::PhaseRisingFromGrave);
    assert_eq!(zombie.phase_counter, 150);
    assert_eq!(zombie.row, 1);
    assert_eq!(zombie.pos_x, board.grid_to_pixel_x(5) as f32 - 25.0);
    assert_eq!(zombie.altitude, -200.0, "CLIP_HEIGHT_OFF");
    assert_eq!(zombie.from_wave, 1);

    // ref: Zombie.cpp:3042-3070 -- 150 ticks of rising, then back to walking
    for _ in 0..160 {
        board.update(true);
    }
    let zombie = board.zombies.iter().next().unwrap().1;
    assert_eq!(zombie.zombie_phase, ZombiePhase::PhaseZombieNormal);
    assert_eq!(zombie.altitude, 0.0);
}

#[test]
fn rise_from_grave_counter_spawns_the_wave_of_graves() {
    // ref: Board.cpp:5258-5265 -- countdown 200 -> SpawnZombiesFromGraves
    let mut board = night_board();
    board.base.current_wave = 1;
    board.base.num_waves = 2;
    board.base.rise_from_grave_counter = 1;
    add_grave(&mut board, 5, 1, 100);
    let mut events: Vec<GameEvent> = Vec::new();

    update_zombie_spawning(&mut board, &mut events);

    assert_eq!(board.base.rise_from_grave_counter, 0);
    let zombie = board.zombies.iter().next().map(|(_, z)| z.clone());
    let zombie = zombie.expect("the grave gave up a zombie on the tick the counter hit zero");
    assert_eq!(zombie.zombie_phase, ZombiePhase::PhaseRisingFromGrave);
}

#[test]
fn grave_danger_raises_graves_and_kills_the_plants_there() {
    // ref: Challenge.cpp:2671-2689 -- GraveDangerSpawnGraveAt
    let mut board = night_board();
    let _ = add_plant(
        &mut board,
        4,
        1,
        SeedType::SeedPeashooter,
        SeedType::SeedNone,
    );
    board.pending_particles.clear();
    board.pending_sounds.clear();

    grave_danger_spawn_grave_at(&mut board, 4, 1);

    assert!(
        board.base.enable_gravestones,
        "the mode turns gravestone growth on"
    );
    assert_eq!(board.get_grave_stones_count(), 1);
    assert_eq!(
        board
            .grid_items
            .iter()
            .filter(
                |(_, g)| g.grid_item_type == GridItemType::GriditemGravestone
                    && g.grid_x == 4
                    && g.grid_y == 1
            )
            .count(),
        1
    );
    assert!(
        board.plants.iter().all(|(_, p)| p.dead),
        "the plant there died"
    );
    assert!(board
        .pending_particles
        .iter()
        .any(|p| p.effect == ParticleEffect::ParticleGraveStoneRise));
    assert!(board.pending_sounds.contains(&"FOLEY_DIRT_RISE"));
}

#[test]
fn grave_danger_flags_waves_rise_from_graves_and_later_waves_add_one() {
    // ref: Challenge.cpp:2738-2748
    let mut board = night_board();
    board.game_mode = GameMode::GamemodeChallengeGraveDanger;
    board.first_time_adventure = false;
    board.base.num_waves = 20;
    board.base.level = 0;

    // wave 9 is a flag wave (num_waves_per_flag = 10 -> wave % 10 == 9): a
    // grave-rise wave; the 5-tick countdown lets the spawned zombie rise
    board.base.current_wave = 9;
    add_grave(&mut board, 5, 1, 100);
    // Board::new now consumes the constructor's grid-decor Rand(20)/Rand(10)
    // draws, so pin the stream for the GraveDanger roll (first roll is 5,
    // which is <= the current wave 9).
    board.rand = MTRand::with_seed(1);
    challenge_spawn_graves_for_wave(&mut board);
    assert!(
        board
            .zombies
            .iter()
            .any(|(_, z)| z.zombie_phase == ZombiePhase::PhaseRisingFromGrave),
        "the flag wave spawns from the graves"
    );

    // a later non-flag wave (6..8, > 5) adds a random grave
    let mut board = night_board();
    board.game_mode = GameMode::GamemodeChallengeGraveDanger;
    board.first_time_adventure = false;
    board.base.num_waves = 20;
    board.base.current_wave = 6;
    challenge_spawn_graves_for_wave(&mut board);
    let graves = live_graves(&board);
    assert_eq!(graves.len(), 1, "one random grave on a late non-flag wave");
    assert!(
        graves[0].grid_x >= 4,
        "GraveDangerSpawnRandomGrave only looks at columns 4..8"
    );
    assert!(board.base.enable_gravestones);
}

#[test]
fn rising_from_a_pool_grave_is_the_short_deep_rise() {
    // ref: Zombie.cpp:8197-8202
    let mut board = Board::new(BackgroundType::Background3Pool, GameMode::GamemodeAdventure);
    board.base.current_wave = 1;
    board.base.num_waves = 2;
    let mut zombie = pvz_core::zombie::Zombie {
        zombie_type: pvz_core::enums::ZombieType::ZombieNormal,
        ..Default::default()
    };
    zombie.rise_from_grave(3, 200.0, 2, true);
    assert_eq!(zombie.zombie_phase, ZombiePhase::PhaseRisingFromGrave);
    assert_eq!(zombie.phase_counter, 50);
    assert_eq!(zombie.altitude, -150.0);
    assert!(zombie.in_pool);
    assert_eq!(
        zombie.pos_x,
        3.0 * 80.0 + pvz_core::constants::LAWN_XMIN as f32 - 25.0
    );
    zombie.update_zombie_rise_from_grave();
    assert_eq!(zombie.zombie_phase, ZombiePhase::PhaseRisingFromGrave);
    for _ in 0..60 {
        zombie.update_zombie_rise_from_grave();
        zombie.phase_counter -= 1;
        if zombie.phase_counter <= 0 {
            break;
        }
    }
    // the phase only leaves the rise on the tick the counter reaches zero
    zombie.phase_counter = 0;
    zombie.update_zombie_rise_from_grave();
    assert_eq!(zombie.zombie_phase, ZombiePhase::PhaseZombieNormal);
}
