//! Application data paths and the persisted settings file.
//!
//! The C++ resolves its writable directory through
//! `SDL_GetPrefPath("io.github.wszqkzqk", "PvZPortable")` and stores
//! `registry.regemu` inside it (SexyAppBase.cpp:3407-3434, README "Per-user
//! writable files"). `-savedir` overrides the whole directory.
//!
//! Behaviour note: the C++ only enables the registry emulation when the
//! loaded properties define a `RegistryKey` string (SexyAppBase.cpp:1322-1325);
//! `properties/default.xml` in this repository does not, so the C++ build
//! never persists any setting. This port keeps the same mechanism but turns
//! it on by default with the conventional PopCap key, because M6 requires
//! settings persistence. Set `PVZ_DISABLE_SETTINGS=1` to reproduce the C++
//! behaviour exactly.

use std::path::{Path, PathBuf};

use pvz_core::save::registry::Registry;
use pvz_core::settings::Settings;

/// ref: SDL_GetPrefPath's app/org pair.
pub const ORG_NAME: &str = "io.github.wszqkzqk";
pub const APP_NAME: &str = "PvZPortable";

/// ref: the settings file name inside the app data folder.
pub const REGISTRY_FILE: &str = "registry.regemu";
/// ref: PlayerInfo::SaveDetails writes here (GetAppDataPath("userdata"))
pub const USERDATA_DIR: &str = "userdata";

/// The default registry key. The original PopCap build used
/// `SOFTWARE\\PopCap\\PlantsVsZombies`; the values stored are the ones
/// `SexyAppBase::WriteToRegistry` writes.
pub const DEFAULT_REGISTRY_KEY: &str = "PopCap\\PlantsVsZombies";

/// Resolve the writable app data directory.
///
/// `savedir` mirrors the C++ `-savedir` command-line switch.
pub fn app_data_dir(savedir: Option<&Path>) -> PathBuf {
    if let Some(dir) = savedir {
        return dir.to_path_buf();
    }
    // ref: SDL_GetPrefPath — %APPDATA%\<org>\<app> on Windows,
    // $XDG_DATA_HOME|~/.local/share/<app> on Linux
    #[cfg(target_os = "windows")]
    {
        if let Ok(appdata) = std::env::var("APPDATA") {
            return PathBuf::from(appdata).join(ORG_NAME).join(APP_NAME);
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        if let Ok(xdg) = std::env::var("XDG_DATA_HOME") {
            return PathBuf::from(xdg).join(APP_NAME);
        }
        if let Ok(home) = std::env::var("HOME") {
            return PathBuf::from(home).join(".local/share").join(APP_NAME);
        }
    }
    PathBuf::from("savedata")
}

/// The full path of one app-data file.
pub fn app_data_path(dir: &Path, relative: &str) -> PathBuf {
    dir.join(relative.replace('\\', "/"))
}

/// Load the settings from `registry.regemu`.
///
/// A missing file is not an error: the defaults are the constructor values.
/// A file with a bad header is ignored the same way the C++ ignores it.
pub fn load_settings(dir: &Path, registry_key: &str) -> Settings {
    let mut settings = Settings::new(registry_key);
    let path = app_data_path(dir, REGISTRY_FILE);
    let Ok(bytes) = std::fs::read(&path) else {
        return settings;
    };
    if let Ok(outcome) = Registry::from_bytes(&bytes) {
        let mut registry = outcome.registry;
        settings.read_from(&mut registry);
    }
    settings
}

/// Write the settings back to `registry.regemu`, creating the directory.
///
/// Returns the number of bytes written.
pub fn save_settings(dir: &Path, settings: &Settings) -> std::io::Result<usize> {
    let mut registry = Registry::new();
    settings.write_to(&mut registry);
    let bytes = registry.to_bytes();
    std::fs::create_dir_all(dir)?;
    std::fs::write(app_data_path(dir, REGISTRY_FILE), &bytes)?;
    Ok(bytes.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn savedir_overrides_the_default_folder() {
        let dir = app_data_dir(Some(Path::new("D:/saves")));
        assert_eq!(dir, PathBuf::from("D:/saves"));
    }

    #[test]
    fn relative_paths_are_joined_under_the_data_folder() {
        let dir = Path::new("base");
        assert_eq!(
            app_data_path(dir, REGISTRY_FILE),
            PathBuf::from("base/registry.regemu")
        );
        assert_eq!(
            app_data_path(dir, "userdata/user1.dat"),
            PathBuf::from("base/userdata/user1.dat")
        );
        // the C++ writes Windows separators into the relative name
        assert_eq!(
            app_data_path(dir, "userdata\\user2.dat"),
            PathBuf::from("base/userdata/user2.dat")
        );
    }

    #[test]
    fn a_missing_file_yields_the_defaults() {
        let temp = std::env::temp_dir().join("pvz-rs-missing-settings");
        let _ = std::fs::remove_dir_all(&temp);
        let settings = load_settings(&temp, DEFAULT_REGISTRY_KEY);
        assert_eq!(settings.music_volume, 0.85);
        assert_eq!(settings.registry_key, DEFAULT_REGISTRY_KEY);
        assert!(settings.is_windowed);
    }

    #[test]
    fn settings_round_trip_through_the_file() {
        let temp = std::env::temp_dir().join("pvz-rs-settings-roundtrip");
        let _ = std::fs::remove_dir_all(&temp);

        let mut settings = Settings::new(DEFAULT_REGISTRY_KEY);
        settings.music_volume = 0.4;
        settings.sfx_volume = 0.6;
        settings.is_windowed = false;
        settings.preferred_x = 640;
        settings.preferred_y = 480;
        settings.wait_for_vsync = true;

        let written = save_settings(&temp, &settings).expect("write");
        assert!(written > 0);

        let loaded = load_settings(&temp, DEFAULT_REGISTRY_KEY);
        assert_eq!(loaded.music_volume, 0.4);
        assert_eq!(loaded.sfx_volume, 0.6);
        assert!(!loaded.is_windowed);
        assert_eq!(loaded.preferred_x, 640);
        assert_eq!(loaded.preferred_y, 480);
        assert!(loaded.wait_for_vsync);
        assert!(loaded.last_shutdown_was_graceful);

        let _ = std::fs::remove_dir_all(&temp);
    }

    #[test]
    fn a_corrupt_file_falls_back_to_the_defaults() {
        let temp = std::env::temp_dir().join("pvz-rs-settings-corrupt");
        let _ = std::fs::remove_dir_all(&temp);
        std::fs::create_dir_all(&temp).unwrap();
        std::fs::write(temp.join(REGISTRY_FILE), b"NOTREGEMU").unwrap();

        let settings = load_settings(&temp, DEFAULT_REGISTRY_KEY);
        assert_eq!(settings.music_volume, 0.85);
        let _ = std::fs::remove_dir_all(&temp);
    }
}
