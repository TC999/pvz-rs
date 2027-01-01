//! Scene assembly against the user's real main.pak (skipped when absent).
//!
//! These pin the contract the window shell relies on: a scene produces a render
//! list whose sprites all have a decoded texture, and the draw order matches the
//! C++ (backdrop first, UI on top).

use std::path::Path;

use pvz_app::assets::AssetStore;
use pvz_app::render;
use pvz_app::scene::{AppSession, Scene};
use pvz_reanim as reanim;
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

    let list = render::build_frame(&mut session, &mut store, canvas());

    // ref: TitleScreen.cpp:159-204 -- backdrop, logo, dirt, grass, then the
    // label's glyphs
    let ids: Vec<&str> = list
        .batches
        .iter()
        .filter_map(|batch| list.batch_sprite(batch).map(|sprite| sprite.id.as_str()))
        .collect();
    assert_eq!(ids.first(), Some(&"IMAGE_TITLESCREEN"));
    assert!(ids.contains(&"IMAGE_PVZ_LOGO"));
    assert!(ids.contains(&"IMAGE_LOADBAR_DIRT"));
    assert!(ids.contains(&"IMAGE_LOADBAR_GRASS"));
    // one glyph quad per character of the *translated* label: the state stores
    // the `[KEY]` marker and the draw path resolves it
    // (ref: TitleScreen.cpp:299 / 351, PvzpStringTranslate)
    let label = store.strings().translate(&session.title.button_label);
    assert!(!label.starts_with('['), "no raw marker on screen: {label}");
    let glyph_quads: usize = list
        .batches
        .iter()
        .filter(|batch| {
            list.batch_sprite(batch)
                .is_some_and(|sprite| sprite.id.starts_with("FONTIMAGE:FONT_BRIANNETOD16"))
        })
        .map(|batch| batch.quads.len())
        .sum();
    // some glyphs (the space, and any character the bitmap font lacks) emit no
    // quad, so the count is a lower bound rather than an exact match
    assert!(
        glyph_quads > 0 && glyph_quads <= label.chars().count(),
        "{glyph_quads} glyphs for {label:?}"
    );

    // every textured batch has a texture the app can upload; a solid batch needs
    // none (ref: Graphics::FillRect)
    for batch in &list.batches {
        let Some(sprite) = batch.sprite else {
            continue;
        };
        assert!(
            store.texture(sprite).is_some(),
            "batch sprite {sprite} has no texture"
        );
    }
}

#[test]
fn the_selector_clouds_paint_behind_the_gravestone() {
    let Some(pak) = pak() else {
        return;
    };
    let mut store = AssetStore::open(Some(&pak));
    let mut session = AppSession::new(None, false, false);
    session.scene = Scene::Selector;
    // let the backdrop open and the signs slide in
    for _ in 0..400 {
        let _ = render::build_frame(&mut session, &mut store, canvas());
        if let Some(reanim) = store.reanim_get_mut(render::SELECTOR_REANIM) {
            reanim.update();
        }
        store.update_reanim_instances(false);
    }
    let list = render::build_frame(&mut session, &mut store, canvas());
    let first_batch = |needle: &str| {
        list.batches.iter().position(|batch| {
            batch
                .sprite
                .and_then(|index| list.sprites.get(index as usize))
                .map(|sprite| sprite.id == needle)
                .unwrap_or(false)
        })
    };
    let sky = first_batch("IMAGE_REANIM_SELECTORSCREEN_BG").expect("the sky draws");
    let cloud = first_batch("IMAGE_REANIM_SELECTORSCREEN_CLOUD1")
        .or_else(|| first_batch("IMAGE_REANIM_SELECTORSCREEN_CLOUD2"))
        .expect("a cloud draws");
    let gravestone =
        first_batch("IMAGE_REANIM_SELECTORSCREEN_BG_RIGHT").expect("the gravestone draws");
    // ref: GameSelector.cpp:551-554 -- group 1 (the sky) then the clouds then
    // the normal group (the gravestone and the signs)
    assert!(sky < cloud, "the sky is under the clouds");
    assert!(
        cloud < gravestone,
        "the clouds must be behind the gravestone (cloud {cloud}, stone {gravestone})"
    );

    // Every cloud batch, not just the first one: the leaf/flower pass used to
    // call the instance draw unfiltered, which painted all six clouds a second
    // time *after* the normal group. Checking only the first occurrence hid
    // that -- the clouds reappeared over the tombstone.
    // ref: 552-553 draws the clouds once, before 554.
    let last_cloud = list
        .batches
        .iter()
        .enumerate()
        .filter(|(_, batch)| {
            batch
                .sprite
                .and_then(|index| list.sprites.get(index as usize))
                .is_some_and(|sprite| sprite.id.starts_with("IMAGE_REANIM_SELECTORSCREEN_CLOUD"))
        })
        .map(|(index, _)| index)
        .max()
        .expect("the clouds draw");
    assert!(
        last_cloud < gravestone,
        "no cloud may paint over the gravestone (last cloud {last_cloud}, stone {gravestone})"
    );

    // and each cloud is drawn exactly once per frame
    for cloud_id in [
        "IMAGE_REANIM_SELECTORSCREEN_CLOUD1",
        "IMAGE_REANIM_SELECTORSCREEN_CLOUD2",
        "IMAGE_REANIM_SELECTORSCREEN_CLOUD4",
        "IMAGE_REANIM_SELECTORSCREEN_CLOUD5",
        "IMAGE_REANIM_SELECTORSCREEN_CLOUD6",
        "IMAGE_REANIM_SELECTORSCREEN_CLOUD7",
    ] {
        let draws = list
            .batches
            .iter()
            .filter(|batch| {
                batch
                    .sprite
                    .and_then(|index| list.sprites.get(index as usize))
                    .is_some_and(|sprite| sprite.id == cloud_id)
            })
            .count();
        assert!(
            draws <= 1,
            "{cloud_id} must be drawn at most once per frame, drew {draws} times"
        );
    }
}

#[test]
fn the_selector_backdrop_splits_its_render_groups() {
    let Some(pak) = pak() else {
        return;
    };
    let mut store = AssetStore::open(Some(&pak));
    let mut session = AppSession::new(None, false, false);
    session.scene = Scene::Selector;
    let _ = render::build_frame(&mut session, &mut store, canvas());
    let reanim = store
        .reanim_get_mut(render::SELECTOR_REANIM)
        .expect("the backdrop loads");
    let groups: Vec<i32> = reanim
        .track_instances
        .iter()
        .map(|t| t.render_group)
        .collect();
    // ref: 296-298 -- the leaf and the flowers have their own instances, so
    // their tracks are hidden in the backdrop; the BG sheet is group 1
    assert!(
        groups.iter().any(|g| *g == pvz_reanim::RENDER_GROUP_HIDDEN),
        "the leaf/flower tracks are hidden"
    );
    assert!(
        groups
            .iter()
            .any(|g| *g == pvz_ui::selector::SELECTOR_BG_GROUP),
        "the BG sheet is its own group"
    );
}

