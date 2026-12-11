// SPDX-License-Identifier: LGPL-3.0-or-later
//! The on-disk profile store: `userdata/users.dat` plus one `user<N>.dat`
//! per profile.
//!
//! `pvz-core` owns the byte layouts (`save::profile::ProfileMgr` and
//! `save::player::PlayerInfo`) but stays free of the filesystem (AGENTS.md §3),
//! so this module is the half that actually touches disk. It mirrors the C++
//! `ProfileMgr::Load/Save` and `PlayerInfo::LoadDetails/SaveDetails` call
//! sites one for one:
//!
//! * `ProfileMgr::Load` (ProfileMgr.cpp:90-109) -- a missing file leaves the
//!   list empty, a corrupt file clears it,
//! * `PlayerInfo::LoadDetails` (PlayerInfo.cpp:215-236) -- a missing or short
//!   `user<N>.dat` resets that profile instead of failing,
//! * `GetProfile`/`GetAnyProfile` (ProfileMgr.cpp:30-39, 179-190) -- fetching
//!   a profile is what pulls its details in, not loading the list.

use std::path::{Path, PathBuf};

use pvz_core::board::Board;
use pvz_core::enums::GameMode;
use pvz_core::save::player::PlayerInfo;
use pvz_core::save::profile::ProfileMgr;

/// The profile list plus the directory its per-user files live in.
///
/// The C++ keeps the manager and reaches the app for the path; the port carries
/// the resolved directory alongside so the two cannot drift apart.
#[derive(Debug, Clone)]
pub struct ProfileStore {
    mgr: ProfileMgr,
    dir: PathBuf,
}

