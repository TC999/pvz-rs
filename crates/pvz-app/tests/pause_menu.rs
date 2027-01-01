//! The in-level pause menu's freeze/resume contract (M7 pause menu).
//!
//! Opening the options box over the board is C++ `Board::Pause(true)` (via
//! `LawnApp::ModalOpen`): the board's `mPaused` flag goes up, the sound system
//! freezes its MUTE_ON_PAUSE foley and the music pauses. Back To Game is
//! `Board::Pause(false)`. These pin the scene-level half of that (the audible
//! half rides `pending_game_pause` to the shell's AudioSystem).

use pvz_app::scene::{
    apply_exit, selector_adventure_clicked, tick, AppSession, OverlayKind, Scene, SceneEvent,
    SceneExit,
};

fn to_playing() -> AppSession {
    let mut s = AppSession::new(None, false, false);
    let mut events = Vec::new();
    apply_exit(&mut s, SceneExit::TitleDone, &mut events);
    assert!(selector_adventure_clicked(&mut s, &mut events));
    apply_exit(&mut s, SceneExit::AdventureSelected, &mut events);
    events.clear();
    let mut ticks = 0;
    while s.scene != Scene::Playing && ticks < 6000 {
        tick(&mut s, 1.0, &mut events);
        ticks += 1;
        if events.contains(&SceneEvent::StartPlaying) {
            apply_exit(&mut s, SceneExit::IntroFinished, &mut events);
        }
        events.clear();
    }
    assert_eq!(s.scene, Scene::Playing, "reached playing in {ticks} ticks");
    s
}

#[test]
fn the_pause_menu_freezes_the_board_and_back_to_game_resumes_it() {
    // ref: Board::Pause (Board.cpp:4648-4669) + LawnApp::ModalOpen/ModalClose
    // (1100-1114): mPaused goes up with the box and the foley/music pause rides
    // the pending flag; Back To Game is Pause(false).
    let mut s = to_playing();
    s.options_from_board = true;
    s.pause_board_for_menu();
    assert!(
        s.board.as_ref().unwrap().base.paused,
        "mPaused = true while the menu is up"
    );
    assert_eq!(
        s.pending_game_pause,
        Some(true),
        "GamePause + GameMusicPause are queued for the shell"
    );
    s.scene = Scene::Overlay(OverlayKind::Options);
    s.scene_age = 0;
    s.close_overlay();
    assert_eq!(s.scene, Scene::Playing);
    assert!(
        !s.board.as_ref().unwrap().base.paused,
        "Board::Pause(false) when the box closes"
    );
    assert_eq!(
        s.pending_game_pause,
        Some(false),
        "the foley and the tune are woken where they stopped"
    );
}

#[test]
fn the_pause_menu_shows_the_coin_bank_when_the_player_has_coins() {
    // ref: Board::Pause 4654-4657 -- ShowCoinBank() defaults to 1000 ticks
    let mut s = to_playing();
    let mut player = pvz_core::save::player::PlayerInfo::new();
    player.coins = 25;
    s.player = Some(player);
    s.options_from_board = true;
    s.pause_board_for_menu();
    assert_eq!(
        s.board.as_ref().unwrap().base.coin_bank_fade_count,
        1000,
        "a player with coins sees the bank fade in"
    );

    let mut s = to_playing();
    let mut player = pvz_core::save::player::PlayerInfo::new();
    player.coins = 0;
    s.player = Some(player);
    s.options_from_board = true;
    s.pause_board_for_menu();
    assert_eq!(
        s.board.as_ref().unwrap().base.coin_bank_fade_count,
        0,
        "a broke player does not"
    );
}

