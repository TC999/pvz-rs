//! The scene machine flow: title -> selector -> intro -> chooser -> playing.

use pvz_app::scene::{
    apply_exit, selector_adventure_clicked, tick, AppSession, Scene, SceneEvent, SceneExit,
};

fn session() -> AppSession {
    AppSession::new(None, false, false)
}

#[test]
fn title_then_selector_then_adventure() {
    let mut s = session();
    let mut events = Vec::new();

    // the title ticks with loading done, then start is pressed
    tick(&mut s, 1.0, &mut events);
    assert_eq!(s.scene, Scene::Title);
    apply_exit(&mut s, SceneExit::TitleDone, &mut events);
    assert_eq!(s.scene, Scene::Selector);
}

#[test]
fn adventure_click_builds_the_board_and_intro() {
    let mut s = session();
    let mut events = Vec::new();
    apply_exit(&mut s, SceneExit::TitleDone, &mut events);
    assert!(
        selector_adventure_clicked(&mut s, &mut events),
        "the door is open"
    );
    apply_exit(&mut s, SceneExit::AdventureSelected, &mut events);
    assert_eq!(s.scene, Scene::LevelIntro);
    assert!(s.board.is_some());
    assert!(s.cutscene.is_some());
    // ref: the level -> background map, level 1 = day
    assert_eq!(
        s.board.as_ref().unwrap().base.background,
        pvz_core::enums::BackgroundType::Background1Day
    );
}

#[test]
fn the_intro_runs_to_start_playing() {
    let mut s = session();
    let mut events = Vec::new();
    apply_exit(&mut s, SceneExit::TitleDone, &mut events);
    assert!(selector_adventure_clicked(&mut s, &mut events));
    apply_exit(&mut s, SceneExit::AdventureSelected, &mut events);

    // level 1 first-time: no chooser (level <= 7), straight to playing
    let mut ticks = 0;
    while s.scene != Scene::Playing && ticks < 5000 {
        tick(&mut s, 1.0, &mut events);
        ticks += 1;
        if events.contains(&SceneEvent::StartPlaying) {
            apply_exit(&mut s, SceneExit::IntroFinished, &mut events);
        }
    }
    assert_eq!(s.scene, Scene::Playing, "reached playing in {ticks} ticks");
}

#[test]
fn level_13_opens_the_seed_chooser_mid_intro() {
    let mut s = session();
    s.level = 13; // past the level-7 gate: the chooser opens (slot pitch: Dave 2500 ticks)
    let mut events = Vec::new();
    apply_exit(&mut s, SceneExit::TitleDone, &mut events);
    assert!(selector_adventure_clicked(&mut s, &mut events));
    apply_exit(&mut s, SceneExit::AdventureSelected, &mut events);

    let dave = s.cutscene.as_ref().map(|c| {
        (
            c.durations.crazy_dave_time,
            c.durations.crazy_dave_dialog_start,
        )
    });
    let mut ticks = 0;
    while s.scene != Scene::SeedChoosing && ticks < 2000 {
        tick(&mut s, 1.0, &mut events);
        ticks += 1;
    }
    assert_eq!(
        s.scene,
        Scene::SeedChoosing,
        "dave={:?} ticks={ticks}",
        dave
    );

    // the player commits: the cutscene resumes and finishes
    apply_exit(&mut s, SceneExit::SeedsChosen, &mut events);
    let mut more = 0;
    while s.scene != Scene::Playing && more < 5000 {
        tick(&mut s, 1.0, &mut events);
        more += 1;
        if events.contains(&SceneEvent::StartPlaying) {
            apply_exit(&mut s, SceneExit::IntroFinished, &mut events);
        }
    }
    assert_eq!(s.scene, Scene::Playing);
}

#[test]
fn the_background_map_follows_the_areas() {
    // ref: the level -> background map
    assert_eq!(
        pvz_app::scene::background_for_level(1),
        pvz_core::enums::BackgroundType::Background1Day
    );
    assert_eq!(
        pvz_app::scene::background_for_level(11),
        pvz_core::enums::BackgroundType::Background2Night
    );
    assert_eq!(
        pvz_app::scene::background_for_level(21),
        pvz_core::enums::BackgroundType::Background3Pool
    );
    assert_eq!(
        pvz_app::scene::background_for_level(31),
        pvz_core::enums::BackgroundType::Background4Fog
    );
    assert_eq!(
        pvz_app::scene::background_for_level(41),
        pvz_core::enums::BackgroundType::Background5Roof
    );
}
