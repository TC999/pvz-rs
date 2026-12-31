//! Application data paths and the persisted settings file.
//!
//! The C++ resolves its writable directory through
//! `SDL_GetPrefPath("io.github.wszqkzqk", "PvZPortable")` and stores
//! `registry.regemu` inside it (SexyAppBase.cpp:3407-3434, README "Per-user
//! writable files"). `-savedir` overrides the whole directory.
//!
//! The port deliberately uses its own org/app pair ([ORG_NAME]/[APP_NAME])
//! instead of the C++ values: the two builds are separate applications and
//! must not share one save folder, or their `user*.dat` files would overwrite
//! each other. The resolution *rule* is unchanged; only the brand differs.
//! A player moving from the C++ build can point `-savedir` at the old folder.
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
pub const ORG_NAME: &str = "io.github.tc999";
pub const APP_NAME: &str = "PvZ-rs";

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

/// The resource (read-only) folder: where `main.pak` and `properties/` live.
///
/// ref: SexyAppBase::Init (3364-3370) — the C++ first tries to chdir into
/// `mResourceDir` and falls back to an explicit resource folder when that
/// fails. A process-wide chdir is a poor fit for a Rust app (it breaks other
/// threads and relative paths), so the port always uses the explicit form:
/// every resource path is resolved against the returned folder.
///
/// Order: `-resdir` wins; otherwise the executable's directory (which is what
/// the README promises: "launch the binary from any working directory");
/// otherwise the current directory.
pub fn resource_dir(explicit: Option<&Path>) -> PathBuf {
    if let Some(dir) = explicit {
        return dir.to_path_buf();
    }
    // ref: SDL_GetBasePath's role — the directory holding the executable
    if let Ok(exe) = std::env::current_exe() {
        if let Some(parent) = exe.parent() {
            return parent.to_path_buf();
        }
    }
    PathBuf::from(".")
}

/// ref: Sexy::GetResourcePath (Common.cpp:143-146) — `gResourceFolder / rel`.
pub fn resource_path(dir: &Path, relative: &str) -> PathBuf {
    dir.join(relative.replace('\\', "/"))
}

/// Load the properties tables in the C++ order.
///
/// ref: SexyApp::InitPropertiesHook (SexyApp.cpp:117-131) loads
/// `partner.xml` during `SexyAppBase::Init`, before
/// `LawnApp::LoadingThreadProc` (LawnApp.cpp:1643-1646) merges
/// `default.xml`, `Layout.xml` and `pvz-portable.xml` over it. Each file is
/// merged over the previous ones, so the last one wins; that is the override
/// mechanism AGENTS.md 5.5 protects.
///
/// A missing file is not an error (`required=false` in the C++): a checkout
/// without `properties/` still boots, it just has no strings.
///
/// The files are read from the resource folder first, then from the pak. The
/// C++ reads them through the pak virtual filesystem, and a bare checkout keeps
/// them on disk, so both spellings have to work.
pub fn load_properties(
    dir: &Path,
    pak: Option<&mut pvz_asset::PakInterface>,
) -> pvz_asset::properties::Properties {
    const FILES: [&str; 4] = [
        "properties/partner.xml",
        "properties/default.xml",
        "properties/Layout.xml",
        "properties/pvz-portable.xml",
    ];

    let mut merged = pvz_asset::properties::Properties::new();
    let mut pak = pak;
    for file in FILES {
        let bytes = std::fs::read(resource_path(dir, file))
            .ok()
            .or_else(|| pak.as_deref_mut().and_then(|pak| pak.read(file)));
        let Some(bytes) = bytes else {
            continue;
        };
        match pvz_asset::properties::parse_properties(&bytes) {
            Ok(props) => merged.merge(&props),
            // ref: a failed LoadProperties leaves the earlier values in place
            Err(err) => tracing::warn!(file, %err, "properties file rejected"),
        }
    }
    merged
}
/// Find `main.pak`, mirroring the C++ lookup order.
///
/// The C++ has a single resource folder, so this is just the one candidate.
/// The port additionally accepts a `.pak` path on the command line (see
/// [`crate::cli`]), which is how a checkout is launched without `-resdir`.
pub fn find_pak(dir: &Path) -> Option<PathBuf> {
    let candidate = resource_path(dir, "main.pak");
    candidate.is_file().then_some(candidate)
}

