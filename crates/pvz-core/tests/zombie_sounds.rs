//! The zombie foley batch: spawn appearance sounds, the damage-event foleys,
//! the polevaulter's jump cues and the groan timer.
//!
//! ref: Zombie.cpp PlayZombieAppearSound (7444-7458), TakeShieldDamage
//! (7600-7615), DropShield (7579-7583), DropHead/DropArm (3692 / 3901),
//! LandFlyer (1642-1659), PlayDeathAnim (8979-8987), UpdatePlaying
//! (4580-4608) and UpdateZombiePolevaulter (1755-1777).

use pvz_core::board::Board;
use pvz_core::enums::{BackgroundType, GameMode, ZombiePhase, ZombieType};
use pvz_core::gameplay;

fn fresh_board() -> Board {
    Board::new(BackgroundType::Background1Day, GameMode::GamemodeAdventure)
}

fn board_with(zombie_type: ZombieType, variant: bool) -> (Board, usize) {
    let mut board = fresh_board();
    let zombie = gameplay::initialize_zombie(&mut board, zombie_type, 0, 0, variant);
    let index = board.zombies.alloc(zombie).expect("zombie").index() as usize;
    (board, index)
}

#[test]
fn the_balloon_and_zamboni_play_their_appear_foley_on_the_board() {
    let mut board = fresh_board();
    board.pending_sounds.clear();
    gameplay::add_zombie_in_row(&mut board, ZombieType::ZombieBalloon, 0, 0).expect("balloon");
    assert!(board.pending_sounds.contains(&"FOLEY_BALLOONINFLATE"));
    board.pending_sounds.clear();
    gameplay::add_zombie_in_row(&mut board, ZombieType::ZombieZamboni, 0, 0).expect("zamboni");
    assert!(board.pending_sounds.contains(&"FOLEY_ZAMBONI"));
    // cut-scene props stay silent
    board.pending_sounds.clear();
    gameplay::add_zombie_in_row(
        &mut board,
        ZombieType::ZombieBalloon,
        0,
        pvz_core::level_end::ZOMBIE_WAVE_CUTSCENE,
    )
    .expect("prop");
    assert!(!board.pending_sounds.contains(&"FOLEY_BALLOONINFLATE"));
}

#[test]
fn a_door_shield_hit_plays_the_shield_foley() {
    let (mut board, index) = board_with(ZombieType::ZombieDoor, false);
    board.pending_sounds.clear();
    board.damage_zombie(index, 10, 0);
    assert!(board.pending_sounds.contains(&"FOLEY_SHIELD_HIT"));
}

#[test]
fn a_newspaper_tear_plays_the_rip_foley() {
    let (mut board, index) = board_with(ZombieType::ZombieNewspaper, false);
    board.pending_sounds.clear();
    board.damage_zombie(index, 200, 0);
    assert!(board.pending_sounds.contains(&"FOLEY_NEWSPAPER_RIP"));
}

#[test]
fn dropping_an_arm_or_head_plays_the_limb_foley() {
    let (mut board, index) = board_with(ZombieType::ZombieNormal, false);
    // 270 -> 170 crosses the 2/3 arm threshold
    board.pending_sounds.clear();
    board.damage_zombie(index, 100, 0);
    assert!(board.pending_sounds.contains(&"FOLEY_LIMBS_POP"), "arm drop");
    // 170 -> 70 crosses the 1/3 head threshold
    board.pending_sounds.clear();
    board.damage_zombie(index, 100, 0);
    assert!(board.pending_sounds.contains(&"FOLEY_LIMBS_POP"), "head drop");
}

#[test]
fn a_balloon_pop_plays_the_pop_sample() {
    let (mut board, index) = board_with(ZombieType::ZombieBalloon, false);
    board.pending_sounds.clear();
    board.damage_zombie(index, 20, 0);
    assert!(board.pending_sounds.contains(&"SOUND_BALLOON_POP"));
}

#[test]
fn a_gargantuar_death_plays_the_gargantudeath_foley() {
    let (mut board, index) = board_with(ZombieType::ZombieGargantuar, false);
    board.pending_sounds.clear();
    board.damage_zombie(index, 5000, 0);
    assert!(board.pending_sounds.contains(&"FOLEY_GARGANTUDEATH"));
    assert_eq!(
        board.zombies.get_at(index as u32).unwrap().zombie_phase,
        ZombiePhase::PhaseZombieDying
    );
}

