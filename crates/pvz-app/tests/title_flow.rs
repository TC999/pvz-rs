//! The title screen's scene-machine half: the loading-bar sprouts and the
//! quick-load ladder.
//!
//! ref: TitleScreen.cpp:386-492 -- the sprouts and the key ladder both run
//! from `TitleScreen::Update`, which is why they are tested through `tick`.

use pvz_app::scene::{tick, AppSession, Scene, SceneEvent, SceneExit};
use pvz_audio::MusicTune;

fn session_with_player(cheat_keys: bool) -> AppSession {
    let mut s = AppSession::new(None, cheat_keys, false);
    let mut player = pvz_core::save::player::PlayerInfo::new();
    player.level = 1;
    s.player = Some(player);
    s.title.loader_screen_loaded = true;
    s
}

/// Drive the title screen until the loading bar has filled.
fn run_to_full_bar(s: &mut AppSession) -> Vec<SceneEvent> {
    let mut events = Vec::new();
    for _ in 0..3000 {
        tick(s, 1.0, &mut events);
        if s.title.bar.is_full() {
            break;
        }
    }
    events
}

/// The five triggers each add one reanimation, with the C++ placement and
/// scale overrides, and the samples that go with them.
/// // ref: TitleScreen.cpp:453-492
#[test]
fn the_bar_triggers_spawn_five_sprouts_with_their_samples() {
    let mut s = session_with_player(false);
    let events = run_to_full_bar(&mut s);

    assert_eq!(s.title_reanims.len(), 5, "one reanimation per trigger");
    let head = &s.title_reanims[4];
    assert_eq!(
        head.path,
        pvz_core::reanim_defs::reanim_file(
            pvz_core::reanim_defs::ReanimationType::ReanimLoadbarZombiehead
        )
        .expect("the zombie head definition"),
        "the fifth trigger is the zombie head"
    );
    assert!(s.title_reanims[0].path.contains("LoadBar_sprout"));
    // ref: 468-471 -- indexes 1 and 3 are mirrored
    assert_eq!(s.title_reanims[1].scale_x, -1.0);
    assert_eq!(s.title_reanims[3].scale_x, -1.0);
    // ref: 472-476 -- index 2 rides 5 px higher and stretches 1.1 x 1.3
    assert!((s.title_reanims[2].scale_x - 1.1).abs() < 1e-6);
    assert!((s.title_reanims[2].scale_y - 1.3).abs() < 1e-6);
    // ref: 465-466 -- rate 18, play once and hold
    for entry in &s.title_reanims {
        assert_eq!(entry.anim_rate, 18.0);
        assert!(entry.loop_once_and_hold);
    }
    // ref: 484-490 -- a flower pop each, plus the groan on the head
    let flowers = events
        .iter()
        .filter(|e| matches!(e, SceneEvent::Sound("SOUND_LOADINGBAR_FLOWER")))
        .count();
    let groans = events
        .iter()
        .filter(|e| matches!(e, SceneEvent::Sound("SOUND_LOADINGBAR_ZOMBIE")))
        .count();
    assert_eq!(flowers, 5, "one flower pop per trigger: {events:?}");
    assert_eq!(groans, 1, "the zombie head groans once");
}

/// The sprout phase stays inside 0..=1 and only moves once the art is loaded.
///
/// The headless session has no pak, so `reanim_whole` returns nothing and the
/// shell keeps the entry's phase untouched -- which is exactly the degraded
/// behaviour that must not panic. With the art present the same loop drives the
/// phase to 1.0 and holds it there (ref: 466, REANIM_PLAY_ONCE_AND_HOLD).
#[test]
fn the_sprout_phase_stays_in_range() {
    let mut s = session_with_player(false);
    run_to_full_bar(&mut s);
    let mut events = Vec::new();
    for _ in 0..400 {
        tick(&mut s, 1.0, &mut events);
    }
    for entry in &s.title_reanims {
        assert!(
            (0.0..=1.0).contains(&entry.anim_time),
            "phase out of range: {}",
            entry.anim_time
        );
    }
}

/// The quick-load keys route the app before the start button is ever used.
/// // ref: TitleScreen.cpp:391-438
#[test]
fn the_menu_quick_load_reaches_the_selector() {
    let mut s = session_with_player(true);
    s.title.quick_load_key = pvz_ui::title::QUICK_LOAD_MENU;
    let mut events = Vec::new();
    for _ in 0..600 {
        tick(&mut s, 1.0, &mut events);
        if s.scene != Scene::Title {
            break;
        }
    }
    assert_eq!(s.scene, Scene::Selector, "M means LoadingCompleted");
    assert!(
        s.title_reanims.is_empty(),
        "the title sprouts leave with the widget"
    );
}

#[test]
fn the_survival_quick_load_opens_the_challenge_page() {
    let mut s = session_with_player(true);
    s.title.quick_load_key = pvz_ui::title::QUICK_LOAD_SURVIVAL;
    let mut events = Vec::new();
    for _ in 0..600 {
        tick(&mut s, 1.0, &mut events);
        if s.scene != Scene::Title {
            break;
        }
    }
    assert!(matches!(
        s.scene,
        Scene::Overlay(pvz_app::scene::OverlayKind::Challenge)
    ));
    let screen = s.challenge.as_ref().expect("the challenge screen is up");
    assert_eq!(
        screen.page,
        pvz_core::enums::ChallengePage::ChallengePageSurvival
    );
}

