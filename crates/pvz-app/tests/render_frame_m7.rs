//! Selector doors, overlay backdrops and glyph masks (M7-37).
//!
//! These pin the four user-visible breaks this batch fixed:
//! * the four big mode doors were outside the hit test, so they ignored clicks;
//! * no door swapped to its hover art;
//! * every overlay except the almanac drew nothing (art decoded after the
//!   sprite table was copied);
//! * bitmap-font masks painted as opaque blocks instead of text.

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

// =====================================================================
// The doors, the overlays and the glyph masks (M7-37)
// =====================================================================

/// Every selector door must paint at least once, and a hovered door must swap
/// to its highlight art.
///
/// Before this, the draw path painted the normal art unconditionally, so no
/// door ever answered the mouse even though the hit test found it.
/// // ref: NewLawnButton::Draw 370-373
#[test]
fn the_selector_paints_every_door_and_swaps_the_hovered_one() {
    let Some(pak) = pak() else {
        return;
    };
    let mut store = AssetStore::open(Some(&pak));
    let mut session = AppSession::new(None, false, false);
    session.scene = Scene::Selector;
    // warm the backdrop up so the open animation has landed
    for _ in 0..2600 {
        let _ = render::build_frame(&mut session, &mut store, canvas());
        if let Some(reanim) = store.reanim_get_mut(render::SELECTOR_REANIM) {
            reanim.update();
        }
    }
    assert!(
        session.selector_landed,
        "anim_open has landed, so the buttons own the doors"
    );

    let drawn = |list: &pvz_render::RenderList| -> Vec<String> {
        list.batches
            .iter()
            .filter_map(|batch| list.batch_sprite(batch).map(|s| s.id.clone()))
            .collect()
    };

    let plain = render::build_frame(&mut session, &mut store, canvas());
    let ids = drawn(&plain);
    for door in pvz_ui::selector::SelectorButton::ALL {
        let Some((normal, _)) =
            pvz_ui::selector::button_art(door, session.selector.show_start_button)
        else {
            continue;
        };
        assert!(
            ids.contains(&normal.to_string()),
            "{door:?} ({normal}) must draw"
        );
    }

    // a hovered door swaps in the highlight
    for door in [
        pvz_ui::selector::SelectorButton::Adventure,
        pvz_ui::selector::SelectorButton::Options,
        pvz_ui::selector::SelectorButton::Almanac,
    ] {
        session.selector_hover = Some(door);
        let list = render::build_frame(&mut session, &mut store, canvas());
        let ids = drawn(&list);
        let (normal, highlight) =
            pvz_ui::selector::button_art(door, session.selector.show_start_button).unwrap();
        assert!(
            ids.contains(&highlight.to_string()),
            "{door:?}: the hover must draw {highlight} (got {ids:?})"
        );
        assert!(
            !ids.contains(&normal.to_string()),
            "{door:?}: the normal art must be replaced while hovered"
        );
    }
    session.selector_hover = None;
}

/// The backdrop's own door tracks are hidden once the animation lands, or every
/// door paints twice (and a locked door's grey tint sits under a clean copy).
/// // ref: GameSelector.cpp:806-816
#[test]
fn the_landed_selector_hides_the_backdrop_door_tracks() {
    let Some(pak) = pak() else {
        return;
    };
    let mut store = AssetStore::open(Some(&pak));
    let mut session = AppSession::new(None, false, false);
    session.scene = Scene::Selector;
    for _ in 0..2600 {
        let _ = render::build_frame(&mut session, &mut store, canvas());
        if let Some(reanim) = store.reanim_get_mut(render::SELECTOR_REANIM) {
            reanim.update();
        }
    }
    // the same image ids are also the buttons' own art, so the render list
    // cannot tell the two apart -- inspect the reanimation's render groups
    let _ = render::build_frame(&mut session, &mut store, canvas());
    let reanim = store
        .reanim_get_mut(render::SELECTOR_REANIM)
        .expect("the backdrop is loaded");
    for track in pvz_ui::selector::MODE_DOOR_TRACKS {
        let index = reanim
            .find_track_index(track)
            .unwrap_or_else(|| panic!("{track} exists"));
        assert_eq!(
            reanim.track_instances[index].render_group,
            pvz_reanim::RENDER_GROUP_HIDDEN,
            "{track} must be hidden once the doors are the buttons' job"
        );
    }
    // and the unused adventure variant stays hidden too
    let unused = if session.selector.show_start_button {
        "SelectorScreen_Adventure_button"
    } else {
        "SelectorScreen_StartAdventure_button"
    };
    let index = reanim.find_track_index(unused).expect("the track exists");
    assert_eq!(
        reanim.track_instances[index].render_group,
        pvz_reanim::RENDER_GROUP_HIDDEN,
        "{unused} is the variant the profile does not use"
    );
}

