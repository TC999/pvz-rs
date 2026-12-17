//! Explode-o-nut colour: the card portrait and the landed body must read red.
//!
//! ref: ReanimationLawn.cpp:230-235 (the cached packet portrait is colorized
//! Color(255,64,64)) and Plant.cpp:295 (the planted body carries the same
//! mColorOverride). The port paints both through a colour override that
//! multiplies every track, so an explode-o-nut must never draw like a plain
//! wall-nut.
//!
//! The render half runs against the real `main.pak` and is skipped when it is
//! absent, like the other frame tests.

use std::path::Path;

use pvz_app::assets::AssetStore;
use pvz_app::scene::{apply_exit, selector_adventure_clicked, AppSession, SceneExit};
use pvz_core::enums::SeedType;
use pvz_core::gameplay::add_plant;
use pvz_core::reanim_defs::reanim_file;
use pvz_core::reanim_defs::ReanimationType;
use pvz_core::save::player::PlayerInfo;
use pvz_ui::entity_anim::plant_color;

/// The body image the wall-nut family draws with (the `anim_face` track).
const WALLNUT_BODY: &str = "IMAGE_REANIM_WALLNUT_BODY";

fn pak() -> Option<std::path::PathBuf> {
    ["main.pak", "../../main.pak", "../../../main.pak"]
        .iter()
        .map(Path::new)
        .find(|p| p.is_file())
        .map(|p| p.to_path_buf())
}

/// True when a tint reads red: a strong red channel that dominates the others.
fn reads_red(tint: [f32; 3]) -> bool {
    tint[0] > 0.5 && tint[1] < tint[0] && tint[2] < tint[0]
}

#[test]
fn the_landed_explode_o_nut_tints_red() {
    let Some(pak) = pak() else {
        return;
    };
    let mut store = AssetStore::open(Some(&pak));
    let path = reanim_file(ReanimationType::ReanimWallnut).unwrap();
    let Some(reanim) =
        store.reanim_mut_with(path, "_ground", pvz_reanim::ReanimLoopType::Loop, 15.0)
    else {
        return;
    };
    let body = pvz_core::plant::Plant::new(SeedType::SeedExplodeONut, 0, 0, 0, 0);
    let color = plant_color(&body);
    assert!((color.color[0] - 1.0).abs() < 1e-4, "red override applied");
    reanim.color_override = color.color;
    let cmds = reanim.draw_commands(pvz_reanim::RENDER_GROUP_NORMAL);
    let visible: Vec<_> = cmds.iter().filter(|c| c.image.is_some()).collect();
    assert!(!visible.is_empty(), "the roll frame draws the nut body");
    for c in &visible {
        assert!(
            reads_red(c.tint),
            "an explode-o-nut must read red, got tint {:?}",
            c.tint
        );
    }
}

#[test]
fn the_landed_explode_o_nut_draws_red_through_build_frame() {
    let Some(pak) = pak() else {
        return;
    };
    let mut store = AssetStore::open(Some(&pak));

    let mut player = PlayerInfo::new();
    player.name = "Dave".into();
    player.level = 5;
    player.finished_adventure = 0;
    let mut session = AppSession::new(Some(player), false, false);
    session.level = 5;
    let mut events = Vec::new();
    apply_exit(&mut session, SceneExit::TitleDone, &mut events);
    assert!(selector_adventure_clicked(&mut session, &mut events));
    apply_exit(&mut session, SceneExit::AdventureSelected, &mut events);
    session.start_playing();

    let landed = session
        .board
        .as_mut()
        .and_then(|b| add_plant(b, 0, 2, SeedType::SeedExplodeONut, SeedType::SeedNone));
    assert!(landed.is_some(), "the explode-o-nut lands on the lawn");

    let list = pvz_app::render::build_frame(
        &mut session,
        &mut store,
        pvz_render::Canvas::new(800, 600),
    );
    let mut red_body = false;
    for batch in &list.batches {
        let Some(sprite) = list.batch_sprite(batch) else {
            continue;
        };
        if sprite.id != WALLNUT_BODY {
            continue;
        }
        for q in &batch.quads {
            if reads_red(q.tint) {
                red_body = true;
            }
        }
    }
    assert!(
        red_body,
        "the landed explode-o-nut body must draw red through build_frame"
    );
}

/// The seed-packet portrait colors the explode-o-nut red too, so the belt card
/// is distinguishable from a plain wall-nut by art, not just its label.
/// ref: ReanimationLawn.cpp:230-235 -- the cached portrait is colorized.
#[test]
fn the_card_portrait_colors_the_explode_o_nut_red() {
    let Some(pak) = pak() else {
        return;
    };
    let mut store = AssetStore::open(Some(&pak));

    let mut player = PlayerInfo::new();
    player.name = "Dave".into();
    player.level = 5;
    player.finished_adventure = 0;
    let mut session = AppSession::new(Some(player), false, false);
    session.level = 5;
    let mut events = Vec::new();
    apply_exit(&mut session, SceneExit::TitleDone, &mut events);
    assert!(selector_adventure_clicked(&mut session, &mut events));
    apply_exit(&mut session, SceneExit::AdventureSelected, &mut events);
    session.start_playing();

    // swap the first belt card (a wall-nut) for an explode-o-nut so the
    // portrait path must colorize it red
    if let Some(board) = session.board.as_mut() {
        board.seed_packets[0].packet_type = SeedType::SeedExplodeONut;
    }

    let list = pvz_app::render::build_frame(
        &mut session,
        &mut store,
        pvz_render::Canvas::new(800, 600),
    );
    let mut red_card = false;
    for batch in &list.batches {
        let Some(sprite) = list.batch_sprite(batch) else {
            continue;
        };
        if sprite.id != WALLNUT_BODY {
            continue;
        }
        for q in &batch.quads {
            if reads_red(q.tint) {
                red_card = true;
            }
        }
    }
    assert!(
        red_card,
        "the explode-o-nut card portrait must read red"
    );
}
