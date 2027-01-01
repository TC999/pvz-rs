//! The board entities' animation state (M7-57).
//!
//! The port used to draw every plant on `anim_idle` and every zombie on
//! `anim_idle` too (except a dying one), so zombies slid across the lawn
//! without moving their legs and a peashooter never opened its mouth. This
//! file pins the state -> animation mapping at the renderer:
//!
//! * a walking zombie plays `anim_walk`, an eating one `anim_eat`,
//! * a shooting pea plays the shooting layer on its *head* reanimation and
//!   keeps the body idling (Plant.cpp:751-768),
//! * the walk layer actually advances over ticks (the ground-track rate is not
//!   zero, which would freeze the legs while the body slides).

use std::path::Path;

use pvz_app::assets::AssetStore;
use pvz_app::render;
use pvz_app::scene::{AppSession, Scene};
use pvz_core::enums::{SeedType, ZombiePhase, ZombieType};
use pvz_core::zombie::Zombie;
use pvz_render::Canvas;

fn pak() -> Option<std::path::PathBuf> {
    ["main.pak", "../../main.pak", "../../../main.pak"]
        .iter()
        .map(Path::new)
        .find(|p| p.is_file())
        .map(|p| p.to_path_buf())
}

fn canvas() -> Canvas {
    Canvas::new(800, 600)
}

fn board_session() -> Option<(AppSession, AssetStore)> {
    let pak = pak()?;
    let store = AssetStore::open(Some(&pak));
    let mut session = AppSession::new(None, false, false);
    session.scene = Scene::Playing;
    session.pre_new_game();
    session.scene = Scene::Playing;
    Some((session, store))
}

fn zombie(pos_x: f32, row: i32) -> Zombie {
    Zombie {
        zombie_type: ZombieType::ZombieNormal,
        zombie_phase: ZombiePhase::PhaseZombieNormal,
        zombie_height: pvz_core::enums::ZombieHeight::HeightZombieNormal,
        pos_x,
        pos_y: row as f32 * 100.0 + 80.0,
        vel_x: 0.5,
        vel_z: 0.0,
        row,
        altitude: 0.0,
        scale_zombie: 1.0,
        dead: false,
        has_head: true,
        has_arm: true,
        has_object: false,
        in_pool: false,
        on_high_ground: false,
        is_eating: false,
        mind_controlled: false,
        body_health: 200,
        body_max_health: 200,
        helm_type: pvz_core::enums::HelmType::HelmtypeNone,
        helm_health: 0,
        helm_max_health: 0,
        shield_type: pvz_core::enums::ShieldType::ShieldtypeNone,
        shield_health: 0,
        shield_max_health: 0,
        flying_health: 0,
        flying_max_health: 0,
        just_got_shot_counter: 0,
        shield_just_got_shot_counter: 0,
        shield_recoil_counter: 0,
        chilled_counter: 0,
        buttered_counter: 0,
        ice_trap_counter: 0,
        blowing_away: false,
        target_col: -1,
        related_zombie_id: 0,
        width: 40,
        height: 40,
        render_order: 0,
        zombie_rect: pvz_core::rect::Rect::new(36, 0, 42, 115),
        zombie_attack_rect: pvz_core::rect::Rect::new(50, 0, 20, 115),
        from_wave: 1,
        zombie_age: 0,
        dropped_loot: false,
        anim_ticks_per_frame: 12,
        anim_counter: 0,
        frame: 0,
        zombie_fade: -1,
        phase_counter: 0,
        flat_tires: false,
        zamboni_wheelie2: false,
        groan_counter: 0,
        variant: false,
        summon_counter: 0,
        follower_zombie_id: [0; 4],
    }
}

/// The current layer of one named instance, if it was created this frame.
fn layer_of(store: &mut AssetStore, path: &str, tag: &str) -> Option<String> {
    let key = format!("{path}#{tag}");
    store
        .reanim_instance_by_key(&key)
        .and_then(|reanim| reanim.current_layer().map(|s| s.to_string()))
}

