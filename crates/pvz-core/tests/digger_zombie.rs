// SPDX-License-Identifier: LGPL-3.0-or-later
//! Digger zombie logic (Zombie.cpp:350-375, 2695-2808): the tunnel, the
//! surface rise, the dizzy stun and the no-axe path.

use pvz_core::board::Board;
use pvz_core::curve::animate_curve;
use pvz_core::enums::{
    BackgroundType, GameMode, HelmType, MagnetItemType, ParticleEffect, PvzpCurves, ZombiePhase,
    ZombieType,
};
use pvz_core::gameplay::{add_zombie_in_row, update_zombie_digger};
use pvz_core::plant::PlantBoard;
use pvz_core::reanim_defs::ReanimationType;
use pvz_core::zombie::{row_y_anchor, Zombie};
use pvz_core::zombie_move::DIGGER_STUNNED_TICKS;

fn board() -> Board {
    Board::new(BackgroundType::Background1Day, GameMode::GamemodeAdventure)
}

/// C++ mX/mY: the integer anchor. The port's pos_y is the row line, so the
/// C++ mY is recovered through `row_y_anchor`.
fn anchor(z: &Zombie) -> (f32, f32) {
    (
        (z.pos_x as i32) as f32,
        (z.pos_y + row_y_anchor(z.zombie_type)) as i32 as f32,
    )
}

#[test]
fn a_digger_spawns_tunnelling_with_the_tunnel_particle() {
    // ref: ZombieInitialize (Zombie.cpp:350-372) -- on the board the digger
    // starts in PHASE_DIGGER_TUNNELING with its tunnel particle attached at
    // (60, 100), render offset 7 and the 0.66..0.68 tunnel speed.
    let mut b = board();
    let index = add_zombie_in_row(&mut b, ZombieType::ZombieDigger, 2, 1).expect("digger");
    let z = b.zombies.get_at(index as u32).unwrap();
    assert_eq!(z.zombie_phase, ZombiePhase::PhaseDiggerTunneling);
    assert_eq!(z.helm_type, HelmType::HelmtypeDigger);
    assert_eq!(z.helm_health, 100);
    assert!(z.has_object, "the pickaxe starts in hand");
    assert_eq!(z.zombie_rect, pvz_core::rect::Rect::new(50, 0, 28, 115));
    assert_eq!(z.render_order, Board::zombie_render_order(2, 7));
    assert!((0.66..=0.68).contains(&z.vel_x), "tunnel speed {}", z.vel_x);

    let (m_x, m_y) = anchor(z);
    let particle = b
        .pending_particles
        .iter()
        .find(|p| p.effect == ParticleEffect::ParticleDiggerTunnel)
        .expect("the tunnel particle is queued");
    assert_eq!(
        particle.attachment,
        Some(Board::zombie_attachment_id(index))
    );
    assert_eq!((particle.x, particle.y), (m_x + 60.0, m_y + 100.0));
    assert_eq!(particle.render_order, z.render_order + 1);
}

#[test]
fn an_off_board_prop_digger_is_a_cutscene_not_a_tunneller() {
    // ref: ZombieInitialize (Zombie.cpp:361-363) -- a cut-scene / almanac
    // prop never tunnels
    let mut b = board();
    let index = add_zombie_in_row(
        &mut b,
        ZombieType::ZombieDigger,
        2,
        pvz_core::level_end::ZOMBIE_WAVE_CUTSCENE,
    )
    .expect("prop digger");
    let z = b.zombies.get_at(index as u32).unwrap();
    assert_eq!(z.zombie_phase, ZombiePhase::PhaseDiggerCutscene);
    assert!(!z.is_on_board());
    assert_eq!(z.render_order, Board::zombie_render_order(2, 4));
    assert!(b
        .pending_particles
        .iter()
        .all(|p| p.effect != ParticleEffect::ParticleDiggerTunnel));
}

