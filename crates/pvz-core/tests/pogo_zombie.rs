//! The pogo zombie's bounce: `UpdateZombiePogo` (Zombie.cpp:1430-1520),
//! `PogoBreak` (1397-1423), the `Zombie::Update` hook (4359-4366) and the
//! `DropHead` snap (3561-3565).
//!
//! The behaviour pinned here follows the C++ byte for byte: the bounce
//! height curve, the phase pick at phase counter 0, the tall-nut bonk at
//! phase counter 70 of the forward bounce, and the stick snapping on head
//! loss.

use pvz_core::board::Board;
use pvz_core::enums::{
    BackgroundType, DamageFlags, GameMode, ParticleEffect, SeedType, ZombieHeight, ZombiePhase,
    ZombieType,
};
use pvz_core::gameplay::{initialize_zombie, update_zombie_pogo, POGO_BOUNCE_TIME};
use pvz_core::lawn_mower::MowerBoard;
use pvz_core::plant::{Plant, PlantState};
use pvz_core::rect::Rect;
use pvz_core::zombie::{Zombie, ZombieDamageEvent, ZombieDamageFlags};

fn board() -> Board {
    Board::new(BackgroundType::Background1Day, GameMode::GamemodeAdventure)
}

fn plant(seed: SeedType, row: i32, col: i32, x: i32, y: i32) -> Plant {
    let mut plant = Plant::new(seed, row, col, x, y);
    plant.state = PlantState::Ready;
    plant
}

/// A pogo zombie initialized through the real spawn path and parked where the
/// test needs it. `initialize_zombie` leaves the phase counter random, so the
/// tests that drive one tick clear it unless they check the stagger itself.
fn pogo() -> Zombie {
    let mut b = board();
    let mut zombie = initialize_zombie(&mut b, ZombieType::ZombiePogo, 0, 1, false);
    zombie.pos_x = 390.0;
    zombie.pos_y = 80.0;
    zombie.phase_counter = 0;
    zombie
}

#[test]
fn initialized_pogo_staggers_the_first_bounce_and_sets_the_type_fields() {
    let mut b = board();
    let mut seen = [false; 81];
    for _ in 0..200 {
        let zombie = initialize_zombie(&mut b, ZombieType::ZombiePogo, 0, 1, true);
        assert_eq!(zombie.zombie_phase, ZombiePhase::PhasePogoBouncing);
        assert!(zombie.has_object, "the pogo stick is in hand");
        assert_eq!(zombie.body_health, 500);
        assert_eq!(zombie.zombie_attack_rect, Rect::new(10, 0, 30, 115));
        assert!(!zombie.variant, "ZombieInitialize clears mVariant for pogo");
        assert!(
            (1..=POGO_BOUNCE_TIME).contains(&zombie.phase_counter),
            "phase counter is Rand(80) + 1, got {}",
            zombie.phase_counter
        );
        seen[zombie.phase_counter as usize] = true;
    }
    // the counter is a random draw, not a constant
    assert!(seen.iter().skip(1).filter(|seen| **seen).count() > 1);
}

#[test]
fn bouncing_pogo_walks_on_every_tick_not_only_on_walk_frames() {
    let mut zombie = pogo();
    zombie.zombie_phase = ZombiePhase::PhasePogoBouncing;
    zombie.vel_x = 0.45;
    zombie.anim_ticks_per_frame = 12;
    // This tick lands on frame 5 (not one of the walk frames 0-2 / 6-8).
    zombie.anim_counter = 60;
    zombie.frame = 0;
    let start = zombie.pos_x;
    zombie.update_zombie_walking();
    assert!(
        (start - zombie.pos_x - 0.45).abs() < 1e-4,
        "IsBouncingPogo() skips the _ground walk-frame gate (Zombie.cpp:4113-4121)"
    );
}

#[test]
fn bounce_height_follows_the_phase_curve() {
    let mut b = board();
    let mut zombie = pogo();
    // PHASE_POGO_HIGH_BOUNCE_3 -> aHeight = 50 + 20 * 2 = 90
    zombie.zombie_phase = ZombiePhase::PhasePogoHighBounce3;
    zombie.phase_counter = 40;
    update_zombie_pogo(&mut b, &mut zombie);
    let expected = pvz_core::curve::animate_curve_f32(
        80,
        0,
        40,
        9.0,
        99.0,
        pvz_core::enums::PvzpCurves::CurveBounceSlowMiddle,
    );
    assert!((zombie.altitude - expected).abs() < 1e-4);
    assert_eq!(
        zombie.frame,
        ((3.0 - zombie.altitude / 3.0) as i32).clamp(0, 3)
    );

    // PHASE_POGO_FORWARD_BOUNCE_7 is the 170 px jump
    zombie.zombie_phase = ZombiePhase::PhasePogoForwardBounce7;
    zombie.phase_counter = 40;
    update_zombie_pogo(&mut b, &mut zombie);
    let expected = pvz_core::curve::animate_curve_f32(
        80,
        0,
        40,
        9.0,
        179.0,
        pvz_core::enums::PvzpCurves::CurveBounceSlowMiddle,
    );
    assert!((zombie.altitude - expected).abs() < 1e-4);
}

