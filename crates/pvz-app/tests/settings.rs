//! M6: the settings file the app writes is the byte format the C++ reads.
//!
//! The app layer resolves the app-data folder and persists
//! `registry.regemu`; these tests pin the file against the `pvz-core`
//! reader/writer so the two halves cannot drift.

use std::path::Path;

use pvz_app::paths::{
    app_data_dir, app_data_path, load_settings, save_settings, APP_NAME, DEFAULT_REGISTRY_KEY,
    REGISTRY_FILE,
};
use pvz_core::save::registry::{value_type, Registry};
use pvz_core::settings::Settings;

fn temp_dir(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(name);
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

#[test]
fn the_written_file_is_a_regemu_registry() {
    let dir = temp_dir("pvz-rs-app-settings-format");
    let mut settings = Settings::new(DEFAULT_REGISTRY_KEY);
    settings.music_volume = 0.3;
    save_settings(&dir, &settings).expect("write");

    let path = app_data_path(&dir, REGISTRY_FILE);
    let bytes = std::fs::read(&path).expect("read back");
    assert_eq!(&bytes[..6], b"REGEMU");

    let outcome = Registry::from_bytes(&bytes).expect("header");
    assert!(!outcome.truncated);
    let registry = outcome.registry;

    // the values are the ones WriteToRegistry emits
    let root = format!("SOFTWARE\\{DEFAULT_REGISTRY_KEY}");
    let music = registry
        .read(&root, "MusicVolume")
        .expect("MusicVolume present");
    assert_eq!(music.ty, value_type::DWORD);
    assert_eq!(music.as_i32(), Some(30));
    assert_eq!(
        registry.read(&root, "InProgress").and_then(|v| v.as_i32()),
        Some(0),
        "a clean save clears the crash marker"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_cpp_can_read_a_file_this_port_wrote_and_vice_versa() {
    let dir = temp_dir("pvz-rs-app-settings-interop");
    std::fs::create_dir_all(&dir).unwrap();

    // a file shaped exactly like the C++ SaveToFile output
    let mut cpp_registry = Registry::new();
    let root = format!("SOFTWARE\\{DEFAULT_REGISTRY_KEY}");
    cpp_registry.write(
        &root,
        "MusicVolume",
        pvz_core::save::registry::RegValue::new(value_type::DWORD, 55i32.to_le_bytes().to_vec()),
    );
    cpp_registry.write(
        &root,
        "ScreenMode",
        pvz_core::save::registry::RegValue::new(value_type::DWORD, 1i32.to_le_bytes().to_vec()),
    );
    std::fs::write(app_data_path(&dir, REGISTRY_FILE), cpp_registry.to_bytes()).unwrap();

    let settings = load_settings(&dir, DEFAULT_REGISTRY_KEY);
    assert_eq!(settings.music_volume, 0.55);
    assert!(!settings.is_windowed, "ScreenMode 1 means fullscreen");

    // and the round trip back keeps the fields the app changed
    let mut changed = settings;
    changed.sfx_volume = 0.9;
    save_settings(&dir, &changed).expect("write");

    let reloaded = load_settings(&dir, DEFAULT_REGISTRY_KEY);
    assert_eq!(reloaded.sfx_volume, 0.9);
    assert_eq!(reloaded.music_volume, 0.55);
    assert!(!reloaded.is_windowed);

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn an_empty_registry_key_writes_nothing() {
    let dir = temp_dir("pvz-rs-app-settings-disabled");
    let settings = Settings::new("");
    save_settings(&dir, &settings).expect("write");
    let bytes = std::fs::read(app_data_path(&dir, REGISTRY_FILE)).expect("file exists");
    // only the header, version and a zero key count
    assert_eq!(bytes.len(), 12);
    let loaded = load_settings(&dir, "");
    assert_eq!(loaded.music_volume, 0.85);

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_savedir_switch_wins_over_the_os_folder() {
    let custom = Path::new("D:/pvz-saves");
    assert_eq!(app_data_dir(Some(custom)), custom.to_path_buf());
    // Without the switch the path is non-empty and names the app. Read the
    // name from APP_NAME rather than repeating it here: this test pins the
    // *resolution rule*, not the brand, so renaming the app must not break it.
    let default = app_data_dir(None);
    let text = default.to_string_lossy().to_string();
    assert!(!text.is_empty());
    assert!(
        text.ends_with(APP_NAME) || text.ends_with("savedata"),
        "the default folder must be named after the app ({APP_NAME}): {text}"
    );
}