impl ProfileStore {
    /// Bind a store to the app-data directory (the one holding `userdata/`).
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self {
            mgr: ProfileMgr::new(),
            dir: dir.into(),
        }
    }

    /// The app-data directory the store reads and writes under.
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// The manager, for the pure-logic calls (add/rename/delete).
    pub fn manager(&self) -> &ProfileMgr {
        &self.mgr
    }

    pub fn manager_mut(&mut self) -> &mut ProfileMgr {
        &mut self.mgr
    }

    /// The profile names in `users.dat` order.
    /// // ref: ProfileMgr.h:32 -- the map's key order *is* the file order
    pub fn names(&self) -> Vec<String> {
        self.mgr
            .profiles()
            .keys()
            .map(|k| k.as_str().to_string())
            .collect()
    }

    /// ref: `ProfileMgr::Load` (ProfileMgr.cpp:90-109)
    ///
    /// A missing file is not an error -- a first run simply has no profiles.
    /// A file that does not parse clears the manager, exactly like the C++
    /// `DataReaderException` path.
    pub fn load(&mut self) -> std::io::Result<bool> {
        let path = self.path_for(ProfileMgr::file_name());
        match std::fs::read(&path) {
            Ok(bytes) => {
                self.mgr.load(&bytes);
                Ok(true)
            }
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
                // ref: 97 -- `ReadBufferFromFile` returning false is silent
                Ok(false)
            }
            Err(err) => Err(err),
        }
    }

    /// ref: `ProfileMgr::Save` (ProfileMgr.cpp:111-121) -- creates
    /// `userdata/` first, then writes the whole list.
    pub fn save(&mut self) -> std::io::Result<usize> {
        let path = self.path_for(ProfileMgr::file_name());
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let bytes = self.mgr.save();
        std::fs::write(&path, &bytes)?;
        Ok(bytes.len())
    }

    /// ref: `PlayerInfo::LoadDetails` (PlayerInfo.cpp:215-236)
    ///
    /// Returns `false` when the file is missing; a present-but-corrupt file
    /// resets the profile, which is what the C++ `DataReaderException` arm does.
    pub fn load_details(&self, info: &mut PlayerInfo) -> bool {
        let path = self.path_for(&PlayerInfo::user_file_name(info.id));
        let Ok(bytes) = std::fs::read(&path) else {
            return false;
        };
        // ref: 231-235 -- a parse failure resets rather than aborts
        info.load_details(&bytes);
        true
    }

    /// ref: `PlayerInfo::SaveDetails` (PlayerInfo.cpp:238-248)
    pub fn save_details(&self, info: &PlayerInfo) -> std::io::Result<usize> {
        let path = self.path_for(&PlayerInfo::user_file_name(info.id));
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let bytes = info.save_details();
        std::fs::write(&path, &bytes)?;
        Ok(bytes.len())
    }

    /// ref: `ProfileMgr::GetProfile` (ProfileMgr.cpp:179-190) -- looking a
    /// profile up loads its details and bumps its use sequence.
    pub fn get_profile(&mut self, name: &str) -> Option<PlayerInfo> {
        let mut info = self.mgr.get_profile(name)?.clone();
        self.load_details(&mut info);
        Some(info)
    }

    /// ref: `ProfileMgr::GetAnyProfile` (ProfileMgr.cpp:30-39) -- the first
    /// profile in map order, details loaded.
    pub fn get_any_profile(&mut self) -> Option<PlayerInfo> {
        let mut info = self.mgr.get_any_profile()?.clone();
        self.load_details(&mut info);
        Some(info)
    }

    /// ref: `ProfileMgr::AddProfile` (ProfileMgr.cpp:192-205) -- the new
    /// record is written straight away so a crash cannot lose the name.
    pub fn add_profile(&mut self, name: &str) -> Option<PlayerInfo> {
        let info = self.mgr.add_profile(name)?.clone();
        let _ = self.save();
        Some(info)
    }

    /// ref: `ProfileMgr::DeleteProfile` (ProfileMgr.cpp:123-137) -- the C++
    /// also erases every `user<N>.dat` and `game<N>_*.dat` the profile owns
    /// (`PlayerInfo::DeleteUserFiles`, PlayerInfo.cpp:250-262).
    pub fn delete_profile(&mut self, name: &str) -> bool {
        let Some(info) = self.mgr.get_profile(name).map(|p| p.clone()) else {
            return false;
        };
        self.delete_user_files(info.id);
        let removed = self.mgr.delete_profile(name);
        let _ = self.save();
        removed
    }

    /// ref: `PlayerInfo::DeleteUserFiles` (PlayerInfo.cpp:250-262)
    fn delete_user_files(&self, id: u32) {
        let user = self.path_for(&PlayerInfo::user_file_name(id));
        let _ = std::fs::remove_file(user);
        // ref: 255-261 -- every mode's save, new and legacy spelling
        for mode in pvz_core::enums::GameMode::ALL {
            let new = self.path_for(&pvz_core::save::saved_game_name(mode, id as i32));
            let _ = std::fs::remove_file(new);
            let legacy = self.path_for(&pvz_core::save::legacy_saved_game_name(mode, id as i32));
            let _ = std::fs::remove_file(legacy);
        }
    }

    /// ref: `ProfileMgr::RenameProfile` (ProfileMgr.cpp:139-164)
    pub fn rename_profile(&mut self, old: &str, new: &str) -> bool {
        let renamed = self.mgr.rename_profile(old, new);
        if renamed {
            let _ = self.save();
        }
        renamed
    }

    /// Persist one profile's details. // ref: `WriteCurrentUserConfig`
    pub fn save_player(&self, info: &PlayerInfo) -> std::io::Result<usize> {
        self.save_details(info)
    }

    /// The absolute path of a `userdata/...` relative name.
    /// // ref: `GetAppDataPath` -- the C++ joins the app folder and the name
    fn path_for(&self, relative: &str) -> PathBuf {
        crate::paths::app_data_path(&self.dir, relative)
    }

    /// ref: Board::TryToSaveGame (Board.cpp:316-345) -- write the mid-level
    /// `.v4` save for this profile/mode. The C++ calls this on pause and on
    /// quit; `pvz-core` owns the byte layout (`BoardSave`), this half owns the
    /// filesystem.
    pub fn save_board(&self, mode: GameMode, profile_id: i32, board: &Board) -> std::io::Result<usize> {
        let path = self.board_save_path(mode, profile_id);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let bytes = pvz_core::save::board_save::BoardSave::capture_from(board).to_bytes();
        std::fs::write(&path, &bytes)?;
        Ok(bytes.len())
    }

    /// Read the mid-level save for a profile/mode, if it exists.
    /// // ref: LawnApp::TryLoadGame (382-419) -- the new `.v4` spelling first.
    pub fn load_board(&self, mode: GameMode, profile_id: i32) -> std::io::Result<Option<pvz_core::save::board_save::BoardSave>> {
        let path = self.board_save_path(mode, profile_id);
        let bytes = match std::fs::read(&path) {
            Ok(bytes) => bytes,
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(err) => return Err(err),
        };
        match pvz_core::save::board_save::BoardSave::from_bytes(&bytes) {
            Ok(save) => Ok(Some(save)),
            // ref: LawnLoadGame returning false -- a corrupt file counts as no
            // save, and the caller falls through to a fresh game.
            Err(_) => Ok(None),
        }
    }

    /// ref: Board::TryToSaveGame / KillBoard -- whether a save file exists.
    pub fn board_save_exists(&self, mode: GameMode, profile_id: i32) -> bool {
        self.board_save_path(mode, profile_id).is_file()
    }

    /// Erase the mid-level save for a profile/mode, new and legacy spellings.
    /// // ref: KillBoard (LawnApp.cpp:258-268) / PreNewGame (349-352)
    pub fn delete_board_save(&self, mode: GameMode, profile_id: i32) {
        let new = self.board_save_path(mode, profile_id);
        let _ = std::fs::remove_file(new);
        let legacy = self.path_for(&pvz_core::save::legacy_saved_game_name(mode, profile_id));
        let _ = std::fs::remove_file(legacy);
    }

    /// The absolute `.v4` save path for a profile/mode.
    pub fn board_save_path(&self, mode: GameMode, profile_id: i32) -> PathBuf {
        self.path_for(&pvz_core::save::saved_game_name(mode, profile_id))
    }
}