#[test]
fn a_walking_zombie_plays_the_walk_layer() {
    let Some((mut session, mut store)) = board_session() else {
        return;
    };
    let Some(board) = session.board.as_mut() else {
        return;
    };
    let _ = board.zombies.alloc(zombie(500.0, 0));
    let _ = render::build_frame(&mut session, &mut store, canvas());

    // ref: StartWalkAnim (Zombie.cpp:6786-6789)
    let path = pvz_core::reanim_defs::reanim_file(pvz_core::reanim_defs::zombie_reanim(
        ZombieType::ZombieNormal,
    ))
    .expect("zombie reanim");
    assert_eq!(
        layer_of(&mut store, path, "zombie:0").as_deref(),
        Some("anim_walk")
    );
}

#[test]
fn an_eating_zombie_plays_the_eat_layer() {
    let Some((mut session, mut store)) = board_session() else {
        return;
    };
    let Some(board) = session.board.as_mut() else {
        return;
    };
    let mut eater = zombie(500.0, 0);
    eater.is_eating = true;
    let _ = board.zombies.alloc(eater);
    let _ = render::build_frame(&mut session, &mut store, canvas());

    // ref: StartEating (Zombie.cpp:6737)
    let path = pvz_core::reanim_defs::reanim_file(pvz_core::reanim_defs::zombie_reanim(
        ZombieType::ZombieNormal,
    ))
    .expect("zombie reanim");
    assert_eq!(
        layer_of(&mut store, path, "zombie:0").as_deref(),
        Some("anim_eat")
    );
}

#[test]
fn a_dying_zombie_plays_the_death_layer() {
    let Some((mut session, mut store)) = board_session() else {
        return;
    };
    let Some(board) = session.board.as_mut() else {
        return;
    };
    let mut corpse = zombie(500.0, 0);
    corpse.zombie_phase = ZombiePhase::PhaseZombieDying;
    let _ = board.zombies.alloc(corpse);
    let _ = render::build_frame(&mut session, &mut store, canvas());

    // ref: PlayDeathAnim (Zombie.cpp:9009-9027)
    let path = pvz_core::reanim_defs::reanim_file(pvz_core::reanim_defs::zombie_reanim(
        ZombieType::ZombieNormal,
    ))
    .expect("zombie reanim");
    assert_eq!(
        layer_of(&mut store, path, "zombie:0").as_deref(),
        Some("anim_death")
    );
}

#[test]
fn a_shooting_peashooter_opens_its_head() {
    let Some((mut session, mut store)) = board_session() else {
        return;
    };
    let Some(board) = session.board.as_mut() else {
        return;
    };
    pvz_core::gameplay::add_plant(board, 0, 1, SeedType::SeedPeashooter, SeedType::SeedNone);
    if let Some(plant) = board.plants.get_at_mut(0) {
        plant.state = pvz_core::plant::PlantState::Ready;
        plant.shooting_counter = 30;
    }
    let _ = render::build_frame(&mut session, &mut store, canvas());

    // ref: FindTargetAndFire (Plant.cpp:751-768) -- the head plays the shooting
    // layer while the body stays on anim_idle
    let path = pvz_core::reanim_defs::reanim_file(pvz_core::reanim_defs::plant_reanim(
        SeedType::SeedPeashooter,
    ))
    .expect("peashooter reanim");
    assert_eq!(
        layer_of(&mut store, path, "plant:0:head:anim_head_idle").as_deref(),
        Some("anim_shooting")
    );
    assert_eq!(
        layer_of(&mut store, path, "plant:0").as_deref(),
        Some("anim_idle")
    );
}