#[test]
fn a_logic_tick_before_the_first_draw_keeps_the_selector_backdrop() {
    // Regression: the logic tick advances the selector backdrop, and it must
    // not be the thing that loads it. `AssetStore::reanim_mut` loads on first
    // use and picks `anim_idle`, which draws no background at all -- so a
    // tick that ran before the first draw left the selector without its sky,
    // hills and lawn.
    //
    // The clock runs on real time, so the very first tick can land before the
    // first frame. The backdrop's animation is the draw path's decision; the
    // tick only advances what is already playing.
    let Some(pak) = pak() else {
        return;
    };
    let mut store = AssetStore::open(Some(&pak));
    let mut session = AppSession::new(None, false, false);
    session.scene = Scene::Selector;

    // The tick runs first, exactly as the app's loop does when the clock
    // hands out a tick before the first redraw. This is the very call
    // `App::logic_tick` makes for the selector backdrop.
    store.advance_selector_backdrop(render::SELECTOR_REANIM);
    store.update_reanim_instances(false);

    let list = render::build_frame(&mut session, &mut store, canvas());

    // the backdrop plays `anim_open`, not the default `anim_idle`
    let layer = store
        .reanim_get_mut(render::SELECTOR_REANIM)
        .and_then(|reanim| reanim.current_layer().map(str::to_string));
    assert_eq!(
        layer.as_deref(),
        Some(pvz_ui::selector::SELECTOR_OPEN_ANIM),
        "the draw path owns the choice of animation"
    );

    // and the four background sheets are on the list
    let ids: Vec<&str> = list
        .batches
        .iter()
        .filter_map(|batch| list.batch_sprite(batch).map(|sprite| sprite.id.as_str()))
        .collect();
    for sheet in [
        "IMAGE_REANIM_SELECTORSCREEN_BG",
        "IMAGE_REANIM_SELECTORSCREEN_BG_CENTER",
        "IMAGE_REANIM_SELECTORSCREEN_BG_LEFT",
        "IMAGE_REANIM_SELECTORSCREEN_BG_RIGHT",
    ] {
        assert!(
            ids.contains(&sheet),
            "the backdrop sheet {sheet} is missing"
        );
    }
}

#[test]
fn the_achievements_pedestal_fits_on_the_canvas() {
    let Some(pak) = pak() else {
        return;
    };
    let mut store = AssetStore::open(Some(&pak));
    let mut session = AppSession::new(None, false, false);
    session.scene = Scene::Selector;
    let list = render::build_frame(&mut session, &mut store, canvas());
    let pedestal_id = "IMAGE_SELECTORSCREEN_ACHIEVEMENTS_PEDESTAL";
    let batch = list
        .batches
        .iter()
        .find(|batch| {
            batch
                .sprite
                .and_then(|index| list.sprites.get(index as usize))
                .map(|sprite| sprite.id == pedestal_id)
                .unwrap_or(false)
        })
        .expect("the pedestal draws");
    let quad = &batch.quads[0];
    // canvas space -> pixels, y down
    let to_px = |x: f32, y: f32| ((x + 1.0) * 0.5 * 800.0, (1.0 - y) * 0.5 * 600.0);
    let (_, top) = to_px(quad.quad.corners[0].0, quad.quad.corners[0].1);
    let (_, bottom) = to_px(quad.quad.corners[2].0, quad.quad.corners[2].1);
    let (top, bottom) = (top.min(bottom), top.max(bottom));
    // ref: 177 -- Resize(20, mHeight - pedestalH - 35); the art is 165 tall,
    // so the whole block sits above the 600 px canvas edge
    assert!(
        top >= 0.0,
        "the pedestal must not start off-screen (top {top})"
    );
    assert!(
        bottom <= 600.0 + 0.5,
        "the pedestal must not run past the canvas (bottom {bottom})"
    );
}

#[test]
fn hovering_the_selector_does_not_restart_its_animation() {
    let Some(pak) = pak() else {
        return;
    };
    let mut store = AssetStore::open(Some(&pak));
    let mut session = AppSession::new(None, false, false);
    session.scene = Scene::Selector;
    // let the intro finish and the signs settle
    for _ in 0..400 {
        let _ = render::build_frame(&mut session, &mut store, canvas());
        if let Some(reanim) = store.reanim_get_mut(render::SELECTOR_REANIM) {
            reanim.update();
        }
    }
    let before = {
        let reanim = store.reanim_get_mut(render::SELECTOR_REANIM).unwrap();
        (
            reanim.current_layer().map(str::to_string),
            reanim.anim_time,
            reanim.loop_count,
        )
    };
    assert_eq!(
        before.0.as_deref(),
        Some(pvz_ui::selector::SELECTOR_SIGN_ANIM)
    );

    // ref: TrackButton (936-945) only *reads* the track transforms. The port
    // used to go through reanim_mut_with, which restarted anim_open on every
    // mouse move.
    for _ in 0..20 {
        let reanim = store.reanim_get_mut(render::SELECTOR_REANIM).unwrap();
        let ft = reanim.frame_time();
        let _ = reanim
            .find_track_index("SelectorScreen_BG_Right")
            .map(|idx| reanim.current_transform(idx, &ft));
        if let Some(reanim) = store.reanim_get_mut(render::SELECTOR_REANIM) {
            reanim.update();
        }
    }
    let after = {
        let reanim = store.reanim_get_mut(render::SELECTOR_REANIM).unwrap();
        (
            reanim.current_layer().map(str::to_string),
            reanim.anim_time,
            reanim.loop_count,
        )
    };
    assert_eq!(
        after.0, before.0,
        "the hover probe must not switch the animation layer"
    );
    assert!(
        after.1 > before.1 || (after.1 == 1.0 && before.1 == 1.0),
        "the animation keeps running (before {}, after {})",
        before.1,
        after.1
    );
}

#[test]
fn the_selector_signs_slide_in_and_swap_on_hover() {
    let Some(pak) = pak() else {
        return;
    };
    let mut store = AssetStore::open(Some(&pak));
    let mut session = AppSession::new(None, false, false);
    session.scene = Scene::Selector;

    // ref: GameSelector.cpp:295 + 846 -- anim_open lands, then anim_sign
    let mut saw_sign = false;
    for _ in 0..200 {
        let _ = render::build_frame(&mut session, &mut store, canvas());
        if let Some(reanim) = store.reanim_get_mut(render::SELECTOR_REANIM) {
            reanim.update();
            if reanim.current_layer() == Some(pvz_ui::selector::SELECTOR_SIGN_ANIM) {
                saw_sign = true;
            }
        }
    }
    assert!(saw_sign, "the signs must slide in after the backdrop opens");

    // with the signs held, both are painted
    let plain2 = store.sprite_of("IMAGE_REANIM_SELECTORSCREEN_WOODSIGN2");
    let plain3 = store.sprite_of("IMAGE_REANIM_SELECTORSCREEN_WOODSIGN3");
    let list = render::build_frame(&mut session, &mut store, canvas());
    let used: Vec<u32> = list.batches.iter().filter_map(|b| b.sprite).collect();
    assert!(used.contains(&plain2.expect("woodsign2 art")));
    assert!(used.contains(&plain3.expect("woodsign3 art")));

    // ref: 932-933 -- hovering swaps in the pressed art
    let press2 = store.sprite_of("IMAGE_REANIM_SELECTORSCREEN_WOODSIGN2_PRESS");
    session.selector_hover = Some(pvz_ui::selector::SelectorButton::ChangeUser);
    let list = render::build_frame(&mut session, &mut store, canvas());
    let used: Vec<u32> = list.batches.iter().filter_map(|b| b.sprite).collect();
    assert!(used.contains(&press2.expect("pressed sign art")));
    assert!(
        !used.contains(&plain2.unwrap()),
        "the plain art is replaced"
    );

    let press3 = store.sprite_of("IMAGE_REANIM_SELECTORSCREEN_WOODSIGN3_PRESS");
    session.selector_hover = Some(pvz_ui::selector::SelectorButton::Zombatar);
    let list = render::build_frame(&mut session, &mut store, canvas());
    let used: Vec<u32> = list.batches.iter().filter_map(|b| b.sprite).collect();
    assert!(used.contains(&press3.expect("pressed zombatar art")));
    assert!(
        !used.contains(&plain3.unwrap()),
        "the plain art is replaced"
    );
}

