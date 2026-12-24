//! The doom-shroom crater art in the board draw list.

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

fn board_session(pak: &Path) -> (AssetStore, AppSession) {
    let store = AssetStore::open(Some(pak));
    let mut session = AppSession::new(None, false, false);
    session.scene = Scene::Playing;
    session.pre_new_game();
    session.scene = Scene::Playing;
    (store, session)
}

fn drawn_ids(list: &pvz_render::RenderList) -> Vec<String> {
    list.batches
        .iter()
        .filter_map(|batch| list.batch_sprite(batch).map(|sprite| sprite.id.clone()))
        .collect()
}

#[test]
fn the_crater_draws_its_day_and_fading_images() {
    let Some(pak) = pak() else {
        return;
    };
    let (mut store, mut session) = board_session(&pak);
    let board = session.board.as_mut().expect("the board is up");
    let id = board.add_a_crater(2, 2).expect("crater slot");
    board
        .grid_items
        .get_at_mut(id.index())
        .expect("crater")
        .grid_item_counter = 18000;

    // frame 1 preloads the crater art; frame 2 draws it
    let _ = render::build_frame(&mut session, &mut store, canvas());
    let list = render::build_frame(&mut session, &mut store, canvas());
    let ids = drawn_ids(&list);
    assert!(
        ids.iter().any(|id| id == "IMAGE_CRATER"),
        "a fresh day crater draws IMAGE_CRATER, got {ids:?}"
    );

    // below 9000 ticks the crater switches to its fading art (GridItem.cpp:305-308)
    session
        .board
        .as_mut()
        .expect("board")
        .grid_items
        .get_at_mut(id.index())
        .expect("crater")
        .grid_item_counter = 100;
    let list = render::build_frame(&mut session, &mut store, canvas());
    let ids = drawn_ids(&list);
    assert!(
        ids.iter().any(|id| id == "IMAGE_CRATER_FADING"),
        "a fading day crater draws IMAGE_CRATER_FADING, got {ids:?}"
    );
}
