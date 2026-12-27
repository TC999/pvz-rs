//! Balloon zombie flight and landing (Zombie.cpp:619-634, 1642-1686).

use pvz_core::board::Board;
use pvz_core::enums::{
    BackgroundType, GameMode, LawnMowerState, PlantRowType, ZombieHeight, ZombiePhase, ZombieType,
};
use pvz_core::gameplay::add_zombie_in_row;
use pvz_core::zombie_move::BALLOON_POP_TICKS;

fn board(mode: GameMode) -> Board {
    Board::new(BackgroundType::Background1Day, mode)
}

#[test]
fn a_popped_balloon_zombie_keeps_its_type_and_walks_after_the_pop() {
    // ref: LandFlyer 1642-1659 + UpdateZombieFlyer 1672-1680 -- popping the
    // balloon must not turn the zombie into ZombieNormal; the Zombie_balloon
    // reanimation keeps anim_pop and anim_walk and the body walks on after the
    // one-shot pop.
    let mut board = board(GameMode::GamemodeAdventure);
    let index = add_zombie_in_row(&mut board, ZombieType::ZombieBalloon, 2, 1)
        .expect("balloon") as u32;
    {
        let z = board.zombies.get_at(index).expect("zombie");
        assert_eq!(z.zombie_phase, ZombiePhase::PhaseBalloonFlying);
        assert_eq!(z.altitude, 25.0);
        assert_eq!(z.flying_health, 20);
    }

    // the balloon takes the hit: 20 flying health -> popped
    board.damage_zombie(index as usize, 20, 0);
    {
        let z = board.zombies.get_at(index).expect("zombie");
        assert_eq!(z.zombie_type, ZombieType::ZombieBalloon);
        assert_eq!(z.zombie_phase, ZombiePhase::PhaseBalloonPopping);
        assert_eq!(z.zombie_height, ZombieHeight::HeightFalling);
        assert_eq!(z.phase_counter, BALLOON_POP_TICKS);
    }
    assert!(board.pending_sounds.iter().any(|s| *s == "SOUND_BALLOON_POP"));

    // run the 28-frame anim_pop (24 fps, 117 ticks) plus the fall
    for _ in 0..BALLOON_POP_TICKS {
        board.update(true);
    }
    let z = board.zombies.get_at(index).expect("zombie");
    assert_eq!(z.zombie_type, ZombieType::ZombieBalloon);
    assert_eq!(z.zombie_phase, ZombiePhase::PhaseBalloonWalking);
    assert_eq!(z.zombie_height, ZombieHeight::HeightZombieNormal);
    assert_eq!(z.altitude, 0.0);
    // ref: StartWalkAnim(0) -> PickRandomSpeed: landed walkers use 0.23..0.37
    assert!((0.23..=0.37).contains(&z.vel_x), "vel_x {}", z.vel_x);
}

#[test]
fn a_balloon_popped_over_the_pool_leaves_with_its_loot() {
    // ref: LandFlyer 1651-1654 -- the pool branch calls DieWithLoot
    let mut board = board(GameMode::GamemodeAdventure);
    board.set_plant_row(2, PlantRowType::PlantrowPool);
    let index = add_zombie_in_row(&mut board, ZombieType::ZombieBalloon, 2, 1)
        .expect("balloon") as u32;
    board.damage_zombie(index as usize, 20, 0);
    let z = board.zombies.get_at(index).expect("zombie");
    assert!(z.dead, "LandFlyer's pool branch calls DieWithLoot");
    assert_eq!(z.zombie_type, ZombieType::ZombieBalloon);
}

#[test]
fn a_high_gravity_balloon_sinks_and_pops_at_minus_35() {
    // ref: UpdateZombieFlyer 1663-1670 -- HIGH GRAVITY sinks at 0.1 px/tick
    // until mAltitude < -35, then LandFlyer(0U) pops the balloon
    let mut board = board(GameMode::GamemodeChallengeHighGravity);
    let index = add_zombie_in_row(&mut board, ZombieType::ZombieBalloon, 2, 1)
        .expect("balloon") as u32;
    {
        let z = board.zombies.get_at_mut(index).expect("zombie");
        z.pos_x = 600.0;
        z.altitude = -35.0;
    }
    board.update(true);
    let z = board.zombies.get_at(index).expect("zombie");
    assert_eq!(z.zombie_phase, ZombiePhase::PhaseBalloonPopping);
    assert_eq!(z.zombie_type, ZombieType::ZombieBalloon);
    assert_eq!(z.phase_counter, BALLOON_POP_TICKS);
}

#[test]
fn the_lawn_mower_clears_a_flying_balloon_zombie() {
    // ref: LawnMower.cpp:221-231 -- the mower asks EffectedByDamage(127U),
    // whose bit 1 is DAMAGES_FLYING; a flying balloon is mowable with the
    // 20 px balloon overlap threshold.
    let mut board = board(GameMode::GamemodeAdventure);
    board.base.level = 1;
    board.init_lawn_mowers(false, false);
    let index = add_zombie_in_row(&mut board, ZombieType::ZombieBalloon, 0, 1)
        .expect("balloon") as u32;
    {
        let z = board.zombies.get_at_mut(index).expect("zombie");
        assert_eq!(z.zombie_phase, ZombiePhase::PhaseBalloonFlying);
        // attack rect x = -21..29, zombie rect x = -30 + 36 = 6: 23 px overlap
        z.pos_x = -30.0;
    }
    {
        let mower = board.lawn_mowers.get_at_mut(0).expect("row-0 mower");
        assert_eq!(mower.row, 0);
        assert_eq!(mower.mower_state, LawnMowerState::MowerReady);
        mower.pos_x = -21.0;
    }
    board.update(true);
    let mower = board.lawn_mowers.get_at(0).expect("row-0 mower");
    assert_eq!(
        mower.mower_state,
        LawnMowerState::MowerTriggered,
        "the flying balloon zombie must trigger the mower"
    );
    let cleared = board.zombies.get_at(index).map_or(true, |z| z.dead);
    assert!(cleared, "the mower must clear the flying balloon zombie");
}