/// The hover swap must keep the sign on screen.
///
/// The pressed wood-sign art is not named by the backdrop reanimation, so it is
/// only registered when the selector's resource group loads it (ref:
/// GameSelector.cpp:65-69). An undecoded sprite measures 0x0 and its quad is
/// degenerate: the cursor used to erase the very sign it was hovering.
#[test]
fn the_hovered_wood_sign_keeps_a_drawable_quad() {
    let Some(pak) = pak() else {
        return;
    };
    let mut store = AssetStore::open(Some(&pak));
    let mut session = AppSession::new(None, false, false);
    session.scene = Scene::Selector;

    // warm the selector up so the backdrop and its signs are on screen
    for _ in 0..200 {
        let _ = render::build_frame(&mut session, &mut store, canvas());
        if let Some(reanim) = store.reanim_get_mut(render::SELECTOR_REANIM) {
            reanim.update();
        }
    }

    for (sign, hover) in [
        (
            pvz_ui::selector::WoodSign::ChangeUser,
            pvz_ui::selector::SelectorButton::ChangeUser,
        ),
        (
            pvz_ui::selector::WoodSign::Zombatar,
            pvz_ui::selector::SelectorButton::Zombatar,
        ),
    ] {
        // the pressed art is decoded with the scene, before the hover happens
        let (press_w, press_h) = store
            .size_of(sign.press_image())
            .unwrap_or_else(|| panic!("{sign:?}: the pressed art must be decoded"));

        session.selector_hover = Some(hover);
        let list = render::build_frame(&mut session, &mut store, canvas());
        let mut quads = 0;
        for batch in &list.batches {
            let Some(sprite) = list.batch_sprite(batch) else {
                continue;
            };
            if sprite.id != sign.press_image() {
                continue;
            }
            for batched in &batch.quads {
                // the corners are already in NDC; map them back to canvas pixels
                let [bl, br, _, tl] = batched.quad.corners;
                let width = (br.0 - bl.0).abs() * canvas().width * 0.5;
                let height = (tl.1 - bl.1).abs() * canvas().height * 0.5;
                assert!(
                    width > press_w as f32 * 0.5 && height > press_h as f32 * 0.5,
                    "{sign:?} hovered: the pressed art drew a {width}x{height} quad \
                     (the sprite is {press_w}x{press_h})"
                );
                quads += 1;
            }
        }
        assert!(quads > 0, "{sign:?} hovered: the pressed art must be drawn");
    }
    session.selector_hover = None;
}

#[test]
fn the_selector_draws_the_backdrop_animation_in_two_render_groups() {
    let Some(pak) = pak() else {
        return;
    };
    let mut store = AssetStore::open(Some(&pak));
    let mut session = AppSession::new(None, false, false);
    session.scene = Scene::Selector;

    let list = render::build_frame(&mut session, &mut store, canvas());
    assert!(!list.is_empty(), "the selector backdrop must draw");

    let ids: Vec<&str> = list
        .batches
        .iter()
        .filter_map(|batch| list.batch_sprite(batch).map(|sprite| sprite.id.as_str()))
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

    let list = render::build_frame(&mut session, &mut store, canvas());
    // level 1 draws the unsodded lawn and the seed bank strip on top
    // (the C++ draws the bank from the UI layer after the backdrop)
    let ids: Vec<&str> = list
        .batches
        .iter()
        .filter_map(|batch| list.batch_sprite(batch).map(|sprite| sprite.id.as_str()))
        .collect();
    let lawn = ids
        .iter()
        .position(|id| *id == "IMAGE_BACKGROUND1UNSODDED")
        .expect("the unsodded lawn draws");
    let bank = ids
        .iter()
        .position(|id| *id == "IMAGE_SEEDBANK")
        .expect("the seed bank draws on top");
    assert!(lawn < bank, "the bank paints after the backdrop");
}

#[test]
fn a_scene_with_no_pak_draws_only_flat_fills_and_does_not_panic() {
    let mut store = AssetStore::empty();
    let mut session = AppSession::new(None, false, false);
    let list = render::build_frame(&mut session, &mut store, canvas());

    // ref: TitleScreen.cpp:89-101 -- before the first paint the screen is a
    // black fill, which needs no asset at all, so a pak-less build still draws
    // something instead of crashing on a missing texture.
    assert_eq!(list.batches.len(), 1);
    assert_eq!(list.batches[0].sprite, None, "the backdrop is a flat fill");
    assert_eq!(list.quad_count(), 1);
}

#[test]
fn the_selector_draws_its_decorations_and_buttons() {
    let Some(pak) = pak() else {
        return;
    };
    let mut store = AssetStore::open(Some(&pak));
    let mut session = AppSession::new(None, false, false);
    session.scene = Scene::Selector;
    // let the backdrop animation finish so the clouds sit at their anchors
    if let Some(reanim) = store.reanim_mut_with(
        pvz_app::render::SELECTOR_REANIM,
        "anim_open",
        pvz_reanim::ReanimLoopType::PlayOnceAndHold,
        30.0,
    ) {
        for _ in 0..2400 {
            reanim.update();
        }
    }

    let list = render::build_frame(&mut session, &mut store, canvas());

    let ids: Vec<&str> = list
        .batches
        .iter()
        .filter_map(|batch| list.batch_sprite(batch).map(|sprite| sprite.id.as_str()))
        .collect();
    // the four static buttons ride the screen: store / almanac / zen garden /
    // achievements pedestal (GameSelector.cpp 266-279 + TrackButton 923)
    for id in [
        "IMAGE_SELECTORSCREEN_STORE",
        "IMAGE_SELECTORSCREEN_ALMANAC",
        "IMAGE_SELECTORSCREEN_ZENGARDEN",
        "IMAGE_SELECTORSCREEN_ACHIEVEMENTS_PEDESTAL",
        "IMAGE_SELECTORSCREEN_OPTIONS1",
        "IMAGE_SELECTORSCREEN_HELP1",
        "IMAGE_SELECTORSCREEN_QUIT1",
    ] {
        assert!(
            ids.contains(&id),
            "{id} must draw on the selector (got {:?})",
            ids
        );
    }
}

