// SPDX-License-Identifier: LGPL-3.0-or-later
//! One-shot effect reanimations the digger logic queues (the rising dirt at
//! 24 fps and the attached surprise mark).

use std::path::Path;

use pvz_app::assets::AssetStore;
use pvz_app::render;
use pvz_app::scene::{AppSession, Scene};
use pvz_core::reanim_defs::{self, ReanimationType};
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
fn the_digger_dirt_reanim_draws_then_retires() {
    let Some(pak) = pak() else {
        return;
    };
    let (mut store, mut session) = board_session(&pak);
    let board = session.board.as_mut().expect("the board is up");
    // ref: Zombie::UpdateZombieDigger (Zombie.cpp:2729-2730) --
    // AddReanimation(x, y, order, REANIM_DIGGER_DIRT) with mAnimRate = 24
    board.add_effect_reanim(ReanimationType::ReanimDiggerDirt, 300.0, 400.0, 12345, 2.0);
    assert_eq!(board.effect_reanims.len(), 1);
    let entry = board.effect_reanims[0].clone();
    let path = reanim_defs::reanim_file(ReanimationType::ReanimDiggerDirt)
        .expect("the dirt reanimation file");
    let key = format!("{}#effect:{}", path, entry.id);

    let _ = render::build_frame(&mut session, &mut store, canvas());
    let Some(inst) = store.reanim_instance_by_key(&key) else {
        panic!("the dirt reanimation instance was not spawned");
    };
    // ref: Reanimation constructor default REANIM_PLAY_ONCE; the C++ overrides
    // the definition's 12 fps with 24 (rate factor 2.0)
    assert_eq!(inst.loop_type, pvz_reanim::ReanimLoopType::PlayOnce);
    assert!(
        (inst.anim_rate - 24.0).abs() < 1e-3,
        "rate {}",
        inst.anim_rate
    );
    assert_eq!(inst.current_layer(), None, "the whole definition plays");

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
    store.retire_effect_reanims(board);
    assert!(board.effect_reanims.is_empty());
    assert!(store.reanim_instance_by_key(&key).is_none());
}
