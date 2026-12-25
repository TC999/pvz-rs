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

/// The options dialog is a modal *over* the selector, so its frame must carry
/// both the dialog art and the selector backdrop underneath it.
///
/// The port used to paint the panel straight onto the clear colour, which left
/// a flat grey rectangle where the selector should be (the "background mask"
/// the screenshot showed).
/// // ref: LawnApp::DoNewOptions (610-618) -- `AddDialog` keeps the screen below
#[test]
fn the_options_dialog_draws_over_the_selector() {
    let Some(pak) = pak() else {
        return;
    };
    let mut store = AssetStore::open(Some(&pak));
    let mut session = AppSession::new(None, false, false);
    session.scene = Scene::Overlay(pvz_app::scene::OverlayKind::Options);
    // warm the backdrop up the way the app's logic tick does
    for _ in 0..2600 {
        let _ = render::build_frame(&mut session, &mut store, canvas());
        if let Some(reanim) = store.reanim_get_mut(render::SELECTOR_REANIM) {
            reanim.update();
        }
    }
    let list = render::build_frame(&mut session, &mut store, canvas());
    let ids: Vec<&str> = list
        .batches
        .iter()
        .filter_map(|batch| list.batch_sprite(batch).map(|s| s.id.as_str()))
        .collect();
    assert!(
        ids.contains(&pvz_ui::options_draw::IMAGE_OPTIONS_MENUBACK),
        "the dialog itself draws (got {ids:?})"
    );
    // the selector's backdrop art: the wooden signs, the shop, the options door
    assert!(
        ids.iter().any(|id| id.contains("SELECTORSCREEN")),
        "the selector backdrop stays behind the dialog (got {ids:?})"
    );
}

