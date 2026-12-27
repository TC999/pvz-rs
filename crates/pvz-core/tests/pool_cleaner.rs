//! The pool cleaner: purchase-driven mower type, the pool height state machine,
//! the vacuum kill and the bonus-mower replacement.
//!
//! ref: LawnMower.cpp:30-85 (initialize), 87-141 (UpdatePool), 143-176
//! (MowZombie), 178-273 (Update), 369-380 (Die), 382-404 (StartMower).

use pvz_core::board::Board;
use pvz_core::enums::{
    BackgroundType, GameMode, LawnMowerState, LawnMowerType, MowerHeight, ParticleEffect,
    PlantRowType, ZombieType,
};
use pvz_core::gameplay::add_zombie_in_row;
use pvz_core::lawn_mower::PoolCleanerAnim;
use pvz_core::level_init::{init_level, InitLevelFacts};

fn pool_board(level: i32) -> Board {
    let mut board = Board::new(BackgroundType::Background3Pool, GameMode::GamemodeAdventure);
    init_level(
        &mut board,
        &InitLevelFacts {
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
        },
    );
    board
}

/// The first row whose plant row type is pool, with the mower slot index.
fn pool_row(board: &Board) -> (i32, usize) {
    for row in 0..pvz_core::board::MAX_GRID_SIZE_Y as i32 {
        if board.plant_row(row) == PlantRowType::PlantrowPool {
            for (id, mower) in board.lawn_mowers.iter() {
                if mower.row == row {
                    return (row, id.index() as usize);
                }
            }
        }
    }
    panic!("no pool row with a mower");
}

#[test]
fn buying_the_pool_cleaner_switches_the_pool_rows_to_cleaners() {
    // ref: LawnMower.cpp:52-55 -- the pool row type is chosen by the purchase
    let mut board = pool_board(21);
    board.init_lawn_mowers(false, true);
    let mut saw_pool = false;
    let mut saw_lawn = false;
    for (_, mower) in board.lawn_mowers.iter() {
        match board.plant_row(mower.row) {
            PlantRowType::PlantrowPool => {
                assert_eq!(mower.mower_type, LawnMowerType::LawnmowerPool);
                saw_pool = true;
            }
            PlantRowType::PlantrowDirt => {}
            _ => {
                assert_eq!(mower.mower_type, LawnMowerType::LawnmowerLawn);
                saw_lawn = true;
            }
        }
    }
    assert!(saw_pool, "3-1 has pool rows");
    assert!(saw_lawn, "and grass rows");

    // without the purchase the pool row keeps the plain mower and dies in water
    let mut board = pool_board(21);
    board.init_lawn_mowers(false, false);
    for (_, mower) in board.lawn_mowers.iter() {
        assert_eq!(mower.mower_type, LawnMowerType::LawnmowerLawn);
    }
}

#[test]
fn the_pool_cleaner_vacuums_a_zombie_and_records_the_trigger() {
    let mut board = pool_board(21);
    board.init_lawn_mowers(false, true);
    board.base.current_wave = 3;
    let (row, slot) = pool_row(&board);
    {
        let mower = board.lawn_mowers.get_at_mut(slot as u32).expect("mower");
        assert_eq!(mower.mower_type, LawnMowerType::LawnmowerPool);
        mower.pos_x = -21.0;
        mower.mower_state = LawnMowerState::MowerReady;
        mower.visible = true;
    }
    let zombie = add_zombie_in_row(&mut board, ZombieType::ZombieNormal, row, 1).expect("zombie");
    {
        let z = board.zombies.get_at_mut(zombie as u32).expect("zombie");
        z.pos_x = -40.0;
    }
    board.update(true);

    let mower = board.lawn_mowers.get_at(slot as u32).expect("mower");
    assert_eq!(mower.mower_state, LawnMowerState::MowerTriggered);
    // ref: StartMower (401-402) -- the row remembers the wave that fired it
    assert_eq!(board.base.wave_row_got_lawn_mowered[row as usize], 3);
    assert_eq!(board.base.triggered_lawn_mowers, 1);
    // ref: LawnMower.cpp:390-393, 155-157
    assert!(board.pending_sounds.contains(&"FOLEY_POOL_CLEANER"));
    assert!(board.pending_sounds.contains(&"FOLEY_SHOOP"));
    // ref: 169 -- DieWithLoot removes the body and drops its loot
    let dead = board.zombies.get_at(zombie as u32).is_none_or(|z| z.dead);
    assert!(dead, "the pool cleaner kills with DieWithLoot");
}