#[test]
fn a_digger_breaks_the_surface_at_the_house_edge() {
    // ref: UpdateZombieDigger (Zombie.cpp:2714-2730) -- pos_x < 10 starts the
    // rise: altitude -120, counter 130, the two foleys, the tunnel particle
    // detach, the DIGGER_RISE particle and the 24 fps dirt reanimation.
    let mut b = board();
    let index = add_zombie_in_row(&mut b, ZombieType::ZombieDigger, 2, 1).expect("digger");
    b.pending_particles.clear();
    b.pending_particle_detaches.clear();
    b.effect_reanims.clear();
    b.pending_sounds.clear();
    if let Some(z) = b.zombies.get_at_mut(index as u32) {
        z.pos_x = 5.0;
    }
    b.update(true);

    let z = b.zombies.get_at(index as u32).unwrap();
    assert_eq!(z.zombie_phase, ZombiePhase::PhaseDiggerRising);
    assert_eq!(z.altitude, -120.0);
    assert_eq!(z.phase_counter, 130);
    assert_eq!(z.pos_x, 5.0, "the rise stops the tunnel walk");
    assert!(b.pending_sounds.contains(&"FOLEY_DIRT_RISE"));
    assert!(b.pending_sounds.contains(&"FOLEY_WAKEUP"));
    assert!(b.pending_particle_detaches.iter().any(|d| {
        d.attachment == Board::zombie_attachment_id(index)
            && d.effect == ParticleEffect::ParticleDiggerTunnel
    }));

    let (m_x, m_y) = anchor(z);
    let rise = b
        .pending_particles
        .iter()
        .find(|p| p.effect == ParticleEffect::ParticleDiggerRise)
        .expect("the rise particle is queued");
    assert_eq!((rise.x, rise.y), (z.pos_x + 60.0, m_y + 118.0));
    assert_eq!(rise.render_order, z.render_order + 1);
    let dirt = b
        .effect_reanims
        .iter()
        .find(|r| r.reanim_type == ReanimationType::ReanimDiggerDirt)
        .expect("the dirt reanimation is queued");
    assert_eq!((dirt.x, dirt.y), (z.pos_x + 13.0, m_y + 97.0));
    assert_eq!(dirt.render_order, z.render_order + 1);
    assert_eq!(
        dirt.anim_rate_factor, 2.0,
        "24 fps over the 12 fps definition"
    );
    let _ = m_x;
}

#[test]
fn the_rising_altitude_curves_then_stuns_and_walks() {
    // ref: UpdateZombieDigger (Zombie.cpp:2733-2755, 2799-2806)
    let mut b = board();
    let index = add_zombie_in_row(&mut b, ZombieType::ZombieDigger, 2, 1).expect("digger");
    let mut z = b.zombies.get_at(index as u32).unwrap().clone();
    z.zombie_phase = ZombiePhase::PhaseDiggerRising;

    z.phase_counter = 130;
    update_zombie_digger(&mut b, index, &mut z);
    assert_eq!(z.altitude, -120.0);

    z.phase_counter = 100;
    update_zombie_digger(&mut b, index, &mut z);
    assert_eq!(
        z.altitude,
        animate_curve(130, 40, 100, -120, 20, PvzpCurves::CurveEaseOut) as f32
    );

    z.phase_counter = 41;
    update_zombie_digger(&mut b, index, &mut z);
    assert_eq!(
        z.altitude,
        animate_curve(130, 40, 41, -120, 20, PvzpCurves::CurveEaseOut) as f32
    );

    z.phase_counter = 40;
    update_zombie_digger(&mut b, index, &mut z);
    assert_eq!(z.altitude, 20.0, "the second curve starts at 20");

    z.phase_counter = 30;
    update_zombie_digger(&mut b, index, &mut z);
    assert_eq!(
        z.altitude,
        animate_curve(30, 0, 30, 20, 0, PvzpCurves::CurveEaseIn) as f32
    );

    z.phase_counter = 0;
    update_zombie_digger(&mut b, index, &mut z);
    assert_eq!(z.altitude, 0.0);
    assert_eq!(z.zombie_phase, ZombiePhase::PhaseDiggerStunned);
    assert_eq!(z.phase_counter, DIGGER_STUNNED_TICKS);

    // ref: 2802-2806 -- after anim_dizzy runs more than one loop, StartWalkAnim(20)
    z.phase_counter = 0;
    update_zombie_digger(&mut b, index, &mut z);
    assert_eq!(z.zombie_phase, ZombiePhase::PhaseDiggerWalking);
    assert_eq!(z.vel_x, 0.12, "PickRandomSpeed's digger walk speed");
}