/// The level's reward has to be visible -- it is the object the player clicks
/// to finish the level.
///
/// // ref: Coin::Draw (Coin.cpp:799-1004) -- the awards are static cels (the
/// seed packet is `DrawSeedPacket` itself), not reanimations. The port drew
/// nothing for them, so a won level offered nothing to click and the whole
/// end-of-level chain stalled.
#[test]
fn the_level_award_coin_draws_its_props() {
    let Some((mut session, mut store)) = board_session() else {
        return;
    };
    let Some(board) = session.board.as_mut() else {
        return;
    };
    board.first_time_adventure = true;
    board.base.level = 1;
    board.add_coin_at(
        320,
        260,
        pvz_core::enums::CoinType::CoinFinalSeedPacket,
        pvz_core::enums::CoinMotion::CoinMotionCoin,
    );
    board.add_coin_at(
        420,
        260,
        pvz_core::enums::CoinType::CoinTrophy,
        pvz_core::enums::CoinMotion::CoinMotionCoin,
    );
    board.add_coin_at(
        520,
        260,
        pvz_core::enums::CoinType::CoinShovel,
        pvz_core::enums::CoinMotion::CoinMotionCoin,
    );
    // the 2-4 (level 14) reward is the Suburban Almanac itself
    board.add_coin_at(
        620,
        260,
        pvz_core::enums::CoinType::CoinAlmanac,
        pvz_core::enums::CoinMotion::CoinMotionCoin,
    );

    let list = render::build_frame(&mut session, &mut store, canvas());
    let ids: Vec<String> = list
        .batches
        .iter()
        .filter_map(|batch| list.batch_sprite(batch).map(|s| s.id.clone()))
        .collect();
    assert!(
        ids.iter().any(|id| id == "IMAGE_SEEDS"),
        "the reward packet card draws (got {ids:?})"
    );
    assert!(
        ids.iter()
            .any(|id| id.starts_with("IMAGE_REANIM_SUNFLOWER")),
        "the packet's plant portrait draws (got {ids:?})"
    );
    assert!(
        ids.iter().any(|id| id == "IMAGE_TROPHY_HI_RES"),
        "the trophy draws (got {ids:?})"
    );
    assert!(
        ids.iter().any(|id| id == "IMAGE_SHOVEL_HI_RES"),
        "the shovel draws (got {ids:?})"
    );
    let almanac = list
        .batches
        .iter()
        .filter_map(|batch| list.batch_sprite(batch))
        .find(|sprite| sprite.id == "IMAGE_ALMANAC");
    assert!(
        almanac.is_some_and(|sprite| sprite.width > 0 && sprite.height > 0),
        "the almanac reward draws a decoded cel, not a zero-sized quad"
    );
}

#[test]
fn the_end_of_level_veil_fades_the_screen() {
    // ref: Board::DrawFadeOut (7094-7109) -- the last 200 fade ticks paint a
    // flat white (or black on a flag level) veil over everything
    let Some((mut session, mut store)) = board_session() else {
        return;
    };
    if let Some(board) = session.board.as_mut() {
        board.base.board_fade_out_counter = 100;
    }
    let list = render::build_frame(&mut session, &mut store, canvas());
    let solid = list
        .batches
        .iter()
        .filter(|batch| batch.sprite.is_none())
        .flat_map(|batch| batch.quads.iter())
        .next()
        .expect("the veil draws");
    assert!(
        (solid.alpha - 0.5).abs() < 0.1,
        "the veil is half opaque at 100 ticks (got {})",
        solid.alpha
    );
    assert!(
        solid.tint[0] > 0.9 && solid.tint[1] > 0.9 && solid.tint[2] > 0.9,
        "an ordinary level fades to white (got {:?})",
        solid.tint
    );
}

#[test]
fn a_flag_level_fades_to_black() {
    // ref: 7100-7103 -- levels 9/19/29/39/49 fade to black
    let Some((mut session, mut store)) = board_session() else {
        return;
    };
    if let Some(board) = session.board.as_mut() {
        board.base.level = 9;
        board.base.board_fade_out_counter = 100;
    }
    let list = render::build_frame(&mut session, &mut store, canvas());
    let solid = list
        .batches
        .iter()
        .filter(|batch| batch.sprite.is_none())
        .flat_map(|batch| batch.quads.iter())
        .next()
        .expect("the veil draws");
    assert!(
        solid.tint[0] < 0.1 && solid.tint[1] < 0.1 && solid.tint[2] < 0.1,
        "a flag level fades to black (got {:?})",
        solid.tint
    );
}