#[test]
fn pause_during_the_level_intro_keeps_the_audio_playing() {
    // ref: Board::Pause 4659-4663 -- SCENE_LEVEL_INTRO skips the sound/music
    // half (the seed chooser's menu box is the in-intro path).
    let mut s = to_playing();
    s.scene = Scene::SeedChoosing;
    s.options_from_chooser = true;
    s.pause_board_for_menu();
    assert!(s.board.as_ref().unwrap().base.paused);
    assert_eq!(
        s.pending_game_pause, None,
        "the intro pause leaves the tune and the foley alone"
    );
    s.resume_board_from_menu();
    assert!(!s.board.as_ref().unwrap().base.paused);
    assert_eq!(
        s.pending_game_pause,
        Some(false),
        "the resume is queued and idempotent when the audio never paused"
    );
}

#[test]
fn pausing_an_already_paused_board_is_a_noop() {
    // ref: Board::Pause 4650-4651 -- the second pause returns before anything
    let mut s = to_playing();
    s.pause_board_for_menu();
    s.pending_game_pause = None;
    s.pause_board_for_menu();
    assert_eq!(s.pending_game_pause, None, "the second pause does nothing");
}

#[test]
fn restart_from_the_pause_menu_cancels_the_frozen_foley_instead_of_resuming() {
    // ref: NewOptionsDialog.cpp:375-380 -- StopAllMusic + CancelPausedFoley, then
    // PreNewGame(RESTART). The paused level's foley must not wake for a board
    // that no longer exists.
    let mut s = to_playing();
    s.options_from_board = true;
    s.pause_board_for_menu();
    s.scene = Scene::Overlay(OverlayKind::Options);
    s.restart_level_confirmed();
    assert!(
        s.pending_cancel_paused_foley,
        "the frozen foley is cancelled"
    );
    assert_eq!(
        s.pending_game_pause, None,
        "no resume is queued for the old board"
    );
    let board = s.board.as_ref().expect("the restarted board is built");
    assert!(!board.base.paused, "the fresh board starts unpaused");
}

#[test]
fn leaving_from_the_pause_menu_stops_the_tune_and_drops_the_frozen_foley() {
    // ref: LawnApp::DoBackToMain (585-590) -- StopAllMusic + CancelPausedFoley
    let mut s = to_playing();
    s.options_from_board = true;
    s.pause_board_for_menu();
    s.scene = Scene::Overlay(OverlayKind::Options);
    s.back_to_main_confirmed();
    assert_eq!(s.scene, Scene::Selector);
    assert!(s.board.is_none(), "the board is gone");
    assert!(
        s.pending_cancel_paused_foley,
        "the frozen foley is cancelled"
    );
    assert_eq!(s.pending_game_pause, None, "nothing wakes for the old board");
    assert_eq!(s.pending_music, Some("STOP_MUSIC"));
}

fn pak() -> Option<std::path::PathBuf> {
    ["main.pak", "../../main.pak", "../../../main.pak"]
        .iter()
        .map(std::path::Path::new)
        .find(|p| p.is_file())
        .map(|p| p.to_path_buf())
}

#[test]
fn a_paused_board_freezes_its_entity_reanimation_but_not_the_almanac_showcase() {
    // ref: Board::Update (5712-5718) -- a paused board returns before the
    // entity arrays and the effect system tick; the menu's own showcase
    // animations (the almanac opened from the pause menu) keep playing.
    use pvz_app::assets::AssetStore;
    use pvz_core::enums::{SeedType, ZombieType};
    use pvz_core::reanim_defs::{plant_reanim, reanim_file, zombie_reanim};
    use pvz_reanim::ReanimLoopType;

    let Some(pak) = pak() else {
        return;
    };
    let mut store = AssetStore::open(Some(&pak));
    let zombie_path = reanim_file(zombie_reanim(ZombieType::ZombieNormal)).expect("zombie reanim");
    let plant_path = reanim_file(plant_reanim(SeedType::SeedPeashooter)).expect("plant reanim");
    assert!(store
        .reanim_instance(zombie_path, "zombie:0", "anim_idle", ReanimLoopType::Loop, 12.0)
        .is_some());
    assert!(store
        .reanim_instance(plant_path, "almanac_plant:0", "anim_idle", ReanimLoopType::Loop, 12.0)
        .is_some());
    let zombie_key = format!("{zombie_path}#zombie:0");
    let almanac_key = format!("{plant_path}#almanac_plant:0");
    let zombie_before = store.reanim_instance_by_key(&zombie_key).unwrap().anim_time;
    let almanac_before = store.reanim_instance_by_key(&almanac_key).unwrap().anim_time;

    store.update_reanim_instances(true);
    let zombie_paused = store.reanim_instance_by_key(&zombie_key).unwrap().anim_time;
    let almanac_paused = store.reanim_instance_by_key(&almanac_key).unwrap().anim_time;
    assert_eq!(zombie_paused, zombie_before, "the paused board's entity animation freezes");
    assert_ne!(almanac_paused, almanac_before, "the almanac showcase keeps animating");

    store.update_reanim_instances(false);
    let zombie_resumed = store.reanim_instance_by_key(&zombie_key).unwrap().anim_time;
    assert_ne!(zombie_resumed, zombie_paused, "the entity animation resumes");
}