#[test]
fn pogo_plays_its_spring_sample_at_phase_counter_five() {
    let mut b = board();
    let mut zombie = pogo();
    zombie.zombie_phase = ZombiePhase::PhasePogoBouncing;
    zombie.phase_counter = 5;
    update_zombie_pogo(&mut b, &mut zombie);
    assert_eq!(b.pending_sounds, vec!["FOLEY_POGO_ZOMBIE"]);
    // the sample only fires at 5, not on the ticks around it
    b.pending_sounds.clear();
    zombie.phase_counter = 4;
    update_zombie_pogo(&mut b, &mut zombie);
    assert!(b.pending_sounds.is_empty());
}

#[test]
fn high_ground_is_folded_into_the_bounce_altitude() {
    let mut b = board();
    let mut zombie = pogo();
    zombie.zombie_phase = ZombiePhase::PhasePogoBouncing;
    zombie.phase_counter = 40;
    zombie.zombie_height = ZombieHeight::HeightUpToHighGround;
    update_zombie_pogo(&mut b, &mut zombie);
    let base = pvz_core::curve::animate_curve_f32(
        80,
        0,
        40,
        9.0,
        49.0,
        pvz_core::enums::PvzpCurves::CurveBounceSlowMiddle,
    );
    assert!((zombie.altitude - (base + 30.0)).abs() < 1e-4);
    assert_eq!(zombie.zombie_height, ZombieHeight::HeightZombieNormal);

    // already on the high ground: the bounce is lifted every tick
    zombie.on_high_ground = true;
    zombie.zombie_height = ZombieHeight::HeightZombieNormal;
    update_zombie_pogo(&mut b, &mut zombie);
    assert!((zombie.altitude - (base + 30.0)).abs() < 1e-4);

    // the way down clears the flag without lifting
    zombie.on_high_ground = true;
    zombie.zombie_height = ZombieHeight::HeightDownOffHighGround;
    update_zombie_pogo(&mut b, &mut zombie);
    assert!(!zombie.on_high_ground);
    assert_eq!(zombie.zombie_height, ZombieHeight::HeightZombieNormal);
    assert!((zombie.altitude - base).abs() < 1e-4);
}

#[test]
fn pogo_with_nothing_in_reach_bounces_in_place_and_repicks_speed() {
    let mut b = board();
    let mut zombie = pogo();
    zombie.zombie_phase = ZombiePhase::PhasePogoBouncing;
    zombie.phase_counter = 0;
    zombie.vel_x = 0.05;
    update_zombie_pogo(&mut b, &mut zombie);
    assert_eq!(zombie.zombie_phase, ZombiePhase::PhasePogoBouncing);
    assert_eq!(zombie.phase_counter, POGO_BOUNCE_TIME);
    assert_eq!(zombie.vel_x, 0.45, "PickRandomSpeed for a pogo is 0.45");
}

#[test]
fn pogo_rises_into_the_high_bounce_over_a_plant() {
    let mut b = board();
    let _ = b.plants.alloc(plant(SeedType::SeedWallnut, 0, 4, 360, 80));
    let mut zombie = pogo();
    zombie.zombie_phase = ZombiePhase::PhasePogoBouncing;
    zombie.phase_counter = 0;
    update_zombie_pogo(&mut b, &mut zombie);
    assert_eq!(zombie.zombie_phase, ZombiePhase::PhasePogoHighBounce1);
    assert_eq!(zombie.vel_x, 0.0, "the high bounce stays in place");
    assert_eq!(zombie.phase_counter, POGO_BOUNCE_TIME);
}

#[test]
fn high_bounce_over_a_plant_turns_into_the_forward_bounce() {
    let mut b = board();
    let _ = b.plants.alloc(plant(SeedType::SeedWallnut, 0, 4, 360, 80));
    let mut zombie = pogo();
    zombie.zombie_phase = ZombiePhase::PhasePogoHighBounce1;
    zombie.phase_counter = 0;
    update_zombie_pogo(&mut b, &mut zombie);
    assert_eq!(zombie.zombie_phase, ZombiePhase::PhasePogoForwardBounce2);
    // ref: 1511 -- (mX - aPlant->mX + 60) / POGO_BOUNCE_TIME with mX truncated
    let expected = ((zombie.pos_x as i32 - 360 + 60) as f32) / POGO_BOUNCE_TIME as f32;
    assert!((zombie.vel_x - expected).abs() < 1e-6);
    assert!(zombie.vel_x > 0.0, "the jump carries the zombie forward");
    assert_eq!(zombie.phase_counter, POGO_BOUNCE_TIME);
}

