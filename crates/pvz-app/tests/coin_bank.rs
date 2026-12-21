//! The coin-bank plaque drawn after money is collected.
//! // ref: Board::DrawUICoinBank (Board.cpp:7197-7222)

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

fn drawn_ids(list: &pvz_render::RenderList) -> Vec<String> {
    list.batches
        .iter()
        .filter_map(|batch| list.batch_sprite(batch).map(|s| s.id.clone()))
        .collect()
}

#[test]
fn the_coin_bank_plaque_shows_while_its_fade_timer_runs() {
    let Some(pak) = pak() else {
        return;
    };
    let mut store = AssetStore::open(Some(&pak));
    let mut session = AppSession::new(None, false, false);
    session.scene = Scene::Playing;
    session.pre_new_game();
    session.scene = Scene::Playing;
    let mut player = pvz_core::save::player::PlayerInfo::new();
    player.coins = 42;
    session.player = Some(player);
    session
        .board
        .as_mut()
        .expect("the board is up")
        .base
        .coin_bank_fade_count = 1000;

    // first frame decodes the plaque art, the second paints it
    let _ = render::build_frame(&mut session, &mut store, canvas());
    let list = render::build_frame(&mut session, &mut store, canvas());
    let ids = drawn_ids(&list);
    assert!(
        ids.iter().any(|id| id == "IMAGE_COINBANK"),
        "the balance plaque draws, got {ids:?}"
    );

    // a zero counter hides the plaque (Board.cpp:7202-7203)
    session
        .board
        .as_mut()
        .expect("the board is up")
        .base
        .coin_bank_fade_count = 0;
    let list = render::build_frame(&mut session, &mut store, canvas());
    let ids = drawn_ids(&list);
    assert!(
        !ids.iter().any(|id| id == "IMAGE_COINBANK"),
        "the plaque hides when the timer is empty, got {ids:?}"
    );
}
