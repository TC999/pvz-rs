//! The FINAL WAVE banner the last wave adds above the UI.
//!
//! // ref: Board::NextWaveComing (Board.cpp:5214-5233) -- on the last wave the
//! board adds REANIM_FINAL_WAVE at (0, 30) on the ABOVE_UI layer and arms the
//! 60-tick fanfare delay. The banner plays once (the C++ Reanimation default
//! is REANIM_PLAY_ONCE) and disappears when it dies.

use std::path::Path;

use pvz_app::assets::AssetStore;
use pvz_app::render;
use pvz_app::scene::{AppSession, Scene, SceneEvent};
use pvz_core::enums::{AdviceType, BackgroundType, GameMode};
use pvz_render::Canvas;

fn pak() -> Option<std::path::PathBuf> {
    ["main.pak", "../../main.pak", "../../../main.pak"]
        .iter()
        .map(Path::new)
        .find(|p| p.is_file())
        .map(|p| p.to_path_buf())
}

fn drawn_ids(list: &pvz_render::RenderList) -> Vec<String> {
    list.batches
        .iter()
        .filter_map(|batch| list.batch_sprite(batch).map(|s| s.id.clone()))
        .collect()
}

#[test]
fn the_last_wave_adds_the_final_wave_banner_and_plays_its_fanfare_later() {
    let Some(pak) = pak() else {
        return;
    };
    let mut store = AssetStore::open(Some(&pak));
    let mut session = AppSession::new(None, false, false);
    session.scene = Scene::Playing;
    session.game_mode = GameMode::GamemodeAdventure;
    session.level = 3;
    session.pre_new_game();
    session.scene = Scene::Playing;
    {
        let board = session.board.as_mut().expect("the board is up");
        board.base.background = BackgroundType::Background1Day;
        board.base.current_wave = board.base.num_waves - 1;
        board.base.huge_wave_countdown = 1;
        board.base.help_index = AdviceType::AdviceHugeWave;
        board.base.help_displayed[AdviceType::AdviceHugeWave as usize] = true;
    }
    let mut events = Vec::new();
    pvz_app::scene::tick(&mut session, 1.0, &mut events);
    assert!(
        session.final_wave_reanim.is_some(),
        "the last wave raises the FINAL WAVE banner"
    );
    // ref: 5221 + 5240-5247 -- the SOUND_FINALWAVE sample waits 60 ticks
    assert!(
        !events.contains(&SceneEvent::Sound("SOUND_FINALWAVE")),
        "the fanfare is not played on the banner tick: {events:?}"
    );
    {
        let board = session.board.as_mut().expect("the board is up");
        assert_eq!(board.base.final_wave_sound_counter, 60);
    }
    // let the countdown run out: the fanfare plays only at zero
    let mut heard_fanfare_at = None;
    for tick in 1..=70 {
        let mut events = Vec::new();
        pvz_app::scene::tick(&mut session, 1.0, &mut events);
        if events.contains(&SceneEvent::Sound("SOUND_FINALWAVE")) {
            heard_fanfare_at = Some(tick);
            break;
        }
    }
    assert_eq!(heard_fanfare_at, Some(60), "the fanfare plays 60 ticks later");

    // the banner is a real reanimation above the HUD
    let _ = render::build_frame(&mut session, &mut store, Canvas::new(800, 600));
    let mut banner_ids = Vec::new();
    for _ in 0..20 {
        pvz_app::scene::advance_screen_reanims(&mut session, &mut store);
        let list = render::build_frame(&mut session, &mut store, Canvas::new(800, 600));
        banner_ids = drawn_ids(&list);
        if banner_ids.iter().any(|id| id.contains("FINALWAVE") || id.contains("FINAL_WAVE")) {
            break;
        }
    }
    assert!(
        banner_ids.iter().any(|id| id.contains("FINALWAVE") || id.contains("FINAL_WAVE")),
        "the FINAL WAVE banner paints its art, got {banner_ids:?}"
    );
    // one-shot: after the animation completes the entry is dropped
    for _ in 0..500 {
        pvz_app::scene::advance_screen_reanims(&mut session, &mut store);
    }
    assert!(
        session.final_wave_reanim.is_none(),
        "the banner plays once and is removed"
    );
}

#[test]
fn a_flag_wave_shows_the_huge_wave_banner_text() {
    // ref: Board.cpp:5343-5344 -- ClearAdviceImmediately + DisplayAdviceAgain
    // with MESSAGE_STYLE_HUGE_WAVE; the port used to set the countdown and
    // return without ever writing the advice line.
    let Some(pak) = pak() else {
        return;
    };
    let mut store = AssetStore::open(Some(&pak));
    let mut session = AppSession::new(None, false, false);
    session.scene = Scene::Playing;
    session.game_mode = GameMode::GamemodeAdventure;
    session.level = 3;
    session.pre_new_game();
    session.scene = Scene::Playing;
    {
        let board = session.board.as_mut().expect("the board is up");
        board.base.background = BackgroundType::Background1Day;
        board.base.current_wave = board.base.num_waves - 1;
        board.base.zombie_countdown = 6;
    }
    let mut events = Vec::new();
    pvz_app::scene::tick(&mut session, 1.0, &mut events);
    assert_eq!(
        session.message.style,
        pvz_core::enums::MessageStyle::MessageStyleHugeWave
    );
    assert!(session.message.is_being_displayed());
    assert_eq!(session.message.label, "[ADVICE_HUGE_WAVE]");
    assert_eq!(session.message.duration, 750);
    assert_eq!(
        session
            .board
            .as_ref()
            .expect("the board is up")
            .base
            .huge_wave_countdown,
        750
    );
    // the red text paints with the House of Terror face the style asks for
    let list = render::build_frame(&mut session, &mut store, Canvas::new(800, 600));
    let ids = drawn_ids(&list);
    assert!(
        ids.iter().any(|id| id.contains("FONT_HOUSEOFTERROR28")),
        "the huge-wave text glyphs paint, got {ids:?}"
    );
}