/// A locked mode door draws grey.
/// // ref: SyncButtons 407-442 -- SetBkgColor(128,128,128)
#[test]
fn a_locked_mode_door_is_drawn_grey() {
    let Some(pak) = pak() else {
        return;
    };
    let mut store = AssetStore::open(Some(&pak));
    let mut session = AppSession::new(None, false, false);
    session.scene = Scene::Selector;
    // no profile: every mode stays locked (SyncProfile 500-503)
    assert!(session.selector.minigames_locked);
    for _ in 0..2600 {
        let _ = render::build_frame(&mut session, &mut store, canvas());
        if let Some(reanim) = store.reanim_get_mut(render::SELECTOR_REANIM) {
            reanim.update();
        }
    }
    let list = render::build_frame(&mut session, &mut store, canvas());
    let mini = pvz_ui::selector::button_art(
        pvz_ui::selector::SelectorButton::Minigame,
        session.selector.show_start_button,
    )
    .unwrap()
    .0;
    let mut found = false;
    for batch in &list.batches {
        let Some(sprite) = list.batch_sprite(batch) else {
            continue;
        };
        if sprite.id != mini {
            continue;
        }
        found = true;
        for quad in &batch.quads {
            for channel in quad.tint {
                assert!(
                    (channel - pvz_ui::selector::LOCKED_TINT[0]).abs() < 0.01,
                    "the locked door must draw grey, got {:?}",
                    quad.tint
                );
            }
        }
    }
    assert!(found, "the locked minigame door still draws");
}

/// A bitmap font that ships as an alpha **mask** must become
/// "white + mask coverage", not "white + opaque".
///
/// The C++ promotes the mask's own gray level into the alpha byte
/// (ImageLib.cpp:1245-1252). Painting the RGB white while keeping the decoded
/// alpha of 255 turned every glyph into a solid block, which is what the title
/// and almanac text looked like before the fix.
#[test]
fn a_font_mask_becomes_transparent_where_the_mask_is_dark() {
    let Some(pak) = pak() else {
        return;
    };
    let mut store = AssetStore::open(Some(&pak));
    store.ensure_font_decoded("FONT_BRIANNETOD12");
    let font = store.font("FONT_BRIANNETOD12").expect("the font decodes");
    let image = font.layers[0].image.clone();
    let index = store.sprite_of(&image).expect("the glyph sheet registers");
    let texture = store.texture(index).expect("the glyph sheet decodes");
    let (pixels, _) = texture.rgba.as_chunks::<4>();
    let opaque = pixels.iter().filter(|p| p[3] == 255).count();
    let clear = pixels.iter().filter(|p| p[3] == 0).count();
    assert!(opaque > 0, "some coverage must be fully opaque");
    assert!(
        clear > 0,
        "the sheet's background must be transparent, not an opaque block"
    );
    // every white pixel keeps its coverage in alpha, so the mask survives
    assert!(
        pixels
            .iter()
            .all(|p| p[0] == 255 && p[1] == 255 && p[2] == 255),
        "the mask is painted white"
    );
}

