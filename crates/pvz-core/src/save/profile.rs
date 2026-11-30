//! `users.dat` — the profile list.
//!
//! Clean-room translation of `src/Lawn/System/ProfileMgr.{h,cpp}`:
//! - `gProfileVersion = 14` gate, then `u16 count` followed by that many
//!   `PlayerInfo::SyncSummary` records (ProfileMgr.cpp:48-88),
//! - the map is keyed case-insensitively and kept in key order
//!   (`std::map<std::string, PlayerInfo, Sexy::StringLessNoCase>`,
//!   ProfileMgr.h:32) — that order is the write order, so it is part of the
//!   file format,
//! - `DeleteOldProfiles` trims the list to 200 entries by dropping the
//!   smallest `mUseSeq` (ProfileMgr.h:44, 166-177).

use std::cmp::Ordering;
use std::collections::BTreeMap;

use crate::save::datasync::{DataError, DataSync};
use crate::save::player::PlayerInfo;

/// ref: gProfileVersion (ProfileMgr.cpp:28)
pub const PROFILE_FILE_VERSION: i32 = 14;
/// ref: DeleteOldProfiles — `while (mProfileMap.size() > 200)`
pub const MAX_PROFILES: usize = 200;

/// ref: Sexy::StringLessNoCase (SexyAppFramework/Common.h:462) — the C
/// `strcasecmp` comparison, i.e. byte-wise ASCII case folding, used as the
/// map's ordering key.
#[derive(Debug, Clone, Copy, Default)]
pub struct StringLessNoCase;

impl StringLessNoCase {
    pub fn cmp(a: &str, b: &str) -> Ordering {
        let mut left = a.bytes();
        let mut right = b.bytes();
        loop {
            match (left.next(), right.next()) {
                (None, None) => return Ordering::Equal,
                (None, Some(_)) => return Ordering::Less,
                (Some(_), None) => return Ordering::Greater,
                (Some(l), Some(r)) => {
                    let l = l.to_ascii_lowercase();
                    let r = r.to_ascii_lowercase();
                    match l.cmp(&r) {
                        Ordering::Equal => continue,
                        other => return other,
                    }
                }
            }
        }
    }
}

/// ref: ProfileMap = std::map<std::string, PlayerInfo, StringLessNoCase>
pub type ProfileMap = BTreeMap<CaseInsensitiveName, PlayerInfo>;

/// A profile name that compares (and therefore sorts) case-insensitively but
/// still remembers the exact spelling it was created with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CaseInsensitiveName(pub String);

