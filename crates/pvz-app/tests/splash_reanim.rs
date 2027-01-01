//! One-shot REANIM_SPLASH reanimations the plant logic queues (the squash
//! drowning in the pool, the tangle kelp's big splash).
//!
//! ref: Plant::UpdateSquash (Plant.cpp:1555), Plant::UpdateTanglekelp (1247)
//! and Board::DrawGameObjects (6191-6204).

use std::path::Path;

use pvz_app::assets::AssetStore;
use pvz_app::render;
use pvz_app::scene::{AppSession, Scene};
use pvz_core::reanim_defs;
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

fn board_session(pak: &Path) -> (AssetStore, AppSession) {
    let store = AssetStore::open(Some(pak));
    let mut session = AppSession::new(None, false, false);
    session.scene = Scene::Playing;
    session.pre_new_game();
    session.scene = Scene::Playing;
    (store, session)
}

#[test]
fn a_splash_reanim_draws_then_retires() {
    let Some(pak) = pak() else {
        return;
    };
    let (mut store, mut session) = board_session(&pak);
    let board = session.board.as_mut().expect("the board is up");
    board.add_splash_reanim(300.0, 400.0, 12345, 1.3, 1.3);
    assert_eq!(board.splash_reanims.len(), 1);
    let entry = board.splash_reanims[0].clone();
    let path = reanim_defs::reanim_file(reanim_defs::ReanimationType::ReanimSplash)
        .expect("the splash reanimation file");
    let key = format!("{}#splash:{}", path, entry.id);

    let _ = render::build_frame(&mut session, &mut store, canvas());
    let Some(inst) = store.reanim_instance_by_key(&key) else {
        panic!("the splash instance was not spawned");
    };
    assert_eq!(inst.loop_type, pvz_reanim::ReanimLoopType::PlayOnce);
    assert_eq!(inst.current_layer(), None, "the whole definition plays");

    let art: Vec<String> = store
        .reanim_instance_by_key(&key)
        .expect("the splash instance")
        .definition
        .tracks
        .iter()
        .flat_map(|t| t.transforms.iter().filter_map(|tr| tr.image.clone()))
        .collect();
    let list = render::build_frame(&mut session, &mut store, canvas());
    let drawn: Vec<String> = list
        .batches
        .iter()
        .filter_map(|batch| list.batch_sprite(batch).map(|sprite| sprite.id.clone()))
        .collect();
    assert!(
        art.iter().any(|id| drawn.contains(id)),
        "the splash animation draws its own art, got {drawn:?}"
    );

    let mut ticks = 0;
    while store
        .reanim_instance_by_key(&key)
        .is_some_and(|inst| !inst.dead)
        && ticks < 2000
    {
        store.update_reanim_instances(false);
        ticks += 1;
    }
    assert!(store
        .reanim_instance_by_key(&key)
        .is_some_and(|inst| inst.dead));
    assert!(ticks > 0 && ticks < 2000);

    let board = session.board.as_mut().expect("the board is up");
    store.retire_splash_reanims(board);
    assert!(board.splash_reanims.is_empty());
    assert!(store.reanim_instance_by_key(&key).is_none());
}
