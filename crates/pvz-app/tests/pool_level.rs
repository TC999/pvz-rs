//! The pool level's animated water and its pool-only state.
//!
//! Repro: a 3-x (day pool) board painted the backdrop image with the pool hole
//! blank -- a white rectangle -- because `Board::DrawBackdrop`'s
//! `StageHasPool() -> PoolEffectDraw(g, StageIsNight())` step (Board.cpp:5907-5910)
//! was never ported. These pin the water meshes, the caustic refresh and the
//! pool-sparkly particle lifecycle against the real pak.

use std::path::Path;

use pvz_app::assets::AssetStore;
use pvz_app::render;
use pvz_app::scene::{AppSession, Scene};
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

fn pool_session(level: i32, pak: &Path) -> (AppSession, AssetStore) {
    let store = AssetStore::open(Some(pak));
    let mut session = AppSession::new(None, false, false);
    session.level = level;
    session.scene = Scene::Playing;
    session.pre_new_game();
    session.scene = Scene::Playing;
    if let Some(board) = session.board.as_mut() {
        // the intro pan is not run here; a settled board sits at 0
        board.offset_x = 0;
    }
    (session, store)
}

fn ids_of(list: &pvz_render::RenderList) -> Vec<&str> {
    list.batches
        .iter()
        .filter_map(|batch| list.batch_sprite(batch).map(|sprite| sprite.id.as_str()))
        .collect()
}

fn first_batch(list: &pvz_render::RenderList, id: &str) -> Option<usize> {
    list.batches.iter().position(|batch| {
        list.batch_sprite(batch)
            .is_some_and(|sprite| sprite.id == id)
    })
}

fn batch_quad_count(list: &pvz_render::RenderList, id: &str) -> usize {
    list.batches
        .iter()
        .filter(|batch| {
            list.batch_sprite(batch)
                .is_some_and(|sprite| sprite.id == id)
        })
        .map(|batch| batch.quads.len())
        .sum()
}

#[test]
fn a_day_pool_level_draws_the_three_water_layers_between_backdrop_and_entities() {
    let Some(pak) = pak() else {
        return;
    };
    let (mut session, mut store) = pool_session(21, &pak);
    let board = session.board.as_ref().expect("level 21 has a board");
    assert_eq!(
        board.base.background,
        pvz_core::enums::BackgroundType::Background3Pool,
        "adventure 3-1 is the day pool"
    );
    assert!(board.stage.has_pool());

    let list = render::build_frame(&mut session, &mut store, canvas());
    let ids = ids_of(&list);
    assert!(ids.contains(&"IMAGE_BACKGROUND3"), "the pool backdrop draws");
    assert!(
        ids.contains(&"IMAGE_POOL_BASE"),
        "the water base layer draws (got {ids:?}, first entries)"
    );
    assert!(ids.contains(&"IMAGE_POOL_SHADING"));
    assert!(ids.contains(&"IMAGE_POOL_CAUSTIC_DYNAMIC"));
    assert!(!ids.contains(&"IMAGE_POOL_BASE_NIGHT"));
    assert!(!ids.contains(&"IMAGE_POOL_SHADING_NIGHT"));

    // each layer has the 15x5 = 75 cells, and the caustic layer carries
    // per-corner UVs (the uv doubles and wraps) and varying per-corner alpha
    assert_eq!(batch_quad_count(&list, "IMAGE_POOL_BASE"), 75);
    assert_eq!(batch_quad_count(&list, "IMAGE_POOL_SHADING"), 75);
    assert_eq!(batch_quad_count(&list, "IMAGE_POOL_CAUSTIC_DYNAMIC"), 75);
    let caustic_batch = list
        .batches
        .iter()
        .find(|batch| {
            list.batch_sprite(batch)
                .is_some_and(|sprite| sprite.id == "IMAGE_POOL_CAUSTIC_DYNAMIC")
        })
        .expect("the caustic layer draws");
    let first = caustic_batch.quads[0];
    let corners = first.corners.expect("the pool mesh uses per-corner data");
    assert_eq!(corners.triangles, pvz_ui::pool_effect::POOL_TRIANGLES);
    let max_u = caustic_batch
        .quads
        .iter()
        .filter_map(|quad| quad.corners)
        .flat_map(|corners| corners.uv)
        .map(|uv| uv[0].max(uv[1]))
        .fold(0.0f32, f32::max);
    assert!(max_u > 1.0, "the caustic texture repeats (max uv {max_u})");
    assert!(
        corners.alpha.iter().any(|a| *a < 0.5),
        "boundary vertices fade (got {:?})",
        corners.alpha
    );

    // the caustic texture is regenerated every frame, so the shell must be
    // told to re-upload it
    let caustic_sprite = store
        .sprite_of(pvz_ui::pool_effect::IMAGE_POOL_CAUSTIC_DYNAMIC)
        .expect("the caustic sprite exists");
    assert!(list.refresh_sprites.contains(&caustic_sprite));
    assert!(
        store
            .texture(caustic_sprite)
            .is_some_and(|t| t.width == 128 && t.height == 64),
        "the caustic sprite is the 128x64 frame texture"
    );

    // the water paints after the backdrop and before the entities/UI
    let backdrop = first_batch(&list, "IMAGE_BACKGROUND3").expect("backdrop");
    let water = first_batch(&list, "IMAGE_POOL_BASE").expect("water");
    let shading = first_batch(&list, "IMAGE_POOL_SHADING").expect("shading");
    let caustic = first_batch(&list, "IMAGE_POOL_CAUSTIC_DYNAMIC").expect("caustic");
    assert!(backdrop < water && water < shading && shading < caustic);
}

