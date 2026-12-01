//! Application settings: the `ReadFromRegistry` / `WriteToRegistry` field
//! table of `SexyAppBase` and `LawnApp`, on top of the `registry.regemu`
//! file (`save::registry`).
//!
//! Clean-room translation of:
//! - `SexyAppBase::ReadFromRegistry` (SexyAppBase.cpp:1319-1360),
//! - `SexyAppBase::WriteToRegistry` (1082-1093),
//! - `LawnApp::WriteToRegistry` / `ReadFromRegistry` (LawnApp.cpp:313-327),
//! - the typed accessors `RegistryReadString/Integer/Boolean/Data` and their
//!   write twins (1004-1317).
//!
//! Semantics that must survive the port:
//!
//! * Volumes are stored as **integer percent** (`int(mMusicVolume * 100)`) and
//!   read back divided by 100.0, so 0.85 round-trips as 85 — a non-integral
//!   volume is truncated on save, exactly like the C++.
//! * `Muted` stores `(mMuteCount - mAutoMuteCount) > 0`, but is read back
//!   into `mMuteCount` directly, so a saved 1 comes back as a mute count of 1
//!   while `mAutoMuteCount` stays 0. The asymmetry is preserved.
//! * `ScreenMode` is 0 for windowed and 1 for fullscreen (the write is
//!   `mIsWindowed ? 0 : 1`, the read is `mIsWindowed = anInt == 0`).
//! * `InProgress` is a crash marker: 1 is written on read, 0 on a clean exit,
//!   and a non-zero value read at startup means the previous run did not shut
//!   down gracefully.
//! * A read that finds no value leaves the field at its constructor default
//!   (volumes 0.85, windowed, position -1/-1, vsync off, custom cursors off).
//! * The whole table is skipped when the registry key is empty — the C++
//!   returns early from `ReadFromRegistry` and every `RegistryWrite` fails
//!   silently (SexyAppBase.cpp:1324-1325, 1006-1007).

use crate::save::registry::{value_type, RegValue, Registry, ValuePath};

/// ref: the SexyAppBase constructor defaults (SexyAppBase.cpp:229-329).
pub const DEFAULT_MUSIC_VOLUME: f64 = 0.85;
pub const DEFAULT_SFX_VOLUME: f64 = 0.85;
pub const DEFAULT_PREFERRED_X: i32 = -1;
pub const DEFAULT_PREFERRED_Y: i32 = -1;

/// The persisted settings block.
/// // ref: the subset of SexyAppBase fields WriteToRegistry/ReadFromRegistry touch
#[derive(Debug, Clone, PartialEq)]
pub struct Settings {
    pub music_volume: f64,
    pub sfx_volume: f64,
    /// ref: mMusicVolume (read) — the value round-trips through Muted
    pub mute_count: i32,
    /// ref: mAutoMuteCount — never persisted, only subtracted on write
    pub auto_mute_count: i32,
    pub is_windowed: bool,
    pub preferred_x: i32,
    pub preferred_y: i32,
    pub custom_cursors: bool,
    pub wait_for_vsync: bool,
    /// ref: mLastShutdownWasGraceful — the InProgress marker, inverted
    pub last_shutdown_was_graceful: bool,
    /// ref: mRegKey — the `RegistryKey` property; empty disables persistence
    pub registry_key: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            music_volume: DEFAULT_MUSIC_VOLUME,
            sfx_volume: DEFAULT_SFX_VOLUME,
            mute_count: 0,
            auto_mute_count: 0,
            is_windowed: true,
            preferred_x: DEFAULT_PREFERRED_X,
            preferred_y: DEFAULT_PREFERRED_Y,
            custom_cursors: false,
            wait_for_vsync: false,
            last_shutdown_was_graceful: true,
            registry_key: String::new(),
        }
    }
}

impl Settings {
    pub fn new(registry_key: impl Into<String>) -> Self {
        Self {
            registry_key: registry_key.into(),
            ..Self::default()
        }
    }

    /// ref: `mMuteCount - mAutoMuteCount > 0` (SexyAppBase.cpp:1086)
    pub fn is_muted(&self) -> bool {
        self.mute_count - self.auto_mute_count > 0
    }

    /// The volume the audio layer should actually apply.
    /// // ref: SetMusicVolume / SetSfxVolume (4066-4085) — `(mMuteCount > 0) ? 0 : volume`
    pub fn effective_music_volume(&self) -> f64 {
        if self.mute_count > 0 {
            0.0
        } else {
            self.music_volume
        }
    }

    pub fn effective_sfx_volume(&self) -> f64 {
        if self.mute_count > 0 {
            0.0
        } else {
            self.sfx_volume
        }
    }