#[test]
fn the_selector_spawns_its_cloud_leaf_and_flower_instances() {
    let Some(pak) = pak() else {
        return;
    };
    let mut store = AssetStore::open(Some(&pak));
    let mut session = AppSession::new(None, false, false);
    session.scene = Scene::Selector;
    render::build_frame(&mut session, &mut store, canvas());

    // six clouds + one leaf + three flowers // ref: 305-336
    let keys = store.reanim_instance_keys(pvz_app::render::SELECTOR_REANIM);
    let clouds = keys.iter().filter(|k| k.contains("anim_cloud")).count();
    assert_eq!(clouds, 6, "six cloud instances");
    assert!(keys.iter().any(|k| k.ends_with("#leaf")), "the leaf");
    let flowers = keys.iter().filter(|k| k.contains("flower")).count();
    assert_eq!(flowers, 3, "three flower instances");
}
/// The welcome name belongs inside the "if this is not you" board, centred.
///
/// Two separate bugs put it under the zombatar sign instead:
///
/// 1. the selector never set `mFrameBasePose` (GameSelector.cpp:301-303), so
///    `woodsign1`'s attachment overlay still carried the whole `anim_sign` slide
///    and pushed the text ~173 px down;
/// 2. the selector scene never decoded `FONT_BRIANNETOD16`, so every glyph quad
///    resolved to no sprite and the name vanished entirely.
///
/// The assertion is geometric: the name's glyph quads must land inside the
/// `woodsign1` quad, and their centre must be the sign's centre.
#[test]
fn the_welcome_name_centres_inside_the_wood_sign() {
    use pvz_core::save::player::PlayerInfo;

    let Some(pak) = pak() else {
        return;
    };
    let mut store = AssetStore::open(Some(&pak));
    let mut player = PlayerInfo::new();
    player.name = "114514191981".to_string();
    let mut session = AppSession::new(Some(player), false, false);
    session.scene = Scene::Selector;

    // warm the selector up until `anim_sign` has landed
    for _ in 0..400 {
        let _ = render::build_frame(&mut session, &mut store, canvas());
        if let Some(reanim) = store.reanim_get_mut(render::SELECTOR_REANIM) {
            reanim.update();
        }
    }
    assert!(
        session.selector_landed,
        "the signs must have slid in before the name draws"
    );

    // ref: GameSelector.cpp:301-303 -- the signs' base pose is anim_sign's last
    // frame; without it the attachment matrix carries the whole slide
    let (base_pose, sign_layer) = {
        let reanim = store.reanim_get_mut(render::SELECTOR_REANIM).unwrap();
        (
            reanim.frame_base_pose,
            reanim.current_layer().map(str::to_string),
        )
    };
    assert_eq!(
        sign_layer.as_deref(),
        Some(pvz_ui::selector::SELECTOR_SIGN_ANIM),
        "the sign animation is the one the base pose refers to"
    );
    assert!(
        base_pose > 0,
        "mFrameBasePose must be set (got {base_pose})"
    );

    let list = render::build_frame(&mut session, &mut store, canvas());
    // NDC -> canvas pixels
    let to_px = |c: (f32, f32)| {
        (
            (c.0 + 1.0) / 2.0 * canvas().width,
            (1.0 - c.1) / 2.0 * canvas().height,
        )
    };
    let bounds = |corners: Vec<(f32, f32)>| {
        let (mut x0, mut x1) = (f32::MAX, f32::MIN);
        let (mut y0, mut y1) = (f32::MAX, f32::MIN);
        let mut seen = false;
        for corner in corners {
            let (x, y) = to_px(corner);
            x0 = x0.min(x);
            x1 = x1.max(x);
            y0 = y0.min(y);
            y1 = y1.max(y);
            seen = true;
        }
        seen.then_some((x0, x1, y0, y1))
    };

    let mut sign_corners = Vec::new();
    let mut glyph_corners = Vec::new();
    for batch in &list.batches {
        let Some(sprite) = list.batch_sprite(batch) else {
            continue;
        };
        if sprite.id == "IMAGE_REANIM_SELECTORSCREEN_WOODSIGN1" {
            for q in &batch.quads {
                sign_corners.extend(q.quad.corners);
            }
        } else if sprite.id.starts_with("FONTIMAGE") {
            for q in &batch.quads {
                glyph_corners.extend(q.quad.corners);
            }
        }
    }

    let (sx0, sx1, sy0, sy1) = bounds(sign_corners).expect("the welcome sign must draw");
    let (gx0, gx1, gy0, gy1) = bounds(glyph_corners).expect("the welcome name must draw");

    // inside the sign, on both axes
    assert!(
        gx0 >= sx0 && gx1 <= sx1 && gy0 >= sy0 && gy1 <= sy1,
        "the name must sit inside the sign: name x[{gx0},{gx1}] y[{gy0},{gy1}] vs sign x[{sx0},{sx1}] y[{sy0},{sy1}]"
    );

    // ref: 591 -- `170.5 - StringWidth/2`, i.e. the text is centred on the sign
    let name_centre = (gx0 + gx1) / 2.0;
    let sign_centre = (sx0 + sx1) / 2.0;
    assert!(
        (name_centre - sign_centre).abs() <= 3.0,
        "the name centre {name_centre} must match the sign centre {sign_centre}"
    );

    // it sits in the recessed board *below* the painted "WELCOME BACK," line,
    // not over it: the name's top is past the sign's vertical middle
    assert!(
        gy0 > sy0 + (sy1 - sy0) * 0.5,
        "the name belongs on the lower board (name top {gy0}, sign {sy0}..{sy1})"
    );
}

/// The zombie hand rises on top of every other selector sprite: once a mode
/// door is pressed it is the last thing the scene paints, so neither the doors,
/// the level numbers nor the welcome name cover it.
/// // ref: GameSelector.cpp:670-674 -- the C++ draws the hand in DrawOverlay,
/// after the normal group, so it wins the overlap.
#[test]
fn the_zombie_hand_draws_on_top_of_the_selector() {
    let Some(pak) = pak() else {
        return;
    };
    let mut store = AssetStore::open(Some(&pak));
    let mut session = AppSession::new(None, false, false);
    session.scene = Scene::Selector;
    session.starting_game = true;
    session.starting_game_counter = 5;
    store.spawn_zombie_hand();

    // the hand's sprite ids, resolved from its own definition
    let hand_images: Vec<String> = {
        let hand = store
            .reanim_instance_by_key("reanim/Zombie_hand.reanim#zombie_hand")
            .expect("the hand instance");
        hand.definition
            .tracks
            .iter()
            .flat_map(|t| t.transforms.iter().filter_map(|tr| tr.image.clone()))
            .collect()
    };
    assert!(
        !hand_images.is_empty(),
        "the hand definition carries some art"
    );

    // advance the hand to a risen frame so it actually paints art. At anim_time 0
    // the hand is still below the grass line and every track frame is empty.
    for _ in 0..200 {
        if let Some(hand) = store.reanim_instance_by_key("reanim/Zombie_hand.reanim#zombie_hand") {
            hand.update();
        }
    }
    // ref: 1163 -- PLAY_ONCE_AND_HOLD: a fully-rise hand holds its last frame
    let hand_now_draws = {
        let hand = store
            .reanim_instance_by_key("reanim/Zombie_hand.reanim#zombie_hand")
            .expect("the hand instance");
        !hand
            .draw_commands(reanim::RENDER_GROUP_NORMAL)
            .iter()
            .filter_map(|c| c.image.as_deref())
            .collect::<Vec<_>>()
            .is_empty()
    };
    assert!(hand_now_draws, "a fully-risen hand must draw some art");

    let list = render::build_frame(&mut session, &mut store, canvas());

    // the very last batch that carries a sprite is a hand sprite
    let last_sprite_id = list
        .batches
        .iter()
        .rev()
        .filter_map(|b| list.batch_sprite(b).map(|s| s.id.clone()))
        .next()
        .expect("the scene draws at least one sprite");
    assert!(
        hand_images.contains(&last_sprite_id),
        "the hand must be the topmost sprite (got {last_sprite_id:?}, hand {hand_images:?})"
    );
}
/// The earned reel must reach the render list: the award's `Draw` swaps the
/// whole note for `DrawAchievements` while `mShowingAchievements` is up.
/// // ref: AwardScreen.cpp:295-296 + 599-624
#[test]
fn the_earned_reel_draws_over_the_award_note() {
    use pvz_core::save::player::PlayerInfo;

    let Some(pak) = pak() else {
        return;
    };
    let mut store = AssetStore::open(Some(&pak));
    let mut player = PlayerInfo::new();
    player.level = 20;
    player.finished_adventure = 1;
    player.earned_achievements[0] = true;
    let mut session = AppSession::new(Some(player), false, false);
    session.show_award_screen(pvz_core::enums::AwardType::AwardForlevel, &mut Vec::new());
    assert!(
        session
            .award
            .as_ref()
            .map(|a| a.showing_achievements)
            .unwrap_or(false),
        "an unshown achievement raises the reel"
    );

    let list = render::build_frame(&mut session, &mut store, canvas());
    let ids: Vec<String> = list
        .batches
        .iter()
        .filter_map(|batch| list.batch_sprite(batch).map(|s| s.id.clone()))
        .collect();
    assert!(
        ids.iter().any(|id| id == "IMAGE_CHALLENGE_BACKGROUND"),
        "the reel backdrop draws (got {ids:?})"
    );
    assert!(
        ids.iter().any(|id| id == "IMAGE_ACHEESEMENTS_ICONS"),
        "the achievement icon draws (got {ids:?})"
    );
}