#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("pvz-rs-profiles-{tag}"));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn a_first_run_has_no_profiles_and_does_not_error() {
        // ref: ProfileMgr.cpp:97 -- a missing users.dat is silent
        let dir = temp_dir("first-run");
        let mut store = ProfileStore::new(&dir);
        assert!(!store.load().unwrap(), "no file yet");
        assert!(store.names().is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn profiles_round_trip_through_users_dat() {
        let dir = temp_dir("round-trip");
        let mut store = ProfileStore::new(&dir);
        store.add_profile("Dave");
        store.add_profile("Penny");
        assert_eq!(store.names(), vec!["Dave".to_string(), "Penny".to_string()]);

        let mut reopened = ProfileStore::new(&dir);
        assert!(reopened.load().unwrap());
        assert_eq!(
            reopened.names(),
            vec!["Dave".to_string(), "Penny".to_string()]
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_corrupt_users_dat_clears_the_list() {
        // ref: ProfileMgr.cpp:105-108
        let dir = temp_dir("corrupt");
        std::fs::create_dir_all(dir.join("userdata")).unwrap();
        std::fs::write(dir.join("userdata/users.dat"), b"NOTADATABASE").unwrap();
        let mut store = ProfileStore::new(&dir);
        assert!(store.load().unwrap(), "the file was there");
        assert!(store.names().is_empty(), "and it was rejected");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn details_load_when_a_profile_is_fetched() {
        // ref: ProfileMgr.cpp:179-190 -- GetProfile pulls the details in
        let dir = temp_dir("details");
        let mut store = ProfileStore::new(&dir);
        let mut info = store.add_profile("Dave").unwrap();
        info.level = 17;
        info.coins = 250;
        store.save_details(&info).unwrap();

        let loaded = store.get_profile("Dave").unwrap();
        assert_eq!(loaded.level, 17);
        assert_eq!(loaded.coins, 250);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_missing_user_file_leaves_the_profile_at_its_defaults() {
        // ref: PlayerInfo.cpp:221-224
        let dir = temp_dir("no-details");
        let mut store = ProfileStore::new(&dir);
        store.add_profile("Dave");
        let loaded = store.get_profile("Dave").unwrap();
        assert_eq!(loaded.level, 1, "a fresh profile starts at level 1");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn get_any_profile_takes_the_first_in_map_order() {
        // ref: ProfileMgr.cpp:30-39
        let dir = temp_dir("any");
        let mut store = ProfileStore::new(&dir);
        store.add_profile("penny");
        store.add_profile("Dave");
        let any = store.get_any_profile().unwrap();
        assert_eq!(any.name, "Dave", "case-insensitive map order");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn deleting_a_profile_erases_its_user_files() {
        // ref: PlayerInfo.cpp:250-262
        let dir = temp_dir("delete");
        let mut store = ProfileStore::new(&dir);
        let mut info = store.add_profile("Dave").unwrap();
        info.level = 9;
        store.save_details(&info).unwrap();
        let user_file = dir.join(pvz_core::save::player::PlayerInfo::user_file_name(info.id));
        assert!(user_file.is_file());

        assert!(store.delete_profile("Dave"));
        assert!(!user_file.exists(), "the record is gone");
        assert!(store.names().is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn renaming_persists_the_new_name() {
        // ref: ProfileMgr.cpp:139-164
        let dir = temp_dir("rename");
        let mut store = ProfileStore::new(&dir);
        store.add_profile("Dave");
        assert!(store.rename_profile("Dave", "Zed"));

        let mut reopened = ProfileStore::new(&dir);
        reopened.load().unwrap();
        assert_eq!(reopened.names(), vec!["Zed".to_string()]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_failed_rename_keeps_the_original_name() {
        let dir = temp_dir("rename-clash");
        let mut store = ProfileStore::new(&dir);
        store.add_profile("Dave");
        store.add_profile("Penny");
        assert!(!store.rename_profile("Dave", "Penny"));
        assert_eq!(store.names(), vec!["Dave".to_string(), "Penny".to_string()]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn ids_and_use_sequences_continue_across_a_reload() {
        // ref: ProfileMgr.cpp:77-78 -- max+1 on load
        let dir = temp_dir("seq");
        let mut store = ProfileStore::new(&dir);
        let first = store.add_profile("Dave").unwrap();
        assert_eq!(first.id, 1);

        let mut reopened = ProfileStore::new(&dir);
        reopened.load().unwrap();
        let second = reopened.add_profile("Penny").unwrap();
        assert_eq!(second.id, 2, "ids do not restart after a reload");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_board_save_round_trips_through_the_v4_file() {
        // ref: Board::TryToSaveGame / LawnApp::TryLoadGame -- the mid-level save
        // captures the whole board graph and reloads it, so pausing and resuming
        // keeps the plants, zombies and the seed bank.
        let dir = temp_dir("board-save");
        let store = ProfileStore::new(&dir);
        let mode = pvz_core::enums::GameMode::GamemodeAdventure;
        let profile_id = 3;

        let mut board = pvz_core::board::Board::new(
            pvz_core::enums::BackgroundType::Background1Day,
            mode,
        );
        board.base.level = 7;
        board.base.sun_money = 250;
        board.seed_bank.num_packets = 4;
        let mut pea = pvz_core::plant::Plant::new(
            pvz_core::enums::SeedType::SeedPeashooter,
            1,
            2,
            400,
            180,
        );
        pea.state = pvz_core::plant::PlantState::Ready;
        let _ = board.plants.alloc(pea);

        store.save_board(mode, profile_id, &board).expect("writes");
        let path = store.board_save_path(mode, profile_id);
        assert!(path.is_file(), "the .v4 file exists");
        let save = store
            .load_board(mode, profile_id)
            .unwrap_or(None)
            .expect("the save loads");
        assert_eq!(save.base.level, 7);
        assert_eq!(save.base.sun_money, 250);
        assert_eq!(save.plants.header.size, 1);

        // applying the save to a fresh board restores the entity graph
        let mut loaded = pvz_core::board::Board::new(
            pvz_core::enums::BackgroundType::Background2Night,
            mode,
        );
        save.apply_to(&mut loaded);
        let plant = loaded.plants.get_at(0).expect("the plant came back");
        assert_eq!(plant.seed_type, pvz_core::enums::SeedType::SeedPeashooter);
        assert_eq!((plant.row, plant.plant_col), (1, 2));
        assert_eq!(loaded.base.level, 7);

        store.delete_board_save(mode, profile_id);
        assert!(!path.exists(), "a won/restarted level erases the save");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