#[test]
fn the_pool_cleaner_splashes_into_and_out_of_the_water() {
    let mut board = pool_board(21);
    board.init_lawn_mowers(false, true);
    let (row, slot) = pool_row(&board);
    let render_order = board
        .lawn_mowers
        .get_at(slot as u32)
        .expect("mower")
        .render_order;
    {
        let mower = board.lawn_mowers.get_at_mut(slot as u32).expect("mower");
        mower.pos_x = 24.0;
        mower.mower_state = LawnMowerState::MowerTriggered;
        mower.visible = true;
        mower.mower_height = MowerHeight::MowerHeightLand;
    }
    let splashes_before = board.splash_reanims.len();
    board.update(true);
    // pos_x moves to 26.5 -> in the pool range -> UpdatePool enters the water
    {
        let mower = board.lawn_mowers.get_at(slot as u32).expect("mower");
        assert_eq!(mower.mower_height, MowerHeight::MowerHeightDownToPool);
    }
    assert_eq!(board.splash_reanims.len(), splashes_before + 1);
    let splash = board.splash_reanims.last().expect("splash");
    assert_eq!(splash.render_order, render_order + 1);
    assert!(board
        .pending_particles
        .iter()
        .any(|p| p.effect == ParticleEffect::ParticlePlantingPool));
    assert!(board.pending_sounds.contains(&"FOLEY_ZOMBIESPLASH"));

    // descend to -28 over 14 ticks -> submerged, anim_water
    for _ in 0..14 {
        board.update(true);
    }
    let mower = board.lawn_mowers.get_at(slot as u32).expect("mower");
    assert_eq!(mower.mower_height, MowerHeight::MowerHeightInPool);
    assert_eq!(mower.pool_anim, PoolCleanerAnim::Water);
    assert!(!mower.dead);
    let _ = row;
}

#[test]
fn a_bonus_mower_replaces_a_dead_pool_cleaner() {
    // ref: LawnMower::Die (373-379)
    let mut board = pool_board(21);
    board.init_lawn_mowers(false, true);
    board.base.bonus_lawn_mowers_remaining = 1;
    let (row, slot) = pool_row(&board);
    {
        let mower = board.lawn_mowers.get_at_mut(slot as u32).expect("mower");
        mower.pos_x = 799.0;
        mower.mower_state = LawnMowerState::MowerTriggered;
        mower.visible = true;
    }
    board.update(true);
    assert_eq!(board.base.bonus_lawn_mowers_remaining, 0);
    let replacement = board
        .lawn_mowers
        .iter()
        .find(|(_, m)| m.row == row && m.mower_state == LawnMowerState::MowerRollingIn)
        .map(|(_, m)| m);
    let replacement = replacement.expect("a bonus mower rolls in");
    assert_eq!(replacement.mower_type, LawnMowerType::LawnmowerPool);
    assert!(replacement.visible);
    assert!((replacement.pos_x - (-160.0)).abs() < 1e-5);
}

#[test]
fn a_pool_cleaner_leaving_the_pool_range_plays_the_land_splash() {
    let mut board = pool_board(21);
    board.init_lawn_mowers(false, true);
    let (_, slot) = pool_row(&board);
    {
        let mower = board.lawn_mowers.get_at_mut(slot as u32).expect("mower");
        mower.pos_x = 658.0;
        mower.mower_state = LawnMowerState::MowerTriggered;
        mower.mower_height = MowerHeight::MowerHeightInPool;
        mower.visible = true;
    }
    board.pending_sounds.clear();
    board.update(true);
    // pos_x = 660.5 -> out of the pool range -> ExitingWater
    let mower = board.lawn_mowers.get_at(slot as u32).expect("mower");
    assert_eq!(mower.mower_height, MowerHeight::MowerHeightUpToLand);
    assert_eq!(mower.pool_anim, PoolCleanerAnim::Land);
    assert!(board.pending_sounds.contains(&"FOLEY_PLANT_WATER"));
}
