//! Headless checks for the zamboni in the real frame pipeline: the ice trail
//! is actually drawn, and the flat-tyred wheelie reaches its explosion.
//!
//! These run without a window or GPU (`build_frame` only builds the render
//! list), the same way the other pvz-app integration tests do.

use std::path::{Path, PathBuf};

use pvz_app::assets::AssetStore;
use pvz_app::render;
use pvz_app::scene::{AppSession, Scene};
use pvz_core::board::MAX_GRID_SIZE_Y;
use pvz_core::constants::BOARD_ICE_START;
use pvz_core::enums::{
    BackgroundType, DamageFlags, ParticleEffect, ZombiePhase, ZombieType,
};
use pvz_core::reanim_defs;
use pvz_render::Canvas;

fn pak() -> Option<PathBuf> {
    ["main.pak", "../../main.pak", "../../../main.pak"]
        .iter()
        .map(Path::new)
        .find(|p| p.is_file())
        .map(|p| p.to_path_buf())
}

fn canvas() -> Canvas {
    Canvas::new(800, 600)
}

fn start_board(pak: &Path) -> (AssetStore, AppSession) {
    let store = AssetStore::open(Some(pak));
    let mut session = AppSession::new(None, false, false);
    session.scene = Scene::Playing;
    session.pre_new_game();
    session.scene = Scene::Playing;
    let board = session.board.as_mut().expect("the board is up");
    board.base.background = BackgroundType::Background1Day;
    board.base.level = 1;
    board.base.ice_min_x = [BOARD_ICE_START; MAX_GRID_SIZE_Y];
    board.base.ice_timer = [0; MAX_GRID_SIZE_Y];
    (store, session)
}

fn spawn_zamboni(session: &mut AppSession, pos_x: f32) -> usize {
    let board = session.board.as_mut().expect("the board is up");
    let mut zombie =
        pvz_core::gameplay::initialize_zombie(board, ZombieType::ZombieZamboni, 2, 1, false);
    zombie.pos_x = pos_x;
    zombie.pos_y = board.pos_y_based_on_row(pos_x, 2);
    board.zombies.alloc(zombie).expect("zombie slot").index() as usize
}

fn drawn_ids(list: &pvz_render::RenderList) -> Vec<String> {
    list.batches
        .iter()
        .filter_map(|batch| list.batch_sprite(batch).map(|s| s.id.clone()))
        .collect()
}

#[test]
fn a_headless_frame_draws_the_ice_trail_the_zamboni_leaves() {
    let Some(pak) = pak() else {
        return;
    };
    let (mut store, mut session) = start_board(&pak);
    let index = spawn_zamboni(&mut session, 600.0);
    {
        let board = session.board.as_mut().expect("the board is up");
        board.update(true);
        assert_eq!(board.base.ice_timer[2], 3000, "the car started laying ice");
        assert_eq!(board.base.ice_min_x[2], 600 + 118);
    }

    // the first frame decodes the scene's images, the next one draws them
    let _ = render::build_frame(&mut session, &mut store, canvas());
    let list = render::build_frame(&mut session, &mut store, canvas());
    let ids = drawn_ids(&list);
    for wanted in ["IMAGE_ICE", "IMAGE_ICE_CAP"] {
        let batch = list
            .batches
            .iter()
            .find(|batch| {
                list.batch_sprite(batch)
                    .is_some_and(|sprite| sprite.id == wanted)
            })
            .unwrap_or_else(|| panic!("{wanted} is not drawn; ids = {ids:?}"));
        let quad = batch
            .quads
            .iter()
            .find(|q| q.alpha > 0.0)
            .unwrap_or_else(|| panic!("{wanted} has no visible quad"));
        let xs = quad.quad.corners.map(|c| c.0);
        let ys = quad.quad.corners.map(|c| c.1);
        let width = xs.iter().copied().fold(f32::NEG_INFINITY, f32::max)
            - xs.iter().copied().fold(f32::INFINITY, f32::min);
        let height = ys.iter().copied().fold(f32::NEG_INFINITY, f32::max)
            - ys.iter().copied().fold(f32::INFINITY, f32::min);
        assert!(
            width > 0.0 && height > 0.0,
            "{wanted} drew a degenerate quad ({width}x{height})"
        );
    }

    // the living car plays anim_drive at 12 fps
    let path = reanim_defs::reanim_file(reanim_defs::ReanimationType::ReanimZombieZamboni)
        .expect("the zamboni reanimation");
    let key = format!("{}#zombie:{}", path, index);
    let inst = store
        .reanim_instance_by_key(&key)
        .expect("the zamboni reanim instance");
    assert_eq!(inst.current_layer(), Some("anim_drive"));
    assert_eq!(inst.anim_rate, 12.0);
}