#[test]
fn the_walk_animation_advances_over_ticks() {
    let Some((mut session, mut store)) = board_session() else {
        return;
    };
    let Some(board) = session.board.as_mut() else {
        return;
    };
    let _ = board.zombies.alloc(zombie(500.0, 0));
    let _ = render::build_frame(&mut session, &mut store, canvas());

    let path = pvz_core::reanim_defs::reanim_file(pvz_core::reanim_defs::zombie_reanim(
        ZombieType::ZombieNormal,
    ))
    .expect("zombie reanim");
    let time_before = {
        let key = format!("{path}#zombie:0");
        store
            .reanim_instance_by_key(&key)
            .map(|reanim| reanim.anim_time)
            .unwrap_or(-1.0)
    };
    // the walk rate comes from the `_ground` track; a zero rate would freeze
    // the legs, so the clock must move
    for _ in 0..12 {
        store.update_reanim_instances(false);
    }
    let time_after = {
        let key = format!("{path}#zombie:0");
        store
            .reanim_instance_by_key(&key)
            .map(|reanim| reanim.anim_time)
            .unwrap_or(-1.0)
    };
    assert!(
        time_after > time_before,
        "the walk clock advances ({time_before} -> {time_after})"
    );
}

// =====================================================================
// The ground shadows (Zombie::DrawShadow / Projectile::DrawShadow)
// =====================================================================

/// The zombie's ground shadow must reach the render list. Before this the
/// shadow item was collected but `placement_for` returned None for it, so the
/// lawn had no shadows at all.
/// // ref: Zombie.cpp:9365-9563
#[test]
fn a_zombie_casts_its_ground_shadow() {
    let Some((mut session, mut store)) = board_session() else {
        return;
    };
    let Some(board) = session.board.as_mut() else {
        return;
    };
    board.add_zombie(zombie(700.0, 2)).expect("slot");

    let list = render::build_frame(&mut session, &mut store, canvas());
    let ids: Vec<String> = list
        .batches
        .iter()
        .filter_map(|batch| list.batch_sprite(batch).map(|s| s.id.clone()))
        .collect();
    assert!(
        ids.iter().any(|id| id == "IMAGE_PLANTSHADOW"),
        "the zombie shadow draws (got {ids:?})"
    );
}

/// A pea's shadow is the strip's first cel; the projectile must draw it.
/// // ref: Projectile.cpp:1073-1152
#[test]
fn a_pea_casts_its_shadow() {
    let Some((mut session, mut store)) = board_session() else {
        return;
    };
    let Some(board) = session.board.as_mut() else {
        return;
    };
    let mut p = pvz_core::projectile::Projectile::new(
        pvz_core::enums::ProjectileType::ProjectilePea,
        pvz_core::enums::ProjectileMotion::MotionStraight,
        2,
        200.0,
        280.0,
    );
    p.render_order = pvz_core::board::Board::projectile_render_order(2);
    board.add_projectile(p).expect("slot");

    let list = render::build_frame(&mut session, &mut store, canvas());
    let ids: Vec<String> = list
        .batches
        .iter()
        .filter_map(|batch| list.batch_sprite(batch).map(|s| s.id.clone()))
        .collect();
    assert!(
        ids.iter().any(|id| id == "IMAGE_PEA_SHADOWS"),
        "the pea shadow draws (got {ids:?})"
    );
}

