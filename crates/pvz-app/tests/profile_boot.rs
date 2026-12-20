//! `users.dat` boot loading: the profile list, the remembered user, and the
//! per-profile records behind them.
//!
//! The unit tests in `pvz-app::profile_store` cover the byte-level round trip;
//! these exercise the scene machine the way the app boots it.

use pvz_app::profile_store::ProfileStore;
use pvz_app::scene::{AppSession, Scene};
use pvz_core::save::player::PlayerInfo;

fn temp_dir(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("pvz-rs-boot-{tag}"));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

#[test]
fn a_first_run_boots_with_nobody_and_the_selector_asks_for_a_user() {
    // ref: LawnApp.cpp:1198-1201 -- no profile leaves mPlayerInfo null, which
    // is what makes GameSelector open the create-user dialog
    let dir = temp_dir("nobody");
    let store = ProfileStore::new(&dir);
    let session = AppSession::new(None, false, false).boot_with_store(store);

    assert!(session.player.is_none());
    assert!(session.profiles.is_empty());
    // ref: GameSelector.cpp:500-503 -- every mode stays locked without a profile
    assert!(session.selector.minigames_locked);
    assert!(session.selector.show_start_button);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_selector_puts_the_create_user_box_up_when_nobody_is_playing() {
    // ref: GameSelector.cpp:836-843 -- `mPlayerInfo == nullptr` opens
    // DIALOG_CREATEUSER and parks the selector in SELECTOR_NEW_USER
    let dir = temp_dir("auto-create");
    let store = ProfileStore::new(&dir);
    let mut session = AppSession::new(None, false, false).boot_with_store(store);
    session.scene = Scene::Selector;
    let mut events = Vec::new();
    pvz_app::scene::tick(&mut session, 1.0, &mut events);

    assert!(session.selector_new_user, "the selector is parked");
    let name_box = session
        .new_user_dialog
        .as_ref()
        .expect("the create box is up");
    assert_eq!(
        name_box.box_dialog.id,
        pvz_app::scene::CREATE_USER_DIALOG_ID
    );
    assert_eq!(
        name_box.box_dialog.header,
        pvz_ui::user_dialog::NEW_USER_HEADER
    );
    assert!(!name_box.rename_mode);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_cancelled_first_run_box_comes_back() {
    // ref: GameSelector.cpp:868-874 -- the state only leaves SELECTOR_NEW_USER
    // once the create box is gone, so the port re-opens it while nobody plays
    let dir = temp_dir("reopen");
    let store = ProfileStore::new(&dir);
    let mut session = AppSession::new(None, false, false).boot_with_store(store);
    session.scene = Scene::Selector;
    let mut events = Vec::new();
    pvz_app::scene::tick(&mut session, 1.0, &mut events);
    assert!(session.new_user_dialog.is_some());

    // the player cancels: the box closes ...
    session.new_user_dialog = None;
    // ... and the very next check puts it back, because there is still nobody
    assert!(
        session.ensure_new_user_dialog(),
        "the box comes straight back"
    );
    assert!(session.new_user_dialog.is_some());
    // a second call is a no-op while the box is up
    assert!(!session.ensure_new_user_dialog());
    let _ = &mut events;
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_profile_in_users_dat_suppresses_the_create_box() {
    // ref: GameSelector.cpp:844-848 -- with a profile the selector plays
    // `anim_sign` and never opens the create box
    let dir = temp_dir("has-user");
    let mut store = ProfileStore::new(&dir);
    store.load().unwrap();
    store.add_profile("Dave");
    store.save().unwrap();

    let store = ProfileStore::new(&dir);
    let mut session = AppSession::new(None, false, false).boot_with_store(store);
    session.scene = Scene::Selector;
    let mut events = Vec::new();
    pvz_app::scene::tick(&mut session, 1.0, &mut events);
    assert!(session.new_user_dialog.is_none());
    assert!(!session.selector_new_user);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn creating_the_first_profile_closes_the_box_and_ends_the_wait() {
    // ref: LawnApp.cpp:807-833 -- AddProfile, save, make current, kill both
    // boxes and re-sync the selector
    let dir = temp_dir("create-first");
    let mut store = ProfileStore::new(&dir);
    store.load().unwrap();
    let mut session = AppSession::new(None, false, false).boot_with_store(store);
    session.scene = Scene::Selector;
    let mut events = Vec::new();
    pvz_app::scene::tick(&mut session, 1.0, &mut events);
    assert!(session.new_user_dialog.is_some());

    // the shell's create path: add, save, switch
    let info = session.profile_store.as_mut().unwrap().add_profile("Dave");
    assert!(info.is_some(), "a fresh name is accepted");
    session.profiles = session.profile_store.as_ref().unwrap().names();
    assert!(session.switch_user("Dave"));
    session.new_user_dialog = None;
    session.selector_new_user = false;

    pvz_app::scene::tick(&mut session, 1.0, &mut events);
    assert!(session.new_user_dialog.is_none(), "the box stays closed");
    assert_eq!(session.player.as_ref().unwrap().name, "Dave");
    // the profile reached users.dat
    let mut reopened = ProfileStore::new(&dir);
    reopened.load().unwrap();
    assert_eq!(reopened.names(), vec!["Dave".to_string()]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_rename_with_no_target_never_creates_a_profile() {
    // ref: LawnApp::FinishRenameUserDialog (945-952) -- the rename path reads
    // the old name off the picker and returns when it is empty; it must never
    // fall through into the create branch and add a second record
    let dir = temp_dir("rename-no-target");
    let mut store = ProfileStore::new(&dir);
    store.load().unwrap();
    store.add_profile("Dave");
    store.save().unwrap();
    let store = ProfileStore::new(&dir);
    let mut session = AppSession::new(None, false, false).boot_with_store(store);
    session.pending_user = None;
    session.open_create_user_dialog();
    if let Some(dialog) = session.new_user_dialog.as_mut() {
        dialog.rename_mode = true;
    }
    // rename_user with no target is refused, and the profile list is untouched
    assert!(!session.rename_user("Nobody", "Penny"));
    assert_eq!(session.profiles, vec!["Dave".to_string()]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_name_warning_box_uses_the_lawn_strings() {
    // ref: LawnApp.cpp:777-800 -- `[ENTER_YOUR_NAME]` / `[USER_ERROR_MESSAGE]`
    let mut session = AppSession::new(None, false, false);
    session.open_name_error(false);
    let modal = session.dialog.as_ref().expect("a warning box");
    assert_eq!(modal.dialog.header, "[ENTER_YOUR_NAME]");
    assert_eq!(modal.dialog.lines, "[USER_ERROR_MESSAGE]");
    assert_eq!(modal.dialog.id, pvz_app::scene::CREATE_NAME_ERROR_DIALOG_ID);

    session.dialog = None;
    session.open_name_conflict(true);
    let modal = session.dialog.as_ref().expect("a conflict box");
    assert_eq!(modal.dialog.header, "[NAME_CONFLICT]");
    assert_eq!(modal.dialog.lines, "[ENTER_UNIQUE_PLAYER_NAME]");
    assert_eq!(modal.dialog.id, pvz_app::scene::RENAME_NAME_ERROR_DIALOG_ID);
}

#[test]
fn the_delete_confirm_stacks_above_the_picker() {
    // ref: LawnApp::DoConfirmDeleteUserDialog (869-880) -- the confirm is added
    // *after* DIALOG_USERDIALOG, so it is the frontmost box. The port used to
    // paint the message box first, which hid the confirm completely behind the
    // "WHO ARE YOU?" window.
    let mut session = AppSession::new(None, false, false);
    session.profiles = vec!["Dave".to_string(), "Penny".to_string()];
    session.open_user_dialog();
    session.open_delete_user_confirm("Dave");
    assert!(session.user_dialog.is_some(), "the picker stays up");
    assert!(session.dialog.is_some(), "and the confirm is on top of it");
    // the render list must paint the confirm last: the paint order is the
    // reverse of the C++ widget list
    let order = pvz_app::render::dialog_paint_order(&session);
    assert_eq!(
        order,
        vec!["user", "dialog"],
        "the picker paints first, the confirm last"
    );
}

#[test]
fn the_name_warning_stacks_above_the_create_box() {
    // ref: LawnApp.cpp:777-800 -- the warning is raised over DIALOG_CREATEUSER
    let mut session = AppSession::new(None, false, false);
    session.open_create_user_dialog();
    session.open_name_error(false);
    assert!(session.new_user_dialog.is_some());
    assert!(session.dialog.is_some());
    assert_eq!(
        pvz_app::render::dialog_paint_order(&session),
        vec!["new_user", "dialog"],
        "the create box paints first, the warning last"
    );
}

#[test]
fn the_rename_box_stacks_above_the_picker() {
    // ref: LawnApp::DoRenameUserDialog (925-933)
    let mut session = AppSession::new(None, false, false);
    session.profiles = vec!["Dave".to_string()];
    session.open_user_dialog();
    session.open_rename_user_dialog("Dave");
    assert_eq!(
        pvz_app::render::dialog_paint_order(&session),
        vec!["user", "new_user"]
    );
}

#[test]
fn the_delete_warning_names_the_profile() {
    // ref: LawnApp.cpp:869-880 -- `GetFormattedString(DELETE_USER_WARNING, ...)`
    let mut session = AppSession::new(None, false, false);
    session.open_delete_user_confirm("Penny");
    let modal = session.dialog.as_ref().expect("the confirm box");
    assert_eq!(modal.dialog.header, "[ARE_YOU_SURE]");
    assert!(
        modal.dialog.lines.contains("'Penny'"),
        "the name is substituted into the warning: {:?}",
        modal.dialog.lines
    );
    assert!(
        !modal.dialog.lines.contains("%s"),
        "the format slot is filled"
    );
}

#[test]
fn the_profile_list_and_progress_come_back_after_a_restart() {
    let dir = temp_dir("restart");

    // first run: create a profile and give it progress
    let mut store = ProfileStore::new(&dir);
    store.load().unwrap();
    let mut info = store.add_profile("Dave").unwrap();
    info.level = 22;
    info.coins = 375;
    info.has_unlocked_minigames = 1;
    info.finished_adventure = 1;
    store.save_player(&info).unwrap();

    // second run: the same directory
    let store = ProfileStore::new(&dir);
    let session = AppSession::new(None, false, false).boot_with_store(store);

    let player = session.player.as_ref().expect("Dave is back");
    assert_eq!(player.name, "Dave");
    assert_eq!(player.level, 22, "the level survived the restart");
    assert_eq!(player.coins, 375);
    // ref: GameSelector::SyncProfile -- a finished adventure opens every mode
    assert!(!session.selector.minigames_locked);
    assert!(session.selector.has_trophy);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_remembered_user_wins_over_the_first_profile() {
    // ref: LawnApp.cpp:1194-1196 -- `CurUser` is looked up first
    let dir = temp_dir("remembered");
    let mut store = ProfileStore::new(&dir);
    store.load().unwrap();
    store.add_profile("Dave");
    store.add_profile("Penny");
    store.save().unwrap();

    let store = ProfileStore::new(&dir);
    let session =
        AppSession::new(None, false, false).boot_with_store_and_user(store, Some("Penny"));
    assert_eq!(session.player.as_ref().unwrap().name, "Penny");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_remembered_user_that_no_longer_exists_falls_back() {
    // ref: LawnApp.cpp:1198-1201 -- the fallback runs when the lookup fails
    let dir = temp_dir("stale-user");
    let mut store = ProfileStore::new(&dir);
    store.load().unwrap();
    store.add_profile("Dave");
    store.save().unwrap();

    let store = ProfileStore::new(&dir);
    let session =
        AppSession::new(None, false, false).boot_with_store_and_user(store, Some("Ghost"));
    assert_eq!(session.player.as_ref().unwrap().name, "Dave");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn switching_users_loads_that_users_progress() {
    // ref: ProfileMgr::GetProfile -- the lookup is what pulls the details in
    let dir = temp_dir("switch");
    let mut store = ProfileStore::new(&dir);
    store.load().unwrap();
    let mut dave = store.add_profile("Dave").unwrap();
    dave.level = 8;
    store.save_player(&dave).unwrap();
    let mut penny = store.add_profile("Penny").unwrap();
    penny.level = 31;
    store.save_player(&penny).unwrap();
    store.save().unwrap();

    let store = ProfileStore::new(&dir);
    let mut session = AppSession::new(None, false, false).boot_with_store(store);
    assert_eq!(session.player.as_ref().unwrap().name, "Dave");
    assert_eq!(session.player.as_ref().unwrap().level, 8);

    assert!(session.switch_user("Penny"));
    assert_eq!(session.player.as_ref().unwrap().name, "Penny");
    assert_eq!(
        session.player.as_ref().unwrap().level,
        31,
        "the other profile's level came with it"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn deleting_the_current_user_persists_and_promotes_another() {
    // ref: LawnApp::FinishConfirmDeleteUserDialog (882-923)
    let dir = temp_dir("delete");
    let mut store = ProfileStore::new(&dir);
    store.load().unwrap();
    store.add_profile("Dave");
    store.add_profile("Penny");
    store.save().unwrap();

    let store = ProfileStore::new(&dir);
    let mut session = AppSession::new(None, false, false).boot_with_store(store);
    assert_eq!(session.player.as_ref().unwrap().name, "Dave");

    session.delete_user("Dave");
    assert_eq!(session.profiles, vec!["Penny".to_string()]);
    assert_eq!(session.player.as_ref().unwrap().name, "Penny");

    // the deletion reached the disk
    let mut reopened = ProfileStore::new(&dir);
    reopened.load().unwrap();
    assert_eq!(reopened.names(), vec!["Penny".to_string()]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn renaming_a_user_persists_and_keeps_it_current() {
    // ref: LawnApp::FinishRenameUserDialog (935-979)
    let dir = temp_dir("rename");
    let mut store = ProfileStore::new(&dir);
    store.load().unwrap();
    store.add_profile("Dave");
    store.save().unwrap();

    let store = ProfileStore::new(&dir);
    let mut session = AppSession::new(None, false, false).boot_with_store(store);
    assert!(session.rename_user("Dave", "Zed"));
    assert_eq!(session.player.as_ref().unwrap().name, "Zed");

    let mut reopened = ProfileStore::new(&dir);
    reopened.load().unwrap();
    assert_eq!(reopened.names(), vec!["Zed".to_string()]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_selector_message_fires_once_and_clears_the_flag() {
    // ref: GameSelector.cpp:853-865
    let dir = temp_dir("message");
    let mut store = ProfileStore::new(&dir);
    store.load().unwrap();
    let mut info = store.add_profile("Dave").unwrap();
    info.needs_message_on_game_selector = 1;
    store.save_player(&info).unwrap();
    store.save().unwrap();

    let store = ProfileStore::new(&dir);
    let mut session = AppSession::new(None, false, false).boot_with_store(store);
    assert!(
        session.pending_selector_message,
        "the flag came off the record"
    );

    assert!(session.take_selector_message(), "the note is raised");
    let modal = session.dialog.as_ref().expect("a box is up");
    assert_eq!(modal.dialog.header, "[ADVENTURE_COMPLETE_HEADER]");
    assert!(!session.pending_selector_message, "and the flag is cleared");

    session.dialog = None;
    assert!(!session.take_selector_message(), "it never fires twice");

    // ref: 855-856 -- the cleared flag was written back
    let mut reopened = ProfileStore::new(&dir);
    reopened.load().unwrap();
    let reloaded = reopened.get_profile("Dave").unwrap();
    assert_eq!(reloaded.needs_message_on_game_selector, 0);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_profile_with_no_user_file_still_boots() {
    // ref: PlayerInfo::LoadDetails 221-224 -- a missing file is not fatal
    let dir = temp_dir("bare");
    let mut store = ProfileStore::new(&dir);
    store.load().unwrap();
    // add the profile to users.dat but never write its record
    store.add_profile("Dave");
    store.save().unwrap();

    let store = ProfileStore::new(&dir);
    let session = AppSession::new(None, false, false).boot_with_store(store);
    let player = session.player.as_ref().expect("the profile is there");
    assert_eq!(player.name, "Dave");
    assert_eq!(player.level, 1, "a record-less profile starts fresh");
    assert_eq!(session.scene, Scene::Title, "boot still lands on the title");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_users_file_is_byte_compatible_with_the_core_writer() {
    // the store must not reshape the bytes `ProfileMgr::save` produces
    let dir = temp_dir("bytes");
    let mut store = ProfileStore::new(&dir);
    store.load().unwrap();
    store.add_profile("Dave");
    store.save().unwrap();

    let mut expected = pvz_core::save::profile::ProfileMgr::new();
    expected.add_profile("Dave");
    let on_disk = std::fs::read(dir.join("userdata/users.dat")).unwrap();
    assert_eq!(on_disk, expected.save(), "the file is the core's own bytes");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn saving_a_record_matches_the_core_layout() {
    let dir = temp_dir("record-bytes");
    let store = ProfileStore::new(&dir);
    let mut info = PlayerInfo::new();
    info.name = "Dave".to_string();
    info.id = 1;
    info.level = 5;
    store.save_player(&info).unwrap();

    let on_disk = std::fs::read(dir.join("userdata/user1.dat")).unwrap();
    assert_eq!(on_disk, info.save_details());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_paused_adventure_resumes_its_mid_level_save() {
    // ref: Board::TryToSaveGame (316-345) + LawnApp::TryLoadGame (382-419) --
    // pausing writes the mid-level .v4 save; clicking Adventure again loads it
    // and jumps straight into play instead of starting the level fresh.
    let dir = temp_dir("pause-resume");
    let mut store = ProfileStore::new(&dir);
    let mut info = store.add_profile("Dave").unwrap();
    info.level = 6;
    store.save_details(&info).unwrap();
    let mut session = AppSession::new(None, false, false).boot_with_store(store);
    session.player = Some(info);
    session.game_mode = pvz_core::enums::GameMode::GamemodeAdventure;
    session.level = 6;
    // a live board with one plant and some bank packets
    let mut board = pvz_core::board::Board::new(
        pvz_core::enums::BackgroundType::Background1Day,
        session.game_mode,
    );
    board.base.level = 6;
    board.seed_bank.num_packets = 3;
    let mut pea =
        pvz_core::plant::Plant::new(pvz_core::enums::SeedType::SeedPeashooter, 0, 0, 100, 80);
    pea.state = pvz_core::plant::PlantState::Ready;
    let _ = board.plants.alloc(pea);
    session.board = Some(board);
    session.scene = Scene::Playing;

    // pause writes the save
    session.try_to_save_game();
    assert!(
        session.profile_store.as_ref().unwrap().board_save_exists(
            session.game_mode,
            session.player.as_ref().unwrap().id as i32
        ),
        "the pause wrote a .v4 file"
    );

    // a quit keeps the save; a fresh session resumes it
    let mut fresh = AppSession::new(None, false, false).boot_with_store(ProfileStore::new(&dir));
    fresh.player = session.player.clone();
    fresh.game_mode = pvz_core::enums::GameMode::GamemodeAdventure;
    fresh.level = 6;
    assert!(fresh.load_saved_game(), "the adventure resumes its save");
    assert_eq!(fresh.scene, Scene::Playing);
    let plant = fresh
        .board
        .as_ref()
        .unwrap()
        .plants
        .get_at(0)
        .expect("the pea is back");
    assert_eq!(plant.seed_type, pvz_core::enums::SeedType::SeedPeashooter);
    assert_eq!(fresh.board.as_ref().unwrap().base.level, 6);

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_restarted_game_resumes_the_saved_level_not_1_1() {
    // Repro: play to level 6, pause (save), quit the app, relaunch and click
    // Adventure. The board must resume level 6, not fall back to 1-1.
    let dir = temp_dir("relaunch-level");
    let mut store = ProfileStore::new(&dir);
    let mut info = store.add_profile("Dave").unwrap();
    info.level = 6;
    store.save_details(&info).unwrap();

    // --- session A: at level 6, pause writes the save
    let mut a = AppSession::new(None, false, false).boot_with_store(ProfileStore::new(&dir));
    a.player = Some(info.clone());
    a.game_mode = pvz_core::enums::GameMode::GamemodeAdventure;
    a.level = 6;
    let mut board =
        pvz_core::board::Board::new(pvz_core::enums::BackgroundType::Background1Day, a.game_mode);
    board.base.level = 6;
    a.board = Some(board);
    a.scene = Scene::Playing;
    a.try_to_save_game();
    drop(a);

    // --- session B: fresh boot (as if after an app restart), click Adventure
    let mut b = AppSession::new(None, false, false).boot_with_store(ProfileStore::new(&dir));
    assert!(b.player.is_some(), "the profile loads on boot");
    assert_eq!(b.level, 1, "a fresh session starts at the default level");
    b.scene = Scene::Selector;
    let mut events = Vec::new();
    pvz_app::scene::route_starting_game(&mut b, &mut events);
    let level = b.board.as_ref().map(|board| board.base.level).unwrap_or(-1);
    assert_eq!(
        level, 6,
        "the relaunched adventure resumes level 6, not 1-1"
    );
    assert_eq!(b.scene, Scene::Playing);

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_profiless_save_skips_the_intro_and_resumes() {
    // ref: GameSelector.cpp:771 -- the intro only plays when NO save file exists
    // for the first-time adventure. The port used to gate on `player.is_none()`,
    // so a restart without a profile dropped straight into the 1-1 intro even
    // though a mid-level save was waiting.
    let dir = temp_dir("profiless-save");
    // session A: no profile, level 6 board, pause writes the save (profile id 0)
    let mut a = AppSession::new(None, false, false).boot_with_store(ProfileStore::new(&dir));
    assert!(a.player.is_none());
    a.game_mode = pvz_core::enums::GameMode::GamemodeAdventure;
    a.level = 6;
    let mut board =
        pvz_core::board::Board::new(pvz_core::enums::BackgroundType::Background1Day, a.game_mode);
    board.base.level = 6;
    a.board = Some(board);
    a.scene = Scene::Playing;
    a.try_to_save_game();
    drop(a);

    // session B: restart with no profile; clicking adventure must resume level 6
    let mut b = AppSession::new(None, false, false).boot_with_store(ProfileStore::new(&dir));
    assert!(b.player.is_none());
    b.scene = Scene::Selector;
    let mut events = Vec::new();
    pvz_app::scene::route_starting_game(&mut b, &mut events);
    assert_eq!(b.scene, Scene::Playing, "the save skips the intro");
    assert_eq!(
        b.board.as_ref().map(|board| board.base.level),
        Some(6),
        "it resumes level 6, not the 1-1 intro"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_fresh_adventure_after_restart_starts_at_the_profile_level() {
    // ref: Board::InitLevel (1336) -- an adventure board's level comes from the
    // player profile, never from the session's boot-time default. Without this a
    // restart with a level-6 profile but no save dropped the player back to 1-1.
    let dir = temp_dir("profile-level");
    let mut store = ProfileStore::new(&dir);
    let mut info = store.add_profile("Dave").unwrap();
    info.level = 6;
    store.save_details(&info).unwrap();

    let mut session = AppSession::new(None, false, false).boot_with_store(ProfileStore::new(&dir));
    assert_eq!(session.level, 1, "the boot default is level 1");
    session.scene = Scene::Selector;
    let mut events = Vec::new();
    pvz_app::scene::route_starting_game(&mut session, &mut events);
    let level = session
        .board
        .as_ref()
        .map(|board| board.base.level)
        .unwrap_or(-1);
    assert_eq!(
        level, 6,
        "the new board starts at the profile's level, not 1-1"
    );
    assert_eq!(session.level, 6, "the session level follows the profile");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_intro_street_zombies_re_appear_every_level() {
    // ref: CutScene::PlaceStreetZombies (501-601) -- the preview zombies line up
    // on the street during *every* level intro, not just the first. The port's
    // `cutscene_placed_zombies` latch was set after level 1 and never cleared, so
    // from level 2 on the street stayed empty.
    let dir = temp_dir("street-every-level");
    let mut store = ProfileStore::new(&dir);
    let mut info = store.add_profile("Dave").unwrap();
    info.level = 1;
    store.save_details(&info).unwrap();
    let mut session = AppSession::new(None, false, false).boot_with_store(store);
    session.player = Some(info);
    session.game_mode = pvz_core::enums::GameMode::GamemodeAdventure;

    // level 1 intro: the placement latch clears
    session.level = 1;
    session.pre_new_game();
    session.cutscene_placed_zombies = true; // simulate level-1 intro placing them
    assert!(session.cutscene_placed_zombies);

    // move on to level 2: a fresh intro must be able to place street zombies again
    session.level = 2;
    session.pre_new_game();
    assert!(
        !session.cutscene_placed_zombies,
        "level 2's intro has its own empty placement latch"
    );
    assert_eq!(session.scene, Scene::LevelIntro);

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_resumed_save_keeps_both_the_level_and_the_plants() {
    // ref: Board::LoadGame / TryLoadGame -- a mid-level save carries the whole
    // board graph, so resuming after a restart keeps the level *and* every plant.
    let dir = temp_dir("resume-level-plants");
    let mut store = ProfileStore::new(&dir);
    let mut info = store.add_profile("Dave").unwrap();
    info.level = 6;
    info.finished_adventure = 1;
    info.purchases[0] = 1; // a bought seed, so the player keeps an unlocked card
    store.save_details(&info).unwrap();

    // session A: level-6 board with a plant, pause writes the save
    let mut a = AppSession::new(None, false, false).boot_with_store(ProfileStore::new(&dir));
    a.player = Some(info.clone());
    a.game_mode = pvz_core::enums::GameMode::GamemodeAdventure;
    a.level = 6;
    let mut board =
        pvz_core::board::Board::new(pvz_core::enums::BackgroundType::Background1Day, a.game_mode);
    board.base.level = 6;
    let mut pea =
        pvz_core::plant::Plant::new(pvz_core::enums::SeedType::SeedPeashooter, 0, 0, 100, 80);
    pea.state = pvz_core::plant::PlantState::Ready;
    let _ = board.plants.alloc(pea);
    a.board = Some(board);
    a.scene = Scene::Playing;
    a.try_to_save_game();
    drop(a);

    // session B: restart, click adventure, route it
    let mut b = AppSession::new(None, false, false).boot_with_store(ProfileStore::new(&dir));
    b.scene = Scene::Selector;
    let mut events = Vec::new();
    pvz_app::scene::route_starting_game(&mut b, &mut events);

    let board = b.board.as_ref().expect("the resumed board is up");
    assert_eq!(board.base.level, 6, "the level survives the restart");
    assert_eq!(b.level, 6, "the session level follows the save");
    assert_eq!(b.scene, Scene::Playing);
    assert!(
        board.plants.get_at(0).is_some(),
        "the plant survived the restart"
    );
    assert!(
        b.player.as_ref().map(|p| p.purchases[0]).unwrap_or(0) == 1,
        "the bought card is still unlocked"
    );
    // ref: SceneExit::IntroFinished -- StartPlaying un-hides the in-level menu
    // button; a resumed game skips that transition, so `load_saved_game` has to
    // do the same or the pause button is missing after a restart.
    assert!(
        b.menu_button_visible,
        "the pause button is up after resuming"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn resuming_a_save_asks_continue_and_freezes_the_board_until_answered() {
    // ref: LawnApp::TryLoadGame (382-399) -- a loaded save raises
    // DIALOG_CONTINUE and the level only runs once the player answers it.
    let dir = temp_dir("continue-box");
    let mut store = ProfileStore::new(&dir);
    let mut info = store.add_profile("Dave").unwrap();
    info.level = 6;
    store.save_details(&info).unwrap();
    let mut session = AppSession::new(None, false, false).boot_with_store(store);
    session.player = Some(info.clone());
    session.game_mode = pvz_core::enums::GameMode::GamemodeAdventure;
    session.level = 6;
    let mut board = pvz_core::board::Board::new(
        pvz_core::enums::BackgroundType::Background1Day,
        session.game_mode,
    );
    board.base.level = 6;
    session.board = Some(board);
    session.scene = Scene::Playing;
    session.try_to_save_game();

    let mut fresh = AppSession::new(None, false, false).boot_with_store(ProfileStore::new(&dir));
    fresh.player = Some(info);
    fresh.game_mode = pvz_core::enums::GameMode::GamemodeAdventure;
    fresh.level = 6;
    assert!(fresh.load_saved_game());
    assert_eq!(
        fresh.scene,
        Scene::Playing,
        "the saved lawn paints behind the box"
    );
    assert!(
        fresh.continue_dialog.is_some(),
        "the continue box is up on a resumed game"
    );

    // the frozen board: a playing tick does nothing while the box is up
    let before = fresh.board.as_ref().unwrap().base.main_counter;
    let mut events = Vec::new();
    pvz_app::scene::tick(&mut fresh, 1.0, &mut events);
    assert_eq!(
        fresh.board.as_ref().unwrap().base.main_counter,
        before,
        "the level does not tick behind the box"
    );

    // continue closes the box and the level starts running
    fresh.resolve_continue(pvz_ui::dialog::ContinueAnswer::Continue);
    assert!(fresh.continue_dialog.is_none());
    pvz_app::scene::tick(&mut fresh, 1.0, &mut events);
    assert!(
        fresh.board.as_ref().unwrap().base.main_counter > before,
        "continue resumes the level"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_continue_box_restart_plate_asks_first_and_cancel_keeps_the_save() {
    // ref: ContinueDialog.cpp:162-190 -- the restart plate raises
    // DIALOG_RESTARTCONFIRM; 191-202 -- cancel leaves for the selector with
    // the mid-level save intact.
    let dir = temp_dir("continue-answers");
    let mut store = ProfileStore::new(&dir);
    let mut info = store.add_profile("Dave").unwrap();
    info.level = 6;
    store.save_details(&info).unwrap();
    let mut session = AppSession::new(None, false, false).boot_with_store(store);
    session.player = Some(info.clone());
    session.game_mode = pvz_core::enums::GameMode::GamemodeAdventure;
    session.level = 6;
    let mut board = pvz_core::board::Board::new(
        pvz_core::enums::BackgroundType::Background1Day,
        session.game_mode,
    );
    board.base.level = 6;
    session.board = Some(board);
    session.scene = Scene::Playing;
    session.try_to_save_game();

    let mut fresh = AppSession::new(None, false, false).boot_with_store(ProfileStore::new(&dir));
    fresh.player = Some(info);
    fresh.game_mode = pvz_core::enums::GameMode::GamemodeAdventure;
    fresh.level = 6;
    assert!(fresh.load_saved_game());

    // the restart plate: a confirm on top, the continue box still underneath
    fresh.resolve_continue(pvz_ui::dialog::ContinueAnswer::NewGame);
    let modal = fresh.dialog.as_ref().expect("the restart confirm is up");
    assert_eq!(modal.dialog.header, "[RESTART_LEVEL_HEADER]");
    assert_eq!(
        modal.dialog.button_labels.as_ref().unwrap().0,
        "[RESTART_BUTTON]"
    );
    assert!(
        fresh.continue_dialog.is_some(),
        "the continue box stays under it"
    );

    // cancelling the confirm returns to the continue box
    let intent = fresh.resolve_dialog(pvz_ui::dialog::DialogResult::No);
    assert_eq!(intent, pvz_app::scene::DialogIntent::Dismiss);
    assert!(fresh.dialog.is_none());
    assert!(fresh.continue_dialog.is_some());

    // and cancel on the continue box leaves for the selector, keeping the save
    fresh.resolve_continue(pvz_ui::dialog::ContinueAnswer::Quit);
    assert_eq!(fresh.scene, Scene::Selector);
    assert!(fresh.board.is_none());
    assert!(
        fresh
            .profile_store
            .as_ref()
            .unwrap()
            .board_save_exists(pvz_core::enums::GameMode::GamemodeAdventure, 0)
            || fresh.has_saved_game(),
        "a quit does not erase the mid-level save"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_finished_profile_earns_its_profile_init_achievements() {
    // ref: ReportAchievement::AchievementInitForPlayer (AchievementsScreen.cpp:
    // 244-274) -- a profile that has beaten the adventure and owns every shop
    // plant qualifies for HomeSecurity / NovelPeasPrize / Morticulturalist on
    // boot. The port wires it into boot_with_store_and_user (mirroring the
    // selector's GameSelector.cpp:541).
    let dir = temp_dir("init-achievements");
    let mut store = ProfileStore::new(&dir);
    store.load().unwrap();
    let mut info = store.add_profile("Dave").unwrap();
    info.finished_adventure = 1;
    // ref: HasSeedType(SEED_GATLINGPEA..SEED_IMITATER) -- the nine shop plants
    for i in 0..=8 {
        info.purchases[i] = 1;
    }
    // the tree-of-wisdom record >= 100 feet
    if let Some(idx) = pvz_core::challenge_defs::challenge_index(
        pvz_core::enums::GameMode::GamemodeTreeOfWisdom,
    ) {
        info.challenge_records[idx] = 100;
    }
    store.save_player(&info).unwrap();
    store.save().unwrap();

    let store = ProfileStore::new(&dir);
    let session = AppSession::new(None, false, false).boot_with_store(store);
    let player = session.player.as_ref().expect("Dave is active");
    use pvz_ui::achievements::achievement_id;
    assert!(
        player.earned_achievements[achievement_id::HOME_SECURITY],
        "adventure completion grants Home Lawn Security"
    );
    assert!(
        player.earned_achievements[achievement_id::MORTICULTURALIST],
        "all shop seeds grants Morticulturalist"
    );
    assert!(
        player.earned_achievements[achievement_id::TOWERING_WISDOM],
        "a 100 ft tree grants Towering Wisdom"
    );
    let _ = std::fs::remove_dir_all(&dir);
}