/// A font that has a real colour sheet keeps its own pixels.
#[test]
fn a_colour_font_is_not_treated_as_a_mask() {
    let Some(pak) = pak() else {
        return;
    };
    let mut store = AssetStore::open(Some(&pak));
    store.ensure_font_decoded("FONT_DWARVENTODCRAFT18YELLOW");
    let font = store
        .font("FONT_DWARVENTODCRAFT18YELLOW")
        .expect("the font decodes");
    let image = font.layers[0].image.clone();
    let index = store.sprite_of(&image).expect("registered");
    let texture = store.texture(index).expect("decoded");
    let (pixels, _) = texture.rgba.as_chunks::<4>();
    let coloured = pixels
        .iter()
        .filter(|p| p[3] > 0 && (p[0] != 255 || p[1] != 255 || p[2] != 255))
        .count();
    assert!(
        coloured > 0,
        "the yellow font must keep its own colour, not be painted white"
    );
}

/// Every overlay must put its own backdrop on screen. The store used to draw
/// nothing at all because its art was decoded *after* the sprite table was
/// copied, so the quads resolved past the end of the table.
#[test]
fn every_overlay_draws_its_backdrop() {
    use pvz_app::scene::OverlayKind;
    let Some(pak) = pak() else {
        return;
    };
    for (scene, expected) in [
        (Scene::Overlay(OverlayKind::Store), "IMAGE_STORE_BACKGROUND"),
        (
            Scene::Overlay(OverlayKind::Options),
            pvz_ui::options_draw::IMAGE_OPTIONS_MENUBACK,
        ),
        (Scene::Overlay(OverlayKind::Help), "IMAGE_ZOMBIE_NOTE"),
        (
            Scene::Overlay(OverlayKind::ZenGarden),
            "IMAGE_BACKGROUND_MUSHROOMGARDEN",
        ),
        (
            Scene::Overlay(OverlayKind::Almanac {
                seed: pvz_core::enums::SeedType::SeedNone,
                zombie: -1,
            }),
            pvz_ui::almanac_draw::IMAGE_ALMANAC_INDEXBACK,
        ),
        (
            Scene::Overlay(OverlayKind::Challenge),
            pvz_ui::challenge_screen::IMAGE_CHALLENGE_BACKGROUND,
        ),
    ] {
        let mut store = AssetStore::open(Some(&pak));
        let mut session = AppSession::new(None, false, false);
        session.scene = scene;
        if matches!(scene, Scene::Overlay(OverlayKind::Challenge)) {
            session.open_challenge(pvz_core::enums::ChallengePage::ChallengePageChallenge);
        }
        if matches!(scene, Scene::Overlay(OverlayKind::Store)) {
            session.store = Some(pvz_ui::store::StoreScreen::new(
                &mut session,
                pvz_ui::store::StoreIntro::None,
            ));
        }
        let list = render::build_frame(&mut session, &mut store, canvas());
        let ids: Vec<&str> = list
            .batches
            .iter()
            .filter_map(|batch| list.batch_sprite(batch).map(|s| s.id.as_str()))
            .collect();
        assert!(
            ids.contains(&expected),
            "{scene:?} must draw {expected} (got {ids:?})"
        );
    }
}

/// A localised label must reach the screen as text, not as its `[KEY]`.
#[test]
fn the_almanac_draws_localized_labels() {
    let Some(pak) = pak() else {
        return;
    };
    let mut store = AssetStore::open(Some(&pak));
    let mut session = AppSession::new(None, false, false);
    session.scene = Scene::Overlay(pvz_app::scene::OverlayKind::Almanac {
        seed: pvz_core::enums::SeedType::SeedNone,
        zombie: -1,
    });
    if let Some(dialog) = session.almanac.as_mut() {
        dialog.show_plant(pvz_core::enums::SeedType::SeedPeashooter);
    }
    let list = render::build_frame(&mut session, &mut store, canvas());
    // the glyph quads carry no text, so assert on the string table instead:
    // the keys the draw path uses must all resolve
    for key in [
        "[SUBURBAN_ALMANAC_PLANTS]",
        "[CLOSE_BUTTON]",
        "[ALMANAC_INDEX]",
        "[COST]",
        "[WAIT_TIME]",
        "[PEASHOOTER]",
        "[PEASHOOTER_DESCRIPTION]",
    ] {
        let text = store.strings().translate(key);
        assert_ne!(text, key, "{key} must resolve to text");
    }
    assert!(!list.is_empty());
}