impl CaseInsensitiveName {
    pub fn new(name: impl Into<String>) -> Self {
        Self(name.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl PartialOrd for CaseInsensitiveName {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for CaseInsensitiveName {
    fn cmp(&self, other: &Self) -> Ordering {
        StringLessNoCase::cmp(&self.0, &other.0)
    }
}

/// ref: class ProfileMgr (ProfileMgr.h:34-65)
#[derive(Debug, Clone)]
pub struct ProfileMgr {
    profiles: ProfileMap,
    next_profile_id: u32,
    next_profile_use_seq: u32,
}

impl Default for ProfileMgr {
    fn default() -> Self {
        Self::new()
    }
}

impl ProfileMgr {
    /// ref: ProfileMgr() { Clear(); }
    pub fn new() -> Self {
        Self {
            profiles: ProfileMap::new(),
            next_profile_id: 1,
            next_profile_use_seq: 1,
        }
    }

    /// ref: ProfileMgr::Clear (ProfileMgr.cpp:41-46)
    pub fn clear(&mut self) {
        self.profiles.clear();
        self.next_profile_id = 1;
        self.next_profile_use_seq = 1;
    }

    /// ref: GetNumProfiles
    pub fn len(&self) -> usize {
        self.profiles.len()
    }

    pub fn is_empty(&self) -> bool {
        self.profiles.is_empty()
    }

    /// ref: GetProfileMap — iteration order is the on-disk order
    pub fn profiles(&self) -> &ProfileMap {
        &self.profiles
    }

    /// ref: GetProfile (ProfileMgr.cpp:179-190) — bumping `mUseSeq` is what
    /// makes `DeleteOldestProfile` evict least-recently-used entries.
    pub fn get_profile(&mut self, name: &str) -> Option<&mut PlayerInfo> {
        let use_seq = self.next_profile_use_seq;
        let profile = self.profiles.get_mut(&CaseInsensitiveName::new(name))?;
        self.next_profile_use_seq += 1;
        profile.use_seq = use_seq;
        Some(profile)
    }

    /// ref: GetAnyProfile (ProfileMgr.cpp:30-39)
    pub fn get_any_profile(&mut self) -> Option<&mut PlayerInfo> {
        let use_seq = self.next_profile_use_seq;
        let profile = self.profiles.values_mut().next()?;
        self.next_profile_use_seq += 1;
        profile.use_seq = use_seq;
        Some(profile)
    }

    /// ref: AddProfile (ProfileMgr.cpp:192-205) — returns `None` when the
    /// name already exists (case-insensitively).
    pub fn add_profile(&mut self, name: &str) -> Option<&mut PlayerInfo> {
        let key = CaseInsensitiveName::new(name);
        if self.profiles.contains_key(&key) {
            return None;
        }
        let id = self.next_profile_id;
        let use_seq = self.next_profile_use_seq;
        self.next_profile_id += 1;
        self.next_profile_use_seq += 1;

        let mut info = PlayerInfo::new();
        info.name = name.to_string();
        info.id = id;
        info.use_seq = use_seq;
        self.profiles.insert(key, info);
        // ref: DeleteOldProfiles() runs before the new profile is handed out;
        // it can never evict the entry we just inserted (its use_seq is the
        // largest so far), so looking it up again is safe.
        self.delete_old_profiles();
        self.profiles.get_mut(&CaseInsensitiveName::new(name))
    }

    /// ref: DeleteProfile(const std::string&) (ProfileMgr.cpp:129-137)
    pub fn delete_profile(&mut self, name: &str) -> bool {
        self.profiles
            .remove(&CaseInsensitiveName::new(name))
            .is_some()
    }

    /// ref: RenameProfile (ProfileMgr.cpp:139-164) — a case-only rename edits
    /// the stored name in place; any other rename re-inserts and fails when
    /// the target name is taken.
    pub fn rename_profile(&mut self, old_name: &str, new_name: &str) -> bool {
        let old_key = CaseInsensitiveName::new(old_name);
        let Some(mut info) = self.profiles.remove(&old_key) else {
            return false;
        };

        if StringLessNoCase::cmp(old_name, new_name) == Ordering::Equal {
            info.name = new_name.to_string();
            self.profiles
                .insert(CaseInsensitiveName::new(new_name), info);
            return true;
        }

        let new_key = CaseInsensitiveName::new(new_name);
        if self.profiles.contains_key(&new_key) {
            // put the original back so a failed rename changes nothing
            self.profiles.insert(old_key, info);
            return false;
        }
        info.name = new_name.to_string();
        self.profiles.insert(new_key, info);
        true
    }

    /// ref: DeleteOldestProfile (ProfileMgr.cpp:166-177)
    pub fn delete_oldest_profile(&mut self) {
        let Some(oldest) = self
            .profiles
            .iter()
            .min_by_key(|(_, info)| info.use_seq)
            .map(|(key, _)| key.clone())
        else {
            return;
        };
        self.profiles.remove(&oldest);
    }

    /// ref: DeleteOldProfiles (ProfileMgr.h:44)
    fn delete_old_profiles(&mut self) {
        while self.profiles.len() > MAX_PROFILES {
            self.delete_oldest_profile();
        }
    }

    /// ref: ProfileMgr::SyncState (ProfileMgr.cpp:48-88)
    pub fn sync_state(&mut self, sync: &mut DataSync<'_>) -> Result<(), DataError> {
        let mut version = PROFILE_FILE_VERSION;
        sync.sync_i32(&mut version)?;
        sync.set_version(version);
        if version != PROFILE_FILE_VERSION {
            return Ok(());
        }

        if sync.is_reading() {
            self.profiles.clear();
            let mut max_id = 0u32;
            let mut max_use_seq = 0u32;
            let mut count = 0u16;
            sync.sync_u16(&mut count)?;
            for _ in 0..count {
                let mut info = PlayerInfo::new();
                info.sync_summary(sync)?;
                max_id = max_id.max(info.id);
                max_use_seq = max_use_seq.max(info.use_seq);
                self.profiles
                    .insert(CaseInsensitiveName::new(info.name.clone()), info);
            }
            self.next_profile_id = max_id + 1;
            self.next_profile_use_seq = max_use_seq + 1;
            return Ok(());
        }

        let mut count = self.profiles.len() as u16;
        sync.sync_u16(&mut count)?;
        for info in self.profiles.values_mut() {
            info.sync_summary(sync)?;
        }
        Ok(())
    }

    /// ref: ProfileMgr::Save (ProfileMgr.cpp:111-121)
    pub fn save(&mut self) -> Vec<u8> {
        let mut out = Vec::new();
        let mut sync = DataSync::writer(&mut out);
        self.sync_state(&mut sync)
            .expect("writing the profile list cannot fail");
        out
    }

    /// ref: ProfileMgr::Load (ProfileMgr.cpp:90-109) — a corrupt file clears
    /// the manager instead of failing.
    pub fn load(&mut self, data: &[u8]) {
        let mut sync = DataSync::reader(data);
        if self.sync_state(&mut sync).is_err() {
            self.clear();
        }
    }

    /// ref: GetAppDataPath("userdata/users.dat")
    pub fn file_name() -> &'static str {
        "userdata/users.dat"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn add_profile_assigns_sequential_ids_and_use_seqs() {
        let mut mgr = ProfileMgr::new();
        assert_eq!(mgr.add_profile("Dave").unwrap().id, 1);
        assert_eq!(mgr.add_profile("Penny").unwrap().id, 2);
        assert_eq!(mgr.len(), 2);
        // ref: the initial mLevel is 1, not 0
        assert_eq!(mgr.get_profile("dave").unwrap().level, 1);
    }

    #[test]
    fn names_are_case_insensitive_for_lookup_and_duplicates() {
        let mut mgr = ProfileMgr::new();
        assert!(mgr.add_profile("Dave").is_some());
        assert!(mgr.add_profile("dave").is_none());
        assert!(mgr.get_profile("DAVE").is_some());
        assert_eq!(mgr.len(), 1);
        // the original spelling is preserved
        assert_eq!(mgr.get_profile("dave").unwrap().name, "Dave");
    }

    #[test]
    fn map_order_is_case_insensitive_alphabetical() {
        let mut mgr = ProfileMgr::new();
        for name in ["penny", "Dave", "abe", "Zed"] {
            mgr.add_profile(name);
        }
        let order: Vec<&str> = mgr.profiles().keys().map(|k| k.as_str()).collect();
        assert_eq!(order, vec!["abe", "Dave", "penny", "Zed"]);
    }

    #[test]
    fn case_only_rename_keeps_position() {
        let mut mgr = ProfileMgr::new();
        mgr.add_profile("Dave");
        mgr.add_profile("Penny");
        assert!(mgr.rename_profile("dave", "DAVE"));
        assert_eq!(mgr.get_profile("dave").unwrap().name, "DAVE");
        assert_eq!(mgr.len(), 2);
    }

    #[test]
    fn rename_onto_an_existing_name_fails_and_restores() {
        let mut mgr = ProfileMgr::new();
        mgr.add_profile("Dave");
        mgr.add_profile("Penny");
        assert!(!mgr.rename_profile("Dave", "penny"));
        assert!(mgr.get_profile("Dave").is_some());
        assert_eq!(mgr.len(), 2);
        assert!(!mgr.rename_profile("Nobody", "Anybody"));
    }

    #[test]
    fn oldest_profile_is_evicted_past_two_hundred() {
        let mut mgr = ProfileMgr::new();
        for i in 0..MAX_PROFILES {
            mgr.add_profile(&format!("p{i:03}"));
        }
        assert_eq!(mgr.len(), MAX_PROFILES);
        // touching the first entry makes the second one the oldest
        let _ = mgr.get_profile("p000");
        mgr.add_profile("overflow");
        assert_eq!(mgr.len(), MAX_PROFILES);
        assert!(mgr.get_profile("p000").is_some());
        assert!(mgr.get_profile("p001").is_none());
        assert!(mgr.get_profile("overflow").is_some());
    }

    #[test]
    fn save_load_roundtrip_preserves_order_and_counters() {
        let mut mgr = ProfileMgr::new();
        mgr.add_profile("Dave");
        mgr.add_profile("Penny");
        mgr.get_profile("Dave").unwrap().id = 11;
        let bytes = mgr.save();

        let mut back = ProfileMgr::new();
        back.load(&bytes);
        assert_eq!(back.len(), 2);
        let names: Vec<&str> = back.profiles().keys().map(|k| k.as_str()).collect();
        assert_eq!(names, vec!["Dave", "Penny"]);
        assert_eq!(back.get_profile("Dave").unwrap().id, 11);

        // next ids continue past the largest loaded id (2 saved + 1 new)
        assert_eq!(back.add_profile("New").unwrap().id, 12);
        assert_eq!(back.len(), 3);
        // loading restores mNextProfileUseSeq from the largest stored use_seq
        // (3, stamped on Dave by the get_profile above), so New gets 5 and the
        // get_profile that follows stamps 6.
        assert_eq!(back.get_profile("New").unwrap().use_seq, 6);
    }

    #[test]
    fn version_mismatch_is_ignored() {
        let mut mgr = ProfileMgr::new();
        mgr.add_profile("Dave");
        let mut bytes = mgr.save();
        bytes[..4].copy_from_slice(&13i32.to_le_bytes());
        let mut back = ProfileMgr::new();
        back.load(&bytes);
        assert!(back.is_empty());
        assert_eq!(&back.save()[..4], &14i32.to_le_bytes());
    }

    #[test]
    fn truncated_file_clears_the_manager() {
        let mut mgr = ProfileMgr::new();
        mgr.add_profile("Dave");
        let bytes = mgr.save();
        let mut back = ProfileMgr::new();
        back.add_profile("Existing");
        back.load(&bytes[..3]);
        assert!(back.is_empty());
        assert_eq!(back.add_profile("Fresh").unwrap().id, 1);
    }

    #[test]
    fn clear_resets_the_id_counters() {
        let mut mgr = ProfileMgr::new();
        mgr.add_profile("Dave");
        mgr.clear();
        assert!(mgr.is_empty());
        // ref: mNextProfileId restarts at 1, so the new profile gets id 1.
        // add_profile hands out use_seq 1 and advances mNextProfileUseSeq to
        // 2, so the following GetProfile stamps use_seq 2.
        assert_eq!(mgr.add_profile("Dave").unwrap().id, 1);
        assert_eq!(mgr.get_profile("Dave").unwrap().use_seq, 2);
    }

    #[test]
    fn string_less_no_case_matches_strcasecmp() {
        assert_eq!(StringLessNoCase::cmp("abc", "ABC"), Ordering::Equal);
        assert_eq!(StringLessNoCase::cmp("abc", "abd"), Ordering::Less);
        assert_eq!(StringLessNoCase::cmp("b", "A"), Ordering::Greater);
        assert_eq!(StringLessNoCase::cmp("Dave", "Dave"), Ordering::Equal);
        // shorter prefix sorts first, like strcmp
        assert_eq!(StringLessNoCase::cmp("ab", "abc"), Ordering::Less);
    }
}