#[test]
fn a_night_pool_level_uses_the_night_water_art() {
    let Some(pak) = pak() else {
        return;
    };
    // 4-1 (level 31) is the night-time fog pool
    let (mut session, mut store) = pool_session(31, &pak);
    let board = session.board.as_ref().expect("level 31 has a board");
    assert_eq!(
        board.base.background,
        pvz_core::enums::BackgroundType::Background4Fog
    );
    assert!(board.stage.is_night);
    let list = render::build_frame(&mut session, &mut store, canvas());
    let ids = ids_of(&list);
    assert!(ids.contains(&"IMAGE_POOL_BASE_NIGHT"), "got {ids:?}");
    assert!(ids.contains(&"IMAGE_POOL_SHADING_NIGHT"));
    assert!(!ids.contains(&"IMAGE_POOL_BASE"));
}

#[test]
fn the_pool_clock_advances_only_while_the_pool_is_live() {
    let Some(pak) = pak() else {
        return;
    };
    let (mut session, _store) = pool_session(21, &pak);
    let before = session.pool_effect.counter;
    session.update_pool_effect();
    assert_eq!(session.pool_effect.counter, before + 1);

    // the pool sparkly system is requested once per BACKGROUND_3_POOL board
    let pending = session
        .board
        .as_ref()
        .expect("board")
        .pending_particles
        .iter()
        .filter(|request| {
            request.effect == pvz_core::enums::ParticleEffect::ParticlePoolSparkly
        })
        .count();
    assert_eq!(pending, 1, "one pool sparkly request");
    // a second tick before the shell drains it must not queue another
    session.update_pool_effect();
    let pending = session
        .board
        .as_ref()
        .expect("board")
        .pending_particles
        .iter()
        .filter(|request| {
            request.effect == pvz_core::enums::ParticleEffect::ParticlePoolSparkly
        })
        .count();
    assert_eq!(pending, 1);

    // an Ice-shroom freezes the water clock (Board.cpp:5772)
    let frozen_at = session.pool_effect.counter;
    session.board.as_mut().unwrap().base.ice_trap_counter = 1;
    session.update_pool_effect();
    assert_eq!(session.pool_effect.counter, frozen_at, "frozen pool keeps its phase");
    session.board.as_mut().unwrap().base.ice_trap_counter = 0;
    session.update_pool_effect();
    assert_eq!(session.pool_effect.counter, frozen_at + 1);

    // and the zombies-won cut scene pauses it too
    session.scene = Scene::ZombiesWon;
    let won_at = session.pool_effect.counter;
    session.update_pool_effect();
    assert_eq!(session.pool_effect.counter, won_at);
}

#[test]
fn the_pool_sparkly_particle_is_spawned_and_freezes_with_the_pool() {
    let Some(pak) = pak() else {
        return;
    };
    let (mut session, store) = pool_session(21, &pak);
    let source = pvz_asset::ResourceSource {
        pak: store.pak(),
        dir: None,
    };
    assert!(
        session.load_particle_definitions(&source) > 0,
        "the pak carries the particle definitions"
    );
    session.update_pool_effect();
    assert_eq!(session.drain_particle_requests(), 1);
    let id = session
        .board
        .as_ref()
        .expect("board")
        .base
        .pool_sparkly_particle_id;
    assert_ne!(id, 0, "the spawn wrote mPoolSparklyParticleID");
    let system = |session: &AppSession| {
        session
            .particles
            .systems()
            .iter()
            .find(|system| system.id == id)
            .map(|system| system.dont_update)
    };
    session.update_particles();
    assert_eq!(system(&session), Some(false));
    session.board.as_mut().unwrap().base.ice_trap_counter = 5;
    session.update_particles();
    assert_eq!(system(&session), Some(true), "ice freezes the sparkles");
    session.board.as_mut().unwrap().base.ice_trap_counter = 0;
    session.update_particles();
    assert_eq!(system(&session), Some(false), "the thaw resumes them");
    session.scene = Scene::ZombiesWon;
    session.update_particles();
    assert_eq!(system(&session), Some(true), "the won cut scene freezes them");
}

#[test]
fn a_lawn_level_does_not_draw_the_pool_water() {
    let Some(pak) = pak() else {
        return;
    };
    let (mut session, mut store) = pool_session(1, &pak);
    let list = render::build_frame(&mut session, &mut store, canvas());
    let ids = ids_of(&list);
    assert!(!ids.iter().any(|id| id.contains("IMAGE_POOL")));
}
