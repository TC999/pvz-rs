//! Scene rendering: what each scene actually paints, in draw order.
//!
//! This is the assembly half of the render batch. `pvz-ui` decides *what* a
//! screen draws (rects, images, text) and `pvz-render` decides *how* a quad
//! becomes triangles; this module puts the two together for a scene and returns
//! one [`RenderList`] the app can submit.
//!
//! The draw order follows the C++:
//!
//! * the title screen -- `TitleScreen::Draw` (TitleScreen.cpp:85-210),
//! * the selector -- `GameSelector::Draw`, whose backdrop is the
//!   `SelectorScreen` reanimation (GameSelector.cpp:900-933),
//! * the board -- `Board::DrawBackdrop` (Board.cpp:5850-5901), background first
//!   and the sod roll on the first-playthrough tutorial levels.
//!
//! Everything here is headless: no wgpu, no winit. The app uploads whatever
//! textures the finished list references.

use pvz_core::enums::BackgroundType;
use pvz_render::{Canvas, RenderCanvas, RenderList};
use pvz_ui::widget::draw_tree;

use crate::assets::AssetStore;
use crate::scene::{AppSession, Scene};

/// ref: GameConstants.h:31 -- the board sits 220 px right of the canvas origin.
pub const BOARD_OFFSET: i32 = 220;

/// The reanimation that draws the selector backdrop.
/// // ref: GameSelector.cpp:80 mSelectorReanim
pub const SELECTOR_REANIM: &str = "reanim/SelectorScreen.reanim";

/// The image a background type paints. // ref: Board.cpp:5853-5866
pub fn background_image(background: BackgroundType) -> Option<&'static str> {
    match background {
        BackgroundType::Background1Day => Some("IMAGE_BACKGROUND1"),
        BackgroundType::Background2Night => Some("IMAGE_BACKGROUND2"),
        BackgroundType::Background3Pool => Some("IMAGE_BACKGROUND3"),
        BackgroundType::Background4Fog => Some("IMAGE_BACKGROUND4"),
        BackgroundType::Background5Roof => Some("IMAGE_BACKGROUND5"),
        _ => None,
    }
}

/// The images a scene needs decoded before it can be drawn.
///
/// The C++ loads a resource group when a screen is entered
/// (`PvzpLoadResources("LoaderBar")` and friends); the port decodes exactly the
/// ids the scene's draw path names.
pub fn scene_images(scene: Scene) -> Vec<&'static str> {
    let mut ids: Vec<&'static str> = vec!["IMAGE_BLANK"];
    match scene {
        Scene::Title => {
            ids.extend([
                pvz_ui::title::IMAGE_TITLESCREEN,
                pvz_ui::title::IMAGE_PVZ_LOGO,
                pvz_ui::title::IMAGE_POPCAP_LOGO,
                pvz_ui::title::IMAGE_PARTNER_LOGO,
                pvz_ui::title::IMAGE_LOADBAR_DIRT,
                pvz_ui::title::IMAGE_LOADBAR_GRASS,
                pvz_ui::title::IMAGE_REANIM_SODROLLCAP,
            ]);
        }
        Scene::Selector => {}
        Scene::LevelIntro | Scene::SeedChoosing | Scene::Playing => {
            ids.extend([
                "IMAGE_BACKGROUND1",
                "IMAGE_BACKGROUND2",
                "IMAGE_BACKGROUND3",
                "IMAGE_BACKGROUND4",
                "IMAGE_BACKGROUND5",
                "IMAGE_BACKGROUND1UNSODDED",
                "IMAGE_SOD1ROW",
                "IMAGE_SOD3ROW",
            ]);
        }
        Scene::Overlay(_) => {}
    }
    ids
}

/// Build the draw list for one frame.
///
/// Textures the scene names are decoded on the spot (the store caches them), so
/// the first frame after a scene change may miss images and the next one is
/// complete -- the same lazy behaviour the C++ has.
pub fn build_frame(session: &AppSession, store: &mut AssetStore, canvas: Canvas) -> RenderList {
    // 1. decode whatever this scene draws. This has to happen before the sprite
    //    table is copied: a decoded image is what gives its sprite its pixel
    //    size, and a zero-sized sprite would emit a degenerate quad.
    for id in scene_images(session.scene) {
        store.ensure_resolved(id);
    }
    let background = session
        .board
        .as_ref()
        .map(|board| board.base.background)
        .unwrap_or(BackgroundType::Background1Day);
    if let Some(id) = background_image(background) {
        store.ensure_resolved(id);
    }

    // the screens that draw text need their glyph atlas decoded too
    if matches!(session.scene, Scene::Title) {
        store.ensure_font_decoded(pvz_ui::title::FONT_START_BUTTON);
    }

    // a scene that draws a reanimation must load it (and so register its image
    // ids) before the sprite table is copied below
    if session.scene == Scene::Selector {
        // ref: GameSelector.cpp:295 -- the backdrop plays its open animation once
        // and holds the last frame, so the doors are in place
        store.reanim_mut_with(
            SELECTOR_REANIM,
            "anim_open",
            pvz_reanim::ReanimLoopType::PlayOnceAndHold,
            30.0,
        );
    }

    // 2. mirror the store's sprite table into the list, so an id resolves to the
    //    same index the texture cache uses
    let mut list = RenderList::new();
    for sprite in store.sprites() {
        list.add_sprite(sprite.clone());
    }

    // 3. draw the scene
    match session.scene {
        Scene::Title => {
            let sprite_of = |id: &str| store.sprite_of(id);
            let sizes = |id: &str| store.size_of(id);
            let fonts = |id: &str| store.font(id);
            let mut rc = RenderCanvas::new(&mut list, canvas, &sprite_of, &sizes, &fonts);
            draw_tree(&session.title, &mut rc, (0, 0));
        }
        Scene::Selector => draw_selector(store, &mut list, canvas),
        Scene::LevelIntro | Scene::SeedChoosing | Scene::Playing => {
            draw_board(session, store, &mut list, canvas, background);
        }
        Scene::Overlay(_) => {
            // an overlay paints over the frozen scene; until those screens are
            // wired the backdrop stays as it was
        }
    }
    list
}