#[test]
fn forward_bounce_into_a_tall_nut_snaps_the_stick_with_a_bonk() {
    let mut b = board();
    let _ = b.plants.alloc(plant(SeedType::SeedTallnut, 0, 4, 360, 80));
    let mut zombie = pogo();
    zombie.zombie_phase = ZombiePhase::PhasePogoForwardBounce2;
    zombie.phase_counter = 70;
    zombie.vel_x = 0.2;
    update_zombie_pogo(&mut b, &mut zombie);
    assert_eq!(zombie.zombie_phase, ZombiePhase::PhaseZombieNormal);
    assert_eq!(zombie.zombie_height, ZombieHeight::HeightFalling);
    assert!(!zombie.has_object, "the stick snapped");
    assert_eq!(zombie.zombie_rect, Rect::new(36, 17, 42, 115));
    assert_eq!(zombie.zombie_attack_rect, Rect::new(20, 17, 50, 115));
    assert_eq!(zombie.shield_health, 0);
    assert_eq!(zombie.vel_x, 0.45, "PogoBreak -> StartWalkAnim -> PickRandomSpeed");
    assert!(b.pending_sounds.contains(&"FOLEY_BONK"));
    let particle = b
        .pending_particles
        .iter()
        .find(|particle| particle.effect == ParticleEffect::ParticleTallNutBlock)
        .expect("the tall-nut block particle");
    assert_eq!((particle.x, particle.y), (420.0, 60.0));
    assert_eq!(particle.render_order, zombie.render_order + 1);
    // PogoBreak(0) also drops the snapped stick beside the tall-nut block
    let stick = b
        .pending_particles
        .iter()
        .find(|particle| particle.effect == ParticleEffect::ParticleZombiePogo)
        .expect("the snapped-stick particle");
    assert_eq!(
        (stick.x, stick.y),
        (
            zombie.pos_x + 8.0,
            zombie.pos_y - 46.0 + 95.0
        )
    );
    assert_eq!(stick.render_order, zombie.render_order + 1);
    assert_eq!(stick.scale_override, zombie.scale_zombie);
}

#[test]
fn forward_bounce_into_a_wall_nut_is_not_a_bonk() {
    let mut b = board();
    let _ = b.plants.alloc(plant(SeedType::SeedWallnut, 0, 4, 360, 80));
    let mut zombie = pogo();
    zombie.zombie_phase = ZombiePhase::PhasePogoForwardBounce2;
    zombie.phase_counter = 70;
    update_zombie_pogo(&mut b, &mut zombie);
    assert_eq!(zombie.zombie_phase, ZombiePhase::PhasePogoForwardBounce2);
    assert!(zombie.has_object, "a plain wall-nut is vaulted, not bonked");
    assert!(!b.pending_sounds.contains(&"FOLEY_BONK"));
}

#[test]
fn losing_the_head_snaps_the_pogo_stick() {
    let mut zombie = pogo();
    zombie.zombie_phase = ZombiePhase::PhasePogoBouncing;
    zombie.body_health = 500;
    zombie.body_max_health = 500;
    let events = zombie.take_damage(400, ZombieDamageFlags(0));
    assert!(
        events.contains(&ZombieDamageEvent::PogoBroke),
        "DropHead calls PogoBreak (Zombie.cpp:3561-3565)"
    );
    assert!(events.iter().any(|event| matches!(
        event,
        ZombieDamageEvent::DroppedHead(pvz_core::zombie::HeadDropKind::Pogo)
    )));
    assert!(!zombie.has_object);
    assert_eq!(zombie.zombie_height, ZombieHeight::HeightFalling);
    assert_eq!(zombie.zombie_phase, ZombiePhase::PhaseZombieNormal);
    assert_eq!(zombie.zombie_rect, Rect::new(36, 17, 42, 115));
}

#[test]
fn does_not_leave_body_skips_the_pogo_break_like_the_cpp_early_return() {
    let mut zombie = pogo();
    zombie.zombie_phase = ZombiePhase::PhasePogoBouncing;
    zombie.body_health = 500;
    zombie.body_max_health = 500;
    let flags = ZombieDamageFlags(1 << DamageFlags::DamageDoesntLeaveBody as u32);
    let events = zombie.take_damage(400, flags);
    assert!(!events.contains(&ZombieDamageEvent::PogoBroke));
    assert!(zombie.has_object, "DropHead returned before PogoBreak");
}