/// The profile name `registry.regemu` remembers, if any.
///
/// ref: `LawnApp.cpp:1194` -- `RegistryReadString("CurUser", &aCurUser)`. A
/// missing or unreadable registry simply has nobody remembered.
pub fn read_current_user(dir: &Path, settings: &Settings) -> Option<String> {
    if settings.registry_key.is_empty() {
        return None;
    }
    let bytes = std::fs::read(app_data_path(dir, REGISTRY_FILE)).ok()?;
    let registry = Registry::from_bytes(&bytes).ok()?.registry;
    settings.read_current_user(&registry)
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
    fn properties_load_in_override_order_from_disk() {
        let dir = std::env::temp_dir().join("pvz-rs-properties");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("properties")).unwrap();
        std::fs::write(
            dir.join("properties/default.xml"),
            b"<Properties><String id=\"A\">default</String><String id=\"B\">keep</String></Properties>",
        )
        .unwrap();
        // pvz-portable.xml overrides A only
        std::fs::write(
            dir.join("properties/pvz-portable.xml"),
            b"<Properties><String id=\"A\">override</String></Properties>",
        )
        .unwrap();

        let props = load_properties(&dir, None);
        assert_eq!(props.get_string("A", ""), "override");
        assert_eq!(props.get_string("B", ""), "keep");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn partner_properties_load_before_the_language_files() {
        // ref: SexyApp::InitPropertiesHook (SexyApp.cpp:121) loads partner.xml
        // before LawnApp::LoadingThreadProc (LawnApp.cpp:1644-1646) overlays
        // the three language files; a later file wins.
        let dir = std::env::temp_dir().join("pvz-rs-properties-partner");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("properties")).unwrap();
        std::fs::write(
            dir.join("properties/partner.xml"),
            b"<Properties><Boolean id=\"DisplayPartnerLogo\">true</Boolean></Properties>",
        )
        .unwrap();
        let props = load_properties(&dir, None);
        assert!(
            props.get_boolean("DisplayPartnerLogo", false),
            "partner.xml alone sets the flag"
        );
        std::fs::write(
            dir.join("properties/default.xml"),
            b"<Properties><Boolean id=\"DisplayPartnerLogo\">false</Boolean></Properties>",
        )
        .unwrap();
        let props = load_properties(&dir, None);
        assert!(
            !props.get_boolean("DisplayPartnerLogo", true),
            "a later language file overrides partner.xml"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_missing_properties_folder_still_boots() {
        let dir = std::env::temp_dir().join("pvz-rs-properties-empty");
        let _ = std::fs::remove_dir_all(&dir);
        let props = load_properties(&dir, None);
        assert!(props.strings.is_empty());
        assert_eq!(props.get_string("ANY", "fallback"), "fallback");
    }
    #[test]
    fn resdir_wins_over_the_executable_folder() {
        let dir = resource_dir(Some(Path::new("D:/game")));
        assert_eq!(dir, PathBuf::from("D:/game"));

        // without -resdir the executable's folder is used, and it is never
        // empty even when current_exe fails.
        let default = resource_dir(None);
        assert!(!default.as_os_str().is_empty());
    }

    #[test]
    fn resource_paths_join_like_the_cpp() {
        let dir = Path::new("res");
        assert_eq!(
            resource_path(dir, "main.pak"),
            PathBuf::from("res/main.pak")
        );
        // the C++ spells Windows separators in some relative names
        assert_eq!(
            resource_path(dir, "properties\\default.xml"),
            PathBuf::from("res/properties/default.xml")
        );
    }

    #[test]
    fn find_pak_only_reports_an_existing_file() {
        let temp = std::env::temp_dir().join("pvz-rs-find-pak");
        let _ = std::fs::remove_dir_all(&temp);
        assert!(find_pak(&temp).is_none(), "a missing folder has no pak");

        std::fs::create_dir_all(&temp).unwrap();
        assert!(find_pak(&temp).is_none());

        std::fs::write(temp.join("main.pak"), b"x").unwrap();
        assert_eq!(find_pak(&temp), Some(temp.join("main.pak")));

        let _ = std::fs::remove_dir_all(&temp);
    }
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