#[test]
fn the_continue_box_freezes_the_tune_and_continue_resumes_it() {
    // ref: LawnApp::DoContinueDialog (654-660) -> AddDialog modal -> ModalOpen
    // (1100-1106) -> Board::Pause(true); KillDialog -> ModalClose -> Pause(false).
    // The loaded-save box used to stop the animation but leave the music on.
    let mut s = to_playing();
    s.open_continue_dialog();
    assert!(s.continue_dialog.is_some());
    assert!(
        s.board.as_ref().unwrap().base.paused,
        "the modal continue box pauses the board"
    );
    assert_eq!(
        s.pending_game_pause,
        Some(true),
        "GamePause + GameMusicPause are queued behind the box"
    );
    s.resolve_continue(pvz_ui::dialog::ContinueAnswer::Continue);
    assert!(s.continue_dialog.is_none());
    assert!(
        !s.board.as_ref().unwrap().base.paused,
        "Continue closes the box and resumes the board"
    );
    assert_eq!(
        s.pending_game_pause,
        Some(false),
        "the foley and the tune wake up again"
    );
}

#[test]
fn the_continue_box_restart_confirm_keeps_the_pause_until_answered() {
    // ref: ContinueDialog.cpp:162-190 -- DIALOG_RESTARTCONFIRM stacks on top of
    // the continue box; the board stays paused until the player answers.
    let mut s = to_playing();
    s.open_continue_dialog();
    s.resolve_continue(pvz_ui::dialog::ContinueAnswer::NewGame);
    assert!(s.dialog.is_some(), "the restart confirm is up");
    assert!(s.continue_dialog.is_some(), "the continue box stays under it");
    assert!(s.board.as_ref().unwrap().base.paused);
    let intent = s.resolve_dialog(pvz_ui::dialog::DialogResult::No);
    assert_eq!(intent, pvz_app::scene::DialogIntent::Dismiss);
    assert!(s.dialog.is_none());
    assert!(s.continue_dialog.is_some());
    assert!(
        s.board.as_ref().unwrap().base.paused,
        "cancelling the confirm returns to the paused continue box"
    );
    s.resolve_continue(pvz_ui::dialog::ContinueAnswer::Continue);
    assert!(!s.board.as_ref().unwrap().base.paused);
    assert_eq!(s.pending_game_pause, Some(false));
}

#[test]
fn cancelling_from_the_continue_box_drops_the_frozen_board_audio() {
    // ref: ContinueDialog.cpp:191-202 -- quit leaves for the selector with the
    // board thrown away: the frozen foley and tune must not come back.
    let mut s = to_playing();
    s.open_continue_dialog();
    s.resolve_continue(pvz_ui::dialog::ContinueAnswer::Quit);
    assert_eq!(s.scene, Scene::Selector);
    assert!(s.board.is_none(), "the board is gone");
    assert!(s.pending_cancel_paused_foley, "the frozen foley is dropped");
    assert_eq!(s.pending_music, Some("STOP_MUSIC"));
    assert_eq!(s.pending_game_pause, None, "nothing wakes for the old board");
}
