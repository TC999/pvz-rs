//! Scene assembly against the user's real main.pak (skipped when absent).
//!
//! These pin the contract the window shell relies on: a scene produces a render
//! list whose sprites all have a decoded texture, and the draw order matches the
//! C++ (backdrop first, UI on top).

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

#[test]
fn the_title_screen_draws_its_backdrop_logo_bar_and_label() {
    let Some(pak) = pak() else {
        return;
    };
    let mut store = AssetStore::open(Some(&pak));
    let mut session = AppSession::new(None, false, false);

    // drive the real state machine until the loader screen is up
    session.title.mark_drawn();
    session.title.loader_screen_loaded = true;
    for _ in 0..400 {
        session.title.update(1.0);
    }
    session.title.finish_loading();
    for _ in 0..600 {
        session.title.update(1.0);
    }
    assert!(session.title.bar.is_full());
    assert_eq!(session.title.button_label, "[CLICK_TO_START]");

    let list = render::build_frame(&session, &mut store, canvas());

    // ref: TitleScreen.cpp:159-204 -- backdrop, logo, dirt, grass, then the
    // label's glyphs
    let ids: Vec<&str> = list
        .batches
        .iter()
        .map(|batch| list.sprites[batch.sprite as usize].id.as_str())
        .collect();
    assert_eq!(ids.first(), Some(&"IMAGE_TITLESCREEN"));
    assert!(ids.contains(&"IMAGE_PVZ_LOGO"));
    assert!(ids.contains(&"IMAGE_LOADBAR_DIRT"));
    assert!(ids.contains(&"IMAGE_LOADBAR_GRASS"));
    // 14 characters in "[CLICK_TO_START]" -- one glyph quad each
    let glyph_quads: usize = list
        .batches
        .iter()
        .filter(|batch| {
            list.sprites[batch.sprite as usize]
                .id
                .starts_with("FONTIMAGE:FONT_BRIANNETOD16")
        })
        .map(|batch| batch.quads.len())
        .sum();
    assert_eq!(glyph_quads, "[CLICK_TO_START]".chars().count());

    // every sprite the list references has a texture the app can upload
    for batch in &list.batches {
        assert!(
            store.texture(batch.sprite).is_some(),
            "batch sprite {} has no texture",
            batch.sprite
        );
    }
}

#[test]
fn the_selector_draws_the_backdrop_animation_in_two_render_groups() {
    let Some(pak) = pak() else {
        return;
    };
    let mut store = AssetStore::open(Some(&pak));
    let mut session = AppSession::new(None, false, false);
    session.scene = Scene::Selector;

    let list = render::build_frame(&session, &mut store, canvas());
    assert!(!list.is_empty(), "the selector backdrop must draw");

    let ids: Vec<&str> = list
        .batches
        .iter()
        .map(|batch| list.sprites[batch.sprite as usize].id.as_str())
        .collect();
    // ref: GameSelector.cpp:551/554 -- group 1 (the "SelectorScreen_BG" sky)
    // paints before the normal group (the signs)
    let sky = ids
        .iter()
        .position(|id| *id == "IMAGE_REANIM_SELECTORSCREEN_BG")
        .expect("the sky track draws");
    let sign = ids
        .iter()
        .position(|id| *id == "IMAGE_REANIM_SELECTORSCREEN_STARTADVENTURE_BUTTON1")
        .expect("the start-adventure sign draws");
    assert!(sky < sign, "the backdrop group must come first");
}

#[test]
fn the_board_draws_the_level_backdrop() {
    let Some(pak) = pak() else {
        return;
    };
    let mut store = AssetStore::open(Some(&pak));
    let mut session = AppSession::new(None, false, false);
    session.pre_new_game();
    session.scene = Scene::Playing;

    let list = render::build_frame(&session, &mut store, canvas());
    assert_eq!(list.quad_count(), 1, "level 1 draws the unsodded lawn only");
    let id = &list.sprites[list.batches[0].sprite as usize].id;
    assert_eq!(id, "IMAGE_BACKGROUND1UNSODDED");
}

#[test]
fn a_scene_with_no_pak_draws_nothing_and_does_not_panic() {
    let mut store = AssetStore::empty();
    let session = AppSession::new(None, false, false);
    let list = render::build_frame(&session, &mut store, canvas());
    assert!(list.is_empty());
}