/// A brand-new profile's 1-1 draws the *day* lawn with its first seed packet.
///
/// Repro: clicking Adventure on a second profile drew a pool lawn with six
/// mowers and an empty seed bank. The first-run route built a
/// `GAMEMODE_INTRO` board, which is the opening cinematic's pool backdrop
/// (Board.cpp:941), so the level never looked like 1-1. The bank was empty for
/// the same reason: that board's `IsAdventureMode()` answer is false, which
/// skipped the fixed-bank fill, and the chooser screen the level needed was
/// never built.
#[test]
fn a_fresh_profiles_1_1_draws_the_unsodded_day_lawn_and_its_packet() {
    use pvz_core::save::player::PlayerInfo;

    let Some(pak) = pak() else {
        return;
    };
    let mut store = AssetStore::open(Some(&pak));
    let mut player = PlayerInfo::new();
    player.name = "Penny".to_string();
    player.level = 1;
    let mut session = AppSession::new(Some(player), false, false);
    session.pre_new_game();
    // the intro's first frame is what the player sees, so draw that scene
    session.scene = Scene::LevelIntro;

    let list = render::build_frame(&mut session, &mut store, canvas());
    let ids: Vec<String> = list
        .batches
        .iter()
        .filter_map(|batch| list.batch_sprite(batch).map(|s| s.id.clone()))
        .collect();
    assert!(
        ids.iter().any(|id| id == "IMAGE_BACKGROUND1UNSODDED"),
        "1-1's unsodded day lawn draws (got {ids:?})"
    );
    assert!(
        !ids.iter().any(|id| id.contains("BACKGROUND3")),
        "the intro cinematic's pool backdrop must not stand in for 1-1 (got {ids:?})"
    );
    // ref: GetNumSeedsInBank + the fixed-bank fill -- one Peashooter packet
    let board = session.board.as_ref().unwrap();
    assert_eq!(board.seed_bank.num_packets, 1);
    assert_eq!(
        board.seed_packets[0].packet_type,
        pvz_core::enums::SeedType::SeedPeashooter
    );
    assert_eq!(
        (0..board.lawn_mowers.max_used_count())
            .filter(|index| board.lawn_mowers.get_at(*index).is_some())
            .count(),
        1,
        "the unsodded lawn fields a single mower"
    );
}

/// The opening cinematic draws its own pool lawn and the full-screen film.
///
/// ref: `CutScene::UpdateIntro`/`DrawIntro` (CutScene.cpp:2232-2310) -- the
/// intro board is the pool backdrop carrying a full garden and a horde, and the
/// film paints a black screen, the `[INTRO_PRESENTS]` line, the PVZ logo and the
/// fade on top of it. The port used to draw a bare "1-1" for this mode.
#[test]
fn the_intro_cinematic_draws_the_pool_lawn_and_the_film() {
    use pvz_core::save::player::PlayerInfo;

    let Some(pak) = pak() else {
        return;
    };
    let mut store = AssetStore::open(Some(&pak));
    let mut player = PlayerInfo::new();
    player.name = "Penny".to_string();
    player.level = 1;
    let mut session = AppSession::new(Some(player), false, false);
    session.game_mode = pvz_core::enums::GameMode::GamemodeIntro;
    session.pre_new_game();
    assert_eq!(session.scene, Scene::LevelIntro);
    // ref: 2236-2239 -- the film loads its own board on the first film tick
    // (mCutsceneTime == 10); before that the board is empty
    pvz_app::scene::tick(&mut session, 1.0, &mut Vec::new());

    // ref: 2267-2271 -- the first frame is black
    let frames = [
        (0, "black screen"),
        (3000, "presents line"),
        (5900, "logo"),
        (5900 + 50, "logo flash"),
        (11000, "fade out"),
    ];
    for (time, what) in frames {
        session.cutscene.as_mut().unwrap().cutscene_time = time;
        let list = render::build_frame(&mut session, &mut store, canvas());
        let ids: Vec<String> = list
            .batches
            .iter()
            .filter_map(|batch| list.batch_sprite(batch).map(|s| s.id.clone()))
            .collect();
        match time {
            0 => {
                // ref: 2267-2271 -- the first frame is a full-screen black
                // fill over the pool lawn (the backdrop is under the fill)
                let last = list.batches.last().expect("the first frame draws");
                assert!(last.sprite.is_none(), "{what}: the black screen is on top");
                let xs: Vec<f32> = last.quads[0]
                    .quad
                    .corners
                    .iter()
                    .map(|c| (c.0 + 1.0) * 0.5 * 800.0)
                    .collect();
                let (x0, x1) = (
                    xs.iter().cloned().fold(f32::INFINITY, f32::min),
                    xs.iter().cloned().fold(f32::NEG_INFINITY, f32::max),
                );
                assert!(
                    x0 <= 0.0 && x1 >= 800.0,
                    "{what}: the fill covers the whole frame (got {x0}..{x1})"
                );
            }
            3000 => {
                // ref: PickBackground 941-942 -- GAMEMODE_INTRO is a pool
                // board; the 1-1 tutorial dirt strip must not stand in for it
                assert!(
                    ids.iter().any(|id| id == "IMAGE_BACKGROUND3"),
                    "{what}: the cinematic board is the pool backdrop (got {ids:?})"
                );
                assert!(
                    ids.iter().any(|id| id == "IMAGE_PLANTSHADOW")
                        || ids.iter().any(|id| id.starts_with("IMAGE_REANIM_")),
                    "{what}: the garden is on the lawn (got {ids:?})"
                );
            }
            5900 | 5950 => assert!(
                ids.iter().any(|id| id == "IMAGE_PVZ_LOGO"),
                "{what}: the PVZ logo draws (got {ids:?})"
            ),
            _ => assert!(
                ids.iter().any(|id| id == "IMAGE_PLANTSHADOW"),
                "{what}: the lawn is still under the fade (got {ids:?})"
            ),
        }
    }

    // the cinematic's board really carries the garden and the horde
    let board = session.board.as_ref().unwrap();
    assert!(board.plants.max_used_count() > 20);
    assert_eq!(board.zombies.max_used_count(), 16);
}