#[test]
fn losing_the_axe_pauses_then_rises_without_it() {
    // ref: DiggerLoseAxe (Zombie.cpp:2695-2710) + UpdateZombieDigger
    // (2756-2797): counters 200 -> 150 (surprise) -> 0 (rise without axe) ->
    // 130 -> 0 (walk without axe, StartWalkAnim(20))
    let mut b = board();
    let index = add_zombie_in_row(&mut b, ZombieType::ZombieDigger, 2, 1).expect("digger");

    // ref: Plant::MagnetShroomAttactItem (Plant.cpp:1958-1960) -> DiggerLoseAxe
    let item = PlantBoard::magnet_take_zombie_item(&mut b, index);
    assert_eq!(item, Some(MagnetItemType::MagnetItemPickAxe));
    let z = b.zombies.get_at(index as u32).unwrap();
    assert_eq!(
        z.zombie_phase,
        ZombiePhase::PhaseDiggerTunnelingPauseWithoutAxe
    );
    assert_eq!(z.phase_counter, 200);
    assert!(!z.has_object);
    // ref: 2703 -- the tunnel particle detaches only when it was tunnelling
    assert!(b.pending_particle_detaches.iter().any(|d| {
        d.attachment == Board::zombie_attachment_id(index)
            && d.effect == ParticleEffect::ParticleDiggerTunnel
    }));

    let mut z = b.zombies.get_at(index as u32).unwrap().clone();
    b.effect_reanims.clear();
    b.pending_particles.clear();
    b.pending_sounds.clear();
    let (m_x, m_y) = anchor(&z);
    z.phase_counter = 150;
    update_zombie_digger(&mut b, index, &mut z);
    // ref: 2758-2761 -- AddAttachedReanim(23, 93, REANIM_ZOMBIE_SURPRISE)
    let surprise = b
        .effect_reanims
        .iter()
        .find(|r| r.reanim_type == ReanimationType::ReanimZombieSurprise)
        .expect("the surprise mark is queued");
    assert_eq!((surprise.x, surprise.y), (m_x + 23.0, m_y + 93.0));
    assert_eq!(surprise.render_order, z.render_order);

    z.phase_counter = 0;
    update_zombie_digger(&mut b, index, &mut z);
    // ref: 2763-2774 -- rise without the axe
    assert_eq!(z.zombie_phase, ZombiePhase::PhaseDiggerRiseWithoutAxe);
    assert_eq!(z.altitude, -120.0);
    assert_eq!(z.phase_counter, 130);
    assert!(b.pending_sounds.contains(&"FOLEY_DIRT_RISE"));
    assert!(
        !b.pending_sounds.contains(&"FOLEY_WAKEUP"),
        "only the normal rise plays FOLEY_WAKEUP"
    );
    let dirt = b
        .effect_reanims
        .iter()
        .find(|r| r.reanim_type == ReanimationType::ReanimDiggerDirt)
        .expect("the dirt reanimation is queued again");
    assert_eq!(dirt.anim_rate_factor, 2.0);

    z.phase_counter = 100;
    update_zombie_digger(&mut b, index, &mut z);
    assert_eq!(
        z.altitude,
        animate_curve(130, 40, 100, -120, 20, PvzpCurves::CurveEaseOut) as f32
    );
    z.phase_counter = 0;
    update_zombie_digger(&mut b, index, &mut z);
    assert_eq!(z.altitude, 0.0);
    assert_eq!(z.zombie_phase, ZombiePhase::PhaseDiggerWalkingWithoutAxe);
    // ref: StartWalkAnim(20) -> PickRandomSpeed falls through to the ordinary
    // 0.23..0.37 walk range for the axe-less digger
    assert!((0.23..=0.37).contains(&z.vel_x), "walk speed {}", z.vel_x);
}

#[test]
fn the_digger_cannot_be_chilled_and_is_only_hit_underground() {
    // ref: CanBeChilled (Zombie.cpp:8040-8045) + EffectedByDamage (8162-8166)
    use pvz_core::enums::DamageRangeFlags;
    use pvz_core::zombie::DamageRangeBits;

    let mut b = board();
    let index = add_zombie_in_row(&mut b, ZombieType::ZombieDigger, 2, 1).expect("digger");
    // the spawn x is off-board (rect right of WIDE_BOARD_WIDTH); move it into
    // the lawn so the underground damage range is exercised
    if let Some(z) = b.zombies.get_at_mut(index as u32) {
        z.pos_x = 500.0;
    }
    let z = b.zombies.get_at(index as u32).unwrap();
    assert!(!z.can_be_chilled());
    assert!(!z.can_be_frozen());
    assert!(
        z.effected_by_damage(DamageRangeBits::default().with(DamageRangeFlags::DamagesUnderground))
    );
    assert!(!z.effected_by_damage(DamageRangeBits::default().with(DamageRangeFlags::DamagesGround)));
}