#[test]
fn the_pogo_break_event_turns_into_the_pogo_particle() {
    let mut zombie = pogo();
    zombie.zombie_phase = ZombiePhase::PhasePogoBouncing;
    zombie.body_health = 500;
    zombie.body_max_health = 500;
    let mut events = zombie.take_damage(400, ZombieDamageFlags(0));
    events.retain(|event| *event == ZombieDamageEvent::PogoBroke);
    let particles = pvz_core::board_update::zombie_drop_particles(&zombie, &events);
    let (_effect, x, y, order, scale, _) = particles
        .iter()
        .find(|(effect, ..)| *effect == ParticleEffect::ParticleZombiePogo)
        .expect("PARTICLE_ZOMBIE_POGO for the snapped stick");
    // ref: 1407-1410 -- Zombie_pogo_stick track ~ (8, 65), then +30 below
    assert_eq!((*x, *y), (zombie.pos_x + 8.0, zombie.pos_y - 46.0 + 95.0));
    assert_eq!(*order, zombie.render_order + 1);
    assert_eq!(*scale, zombie.scale_zombie);
}

#[test]
fn the_board_update_runs_the_pogo_bounce_after_update_playing() {
    let mut b = board();
    let mut zombie = pogo();
    zombie.from_wave = 1;
    zombie.zombie_phase = ZombiePhase::PhasePogoBouncing;
    zombie.phase_counter = 1;
    zombie.vel_x = 0.45;
    let _ = b.zombies.alloc(zombie);
    b.update(true);
    let zombie = b.zombies.get_at(0).expect("the zombie is there");
    // UpdatePlaying decrements the counter to 0, then UpdateZombiePogo sees
    // phase counter 0, finds no plant and restarts the 80-tick bounce.
    assert_eq!(zombie.phase_counter, POGO_BOUNCE_TIME);
    assert_eq!(zombie.zombie_phase, ZombiePhase::PhasePogoBouncing);
}

#[test]
fn an_off_board_street_preview_pogo_keeps_bouncing() {
    // ref: Zombie::Update (Zombie.cpp:4340-4343) -- the phase counter ticks
    // down in Update before the IsOnBoard() gate, so the cutscene / seed
    // chooser street preview (from_wave = ZOMBIE_WAVE_CUTSCENE) bounces too.
    let mut b = board();
    let mut zombie = pogo();
    zombie.from_wave = pvz_core::level_end::ZOMBIE_WAVE_CUTSCENE;
    zombie.zombie_phase = ZombiePhase::PhasePogoBouncing;
    zombie.phase_counter = 40;
    zombie.altitude = 0.0;
    let _ = b.zombies.alloc(zombie);
    let before = b.zombies.get_at(0).unwrap().altitude;
    b.update(false);
    let zombie = b.zombies.get_at(0).expect("the zombie is there");
    assert_eq!(
        zombie.phase_counter, 39,
        "off-board zombies still decrement their phase counter"
    );
    assert!(
        zombie.altitude > before,
        "the preview pogo leaves the ground (altitude {} -> {})",
        before,
        zombie.altitude
    );
}

#[test]
fn the_death_animation_drops_a_mid_bounce_pogo_to_the_ground() {
    // ref: PlayDeathAnim (8944-8947) -- mAltitude = 0 for a dying pogo
    let mut b = board();
    let mut zombie = pogo();
    zombie.zombie_phase = ZombiePhase::PhasePogoBouncing;
    zombie.altitude = 42.0;
    let _ = b.zombies.alloc(zombie);
    b.on_zombie_died(0, 0);
    let zombie = b.zombies.get_at(0).expect("the zombie is there");
    assert_eq!(zombie.zombie_phase, ZombiePhase::PhaseZombieDying);
    assert_eq!(zombie.altitude, 0.0);
}

#[test]
fn mowing_a_pogo_takes_its_head_and_snaps_the_stick() {
    // ref: MowDown (8632-8636) -- DropHead(0U) then mAltitude = 0
    let mut b = board();
    let mut zombie = pogo();
    zombie.zombie_phase = ZombiePhase::PhasePogoBouncing;
    zombie.altitude = 42.0;
    let _ = b.zombies.alloc(zombie);
    b.mow_zombie_died(0, false);
    let zombie = b.zombies.get_at(0).expect("the zombie is there");
    assert_eq!(zombie.zombie_phase, ZombiePhase::PhaseZombieMowered);
    assert!(!zombie.has_head);
    assert_eq!(zombie.altitude, 0.0);
    assert!(b.pending_sounds.contains(&"FOLEY_LIMBS_POP"));
    assert!(b
        .pending_particles
        .iter()
        .any(|particle| particle.effect == ParticleEffect::ParticleZombiePogo));
    assert!(b
        .pending_particles
        .iter()
        .any(|particle| particle.effect == ParticleEffect::ParticleZombiePogoHead));
}