#[test]
fn a_headless_flat_tyred_wheelie_reaches_its_explosion() {
    let Some(pak) = pak() else {
        return;
    };
    let (mut store, mut session) = start_board(&pak);
    let index = spawn_zamboni(&mut session, 500.0);
    {
        let board = session.board.as_mut().expect("the board is up");
        let spike = 1 << DamageFlags::DamageSpike as u32;
        board.damage_zombie(index, 1800, spike);
        let zombie = board.zombies.get_at(index as u32).expect("the zombie");
        assert!(zombie.flat_tires, "the tyres pop");
        assert_eq!(zombie.zombie_phase, ZombiePhase::PhaseZombieDying);
        assert_eq!(zombie.phase_counter, 280);
    }

    let mut exploded = false;
    let mut faded_early = false;
    let mut looped_at: Option<i32> = None;
    for _ in 0..500 {
        // the real shell order: advance the reanimations, tick the board,
        // draw the frame, then run the view's death-fade housekeeping
        store.update_reanim_instances(false);
        {
            let board = session.board.as_mut().expect("the board is up");
            board.update(true);
            if let Some(zombie) = board.zombies.get_at(index as u32) {
                if zombie.zombie_fade >= 0 && zombie.phase_counter > 0 && !zombie.dead {
                    faded_early = true;
                }
                if board.pending_particles.iter().any(|p| {
                    matches!(
                        p.effect,
                        ParticleEffect::ParticleZamboniExplosion
                            | ParticleEffect::ParticleZamboniExplosion2
                    )
                }) {
                    exploded = true;
                }
            }
        }
        let _ = render::build_frame(&mut session, &mut store, canvas());
        let path = reanim_defs::reanim_file(reanim_defs::ReanimationType::ReanimZombieZamboni)
            .expect("the zamboni reanimation");
        let key = format!("{}#zombie:{}", path, index);
        let loop_count = store
            .reanim_instance_by_key(&key)
            .map(|inst| inst.loop_count)
            .unwrap_or(0);
        if looped_at.is_none() && loop_count >= 1 {
            looped_at = session
                .board
                .as_ref()
                .and_then(|b| b.zombies.get_at(index as u32))
                .map(|z| z.phase_counter);
        }
        {
            let board = session.board.as_mut().expect("the board is up");
            let _ = store.advance_entity_reanims(board);
            if board
                .zombies
                .get_at(index as u32)
                .is_some_and(|z| z.dead)
            {
                break;
            }
        }
    }

    // the wheelie completes a loop while the 280-tick countdown still has
    // time left -- that is the moment the ordinary death fade used to reap
    // the car early (before it could explode).
    assert!(
        looped_at.is_some_and(|counter| counter > 0),
        "the wheelie should loop during the countdown, looped at {looped_at:?}"
    );
    assert!(
        !faded_early,
        "the wheelie must not seed the ordinary 100-tick death fade"
    );
    assert!(exploded, "the flat-tyred zamboni must explode (wheelie looped at {looped_at:?})");
}

#[test]
fn the_zamboni_damage_smoke_dies_with_the_exploded_car() {
    let Some(pak) = pak() else {
        return;
    };
    let (store, mut session) = start_board(&pak);
    let source = pvz_asset::ResourceSource {
        pak: store.pak(),
        dir: None,
    };
    assert!(
        session.load_particle_definitions(&source) > 0,
        "the pak carries the particle definitions"
    );
    let index = spawn_zamboni(&mut session, 500.0);

    // ref: TakeBodyDamage (Zombie.cpp:7862-7867) -- below one third health the
    // zamboni attaches PARTICLE_ZAMBONI_SMOKE; 1350 - 1000 = 350 (< 1350/3).
    {
        let board = session.board.as_mut().expect("the board is up");
        board.damage_zombie(index, 1000, 0);
        let zombie = board.zombies.get_at(index as u32).expect("the zombie");
        assert_eq!(zombie.body_health, 350);
        assert!(!zombie.dead, "the car survives the hit");
    }
    assert!(
        session.drain_particle_requests() > 0,
        "the smoke spawn request was queued"
    );
    assert!(
        session
            .particles
            .systems()
            .iter()
            .any(|system| system.effect == ParticleEffect::ParticleZamboniSmoke),
        "the damaged car smokes"
    );

    // a spike hit starts the wheelie; the explosion then removes the car
    {
        let board = session.board.as_mut().expect("the board is up");
        let spike = 1 << DamageFlags::DamageSpike as u32;
        board.damage_zombie(index, 1800, spike);
    }
    let mut dead = false;
    for _ in 0..400 {
        {
            let board = session.board.as_mut().expect("the board is up");
            board.update(true);
            dead = board
                .zombies
                .get_at(index as u32)
                .is_some_and(|zombie| zombie.dead);
        }
        session.drain_particle_requests();
        if dead {
            break;
        }
    }
    assert!(dead, "the car explodes at the end of the wheelie");
    assert!(
        !session
            .particles
            .systems()
            .iter()
            .any(|system| system.effect == ParticleEffect::ParticleZamboniSmoke),
        "the smoke must die with the exploded car, not linger behind"
    );
}