    /// ref: SexyAppBase::ReadFromRegistry (1319-1360)
    ///
    /// Each field is only overwritten when its value exists *and* has the
    /// expected type, so a partially written file keeps defaults elsewhere.
    /// The registry is mutable because the C++ re-arms the `InProgress` crash
    /// marker as the last step of the read.
    pub fn read_from(&mut self, registry: &mut Registry) {
        if self.registry_key.is_empty() {
            return;
        }

        if let Some(v) = self.read_int(registry, "MusicVolume") {
            // ref: mMusicVolume = anInt / 100.0
            self.music_volume = v as f64 / 100.0;
        }
        if let Some(v) = self.read_int(registry, "SfxVolume") {
            self.sfx_volume = v as f64 / 100.0;
        }
        if let Some(v) = self.read_int(registry, "Muted") {
            // ref: mMuteCount = anInt — note this does NOT touch mAutoMuteCount
            self.mute_count = v;
        }
        if let Some(v) = self.read_int(registry, "ScreenMode") {
            self.is_windowed = v == 0;
        }
        if let Some(v) = self.read_int(registry, "PreferredX") {
            self.preferred_x = v;
        }
        if let Some(v) = self.read_int(registry, "PreferredY") {
            self.preferred_y = v;
        }
        if let Some(v) = self.read_int(registry, "CustomCursors") {
            self.custom_cursors = v != 0;
        }
        if let Some(v) = self.read_bool(registry, "WaitForVSync") {
            self.wait_for_vsync = v;
        }
        if let Some(v) = self.read_int(registry, "InProgress") {
            self.last_shutdown_was_graceful = v == 0;
        }

        // ref: 1358-1359 — the crash marker is re-armed on every non-screensaver
        // start, so a process that dies leaves a 1 behind for the next run.
        self.write_int(registry, "InProgress", 1);
    }

    /// ref: SexyAppBase::WriteToRegistry (1082-1093)
    ///
    /// Returns the registry with every setting written, ready to be saved as
    /// `registry.regemu`.
    pub fn write_to(&self, registry: &mut Registry) {
        if self.registry_key.is_empty() {
            return;
        }

        // ref: static_cast<int>(mMusicVolume * 100) — truncating, not rounding
        self.write_int(registry, "MusicVolume", (self.music_volume * 100.0) as i32);
        self.write_int(registry, "SfxVolume", (self.sfx_volume * 100.0) as i32);
        self.write_int(registry, "Muted", i32::from(self.is_muted()));
        self.write_int(registry, "ScreenMode", i32::from(!self.is_windowed));
        self.write_int(registry, "PreferredX", self.preferred_x);
        self.write_int(registry, "PreferredY", self.preferred_y);
        self.write_int(registry, "CustomCursors", i32::from(self.custom_cursors));
        // ref: RegistryWriteInteger("InProgress", 0) — a clean exit clears it
        self.write_int(registry, "InProgress", 0);
        self.write_bool(registry, "WaitForVSync", self.wait_for_vsync);
    }

    /// ref: LawnApp::WriteToRegistry (LawnApp.cpp:313-322) — the current
    /// profile name rides along in the same key.
    pub fn write_current_user(&self, registry: &mut Registry, user_name: &str) {
        if self.registry_key.is_empty() {
            return;
        }
        self.write_string(registry, "CurUser", user_name);
    }

    /// ref: LawnApp.cpp:1194 `RegistryReadString("CurUser", &aCurUser)`
    pub fn read_current_user(&self, registry: &Registry) -> Option<String> {
        if self.registry_key.is_empty() {
            return None;
        }
        let path = ValuePath::resolve(&self.registry_key, "CurUser");
        registry
            .read(&path.key, &path.value)
            .and_then(|v| v.as_string())
    }

    // -- typed accessors ------------------------------------------------

    /// ref: RegistryReadInteger (1282-1295) — DWORD type required, exactly
    /// 4 bytes read into an `int`.
    fn read_int(&self, registry: &Registry, name: &str) -> Option<i32> {
        let path = ValuePath::resolve(&self.registry_key, name);
        registry.read(&path.key, &path.value)?.as_i32()
    }

    /// ref: RegistryReadBoolean (1297-1305) — `anInt != 0`
    fn read_bool(&self, registry: &Registry, name: &str) -> Option<bool> {
        self.read_int(registry, name).map(|v| v != 0)
    }

    /// ref: RegistryWriteInteger (1066-1069)
    fn write_int(&self, registry: &mut Registry, name: &str, value: i32) {
        let path = ValuePath::resolve(&self.registry_key, name);
        registry.write(
            &path.key,
            &path.value,
            RegValue::new(value_type::DWORD, value.to_le_bytes().to_vec()),
        );
    }