/// The opening cinematic's screen flash is a real particle system driven by the
/// pak's `particles/ScreenFlash.xml`.
///
/// ref: CutScene.cpp:2244-2252 -- `PARTICLE_SCREEN_FLASH` at `TimeIntro_LogoEnd`.
/// It used to be a hand-rolled full-screen alpha ramp because the particle
/// system did not exist; now it is spawned and aged by the holder.
#[test]
fn the_intro_screen_flash_is_a_particle_system_from_the_pak() {
    use pvz_core::save::player::PlayerInfo;

    let Some(pak) = pak() else {
        return;
    };
    let mut store = AssetStore::open(Some(&pak));
    let mut player = PlayerInfo::new();
    player.name = "Penny".to_string();
    player.level = 1;
    let mut session = AppSession::new(Some(player), false, false);
    {
        let mut pak_interface = pvz_asset::PakInterface::new();
        pak_interface.add_pak_file(&pak).expect("the pak opens");
        let source = pvz_asset::ResourceSource {
            pak: Some(&pak_interface),
            dir: None,
        };
        let loaded = session.load_particle_definitions(&source);
        assert!(
            loaded > 50,
            "the pak ships the whole effect table, got {loaded}"
        );
    }
    session.game_mode = pvz_core::enums::GameMode::GamemodeIntro;
    session.pre_new_game();

    // run the film to the logo flash
    let mut events = Vec::new();
    let mut guard = 0;
    while session.particles.is_empty() && guard < 2000 {
        pvz_app::scene::tick(&mut session, 1.0, &mut events);
        session.update_particles();
        guard += 1;
    }
    assert!(
        !session.particles.is_empty(),
        "TimeIntro_LogoEnd spawns PARTICLE_SCREEN_FLASH"
    );
    assert_eq!(
        session.particles.particle_count(),
        1,
        "one full-screen particle"
    );

    // it draws as a full-screen tinted fill
    let list = render::build_frame(&mut session, &mut store, canvas());
    assert!(
        list.batches.iter().any(|batch| batch.sprite.is_none()),
        "the flash paints a flat fill"
    );

    // and the system ends by itself within the definition's SystemDuration
    let mut guard = 0;
    while !session.particles.is_empty() && guard < 200 {
        session.update_particles();
        guard += 1;
    }
    assert!(
        session.particles.is_empty(),
        "the flash system dies on schedule"
    );
    assert!(guard < 100, "SystemDuration 50 ends it, took {guard} ticks");
}

/// A planted seed spawns the dirt particle through the board's request queue.
///
/// ref: Board::DoPlantingEffects (Board.cpp:2027-2069) -> the logic queues an
/// `AddPvzpParticle`, `AppSession::drain_particle_requests` turns it into a real
/// system from `particles/Planting.xml`.
#[test]
fn planting_a_seed_spawns_the_dirt_particle_system() {
    let Some(pak) = pak() else {
        return;
    };
    let mut pak_interface = pvz_asset::PakInterface::new();
    pak_interface.add_pak_file(&pak).expect("the pak opens");
    let mut session = AppSession::new(None, false, false);
    {
        let source = pvz_asset::ResourceSource {
            pak: Some(&pak_interface),
            dir: None,
        };
        assert!(session.load_particle_definitions(&source) > 50);
    }
    session.game_mode = pvz_core::enums::GameMode::GamemodeAdventure;
    session.pre_new_game();
    let Some(board) = session.board.as_mut() else {
        return;
    };
    board.pending_particles.clear();
    pvz_core::gameplay::add_plant(
        board,
        2,
        2,
        pvz_core::enums::SeedType::SeedPeashooter,
        pvz_core::enums::SeedType::SeedNone,
    );
    assert_eq!(
        board.pending_particles.len(),
        1,
        "planting queues one effect"
    );

    assert_eq!(session.drain_particle_requests(), 1);
    assert!(!session.particles.is_empty(), "the dirt system is live");
    assert!(
        session.board.as_ref().unwrap().pending_particles.is_empty(),
        "the queue is drained"
    );

    // and it ages out on its own
    let mut guard = 0;
    while !session.particles.is_empty() && guard < 400 {
        session.update_particles();
        guard += 1;
    }
    assert!(session.particles.is_empty(), "the planting dust settles");
}

#[test]
fn the_continue_box_paints_over_the_saved_lawn() {
    // ref: LawnApp::TryLoadGame (382-399) -> DoContinueDialog -- a resumed level
    // keeps its lawn on screen and the box is the last thing painted.
    let Some(pak) = pak() else {
        return;
    };
    let mut store = AssetStore::open(Some(&pak));
    let mut session = AppSession::new(None, false, false);
    session.scene = Scene::Playing;
    session.pre_new_game();
    session.scene = Scene::Playing;
    session.game_mode = pvz_core::enums::GameMode::GamemodeAdventure;
    if let Some(board) = session.board.as_mut() {
        board.base.background = pvz_core::enums::BackgroundType::Background1Day;
    }
    session.open_continue_dialog();
    assert!(session.continue_dialog.is_some());

    // the first frame only resolves the dialog art inside the draw, and the
    // render list's sprite table is snapshotted before that
    let _ = render::build_frame(&mut session, &mut store, canvas());
    let list = render::build_frame(&mut session, &mut store, canvas());
    let ids: Vec<&str> = list
        .batches
        .iter()
        .filter_map(|batch| list.batch_sprite(batch).map(|sprite| sprite.id.as_str()))
        .collect();
    // a first-run 1-1 lawn still rolls its sod in, so either backdrop tile
    assert!(
        ids.contains(&"IMAGE_BACKGROUND1") || ids.contains(&"IMAGE_BACKGROUND1UNSODDED"),
        "the saved lawn paints behind the box"
    );
    assert!(
        ids.contains(&"IMAGE_DIALOG_TOPLEFT") && ids.contains(&"IMAGE_DIALOG_HEADER"),
        "the message box frame and its banner are painted"
    );
    // three plates: the restart one above, then continue / cancel
    assert!(
        ids.iter().filter(|id| **id == "IMAGE_BUTTON_LEFT").count() >= 3,
        "the box owns three stone plates"
    );
}