/// A quick-load key is only remembered while the cheat keys are on.
/// // ref: 548-551
#[test]
fn a_quick_load_key_does_nothing_without_the_cheat_flag() {
    let mut s = session_with_player(false);
    s.title.key_down(pvz_ui::title::QUICK_LOAD_SURVIVAL);
    assert_eq!(s.title.quick_load_key, 0);
    let mut events = Vec::new();
    for _ in 0..600 {
        tick(&mut s, 1.0, &mut events);
        if s.scene != Scene::Title {
            break;
        }
    }
    assert_eq!(s.scene, Scene::Title, "the title stays up");
    assert!(s.title.button_visible);
}

/// The start click still works: a plain click after loading lands on the
/// selector and plays the button sample.
/// // ref: 531-537
#[test]
fn clicking_start_reaches_the_selector() {
    let mut s = session_with_player(false);
    run_to_full_bar(&mut s);
    assert_eq!(s.title.click(), pvz_ui::title::TitleAction::Start);
    let mut events = Vec::new();
    pvz_app::scene::apply_exit(&mut s, SceneExit::TitleDone, &mut events);
    assert_eq!(s.scene, Scene::Selector);
}

/// The sprouts must land on the grass strip, not slide off with the button.
///
/// The first port added `mStartButton->mX` on top of the C++'s absolute
/// `aTriggerPoint[i] + 225`, which double-counted the bar centring and pushed
/// every sprout -- the zombie head especially -- past the strip's right end.
/// // ref: TitleScreen.cpp:462
#[test]
fn every_sprout_lands_on_the_grass_strip() {
    let mut s = session_with_player(false);
    run_to_full_bar(&mut s);
    assert_eq!(s.title_reanims.len(), 5);

    // the bar is drawn at button.x with the 314 px grass over it
    let strip_left = s.title.button.x as f32;
    let strip_right = strip_left + pvz_ui::title::TOTAL_BAR_WIDTH;
    for (index, entry) in s.title_reanims.iter().enumerate() {
        assert!(
            entry.x >= strip_left && entry.x <= strip_right,
            "sprout {index} at x={} is outside the grass {strip_left}..{strip_right}",
            entry.x
        );
    }

    // and the five x positions are the C++ triggers shifted by 225 only
    for (index, entry) in s.title_reanims.iter().enumerate() {
        let trigger = 314.0 * pvz_ui::title::BAR_TRIGGER_POINTS[index] + 225.0;
        let expected = if index == 4 { trigger - 20.0 } else { trigger };
        assert!(
            (entry.x - expected).abs() < 0.1,
            "sprout {index}: {} vs {expected}",
            entry.x
        );
    }
}

/// Without a pak the sprout definitions cannot load, and the phase must stay
/// put instead of panicking or drifting.
///
/// The load-on-demand half of `advance_screen_reanims` (the bug that left every
/// sprout on frame 0, where `LoadBar_sprout.reanim` marks all tracks invisible)
/// needs a real `main.pak`, so it is exercised by the `title_sprouts` snapshot
/// mode instead: `cargo run -p pvz-app --example scene_snapshot -- main.pak
/// target/t.png title_sprouts` drives the phase 0 -> 1 and emits the sprout
/// quads.
#[test]
fn a_sprout_without_art_keeps_its_phase() {
    let mut s = session_with_player(false);
    run_to_full_bar(&mut s);
    let mut events = Vec::new();
    for _ in 0..10 {
        tick(&mut s, 1.0, &mut events);
    }
    assert!(
        s.title_reanims.iter().all(|e| e.anim_time == 0.0),
        "no pak, no phase: {:?}",
        s.title_reanims
            .iter()
            .map(|e| e.anim_time)
            .collect::<Vec<_>>()
    );
}

/// Entering the selector holds the title theme: after leaving the title, the
/// selector tick keeps sending the idempotent EnsureTune(Title) event so the
/// title music survives the menu and its store/almanac returns.
/// // ref: GameSelector.cpp:283, 1237/1243 -- MakeSureMusicIsPlaying
#[test]
fn the_selector_holds_the_title_theme() {
    let mut s = session_with_player(false);
    let events = run_to_full_bar(&mut s);
    // the title itself fires its tune once on entry (TitleScreen.cpp:228)
    let title_tunes = events
        .iter()
        .filter(|e| matches!(e, SceneEvent::Tune(MusicTune::TitleCrazyDaveMainTheme)))
        .count();
    assert_eq!(title_tunes, 1, "the title plays its theme once: {events:?}");

    // leave the title for the selector
    assert_eq!(s.title.click(), pvz_ui::title::TitleAction::Start);
    let mut events = Vec::new();
    pvz_app::scene::apply_exit(&mut s, SceneExit::TitleDone, &mut events);
    assert_eq!(s.scene, Scene::Selector);

    // each selector tick keeps the title theme armed; the audio side treats
    // it as idempotent so no stream is re-decoded while the tune already plays
    for _ in 0..3 {
        tick(&mut s, 1.0, &mut events);
    }
    let ensured = events
        .iter()
        .filter(|e| {
            matches!(
                e,
                SceneEvent::EnsureTune(MusicTune::TitleCrazyDaveMainTheme)
            )
        })
        .count();
    assert!(
        ensured >= 3,
        "the selector holds the title theme: {ensured}"
    );
}