/// A dented traffic cone has to show its cracked art -- the player must be able
/// to see the armour wearing down before it drops.
///
/// // ref: TakeHelmDamage (Zombie.cpp:7742-7749) -- below 2/3 of the cone's 370
/// health the reanimation swaps `anim_cone` for IMAGE_REANIM_ZOMBIE_CONE2 and
/// below 1/3 for IMAGE_REANIM_ZOMBIE_CONE3. The port only ever drew the intact
/// cone, so a cone zombie went from a whole cone straight to a headless body.
#[test]
fn a_dented_cone_swaps_in_the_cracked_art() {
    use pvz_core::enums::HelmType;

    let Some((mut session, mut store)) = board_session() else {
        return;
    };
    let Some(board) = session.board.as_mut() else {
        return;
    };
    let mut conehead = zombie(500.0, 0);
    conehead.zombie_type = ZombieType::ZombieTrafficCone;
    conehead.helm_type = HelmType::HelmtypeTrafficCone;
    conehead.helm_health = 240; // below 2 * 370 / 3 = 246
    conehead.helm_max_health = 370;
    let _ = board.zombies.alloc(conehead);
    let _ = render::build_frame(&mut session, &mut store, canvas());

    // the override only goes in when the pak really carries the cracked art
    if store.size_of("IMAGE_REANIM_ZOMBIE_CONE2").is_none() {
        return;
    }
    let path = pvz_core::reanim_defs::reanim_file(pvz_core::reanim_defs::zombie_reanim(
        ZombieType::ZombieTrafficCone,
    ))
    .expect("zombie reanim");
    let key = format!("{path}#zombie:0");
    let reanim = store
        .reanim_instance_by_key(&key)
        .expect("the zombie instance");
    assert_eq!(
        reanim.image_override("anim_cone"),
        Some("IMAGE_REANIM_ZOMBIE_CONE2")
    );
}

/// A zombie whose cone is gone must not draw the cone any more.
///
/// // ref: DropHelm (Zombie.cpp:7676-7682) -- the cone group goes hidden and
/// // the hair underneath comes back.
#[test]
fn a_dropped_cone_leaves_the_head_bare() {
    use pvz_core::enums::HelmType;
    use pvz_reanim::RENDER_GROUP_NORMAL;

    let Some((mut session, mut store)) = board_session() else {
        return;
    };
    let Some(board) = session.board.as_mut() else {
        return;
    };
    let mut conehead = zombie(500.0, 0);
    conehead.zombie_type = ZombieType::ZombieTrafficCone;
    conehead.helm_type = HelmType::HelmtypeNone; // the cone already dropped
    conehead.helm_health = 0;
    conehead.helm_max_health = 370;
    let _ = board.zombies.alloc(conehead);
    let _ = render::build_frame(&mut session, &mut store, canvas());

    let path = pvz_core::reanim_defs::reanim_file(pvz_core::reanim_defs::zombie_reanim(
        ZombieType::ZombieTrafficCone,
    ))
    .expect("zombie reanim");
    let key = format!("{path}#zombie:0");
    let reanim = store
        .reanim_instance_by_key(&key)
        .expect("the zombie instance");
    for (idx, track) in reanim.definition.tracks.iter().enumerate() {
        if track.name.to_ascii_lowercase().starts_with("anim_cone") {
            assert_ne!(
                reanim.track_render_group(idx),
                RENDER_GROUP_NORMAL,
                "{} still draws after the cone dropped",
                track.name
            );
        }
    }
}

