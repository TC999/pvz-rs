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
fn the_first_level_opens_with_a_tutorial_hint() {
    // ref: Board.cpp:5676-5688 -- level 1 on a first play-through opens with
    // the "click the seed packet" tutorial hint at the bottom of the lawn.
    let mut s = session();
    let mut events = Vec::new();
    apply_exit(&mut s, SceneExit::TitleDone, &mut events);
    assert!(selector_adventure_clicked(&mut s, &mut events));
    apply_exit(&mut s, SceneExit::AdventureSelected, &mut events);
    let mut ticks = 0;
    while s.scene != Scene::Playing && ticks < 5000 {
        tick(&mut s, 1.0, &mut events);
        ticks += 1;
        if events.contains(&SceneEvent::StartPlaying) {
            apply_exit(&mut s, SceneExit::IntroFinished, &mut events);
        }
    }
    assert_eq!(s.scene, Scene::Playing);
    assert!(
        s.message.is_being_displayed(),
        "level 1 first-time opens with a tutorial hint"
    );
    assert_eq!(
        s.message.label, "[ADVICE_CLICK_SEED_PACKET]",
        "the first hint names the seed packet"
    );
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

// =====================================================================
// The selector doors beyond adventure
// =====================================================================

use pvz_app::scene::{selector_button_clicked, DialogIntent};
use pvz_ui::selector::SelectorButton;

fn to_selector() -> AppSession {
    let mut s = AppSession::new(None, false, false);
    let mut events = Vec::new();
    apply_exit(&mut s, SceneExit::TitleDone, &mut events);
    s
}

#[test]
fn the_minigame_door_opens_the_challenge_screen() {
    // ref: GameSelector.cpp:1202-1205
    let mut s = to_selector();
    // unlock minigames so the door is live
    let mut profile = pvz_core::save::player::PlayerInfo::new();
    profile.level = 20;
    profile.has_unlocked_minigames = 1;
    s.player = Some(profile);
    s.sync_selector();

    let mut events = Vec::new();
    assert!(selector_button_clicked(
        &mut s,
        SelectorButton::Minigame,
        &mut events
    ));
    assert_eq!(
        s.scene,
        Scene::Overlay(pvz_app::scene::OverlayKind::Challenge)
    );
    let screen = s.challenge.as_ref().expect("a challenge screen");
    assert_eq!(
        screen.page,
        pvz_core::enums::ChallengePage::ChallengePageChallenge
    );
}

#[test]
fn a_locked_mode_door_answers_with_the_locked_message() {
    // ref: GameSelector.cpp:1181-1195
    let mut s = to_selector();
    let mut events = Vec::new();
    assert!(selector_button_clicked(
        &mut s,
        SelectorButton::Puzzle,
        &mut events
    ));
    let modal = s.dialog.as_ref().expect("the locked box");
    assert_eq!(modal.dialog.header, "[MODE_LOCKED]");
    assert_eq!(modal.dialog.lines, "[PUZZLE_LOCKED_MESSAGE]");
    // the scene did not change: the door was refused
    assert_eq!(s.scene, Scene::Selector);
}

#[test]
fn the_change_user_sign_opens_the_profile_picker() {
    // ref: GameSelector.cpp:1224-1226
    let mut s = to_selector();
    s.profiles = vec!["Dave".to_string(), "Penny".to_string()];
    let mut events = Vec::new();
    assert!(selector_button_clicked(
        &mut s,
        SelectorButton::ChangeUser,
        &mut events
    ));
    let picker = s.user_dialog.as_ref().expect("the picker");
    assert_eq!(picker.num_users, 2);
}

#[test]
fn the_rename_plate_opens_the_rename_box_above_the_picker() {
    // ref: UserDialog::ButtonDepress (169-186) -> LawnApp::DoRenameUserDialog
    // (925-933), which leaves DIALOG_USERDIALOG up under DIALOG_RENAMEUSER
    let mut s = to_selector();
    s.profiles = vec!["Dave".to_string(), "Penny".to_string()];
    s.switch_user("Dave");
    s.open_user_dialog();
    let picker = s.user_dialog.as_mut().expect("the picker");
    let plate = picker.rename_rect;
    let (x, y) = (plate.x + 5, plate.y + 5);
    assert_eq!(
        picker.mouse_down(x, y, 1),
        pvz_ui::user_dialog::UserAction::None,
        "the press only holds the plate"
    );
    assert_eq!(
        picker.mouse_up(x, y),
        pvz_ui::user_dialog::UserAction::Rename
    );

    let name = s
        .user_dialog
        .as_ref()
        .unwrap()
        .selected_name()
        .unwrap()
        .to_string();
    s.open_rename_user_dialog(&name);
    let box_ = s.new_user_dialog.as_ref().expect("the rename box");
    assert!(box_.rename_mode);
    assert_eq!(box_.edit_text, "Dave", "prefilled with the old name");
    assert!(s.user_dialog.is_some(), "the picker stays up underneath");
}

#[test]
fn switching_profiles_rebuilds_the_selector() {
    // ref: LawnApp::FinishUserDialog (736-758)
    let mut s = to_selector();
    s.profiles = vec!["Dave".to_string(), "Penny".to_string()];
    assert!(s.switch_user("Penny"));
    assert_eq!(s.player.as_ref().unwrap().name, "Penny");
    // an unknown name is refused
    assert!(!s.switch_user("Nobody"));
    assert_eq!(s.player.as_ref().unwrap().name, "Penny");
}

#[test]
fn deleting_the_current_profile_falls_back_to_another() {
    // ref: LawnApp::FinishConfirmDeleteUserDialog (882-923)
    let mut s = to_selector();
    s.profiles = vec!["Dave".to_string(), "Penny".to_string()];
    s.switch_user("Dave");
    s.delete_user("Dave");
    assert_eq!(s.profiles, vec!["Penny".to_string()]);
    assert_eq!(s.player.as_ref().unwrap().name, "Penny");
}

#[test]
fn deleting_the_last_profile_opens_the_create_box() {
    let mut s = to_selector();
    s.profiles = vec!["Dave".to_string()];
    s.switch_user("Dave");
    s.delete_user("Dave");
    assert!(s.player.is_none());
    assert!(s.new_user_dialog.is_some(), "the create box takes over");
    // ref: LawnApp.cpp:913-916 -- and the selector parks in NEW_USER
    assert!(s.selector_new_user);
    assert!(s.awaiting_new_user());
}

#[test]
fn renaming_a_profile_keeps_it_current() {
    // ref: LawnApp::FinishRenameUserDialog (935-979)
    let mut s = to_selector();
    s.profiles = vec!["Dave".to_string()];
    s.switch_user("Dave");
    assert!(s.rename_user("Dave", "Zed"));
    assert_eq!(s.profiles, vec!["Zed".to_string()]);
    assert_eq!(s.player.as_ref().unwrap().name, "Zed");
    // a duplicate name is refused
    s.profiles.push("Penny".to_string());
    assert!(!s.rename_user("Zed", "Penny"));
    assert_eq!(s.player.as_ref().unwrap().name, "Zed");
}

#[test]
fn the_quit_box_asks_before_leaving() {
    // ref: LawnApp::ConfirmQuit (1770-1777)
    let mut s = to_selector();
    s.open_quit_confirm();
    let modal = s.dialog.as_ref().expect("the quit box");
    assert_eq!(modal.dialog.header, "[QUIT_HEADER]");
    assert_eq!(modal.on_yes, DialogIntent::Quit);

    let yes = modal.dialog.yes_button.expect("a yes button").rect;
    let mut modal = s.dialog.take().unwrap();
    modal.dialog.mouse_down(yes.x + 5, yes.y + 5);
    let result = modal.dialog.mouse_up(yes.x + 5, yes.y + 5);
    s.dialog = Some(modal);
    assert_eq!(s.resolve_dialog(result), DialogIntent::Quit);
    assert!(s.dialog.is_none(), "the box closed");
}

#[test]
fn the_quit_box_cancel_keeps_the_selector() {
    let mut s = to_selector();
    s.open_quit_confirm();
    assert_eq!(
        s.resolve_dialog(pvz_ui::dialog::DialogResult::No),
        DialogIntent::Dismiss
    );
    assert_eq!(s.scene, Scene::Selector);
}

#[test]
fn the_challenge_screen_plays_a_tile() {
    let mut s = to_selector();
    s.open_challenge(pvz_core::enums::ChallengePage::ChallengePageChallenge);
    let index = pvz_core::challenge_defs::challenge_index(
        pvz_core::enums::GameMode::GamemodeChallengeWarAndPeas,
    )
    .unwrap();
    let rect = pvz_ui::challenge_screen::tile_rect(index);
    let mut screen = s.challenge.take().unwrap();
    let action = {
        let facts = s.challenge_facts();
        screen.mouse_up(&facts, rect.x + 10, rect.y + 10)
    };
    s.challenge = Some(screen);
    assert_eq!(
        action,
        pvz_ui::challenge_screen::ChallengeAction::Play(
            pvz_core::enums::GameMode::GamemodeChallengeWarAndPeas
        )
    );
}
// =====================================================================
// The overlay controls
// =====================================================================

#[test]
fn the_options_panel_controls_are_clickable_and_map_to_volumes() {
    // ref: NewOptionsDialog.cpp:69-78 -- the widgets write straight into the
    // app's volumes, so the panel must not be a read-only picture
    use pvz_ui::options_draw::{
        control_rect, hit_test_control, slider_value_at, OptionsControl, OptionsLayout,
    };
    let layout = OptionsLayout::new(true);
    let rect = control_rect(OptionsControl::MusicVolume, &layout);
    assert_eq!(
        hit_test_control(&layout, rect.x + 60, rect.y + 5),
        Some(OptionsControl::MusicVolume)
    );
    // a mid-slot click maps to a mid volume, not to 0
    let mid = slider_value_at(OptionsControl::MusicVolume, &layout, rect.x + 56);
    assert!((0.3..0.7).contains(&mid), "mid-slot value was {mid}");
}

#[test]
fn the_zombatar_editor_walks_its_own_buttons() {
    // ref: ZombatarWidget::ButtonDepress (1433-1519)
    use pvz_ui::zombatar_screen::{ZombatarClick, ZombatarState, BACK_RECT, FINISHED_RECT};
    let mut s = to_selector();
    let mut screen = pvz_ui::zombatar_screen::ZombatarScreen::default();
    assert_eq!(screen.state, ZombatarState::Create);

    // the create sheet's finished button arms the confirm slide
    let (x, y, w, h) = FINISHED_RECT;
    assert_eq!(screen.click(0, x + w / 2, y + h / 2), ZombatarClick::State);
    assert_eq!(screen.state, ZombatarState::ToConfirm);

    // the back button leaves
    screen.change_state(ZombatarState::Create);
    let (bx, by, bw, bh) = BACK_RECT;
    assert_eq!(
        screen.click(0, bx + bw / 2, by + bh / 2),
        ZombatarClick::Close
    );
    s.zombatar = Some(screen);
}

#[test]
fn deleting_a_zombatar_head_keeps_the_cursor_valid() {
    // ref: ZombatarWidget::DeleteCurrent (572-602)
    let mut s = to_selector();
    let mut player = pvz_core::save::player::PlayerInfo::new();
    player.name = "Dave".into();
    let mut heads = pvz_core::zombatar::ZombatarHeads::new();
    let draft = pvz_core::zombatar::ZombatarDraft::reset();
    heads.save_draft(&draft);
    heads.save_draft(&draft);
    player.zombatar_data = heads.data;
    s.player = Some(player);
    s.zombatar = Some(pvz_ui::zombatar_screen::ZombatarScreen::default());
    if let Some(screen) = s.zombatar.as_mut() {
        screen.current_index = 1;
    }
    s.delete_current_zombatar();
    let heads = pvz_core::zombatar::ZombatarHeads {
        data: s.player.as_ref().unwrap().zombatar_data.clone(),
    };
    assert_eq!(heads.head_count(), 1);
    assert_eq!(s.zombatar.as_ref().unwrap().current_index, 0);
}

// =====================================================================
// The starting-game countdown (GameSelector.cpp:758-793)
// =====================================================================

use pvz_app::scene::start_selector_countdown;

/// ref: GameSelector.cpp:1162-1168 -- a mode door spawns the zombie hand and
/// the countdown does not build the board until 450 ticks have passed.
#[test]
fn the_starting_countdown_builds_the_board_after_450_ticks() {
    let mut s = session();
    apply_exit(&mut s, SceneExit::TitleDone, &mut Vec::new());

    let mut events = Vec::new();
    start_selector_countdown(&mut s, &mut events);
    assert!(s.starting_game, "the countdown is armed");
    assert_eq!(s.starting_game_counter, 0);

    // 450 ticks in the board has not built yet
    for _ in 0..450 {
        tick(&mut s, 1.0, &mut events);
    }
    assert_eq!(s.scene, Scene::Selector, "still the selector");
    assert!(s.board.is_none(), "the board has not built");
    assert!(s.starting_game, "the countdown keeps running");

    // the 451st tick kills the selector and routes the adventure
    tick(&mut s, 1.0, &mut events);
    assert!(!s.starting_game, "the countdown is over");
    assert_eq!(s.scene, Scene::LevelIntro, "the level intro starts");
    assert!(s.board.is_some(), "the board has built");
}

/// ref: GameSelector.cpp:795 -- an evil laugh plays part-way through.
#[test]
fn the_evil_laugh_plays_at_tick_125() {
    let mut s = session();
    apply_exit(&mut s, SceneExit::TitleDone, &mut Vec::new());
    let mut events = Vec::new();
    start_selector_countdown(&mut s, &mut events);

    for _ in 0..125 {
        tick(&mut s, 1.0, &mut events);
    }
    assert!(
        events.contains(&SceneEvent::Sound("SOUND_EVILLAUGH")),
        "the evil laugh plays at 125"
    );
    // and only once
    let count = events
        .iter()
        .filter(|e| matches!(e, SceneEvent::Sound("SOUND_EVILLAUGH")))
        .count();
    assert_eq!(count, 1, "played exactly once");
}

/// ref: GameSelector.cpp:1145 -- ClickedAdventure stops all music immediately
/// and the 450-tick countdown runs without music. The selector used to send
/// EnsureTune(Title) every tick, which restarted the title theme right after
/// the click's STOP_MUSIC; it must stay stopped while the countdown runs.
#[test]
fn the_starting_countdown_does_not_rearm_the_title_theme() {
    let mut s = session();
    apply_exit(&mut s, SceneExit::TitleDone, &mut Vec::new());
    let mut events = Vec::new();
    start_selector_countdown(&mut s, &mut events);
    assert!(
        events.contains(&SceneEvent::MusicChange("STOP_MUSIC")),
        "the adventure click stops the title music immediately: {events:?}"
    );
    events.clear();
    for _ in 0..450 {
        tick(&mut s, 1.0, &mut events);
    }
    assert!(s.starting_game, "the countdown is still running");
    assert!(
        !events.iter().any(|e| matches!(
            e,
            SceneEvent::EnsureTune(pvz_audio::MusicTune::TitleCrazyDaveMainTheme)
        )),
        "the title theme must not be re-armed during the countdown: {events:?}"
    );
}

/// ref: CutScene::StartLevelIntro (928-951) -- the board/cutscene creation
/// picks the intro music: the cinematic plays PoolWateryGraves, Dave levels
/// the title theme, the rest ChooseYourSeeds.
#[test]
fn the_intro_picks_its_music_like_cpp() {
    // first run -> GAMEMODE_INTRO cinematic
    let mut s = session();
    apply_exit(&mut s, SceneExit::TitleDone, &mut Vec::new());
    let mut events = Vec::new();
    start_selector_countdown(&mut s, &mut events);
    s.starting_game_counter = 451;
    tick(&mut s, 1.0, &mut events);
    assert_eq!(s.game_mode, pvz_core::enums::GameMode::GamemodeIntro);
    assert_eq!(s.pending_tune, Some(pvz_audio::MusicTune::PoolWateryGraves));

    // a normal adventure board: follow intro_music's own rule
    let mut s = session();
    let mut player = pvz_core::save::player::PlayerInfo::new();
    player.level = 2;
    s.player = Some(player);
    s.game_mode = pvz_core::enums::GameMode::GamemodeAdventure;
    s.level = 2;
    s.pre_new_game();
    let dave = s
        .cutscene
        .as_ref()
        .expect("cutscene")
        .durations
        .crazy_dave_time;
    let expected = if dave > 0 {
        pvz_audio::MusicTune::TitleCrazyDaveMainTheme
    } else {
        pvz_audio::MusicTune::ChooseYourSeeds
    };
    assert_eq!(s.pending_tune, Some(expected), "dave_time={dave}");
}

/// A first-time level-1 adventure with no save file opens the intro cinematic,
/// and the cinematic hands over to the level-1 adventure when it ends.
///
/// ref: GameSelector.cpp:768-772 routes it to `GAMEMODE_INTRO`; the film runs
/// from `CutScene::UpdateIntro` (CutScene.cpp:2232-2263) and ends with
/// `PreNewGame(GAMEMODE_ADVENTURE, false)` (2259-2262). Building the INTRO
/// board and never running the film -- what the port used to do -- left a pool
/// lawn with six mowers and an empty bank on screen.
#[test]
fn a_fresh_profile_plays_the_intro_then_starts_level_one() {
    let mut s = session(); // player is None, level 1
    apply_exit(&mut s, SceneExit::TitleDone, &mut Vec::new());
    let mut events = Vec::new();
    start_selector_countdown(&mut s, &mut events);
    for _ in 0..451 {
        tick(&mut s, 1.0, &mut events);
    }
    assert_eq!(
        s.game_mode,
        pvz_core::enums::GameMode::GamemodeIntro,
        "a brand-new profile opens the intro cinematic"
    );
    assert_eq!(s.scene, Scene::LevelIntro);

    // the film lasts TimeIntro_End ticks (1389) at ten per tick
    let mut ticks = 0;
    while s.game_mode == pvz_core::enums::GameMode::GamemodeIntro && ticks < 2000 {
        tick(&mut s, 1.0, &mut events);
        ticks += 1;
    }
    assert_eq!(ticks, 1389, "the film ends at TimeIntro_End");
    assert_eq!(
        s.game_mode,
        pvz_core::enums::GameMode::GamemodeAdventure,
        "and starts the adventure"
    );
    // ref: InitLevel 996-1004 + 1348-1355 -- the tutorial lawn and its sun
    let board = s.board.as_ref().expect("the level board is up");
    assert_eq!(
        board.base.background,
        pvz_core::enums::BackgroundType::Background1Day
    );
    assert_eq!(board.base.sun_money, 150);
}

/// The film's garden appears on its own first tick, not when the board is built.
///
/// ref: CutScene::UpdateIntro (2236-2239) -- LoadIntroBoard runs at
/// mCutsceneTime == 10, after the board has been built empty (its black screen
/// covers the empty lawn). LoadIntroBoard then calls ClearUpsellBoard
/// (1792 -> 1742-1778), which frees the freshly-made mowers before planting.
#[test]
fn the_intro_board_loads_on_the_first_film_tick() {
    let mut s = session();
    apply_exit(&mut s, SceneExit::TitleDone, &mut Vec::new());
    let mut events = Vec::new();
    start_selector_countdown(&mut s, &mut events);
    for _ in 0..451 {
        tick(&mut s, 1.0, &mut events);
    }
    assert_eq!(s.game_mode, pvz_core::enums::GameMode::GamemodeIntro);
    let built = s.board.as_ref().expect("the intro board is up");
    assert_eq!(
        built.plants.max_used_count(),
        0,
        "the board is built empty; the garden comes at t == 10"
    );
    assert_eq!(built.zombies.max_used_count(), 0);
    assert!(
        built.lawn_mowers.max_used_count() > 0,
        "the fresh board still has its mowers"
    );

    tick(&mut s, 1.0, &mut events);
    assert_eq!(
        s.cutscene.as_ref().unwrap().cutscene_time,
        10,
        "the first film tick fires LoadBoard"
    );
    let loaded = s.board.as_ref().unwrap();
    assert!(
        loaded.plants.max_used_count() > 20,
        "the garden is planted"
    );
    assert_eq!(loaded.zombies.max_used_count(), 16, "the horde is lined up");
    assert_eq!(
        loaded.lawn_mowers.max_used_count(),
        0,
        "ClearUpsellBoard freed the mowers"
    );
}

/// The film's horde stands still.
///
/// ref: `Zombie::Update` (4309-4322): `doUpdate` is false during SCENE_LEVEL_INTRO
/// unless the zombie is off the board. Every zombie on the cinematic board has
/// `mFromWave == 0` (AddUpsellZombie -> AddZombieInRow(..., 0)), so the whole
/// garden is a frozen picture while the film runs -- exactly like the C++.
#[test]
fn the_intro_film_holds_the_garden_still() {
    let mut s = session();
    apply_exit(&mut s, SceneExit::TitleDone, &mut Vec::new());
    let mut events = Vec::new();
    start_selector_countdown(&mut s, &mut events);
    for _ in 0..451 {
        tick(&mut s, 1.0, &mut events);
    }
    assert_eq!(s.game_mode, pvz_core::enums::GameMode::GamemodeIntro);
    // ref: CutScene::UpdateIntro (2236-2239) -- the garden appears on the
    // first film tick (mCutsceneTime == 10), so tick once before looking
    tick(&mut s, 1.0, &mut events);

    let positions = |session: &AppSession| -> Vec<f32> {
        let board = session.board.as_ref().expect("the intro board is up");
        (0..board.zombies.max_used_count())
            .filter_map(|index| board.zombies.get_at(index as u32))
            .filter(|zombie| !zombie.dead)
            .map(|zombie| zombie.pos_x)
            .collect()
    };
    let start = positions(&s);
    assert!(!start.is_empty(), "the film's horde is on the lawn");
    for _ in 0..100 {
        tick(&mut s, 1.0, &mut events);
    }
    assert_eq!(
        positions(&s),
        start,
        "the garden must not move during the film"
    );
}

/// The film mutes the board but still plays its own two cues.
///
/// ref: LoadIntroBoard (CutScene.cpp:1793) raises mMuteSoundsForCutscene and
/// UpdateIntro lifts it only around SOUND_HUGE_WAVE (2249-2251) and
/// SOUND_SIREN (2255-2257); the flag dies with the cut scene (125).
#[test]
fn the_intro_film_mutes_the_garden_but_plays_its_own_cues() {
    let mut s = session();
    apply_exit(&mut s, SceneExit::TitleDone, &mut Vec::new());
    let mut events = Vec::new();
    start_selector_countdown(&mut s, &mut events);
    for _ in 0..451 {
        tick(&mut s, 1.0, &mut events);
    }
    assert_eq!(s.game_mode, pvz_core::enums::GameMode::GamemodeIntro);

    // first film tick: LoadBoard raises the mute flag, clears the pre-update flag
    tick(&mut s, 1.0, &mut events);
    {
        let cutscene = s.cutscene.as_ref().unwrap();
        assert!(
            cutscene.mute_sounds_for_cutscene,
            "LoadIntroBoard mutes the board"
        );
        assert!(
            !cutscene.pre_updating_board,
            "mPreUpdatingBoard is cleared after the 100 pre-updates"
        );
    }

    // a board sound queued during the film is swallowed
    s.board
        .as_mut()
        .unwrap()
        .pending_sounds
        .push("SOUND_BUZZER");
    events.clear();
    tick(&mut s, 1.0, &mut events);
    assert!(
        !events.contains(&SceneEvent::Sound("SOUND_BUZZER")),
        "the mute flag drops the board foley"
    );

    // run to the film cues: both play even though the board stays muted
    events.clear();
    let mut guard = 0;
    let mut heard_siren = false;
    let mut heard_wave = false;
    while guard < 1200 {
        tick(&mut s, 1.0, &mut events);
        guard += 1;
        heard_siren |= events.contains(&SceneEvent::Sound("SOUND_SIREN"));
        heard_wave |= events.contains(&SceneEvent::Sound("SOUND_HUGE_WAVE"));
        events.clear();
        if heard_siren && heard_wave {
            break;
        }
    }
    assert!(heard_siren, "SOUND_SIREN plays with the mute lifted");
    assert!(
        heard_wave,
        "SOUND_HUGE_WAVE plays with the mute lifted"
    );

    // the film hands over to the adventure and a fresh cut scene (mute off)
    while s.game_mode == pvz_core::enums::GameMode::GamemodeIntro && guard < 2000 {
        tick(&mut s, 1.0, &mut events);
        guard += 1;
        events.clear();
    }
    assert_eq!(
        s.game_mode,
        pvz_core::enums::GameMode::GamemodeAdventure,
        "the film ends"
    );
    assert!(
        !s.cutscene
            .as_ref()
            .unwrap()
            .mute_sounds_for_cutscene,
        "the mute flag dies with the old cut scene"
    );
}
// =====================================================================
// The award-screen story interludes (AwardScreen::StartButtonPressed)
// =====================================================================

fn player_at_level(level: i32) -> AppSession {
    let mut s = session();
    let mut player = pvz_core::save::player::PlayerInfo::new();
    player.level = level;
    s.player = Some(player);
    s
}

/// ref: AwardScreen.cpp:245-252 -- a paper note (levels 10/20/30/40/50) stops
/// every tune and plays FOLEY_PAPER; every other award keeps the zen theme.
#[test]
fn the_award_screen_sets_its_music_like_the_cpp_ctor() {
    let mut s = player_at_level(10);
    let mut events = Vec::new();
    s.show_award_screen(pvz_core::enums::AwardType::AwardForlevel, &mut events);
    assert!(
        events.contains(&SceneEvent::MusicChange("STOP_MUSIC")),
        "{events:?}"
    );
    assert!(
        events.contains(&SceneEvent::Sound("FOLEY_PAPER")),
        "{events:?}"
    );

    let mut s = player_at_level(12);
    let mut events = Vec::new();
    s.show_award_screen(pvz_core::enums::AwardType::AwardForlevel, &mut events);
    assert!(
        events.contains(&SceneEvent::EnsureTune(pvz_audio::MusicTune::ZenGarden)),
        "{events:?}"
    );
    assert!(
        !events.contains(&SceneEvent::MusicChange("STOP_MUSIC")),
        "{events:?}"
    );
}

/// ref: Board::FadeOutLevel (Board.cpp:1828) -- collecting the level award
/// stops the level tune before the win jingle plays.
#[test]
fn collecting_the_level_award_stops_the_music_before_the_win_jingle() {
    let mut s = player_at_level(3);
    s.pre_new_game();
    s.scene = Scene::Playing;
    if let Some(board) = s.board.as_mut() {
        board
            .pending_level_end_events
            .push(pvz_core::level_end::LevelEndEvent::StopAllMusic);
        board
            .pending_level_end_events
            .push(pvz_core::level_end::LevelEndEvent::WinMusic);
    }
    let mut events = Vec::new();
    tick(&mut s, 1.0, &mut events);
    let stop = events
        .iter()
        .position(|e| *e == SceneEvent::MusicChange("STOP_MUSIC"));
    let win = events
        .iter()
        .position(|e| *e == SceneEvent::MusicChange("WIN_MUSIC"));
    assert!(stop.is_some() && win.is_some(), "events: {events:?}");
    assert!(
        stop < win,
        "the tune stops before the win jingle: {events:?}"
    );
}

#[test]
fn the_level_15_award_opens_the_almanac_and_resumes_after_it() {
    // ref: AwardScreen.cpp:523-526 -- DoAlmanacDialog, then the next level
    let mut s = player_at_level(15);
    s.show_award_screen(pvz_core::enums::AwardType::AwardForlevel, &mut Vec::new());
    s.leave_award_screen(&mut Vec::new());
    assert!(matches!(
        s.scene,
        Scene::Overlay(pvz_app::scene::OverlayKind::Almanac { .. })
    ));
    assert!(s.award_interlude);
    // closing the almanac builds the next level instead of the selector
    s.close_overlay();
    assert_eq!(s.scene, Scene::LevelIntro);
    assert!(!s.award_interlude);
    assert_eq!(s.level, 15);
}

#[test]
fn the_level_25_award_opens_the_store_intro_and_resumes_after_it() {
    // ref: AwardScreen.cpp:529-546 -- SetupForIntro(301), then the next level
    let mut s = player_at_level(25);
    s.show_award_screen(pvz_core::enums::AwardType::AwardForlevel, &mut Vec::new());
    s.leave_award_screen(&mut Vec::new());
    assert!(matches!(
        s.scene,
        Scene::Overlay(pvz_app::scene::OverlayKind::Store)
    ));
    assert!(s.award_interlude);
    assert!(s.store.is_some(), "the store intro screen was built");
    s.close_overlay();
    assert_eq!(s.scene, Scene::LevelIntro);
    assert!(!s.award_interlude);
}

#[test]
fn a_plain_level_award_goes_straight_to_the_next_level() {
    // ref: AwardScreen.cpp:569-570 -- PreNewGame(GAMEMODE_ADVENTURE)
    let mut s = player_at_level(12);
    s.show_award_screen(pvz_core::enums::AwardType::AwardForlevel, &mut Vec::new());
    s.leave_award_screen(&mut Vec::new());
    assert_eq!(s.scene, Scene::LevelIntro);
    assert!(!s.award_interlude);
    assert_eq!(s.level, 12);
}