    /// ref: RegistryWriteBoolean (1071-1075) — stored as a DWORD, not a byte
    fn write_bool(&self, registry: &mut Registry, name: &str, value: bool) {
        self.write_int(registry, name, i32::from(value));
    }

    /// ref: RegistryWriteString (1061-1064) — REGEMU_SZ, no NUL in the payload
    fn write_string(&self, registry: &mut Registry, name: &str, value: &str) {
        let path = ValuePath::resolve(&self.registry_key, name);
        registry.write(
            &path.key,
            &path.value,
            RegValue::new(value_type::SZ, value.as_bytes().to_vec()),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn registry_with(settings: &Settings) -> Registry {
        let mut reg = Registry::new();
        settings.write_to(&mut reg);
        reg
    }

    #[test]
    fn defaults_match_the_sexyappbase_constructor() {
        let s = Settings::new("PopCap\\PlantsVsZombies");
        assert_eq!(s.music_volume, 0.85);
        assert_eq!(s.sfx_volume, 0.85);
        assert!(s.is_windowed);
        assert_eq!(s.preferred_x, -1);
        assert_eq!(s.preferred_y, -1);
        assert!(!s.wait_for_vsync);
        assert!(!s.custom_cursors);
        assert!(s.last_shutdown_was_graceful);
        assert!(!s.is_muted());
    }

    #[test]
    fn round_trip_preserves_every_field() {
        let mut original = Settings::new("PopCap\\PlantsVsZombies");
        original.music_volume = 0.5;
        original.sfx_volume = 0.25;
        original.mute_count = 1;
        original.is_windowed = false;
        original.preferred_x = 120;
        original.preferred_y = 340;
        original.custom_cursors = true;
        original.wait_for_vsync = true;

        let mut reg = registry_with(&original);
        // the write path clears the crash marker
        assert_eq!(
            reg.read(
                &ValuePath::resolve(&original.registry_key, "InProgress").key,
                "InProgress"
            )
            .and_then(|v| v.as_i32()),
            Some(0)
        );

        let mut loaded = Settings::new("PopCap\\PlantsVsZombies");
        loaded.read_from(&mut reg);
        assert_eq!(loaded.music_volume, 0.5);
        assert_eq!(loaded.sfx_volume, 0.25);
        assert_eq!(loaded.mute_count, 1);
        assert!(!loaded.is_windowed);
        assert_eq!(loaded.preferred_x, 120);
        assert_eq!(loaded.preferred_y, 340);
        assert!(loaded.custom_cursors);
        assert!(loaded.wait_for_vsync);
        assert!(loaded.last_shutdown_was_graceful);
        // reading re-arms the crash marker
        let path = ValuePath::resolve(&loaded.registry_key, "InProgress");
        assert_eq!(
            reg.read(&path.key, &path.value).and_then(|v| v.as_i32()),
            Some(1),
            "the read leaves InProgress = 1 behind"
        );
    }

    #[test]
    fn volumes_are_stored_as_truncated_percent() {
        let mut s = Settings::new("K");
        s.music_volume = 0.859;
        let mut reg = registry_with(&s);
        let path = ValuePath::resolve("K", "MusicVolume");
        assert_eq!(
            reg.read(&path.key, &path.value).and_then(|v| v.as_i32()),
            Some(85),
            "int(0.859 * 100) truncates to 85"
        );

        let mut back = Settings::new("K");
        back.read_from(&mut reg);
        assert_eq!(back.music_volume, 0.85);
    }

    #[test]
    fn muted_writes_the_mute_count_difference_but_reads_into_mute_count() {
        let mut s = Settings::new("K");
        s.mute_count = 3;
        s.auto_mute_count = 1;
        let reg = registry_with(&s);
        let path = ValuePath::resolve("K", "Muted");
        assert_eq!(
            reg.read(&path.key, &path.value).and_then(|v| v.as_i32()),
            Some(1)
        );

        // auto-muted only: the difference is 0, so nothing is persisted
        let mut auto_only = Settings::new("K");
        auto_only.mute_count = 1;
        auto_only.auto_mute_count = 1;
        let reg2 = registry_with(&auto_only);
        assert_eq!(
            reg2.read(&path.key, &path.value).and_then(|v| v.as_i32()),
            Some(0)
        );

        // read-back puts the stored 1 into mute_count and leaves auto at 0
        let mut back = Settings::new("K");
        back.auto_mute_count = 0;
        let mut reg3 = reg.clone();
        back.read_from(&mut reg3);
        assert_eq!(back.mute_count, 1);
        assert_eq!(back.auto_mute_count, 0);
    }

    #[test]
    fn screen_mode_zero_means_windowed() {
        let mut s = Settings::new("K");
        s.is_windowed = true;
        let reg = registry_with(&s);
        let path = ValuePath::resolve("K", "ScreenMode");
        assert_eq!(
            reg.read(&path.key, &path.value).and_then(|v| v.as_i32()),
            Some(0)
        );

        s.is_windowed = false;
        let reg = registry_with(&s);
        assert_eq!(
            reg.read(&path.key, &path.value).and_then(|v| v.as_i32()),
            Some(1)
        );

        let mut back = Settings::new("K");
        let mut reg_mut = reg.clone();
        back.read_from(&mut reg_mut);
        assert!(!back.is_windowed);
    }

    #[test]
    fn an_empty_registry_key_disables_every_read_and_write() {
        let s = Settings::new("");
        let mut reg = Registry::new();
        s.write_to(&mut reg);
        assert_eq!(reg.key_count(), 0);

        let mut back = Settings::new("");
        let mut reg_mut = reg.clone();
        back.read_from(&mut reg_mut);
        assert_eq!(back, Settings::new(""));
    }

    #[test]
    fn a_missing_value_keeps_the_default() {
        let mut reg = Registry::new();
        let writer = Settings::new("K");
        writer.write_int(&mut reg, "MusicVolume", 40);

        let mut loaded = Settings::new("K");
        loaded.sfx_volume = 0.7;
        loaded.preferred_x = 9;
        let mut reg_mut = reg.clone();
        loaded.read_from(&mut reg_mut);
        assert_eq!(loaded.music_volume, 0.4);
        assert_eq!(
            loaded.sfx_volume, 0.7,
            "no SfxVolume entry keeps the default"
        );
        assert_eq!(
            loaded.preferred_x, 9,
            "no PreferredX entry keeps the default"
        );
    }

    #[test]
    fn a_wrongly_typed_value_is_ignored() {
        let mut reg = Registry::new();
        let _s = Settings::new("K");
        // a string where an integer is expected
        let path = ValuePath::resolve("K", "MusicVolume");
        reg.write(
            &path.key,
            &path.value,
            RegValue::new(value_type::SZ, b"85".to_vec()),
        );

        let mut loaded = Settings::new("K");
        let mut reg_mut = reg.clone();
        loaded.read_from(&mut reg_mut);
        assert_eq!(loaded.music_volume, DEFAULT_MUSIC_VOLUME);

        // a DWORD of the wrong size is ignored too (RegistryReadInteger needs 4)
        let path = ValuePath::resolve("K", "SfxVolume");
        reg.write(
            &path.key,
            &path.value,
            RegValue::new(value_type::DWORD, vec![1, 2]),
        );
        let mut reg_mut2 = reg.clone();
        loaded.read_from(&mut reg_mut2);
        assert_eq!(loaded.sfx_volume, DEFAULT_SFX_VOLUME);
    }

    #[test]
    fn in_progress_marker_tracks_graceful_shutdown() {
        let mut reg = Registry::new();
        let s = Settings::new("K");
        s.write_int(&mut reg, "InProgress", 1);

        let mut crashed = Settings::new("K");
        crashed.read_from(&mut reg);
        assert!(!crashed.last_shutdown_was_graceful);

        // and the read re-armed the marker for the next run
        let path = ValuePath::resolve("K", "InProgress");
        assert_eq!(
            reg.read(&path.key, &path.value).and_then(|v| v.as_i32()),
            Some(1)
        );
    }

    #[test]
    fn current_user_round_trips_through_the_same_key() {
        let s = Settings::new("PopCap\\PlantsVsZombies");
        let mut reg = Registry::new();
        s.write_current_user(&mut reg, "Dave");
        assert_eq!(s.read_current_user(&reg).as_deref(), Some("Dave"));

        let path = ValuePath::resolve(&s.registry_key, "CurUser");
        let value = reg.read(&path.key, &path.value).expect("CurUser present");
        assert_eq!(value.ty, value_type::SZ);
        assert_eq!(
            value.bytes, b"Dave",
            "REGEMU_SZ payload has no NUL terminator"
        );
    }

    #[test]
    fn effective_volume_is_zero_while_muted() {
        let mut s = Settings::new("K");
        s.music_volume = 0.6;
        s.sfx_volume = 0.4;
        assert_eq!(s.effective_music_volume(), 0.6);
        s.mute_count = 1;
        assert_eq!(s.effective_music_volume(), 0.0);
        assert_eq!(s.effective_sfx_volume(), 0.0);
    }
}