/// A shooting plant's head has to ride a body track.
///
/// // ref: Plant.cpp:233-236 -- `aHeadReanim->AttachToAnotherReanimation(
/// aBodyReanim, "anim_stem")` re-parents the head to the stem, and
/// `Reanimation::GetAttachmentOverlayMatrix` (Reanimator.cpp:1021-1034) hands
/// it that track's pose relative to its base pose. The port drew the head at
/// the body's *entity* placement instead, so the stem swayed and the head hung
/// motionless in mid-air.
#[test]
fn a_peashooter_head_rides_the_swinging_stem() {
    let Some((mut session, mut store)) = board_session() else {
        return;
    };
    let Some(board) = session.board.as_mut() else {
        return;
    };
    pvz_core::gameplay::add_plant(board, 0, 1, SeedType::SeedPeashooter, SeedType::SeedNone);
    let path = pvz_core::reanim_defs::reanim_file(pvz_core::reanim_defs::plant_reanim(
        SeedType::SeedPeashooter,
    ))
    .expect("peashooter reanim");
    let body_key = format!("{path}#plant:0");
    let head_key = format!("{path}#plant:0:head:anim_head_idle");

    // the first frame creates both instances
    let _ = render::build_frame(&mut session, &mut store, canvas());

    let mut head_offsets = Vec::new(); // head world y - body world y
    let mut stem_ys = Vec::new();
    // sweep the body through its idle layer: the stem swings a few px
    for step in 0..=10 {
        if let Some(body) = store.reanim_instance_by_key(&body_key) {
            body.anim_time = step as f32 / 10.0;
        }
        let _ = render::build_frame(&mut session, &mut store, canvas());
        let (body_y, stem_y) = {
            let body = store
                .reanim_instance_by_key(&body_key)
                .expect("the body instance exists");
            let ft = body.frame_time();
            let stem = body
                .find_track_index("anim_stem")
                .map(|idx| body.current_transform(idx, &ft).trans_y)
                .unwrap_or(0.0);
            (body.overlay_matrix.m12, stem)
        };
        let head_y = store
            .reanim_instance_by_key(&head_key)
            .expect("the head instance exists")
            .overlay_matrix
            .m12;
        head_offsets.push(head_y - body_y);
        stem_ys.push(stem_y);
    }

    let spread = |values: &[f32]| {
        values.iter().cloned().fold(f32::MIN, f32::max)
            - values.iter().cloned().fold(f32::MAX, f32::min)
    };
    assert!(
        spread(&stem_ys) > 1.0,
        "the stem actually swings over the idle layer (y {:?})",
        stem_ys
    );
    assert!(
        spread(&head_offsets) > 1.0,
        "the head moved with it instead of hanging mid-air (offsets {:?})",
        head_offsets
    );
    // the head carries exactly the stem's motion relative to its base pose
    for i in 0..head_offsets.len() {
        let head_delta = head_offsets[i] - head_offsets[0];
        let stem_delta = stem_ys[i] - stem_ys[0];
        assert!(
            (head_delta - stem_delta).abs() < 1e-3,
            "sample {i}: the head moved {head_delta}, the stem {stem_delta}"
        );
    }
}

/// Every head of a threepeater rides its *own* body track.
///
/// // ref: Plant.cpp:265-283 -- the three heads attach to `anim_head1`,
/// `anim_head2` and `anim_head3`, not to one shared track, so they are free to
/// move independently. The port's layer list names the idle layers; getting
/// the attach track wrong would pin all three heads to the same place.
#[test]
fn a_threepeater_head_rides_its_own_track() {
    let Some((mut session, mut store)) = board_session() else {
        return;
    };
    let Some(board) = session.board.as_mut() else {
        return;
    };
    pvz_core::gameplay::add_plant(board, 0, 1, SeedType::SeedThreepeater, SeedType::SeedNone);
    let path = pvz_core::reanim_defs::reanim_file(pvz_core::reanim_defs::plant_reanim(
        SeedType::SeedThreepeater,
    ))
    .expect("threepeater reanim");
    // the first frame creates the body instance
    let _ = render::build_frame(&mut session, &mut store, canvas());
    // mid-animation the three head tracks sit at different heights (on the
    // first frame every attach equals the placement, which proves nothing)
    if let Some(body) = store.reanim_instance_by_key(&format!("{path}#plant:0")) {
        body.anim_time = 0.5;
    }
    let _ = render::build_frame(&mut session, &mut store, canvas());

    let key = |layer: &str| format!("{path}#plant:0:head:{layer}");
    let mut offsets = Vec::new();
    for layer in ["anim_head_idle1", "anim_head_idle2", "anim_head_idle3"] {
        let head = store
            .reanim_instance_by_key(&key(layer))
            .unwrap_or_else(|| panic!("{layer} instance missing"));
        offsets.push((head.overlay_matrix.m02, head.overlay_matrix.m12));
    }
    assert_eq!(offsets.len(), 3);
    // the three attach tracks sit at different body-space positions; if every
    // head resolved to one track these would all collapse onto the same point
    let distinct = offsets
        .iter()
        .filter(|(x, y)| {
            let (x0, y0) = offsets[0];
            (*x - x0).abs() > 0.5 || (*y - y0).abs() > 0.5
        })
        .count();
    assert!(
        distinct >= 1,
        "the three heads attached to the same track: {offsets:?}"
    );
}