/// The back-to-game button must carry its label: `[DIALOG_BUTTON_OK]` on the
/// selector panel, `[BACK_TO_GAME]` in game. The port drew the plate alone, so
/// the panel had no OK at all.
/// // ref: NewOptionsDialog.cpp:52 + 83 + 64 (`SetFont`)
#[test]
fn the_options_ok_button_draws_its_label() {
    let Some(pak) = pak() else {
        return;
    };
    let mut store = AssetStore::open(Some(&pak));
    let mut session = AppSession::new(None, false, false);
    session.scene = Scene::Overlay(pvz_app::scene::OverlayKind::Options);
    let _ = render::build_frame(&mut session, &mut store, canvas());
    // the 36 px inset font has to be decoded or the glyph quads resolve to a
    // zero-sized sprite and the label stays invisible
    for font in [
        pvz_ui::options_draw::FONT_DWARVENTODCRAFT36GREENINSET,
        pvz_ui::options_draw::FONT_DWARVENTODCRAFT36BRIGHTGREENINSET,
    ] {
        assert!(store.font(font).is_some(), "{font} must be registered");
    }
    // and the key the panel labels itself with must resolve to real text;
    // the wording follows the active localization, so compare by "not a
    // missing-key marker" rather than pinning the English strings
    for key in ["[DIALOG_BUTTON_OK]", "[BACK_TO_GAME]"] {
        let value = store.strings().translate(key);
        assert!(
            !value.is_empty() && !value.contains("Missing") && value != key,
            "{key} must resolve, got {value:?}"
        );
    }
    // the four labels are localized too
    for key in [
        "[OPTIONS_MUSIC_LABEL]",
        "[OPTIONS_SOUNDFX]",
        "[OPTIONS_3D_ACCELERATION]",
        "[OPTIONS_FULL_SCREEN]",
    ] {
        assert_ne!(store.strings().translate(key), key, "{key} must resolve");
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

// =====================================================================
// The level-end screens draw (M7-45)
// =====================================================================

use pvz_render::Canvas as RenderCanvasSurface;

fn drawn_ids(list: &pvz_render::RenderList) -> Vec<String> {
    list.batches
        .iter()
        .filter_map(|batch| list.batch_sprite(batch).map(|s| s.id.clone()))
        .collect()
}

#[test]
fn the_award_screen_paints_its_note_and_buttons() {
    // ref: AwardScreen::Draw (290-423) -- the level note, its start button and
    // the veil
    let Some(pak) = pak() else {
        return;
    };
    let mut store = AssetStore::open(Some(&pak));
    let mut session = AppSession::new(None, false, false);
    session.show_award_screen(pvz_core::enums::AwardType::AwardForlevel, &mut Vec::new());
    assert_eq!(session.scene, Scene::Award);

    let list = render::build_frame(&mut session, &mut store, RenderCanvasSurface::new(800, 600));
    let ids = drawn_ids(&list);
    assert!(
        ids.iter().any(|id| id.contains("SEEDCHOOSER_BUTTON")),
        "the start button draws (got {ids:?})"
    );
}

/// A finished level's award note must paint the new plant on its card.
///
/// The card is `IMAGE_SEEDPACKET_LARGER` (the 2x packet), the portrait is the
/// plant's own reanimation and the labels are bitmap-font glyph quads. All
/// three used to be missing: the award scene preloaded the level-1 group, never
/// decoded its fonts, and never installed the portrait hook -- so the note came
/// up as an empty brown card.
/// // ref: AwardScreen.cpp:274-288 + 314-413
#[test]
fn the_level_award_paints_the_new_plant_card() {
    let Some(pak) = pak() else {
        return;
    };
    let mut store = AssetStore::open(Some(&pak));
    let mut session = AppSession::new(None, false, false);
    let mut player = pvz_core::save::player::PlayerInfo::new();
    player.name = "Dave".into();
    // the profile is already one level further when the note opens; level 4
    // means "just finished level 3", which awards the wall-nut
    player.level = 4;
    session.player = Some(player);
    session.show_award_screen(pvz_core::enums::AwardType::AwardForlevel, &mut Vec::new());

    let list = render::build_frame(&mut session, &mut store, RenderCanvasSurface::new(800, 600));
    let ids = drawn_ids(&list);
    assert!(
        ids.iter().any(|id| id == "IMAGE_SEEDPACKET_LARGER"),
        "the 2x packet card draws (got {ids:?})"
    );
    assert!(
        ids.iter().any(|id| id.starts_with("IMAGE_REANIM_WALLNUT")),
        "the plant portrait draws (got {ids:?})"
    );
    assert!(
        ids.iter().any(|id| id.contains("FONTIMAGE")),
        "the note's labels draw (got {ids:?})"
    );
    assert!(
        ids.iter().any(|id| id == "IMAGE_AWARDSCREEN_BACK"),
        "the note panel draws (got {ids:?})"
    );
}

#[test]
fn the_lost_cut_scene_keeps_painting_the_board() {
    // ref: Board::Draw -- SCENE_ZOMBIES_WON still draws the board backdrop and
    // the zombies-won door mask (6262-6274)
    let Some(pak) = pak() else {
        return;
    };
    let mut store = AssetStore::open(Some(&pak));
    let mut session = AppSession::new(None, false, false);
    session.scene = Scene::Selector;
    session.level = 1;
    session.pre_new_game();
    assert!(session.board.is_some());
    session.scene = Scene::ZombiesWon;

    let list = render::build_frame(&mut session, &mut store, RenderCanvasSurface::new(800, 600));
    let ids = drawn_ids(&list);
    assert!(
        ids.iter().any(|id| id.starts_with("IMAGE_BACKGROUND")),
        "the board backdrop is still drawn (got {ids:?})"
    );
    // ref: Board::DrawHouseDoorBottom/Top (6606-6634) -- the house door is open:
    // the interior overlay is painted over the closed-door backdrop and the mask
    // frames it above the entities so the winner can be seen walking in
    assert!(
        ids.iter()
            .any(|id| id == "IMAGE_BACKGROUND1_GAMEOVER_INTERIOR_OVERLAY"),
        "the open-door interior overlay draws (got {ids:?})"
    );
    assert!(
        ids.iter().any(|id| id == "IMAGE_BACKGROUND1_GAMEOVER_MASK"),
        "the door mask draws over the entities (got {ids:?})"
    );
}

/// A plain walking zombie helper for the fade-residue test.

fn zombie_reanim_file() -> &'static str {
    let t = pvz_core::reanim_defs::zombie_reanim(pvz_core::enums::ZombieType::ZombieNormal);
    pvz_core::reanim_defs::reanim_file(t).unwrap_or("")
}

fn normal_zombie(x: f32, fade: i32) -> pvz_core::zombie::Zombie {
    use pvz_core::enums::ZombiePhase;
    use pvz_core::rect::Rect;
    pvz_core::zombie::Zombie {
        zombie_type: pvz_core::enums::ZombieType::ZombieNormal,
        zombie_phase: if fade >= 0 {
            ZombiePhase::PhaseZombieDying
        } else {
            ZombiePhase::PhaseZombieNormal
        },
        zombie_height: pvz_core::enums::ZombieHeight::HeightZombieNormal,
        pos_x: x,
        pos_y: 80.0,
        vel_x: 0.0,
        vel_z: 0.0,
        row: 0,
        altitude: 0.0,
        scale_zombie: 1.0,
        dead: fade == 0,
        has_head: true,
        has_arm: true,
        has_object: false,
        in_pool: false,
        on_high_ground: false,
        is_eating: false,
        mind_controlled: false,
        body_health: 270,
        body_max_health: 270,
        helm_type: pvz_core::enums::HelmType::HelmtypeNone,
        helm_health: 0,
        helm_max_health: 0,
        shield_type: pvz_core::enums::ShieldType::ShieldtypeNone,
        shield_health: 0,
        shield_max_health: 0,
        flying_health: 0,
        flying_max_health: 0,
        just_got_shot_counter: 0,
        shield_just_got_shot_counter: 0,
        shield_recoil_counter: 0,
        chilled_counter: 0,
        buttered_counter: 0,
        ice_trap_counter: 0,
        blowing_away: false,
        target_col: -1,
        related_zombie_id: 0,
        width: 40,
        height: 40,
        render_order: 0,
        zombie_rect: Rect::new(36, 0, 42, 115),
        zombie_attack_rect: Rect::new(50, 0, 20, 115),
        from_wave: 1,
        zombie_age: 0,
        anim_ticks_per_frame: 12,
        anim_counter: 0,
        frame: 0,
        dropped_loot: false,
        zombie_fade: fade,
        phase_counter: 0,
        flat_tires: false,
        zamboni_wheelie2: false,
        groan_counter: 0,
        variant: false,
        summon_counter: 0,
        follower_zombie_id: [0; 4],
    }
}

/// A dead zombie's per-entity reanimation instance is pruned, so the next
/// board's first zombie (which reuses the same `zombie:0` tag) draws fully
/// opaque instead of inheriting the corpse's leftover fade alpha.
///
/// Before the fix the instance survived across levels with `color_override[3]`
/// left at a dead zombie's near-zero fade, and the draw path only wrote it when
/// the fade counter was active -- so a live zombie on the second playthrough
/// came up translucent (or invisible).
#[test]
fn a_dead_zombie_instance_does_not_bleed_into_the_next_level() {
    let Some(pak) = pak() else {
        return;
    };
    let mut store = AssetStore::open(Some(&pak));
    let mut session = AppSession::new(None, false, false);
    session.scene = Scene::Playing;
    session.level = 1;
    session.pre_new_game();

    // first playthrough: a zombie fades out (mid-fade, alpha dims the body)
    let _ = session
        .board
        .as_mut()
        .unwrap()
        .zombies
        .alloc(normal_zombie(300.0, 5));
    let _ = render::build_frame(&mut session, &mut store, canvas());
    // the dying zombie's instance now holds a dimmed override
    assert!(
        store
            .reanim_instance_keys(zombie_reanim_file())
            .iter()
            .any(|k| k.contains("#zombie:0")),
        "the first zombie drew, so its instance exists"
    );

    // second playthrough: the same `zombie:0` slot reopens with a live zombie
    session.board = None;
    session.pre_new_game();
    let _ = session
        .board
        .as_mut()
        .unwrap()
        .zombies
        .alloc(normal_zombie(400.0, -1));
    // the app advances entity reanimations every tick; that is what prunes the
    // dead instance now
    if let Some(board) = session.board.as_mut() {
        store.advance_entity_reanims(board);
    }
    let _ = render::build_frame(&mut session, &mut store, canvas());

    // the live zombie's per-entity instance must be fully opaque again
    for key in store.reanim_instance_keys(zombie_reanim_file()) {
        if key.contains("#zombie:0") {
            let alpha = store.reanim_instance_by_key(&key).unwrap().color_override[3];
            assert!(
                (alpha - 1.0).abs() < 1e-4,
                "a live zombie draws opaque (got alpha {alpha})"
            );
        }
    }
}

/// The lost cut scene's brain graphic is an app-level screen reanimation that
/// paints over the board, with its `fullscreen` track colour forced to black.
/// // ref: CutScene::UpdateZombiesWon (1478-1502)
#[test]
fn the_lost_cut_scene_paints_the_brain_graphic_over_the_board() {
    let Some(pak) = pak() else {
        return;
    };
    let mut store = AssetStore::open(Some(&pak));
    let mut session = AppSession::new(None, false, false);
    session.scene = Scene::Selector;
    session.level = 1;
    session.pre_new_game();
    session.scene = Scene::ZombiesWon;
    let path = pvz_core::reanim_defs::reanim_file(
        pvz_core::reanim_defs::ReanimationType::ReanimZombiesWon,
    )
    .unwrap();
    session.zombies_won_reanim = Some(pvz_app::scene::CutsceneReanim {
        path,
        x: -220.0,
        y: 0.0,
        age: 0,
        scale_x: 1.0,
        scale_y: 1.0,
        anim_time: 0.0,
        anim_rate: 12.0,
        loop_once_and_hold: true,
        play_once: false,
        layer: Some("ZombiesWon"),
        track_color: Some(("fullscreen", [0.0, 0.0, 0.0, 1.0])),
        shake_track: Some("ZombiesWon"),
        shake_override: 0.0,
    });
    // the ZombiesWon layer is a 24-frame fade-in, so advance a few ticks until
    // the brain image is actually visible
    let mut ids = Vec::new();
    for _ in 0..30 {
        pvz_app::scene::advance_screen_reanims(&mut session, &mut store);
        let list =
            render::build_frame(&mut session, &mut store, RenderCanvasSurface::new(800, 600));
        ids = drawn_ids(&list);
        if ids.iter().any(|id| id == "IMAGE_REANIM_ZOMBIESWON") {
            // the graphic is added at -BOARD_OFFSET but drawn inside the board's
            // translated frame, so with the pan at BOARD_OFFSET it sits at the
            // screen centre rather than 220 px to the left
            let mut centre = None;
            for batch in &list.batches {
                let Some(sprite) = list.batch_sprite(batch) else {
                    continue;
                };
                if sprite.id != "IMAGE_REANIM_ZOMBIESWON" {
                    continue;
                }
                if let Some(quad) = batch.quads.first() {
                    let (mut cx, mut cy) = (0.0f32, 0.0f32);
                    for (x, y) in quad.quad.corners {
                        cx += x;
                        cy += y;
                    }
                    centre = Some((cx / 4.0, cy / 4.0));
                }
            }
            let centre = centre.expect("the brain quad is in the list");
            // the render list's quads are already in NDC, where (0, 0) is the
            // screen centre; 0.15 NDC is 60 px on an 800 px canvas, so the old
            // 220 px left offset (-0.52 NDC) fails this guard
            assert!(
                centre.0.abs() < 0.15 && centre.1.abs() < 0.15,
                "the brain graphic is centred, got {centre:?}"
            );
            break;
        }
    }
    assert!(
        ids.iter().any(|id| id == "IMAGE_REANIM_ZOMBIESWON"),
        "the brain graphic draws over the board (got {ids:?})"
    );
}

/// A revealed zombie page paints its window frames and the showcase entities.
/// // ref: AlmanacDialog.cpp:356-495
#[test]
fn the_almanac_draws_revealed_zombie_windows_and_the_showcase() {
    let Some(pak) = pak() else {
        return;
    };
    let mut store = AssetStore::open(Some(&pak));
    let mut session = AppSession::new(None, false, false);
    let mut player = pvz_core::save::player::PlayerInfo::new();
    player.name = "Dave".into();
    player.finished_adventure = 1;
    player.level = 50;
    session.player = Some(player);
    session.scene = Scene::Overlay(pvz_app::scene::OverlayKind::Almanac {
        seed: pvz_core::enums::SeedType::SeedNone,
        zombie: -1,
    });
    if let Some(dialog) = session.almanac.as_mut() {
        dialog.show_zombie(pvz_core::enums::ZombieType::ZombieNormal);
    }
    let list = render::build_frame(&mut session, &mut store, canvas());
    let ids = drawn_ids(&list);
    assert!(
        ids.iter()
            .any(|id| id == pvz_ui::almanac_draw::IMAGE_ALMANAC_ZOMBIEWINDOW),
        "a revealed zombie window draws (got {ids:?})"
    );
    assert!(
        ids.iter()
            .any(|id| id == pvz_ui::almanac_draw::IMAGE_ALMANAC_ZOMBIEWINDOW2),
        "the window's inner frame draws (got {ids:?})"
    );
    assert!(
        ids.iter().any(|id| id.starts_with("IMAGE_REANIM_ZOMBIE")),
        "the zombie showcase / thumbnails draw (got {ids:?})"
    );
    assert!(
        ids.iter()
            .any(|id| id == pvz_ui::almanac::IMAGE_ALMANAC_CLOSEBUTTON),
        "the close plate uses its real art (got {ids:?})"
    );
    // the plants page paints the selected plant's showcase
    if let Some(dialog) = session.almanac.as_mut() {
        dialog.show_plant(pvz_core::enums::SeedType::SeedPeashooter);
    }
    let list = render::build_frame(&mut session, &mut store, canvas());
    let ids = drawn_ids(&list);
    let reanim_ids: Vec<&String> = ids
        .iter()
        .filter(|id| id.contains("REANIM") || id.contains("PEA"))
        .collect();
    assert!(
        ids.iter()
            .any(|id| id.starts_with("IMAGE_REANIM_PEASHOOTER")),
        "the plant showcase draws (got {reanim_ids:?})"
    );
}

/// The gear the almanac used to lose: the flag zombie's flag is a separate
/// reanimation attached to the hand, and the newspaper / screen door live in
/// the zombie's shield render groups.
/// // ref: Zombie.cpp:587-591 + Zombie::DrawReanim 5748-5787
#[test]
fn the_almanac_shows_the_flag_paper_and_screen_door_gear() {
    let Some(pak) = pak() else {
        return;
    };
    let cases = [
        (
            pvz_core::enums::ZombieType::ZombieFlag,
            "IMAGE_REANIM_ZOMBIE_FLAG",
        ),
        (
            pvz_core::enums::ZombieType::ZombieNewspaper,
            "IMAGE_REANIM_ZOMBIE_PAPER",
        ),
        (
            pvz_core::enums::ZombieType::ZombieDoor,
            "IMAGE_REANIM_ZOMBIE_SCREENDOOR",
        ),
    ];
    for (zombie, expected) in cases {
        let mut store = AssetStore::open(Some(&pak));
        let mut session = AppSession::new(None, false, false);
        let mut player = pvz_core::save::player::PlayerInfo::new();
        player.name = "Dave".into();
        player.finished_adventure = 1;
        player.level = 50;
        session.player = Some(player);
        session.scene = Scene::Overlay(pvz_app::scene::OverlayKind::Almanac {
            seed: pvz_core::enums::SeedType::SeedNone,
            zombie: -1,
        });
        if let Some(dialog) = session.almanac.as_mut() {
            dialog.show_zombie(zombie);
        }
        let list = render::build_frame(&mut session, &mut store, canvas());
        let ids = drawn_ids(&list);
        assert!(
            ids.iter().any(|id| id.starts_with(expected)),
            "{zombie:?} must draw its gear ({expected}) (got {ids:?})"
        );
    }
}