/// The selector backdrop reanimation. // ref: GameSelector.cpp:544-595
///
/// The C++ draws two render groups: group 1 is the "SelectorScreen_BG" layer
/// (the sky, the hills and the lawn) and is painted first, then the normal group
/// (the wooden signs, the buttons and the shadows) on top.
fn draw_selector(store: &mut AssetStore, list: &mut RenderList, canvas: Canvas) {
    let Some(reanim) = store.reanim_mut(SELECTOR_REANIM) else {
        return;
    };
    // ref: 551 -- DrawRenderGroup(g, 1) before the normal group
    let background = reanim.draw_commands(1);
    let foreground = reanim.draw_commands(pvz_reanim::RENDER_GROUP_NORMAL);
    let sprite_of = |id: &str| store.sprite_of(id);
    pvz_render::build_reanim_list(
        list,
        &background,
        &sprite_of,
        &canvas,
        pvz_render::DrawMode::Normal,
    );
    pvz_render::build_reanim_list(
        list,
        &foreground,
        &sprite_of,
        &canvas,
        pvz_render::DrawMode::Normal,
    );
}

/// The board backdrop plus the sod roll. // ref: Board.cpp:5850-5901
fn draw_board(
    session: &AppSession,
    store: &mut AssetStore,
    list: &mut RenderList,
    canvas: Canvas,
    background: BackgroundType,
) {
    let first_time_tutorial = session
        .board
        .as_ref()
        .map(|board| board.base.level == 1)
        .unwrap_or(false);
    let sod_position = session
        .cutscene
        .as_ref()
        .map(|cutscene| cutscene.durations.sod_position)
        .unwrap_or(1000);

    if first_time_tutorial {
        // ref: 5868-5873 -- the unsodded lawn, then the sod rolling over it
        push_image_at(
            store,
            list,
            canvas,
            "IMAGE_BACKGROUND1UNSODDED",
            -BOARD_OFFSET,
            0,
        );
        let width = animate_sod(sod_position, 773);
        if width > 0 {
            let Some(height) = store.size_of("IMAGE_SOD1ROW").map(|(_, h)| h) else {
                return;
            };
            push_image_rect_at(
                store,
                list,
                canvas,
                "IMAGE_SOD1ROW",
                239 - BOARD_OFFSET,
                265,
                [0, 0, width, height as i32],
            );
        }
        return;
    }

    if let Some(id) = background_image(background) {
        push_image_at(store, list, canvas, id, -BOARD_OFFSET, 0);
    }
}

/// ref: PvzpAnimateCurve(0, 1000, sodPosition, 0, maxWidth, CURVE_LINEAR)
fn animate_sod(sod_position: i32, max_width: i32) -> i32 {
    if sod_position <= 0 {
        return 0;
    }
    if sod_position >= 1000 {
        return max_width;
    }
    max_width * sod_position / 1000
}

fn push_image_at(
    store: &AssetStore,
    list: &mut RenderList,
    canvas: Canvas,
    id: &str,
    x: i32,
    y: i32,
) {
    let Some(sprite) = store.sprite_of(id) else {
        return;
    };
    pvz_render::push_image(
        list,
        sprite,
        &canvas,
        x as f32,
        y as f32,
        [1.0, 1.0, 1.0],
        1.0,
    );
}

fn push_image_rect_at(
    store: &AssetStore,
    list: &mut RenderList,
    canvas: Canvas,
    id: &str,
    x: i32,
    y: i32,
    src: [i32; 4],
) {
    let Some(sprite) = store.sprite_of(id) else {
        return;
    };
    pvz_render::push_image_rect(
        list,
        sprite,
        &canvas,
        x as f32,
        y as f32,
        src,
        [1.0, 1.0, 1.0],
        1.0,
    );
}