/// The film stays pinned to the screen while the board pans under it.
///
/// ref: `CutScene::DrawIntro` (2265-2310) runs inside the board widget's
/// `Translate(mX, mY)` frame and cancels it with `-mBoard->mX`/`-mBoard->mY`,
/// so the black screen, the presents line, the logo and the fade are in
/// *screen* space: only the lawn and the things on it move. Painting them with
/// the board offset (what the port used to do) both slid the film with the pan
/// and left the black screen starting at -mX, so it never covered the frame.
#[test]
fn the_intro_film_stays_pinned_while_the_board_pans() {
    use pvz_core::save::player::PlayerInfo;

    let Some(pak) = pak() else {
        return;
    };
    let mut store = AssetStore::open(Some(&pak));
    let mut player = PlayerInfo::new();
    player.name = "Penny".to_string();
    player.level = 1;
    let mut session = AppSession::new(Some(player), false, false);
    session.game_mode = pvz_core::enums::GameMode::GamemodeIntro;
    session.pre_new_game();

    // corners are in NDC; map x/y back to canvas pixels
    let to_px = |x: f32| (x + 1.0) * 0.5 * 800.0;
    let to_py = |y: f32| (1.0 - y) * 0.5 * 600.0;

    // ref: 2267-2271 -- the opening black screen covers (0, 0, 800, 600)
    session.cutscene.as_mut().unwrap().cutscene_time = 0;
    assert_eq!(
        session.board.as_ref().unwrap().offset_x,
        pvz_core::cutscene::BOARD_OFFSET,
        "the intro board starts offset by the house"
    );
    let list = render::build_frame(&mut session, &mut store, canvas());
    let black = list
        .batches
        .iter()
        .filter(|batch| batch.sprite.is_none())
        .flat_map(|batch| batch.quads.iter())
        .max_by(|a, b| {
            a.quad.corners[2]
                .1
                .partial_cmp(&b.quad.corners[2].1)
                .unwrap()
        })
        .expect("the first frame has a fill");
    let xs: Vec<f32> = black.quad.corners.iter().map(|c| to_px(c.0)).collect();
    let ys: Vec<f32> = black.quad.corners.iter().map(|c| to_py(c.1)).collect();
    let (x0, x1) = (
        xs.iter().cloned().fold(f32::INFINITY, f32::min),
        xs.iter().cloned().fold(f32::NEG_INFINITY, f32::max),
    );
    let (y0, y1) = (
        ys.iter().cloned().fold(f32::INFINITY, f32::min),
        ys.iter().cloned().fold(f32::NEG_INFINITY, f32::max),
    );
    assert!(
        x0.abs() < 1.0 && (x1 - 800.0).abs() < 1.0 && y0.abs() < 1.0 && (y1 - 600.0).abs() < 1.0,
        "the black screen must cover the whole frame, got ({x0}, {y0})..({x1}, {y1})"
    );

    // ref: 2296-2298 -- the logo is centred on `(400 - mX, 300 - mY)` inside
    // the translated frame, i.e. on the fixed screen centre; tick 7000 is
    // mid-pan, so a board-relative placement would show up as a 60 px shift
    let t = 7000;
    session.cutscene.as_mut().unwrap().cutscene_time = t;
    let offset = pvz_core::cutscene::intro_board_x(t);
    assert_ne!(offset, 0, "tick {t} is mid-pan");
    session.board.as_mut().unwrap().offset_x = offset;
    let list = render::build_frame(&mut session, &mut store, canvas());
    let logo = list
        .batches
        .iter()
        .find(|batch| {
            batch
                .sprite
                .and_then(|index| list.sprites.get(index as usize))
                .map(|sprite| sprite.id == "IMAGE_PVZ_LOGO")
                .unwrap_or(false)
        })
        .expect("the logo draws");
    let [a, b, _, _] = logo.quads[0].quad.corners;
    let (left, right) = (to_px(a.0), to_px(b.0));
    let centre = (left.min(right) + left.max(right)) * 0.5;
    assert!(
        (centre - 400.0).abs() < 1.5,
        "the logo is pinned to screen centre, got {centre}"
    );

    // and the lawn under it *is* panned: the pool backdrop sits at -220 + mX
    let lawn = list
        .batches
        .iter()
        .find(|batch| {
            batch
                .sprite
                .and_then(|index| list.sprites.get(index as usize))
                .map(|sprite| sprite.id == "IMAGE_BACKGROUND3")
                .unwrap_or(false)
        })
        .expect("the cinematic paints the pool backdrop");
    let [a, b, _, _] = lawn.quads[0].quad.corners;
    let (left, right) = (to_px(a.0), to_px(b.0));
    let lawn_x = left.min(right);
    assert!(
        (lawn_x - (-220.0 + offset as f32)).abs() < 2.0,
        "the lawn begins at -BOARD_OFFSET + mX, got {lawn_x}"
    );
}

/// Hovering a charged card prints the plant's name under the seed bank.
/// // ref: Board::UpdateToolTip (3349-3561) -- the port had no board-level
/// tooltip at all, so a card told the player nothing on hover.
#[test]
fn hovering_a_banked_card_shows_its_tooltip() {
    use pvz_core::enums::SeedType;

    let Some(pak) = pak() else {
        return;
    };
    let mut store = AssetStore::open(Some(&pak));
    let mut session = AppSession::new(None, false, false);
    session.scene = Scene::Playing;
    session.pre_new_game();
    session.scene = Scene::Playing;
    session.game_mode = pvz_core::enums::GameMode::GamemodeAdventure;

    // one charged, affordable peashooter in the first slot
    let (card_x, card_y, packet_y) = {
        let board = session.board.as_mut().unwrap();
        board.seed_bank.num_packets = 1;
        board.seed_packets[0].packet_type = SeedType::SeedPeashooter;
        board.seed_packets[0].imitater_type = SeedType::SeedNone;
        board.seed_packets[0].active = true;
        board.seed_packets[0].x = 85;
        board.seed_packets[0].y = 8;
        board.base.sun_money = 500;
        (
            85 + board.seed_bank.x + 20,
            8 + board.seed_bank.y + 20,
            8 + board.seed_bank.y,
        )
    };

    // a frame first: the tooltip fonts decode with it
    let _ = render::build_frame(&mut session, &mut store, canvas());
    session.pointer = (card_x, card_y);
    pvz_app::scene::tick_board_tooltip(&mut session, &store);
    assert!(session.board_tooltip.visible, "the box is up over the card");
    // ref: Plant::GetNameString -- the label is the plant's name, translated
    assert_eq!(
        session.board_tooltip.label,
        store.strings().translate("[PEASHOOTER]")
    );
    // ref: 3559-3560 -- centred on the card, 70 px below the bank
    assert_eq!(session.board_tooltip.y, packet_y + 70);
    assert!(session.board_tooltip.warning_text.is_empty());

    let glyphs = |list: &pvz_render::RenderList| -> usize {
        list.batches
            .iter()
            .filter(|batch| {
                list.batch_sprite(batch)
                    .is_some_and(|sprite| sprite.id.contains("PICO129"))
            })
            .map(|batch| batch.quads.len())
            .sum()
    };
    let with_tip = glyphs(&render::build_frame(&mut session, &mut store, canvas()));

    // off the bank again: the box hides and its glyphs go with it
    session.pointer = (400, 400);
    pvz_app::scene::tick_board_tooltip(&mut session, &store);
    assert!(!session.board_tooltip.visible);
    let without_tip = glyphs(&render::build_frame(&mut session, &mut store, canvas()));
    assert!(
        with_tip > without_tip,
        "the tooltip must paint its text: {with_tip} vs {without_tip} glyph quads"
    );
}

/// A recharging card paints a shade whose height is the cooldown that is left.
/// // ref: SeedPacket::Draw (SeedPacket.cpp:606-619) + DrawSeedPacket (550-562)
///
/// The shade used to cover the whole card for the entire recharge, so the card
/// never told the player how much of the cooldown remained.
#[test]
fn a_recharging_card_paints_its_remaining_cooldown() {
    use pvz_core::enums::SeedType;

    let Some(pak) = pak() else {
        return;
    };
    let mut store = AssetStore::open(Some(&pak));
    let mut session = AppSession::new(None, false, false);
    session.scene = Scene::Playing;
    session.pre_new_game();
    session.scene = Scene::Playing;
    session.game_mode = pvz_core::enums::GameMode::GamemodeAdventure;

    let mut shade_height = |percent_left: f32| -> f32 {
        {
            let board = session.board.as_mut().unwrap();
            board.seed_bank.num_packets = 1;
            board.seed_packets[0].packet_type = SeedType::SeedPeashooter;
            board.seed_packets[0].imitater_type = SeedType::SeedNone;
            board.seed_packets[0].refresh_time = 750;
            board.seed_packets[0].refresh_counter = (750.0 * (1.0 - percent_left)) as i32;
            board.seed_packets[0].refreshing = percent_left > 0.0;
            board.seed_packets[0].active = percent_left <= 0.0;
            board.seed_packets[0].x = 85;
            board.seed_packets[0].y = 8;
        }
        let list = render::build_frame(&mut session, &mut store, canvas());
        let to_py = |y: f32| (1.0 - y) * 0.5 * 600.0;
        let quads: Vec<_> = list
            .batches
            .iter()
            .filter(|batch| {
                list.batch_sprite(batch)
                    .is_some_and(|sprite| sprite.id == "IMAGE_SEEDS")
            })
            .flat_map(|batch| batch.quads.iter())
            // ref: 554 -- the shade redraws the card at Color(64,64,64)
            .filter(|quad| (quad.tint[0] - 0.25).abs() < 1e-6)
            .collect();
        if quads.is_empty() {
            return 0.0;
        }
        let corners = quads[0].quad.corners;
        (to_py(corners[3].1) - to_py(corners[0].1)).abs()
    };

    // ref: 550-552 -- 68 * percent + 2, so a full card is 70 px and half is 36
    let full = shade_height(1.0);
    let half = shade_height(0.5);
    let ready = shade_height(0.0);
    assert!((full - 70.0).abs() < 1.5, "a fresh cooldown, got {full}");
    assert!(
        (half - 36.0).abs() < 1.5,
        "half the cooldown left, got {half}"
    );
    assert_eq!(ready, 0.0, "a ready card is not shaded");
}

