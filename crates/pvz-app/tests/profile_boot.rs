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