#[test]
fn the_groan_timer_plays_the_voice_for_each_variant() {
    // a single zombie makes Rand(1) always zero, so the first zeroed counter fires
    let (mut board, index) = board_with(ZombieType::ZombieNormal, false);
    board.zombies.get_at_mut(index as u32).unwrap().groan_counter = 1;
    board.pending_sounds.clear();
    board.update(true);
    assert!(board.pending_sounds.contains(&"FOLEY_GROAN"));
    let counter = board.zombies.get_at(index as u32).unwrap().groan_counter;
    assert!((500..=1499).contains(&counter), "groan reset {counter}");

    // the variant voice is FOLEY_BRAINS
    let (mut board, index) = board_with(ZombieType::ZombieNormal, true);
    board.zombies.get_at_mut(index as u32).unwrap().groan_counter = 1;
    board.pending_sounds.clear();
    board.update(true);
    assert!(board.pending_sounds.contains(&"FOLEY_BRAINS"));

    // the gargantuar has its own low groan
    let (mut board, index) = board_with(ZombieType::ZombieGargantuar, false);
    board.zombies.get_at_mut(index as u32).unwrap().groan_counter = 1;
    board.pending_sounds.clear();
    board.update(true);
    assert!(board.pending_sounds.contains(&"FOLEY_LOW_GROAN"));
}

#[test]
fn a_headless_zombie_does_not_groan_and_keeps_its_countdown() {
    let (mut board, index) = board_with(ZombieType::ZombieNormal, false);
    {
        let z = board.zombies.get_at_mut(index as u32).unwrap();
        z.has_head = false;
        z.groan_counter = 1;
    }
    board.pending_sounds.clear();
    board.update(true);
    assert!(!board.pending_sounds.contains(&"FOLEY_GROAN"));
    assert!(!board.pending_sounds.contains(&"FOLEY_BRAINS"));
    assert_eq!(board.zombies.get_at(index as u32).unwrap().groan_counter, 0);
}
#[test]
fn a_mowered_dolphin_rider_puffs_with_the_limb_foley() {
    use pvz_core::lawn_mower::MowerBoard;
    let (mut board, index) = board_with(ZombieType::ZombieDolphinRider, false);
    board.pending_sounds.clear();
    board.mow_zombie_died(index, false);
    assert!(board.pending_sounds.contains(&"FOLEY_LIMBS_POP"));
}

#[test]
fn a_mowered_newspaper_zombie_tears_the_paper_and_pops_the_limb() {
    use pvz_core::lawn_mower::MowerBoard;
    let (mut board, index) = board_with(ZombieType::ZombieNewspaper, false);
    board.pending_sounds.clear();
    board.mow_zombie_died(index, false);
    assert!(board.pending_sounds.contains(&"FOLEY_NEWSPAPER_RIP"));
    assert!(board.pending_sounds.contains(&"FOLEY_LIMBS_POP"));
}

#[test]
fn an_already_dead_zombie_plays_no_mow_foley() {
    use pvz_core::lawn_mower::MowerBoard;
    let (mut board, index) = board_with(ZombieType::ZombieNormal, false);
    board.zombies.get_at_mut(index as u32).unwrap().dead = true;
    board.pending_sounds.clear();
    board.mow_zombie_died(index, false);
    assert!(board.pending_sounds.is_empty());
}
#[test]
fn a_mowered_zamboni_and_catapult_blow_up_with_the_explosion_foley() {
    use pvz_core::lawn_mower::MowerBoard;
    for zombie_type in [ZombieType::ZombieZamboni, ZombieType::ZombieCatapult] {
        let (mut board, index) = board_with(zombie_type, false);
        board.pending_sounds.clear();
        board.mow_zombie_died(index, false);
        assert!(
            board.pending_sounds.contains(&"FOLEY_EXPLOSION"),
            "{zombie_type:?}"
        );
        assert!(board
            .zombies
            .get_at(index as u32)
            .is_some_and(|z| z.dead));
    }
}