/// A charged card the wallet cannot pay for is still drawn greyed.
/// // ref: SeedPacket::Draw (SeedPacket.cpp:646-680) -- grayness 128 when
/// CanTakeSunMoney fails, even with no recharge shade left.
#[test]
fn an_unaffordable_ready_card_is_drawn_greyed() {
    use pvz_core::enums::SeedType;

    let Some(pak) = pak() else {
        return;
    };
    let mut store = AssetStore::open(Some(&pak));
    let mut session = AppSession::new(None, false, false);
    session.scene = Scene::Playing;
    session.pre_new_game();
    session.scene = Scene::Playing;
    session.game_mode = pvz_core::enums::GameMode::GamemodeAdventure;

    let grey_quads = |session: &mut AppSession, store: &mut AssetStore, sun: i32| -> usize {
        {
            let board = session.board.as_mut().unwrap();
            board.seed_bank.num_packets = 1;
            board.seed_packets[0].packet_type = SeedType::SeedPeashooter; // 100 sun
            board.seed_packets[0].imitater_type = SeedType::SeedNone;
            board.seed_packets[0].active = true;
            board.seed_packets[0].refreshing = false;
            board.seed_packets[0].refresh_time = 0;
            board.seed_packets[0].refresh_counter = 0;
            board.seed_packets[0].x = 85;
            board.seed_packets[0].y = 8;
            board.base.sun_money = sun;
        }
        let list = render::build_frame(session, store, canvas());
        let grey = 128.0 / 255.0;
        list.batches
            .iter()
            .filter(|batch| {
                list.batch_sprite(batch)
                    .is_some_and(|sprite| sprite.id == "IMAGE_SEEDS")
            })
            .flat_map(|batch| batch.quads.iter())
            .filter(|quad| (quad.tint[0] - grey).abs() < 1e-3)
            .count()
    };

    assert_eq!(
        grey_quads(&mut session, &mut store, 500),
        0,
        "affordable: full colour"
    );
    assert!(
        grey_quads(&mut session, &mut store, 50) > 0,
        "50 sun for a 100-sun card: the card must be greyed even though it is ready"
    );
}

/// A conveyor bank draws its packets in the belt window: the C++ sets
/// `ClipRect(90, 0, 501, BOARD_HEIGHT)` (SeedPacket.cpp:950), and the cards
/// slide in at `bank.x + packet.x + mOffsetX` (942-968).
#[test]
fn a_conveyor_bank_clips_its_sliding_cards_to_the_belt() {
    use pvz_core::constants::BOARD_HEIGHT;
    use pvz_core::enums::{GameMode, SeedType};
    use pvz_core::rect::Rect;

    let Some(pak) = pak() else {
        return;
    };
    let mut store = AssetStore::open(Some(&pak));
    let mut session = AppSession::new(None, false, false);
    session.scene = Scene::Playing;
    session.game_mode = GameMode::GamemodeChallengeShovel;
    session.pre_new_game();
    session.scene = Scene::Playing;
    session.game_mode = GameMode::GamemodeChallengeShovel;
    {
        let board = session.board.as_mut().unwrap();
        board.game_mode = GameMode::GamemodeChallengeShovel;
        board.seed_bank.num_packets = 1;
        board.seed_bank.width = 446;
        board.seed_bank.x = 10;
        board.seed_bank.y = 0;
        board.seed_packets[0].packet_type = SeedType::SeedPeashooter;
        board.seed_packets[0].imitater_type = SeedType::SeedNone;
        board.seed_packets[0].active = true;
        board.seed_packets[0].refreshing = false;
        board.seed_packets[0].refresh_time = 0;
        board.seed_packets[0].refresh_counter = 0;
        board.seed_packets[0].x = 91;
        board.seed_packets[0].y = 8;
        board.seed_packets[0].offset_x = 200;
        board.base.sun_money = 500;
    }

    let list = render::build_frame(&mut session, &mut store, canvas());
    let seeds: Vec<_> = list
        .batches
        .iter()
        .filter(|batch| {
            list.batch_sprite(batch)
                .is_some_and(|sprite| sprite.id == "IMAGE_SEEDS")
        })
        .collect();
    assert!(!seeds.is_empty(), "the conveyor card is drawn");
    assert!(
        seeds
            .iter()
            .any(|batch| { batch.clip == Some(Rect::new(10 + 90, 0, 501, BOARD_HEIGHT)) }),
        "the belt window becomes the batch scissor"
    );
    let to_px = |x: f32| (x + 1.0) * 400.0;
    let card = seeds
        .iter()
        .flat_map(|batch| batch.quads.iter())
        .find(|quad| (to_px(quad.quad.corners[3].0) - (10 + 91 + 200) as f32).abs() < 0.5)
        .expect("the card sits at bank.x + packet.x + offset_x");
    // 50 px card width
    assert!((to_px(card.quad.corners[1].0) - to_px(card.quad.corners[3].0) - 50.0).abs() < 0.5);
}

#[test]
fn a_night_lawn_draws_its_gravestones() {
    // ref: GridItem::DrawGraveStone (GridItem.cpp:157-199) -- the stone and
    // the dirt mound are static image cels, not reanimations.
    let Some(pak) = pak() else {
        return;
    };
    let mut store = AssetStore::open(Some(&pak));
    let mut session = AppSession::new(None, false, false);
    session.scene = Scene::Playing;
    session.game_mode = pvz_core::enums::GameMode::GamemodeAdventure;
    session.level = 11;
    session.pre_new_game();
    session.scene = Scene::Playing;
    {
        let Some(board) = session.board.as_mut() else {
            return;
        };
        // the level-11 layout places four stones (Board.cpp:1098-1103)
        assert_eq!(board.get_grave_stones_count(), 4);
        let stone = board
            .grid_items
            .iter()
            .find(|(_, g)| {
                !g.dead && g.grid_item_type == pvz_core::enums::GridItemType::GriditemGravestone
            })
            .map(|(id, _)| id.index())
            .expect("a gravestone");
        board
            .grid_items
            .get_at_mut(stone)
            .unwrap()
            .grid_item_counter = 100;
    }
    // the first frame decodes/registers the sheets and snapshots the sprite
    // table after the preload pass; the second frame draws from that copy
    let _ = render::build_frame(&mut session, &mut store, canvas());
    let list = render::build_frame(&mut session, &mut store, canvas());
    let ids: Vec<&str> = list
        .batches
        .iter()
        .filter_map(|batch| list.batch_sprite(batch).map(|sprite| sprite.id.as_str()))
        .collect();
    assert!(ids.contains(&"IMAGE_TOMBSTONES"), "the stone cel draws");
    assert!(
        ids.contains(&"IMAGE_TOMBSTONE_MOUNDS"),
        "the dirt mound draws with it"
    );
}
