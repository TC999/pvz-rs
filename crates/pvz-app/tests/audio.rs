//! The audio wiring: the gameplay Event -> sample-id table and the pak sound
//! bank the kira backend plays from.
//!
//! These pin the two halves of the M2 endpoint that can run without an audio
//! device: the core `GameEvent`s map onto the C++ sample ids, and
//! `AssetStore::sound_bank` hands the backend real, decodable OGG bytes for
//! those ids (skipped when the user has no main.pak).

use std::path::Path;

use pvz_app::assets::AssetStore;
use pvz_app::audio::sound_decodes;
use pvz_app::scene::game_event_sound;
use pvz_core::gameplay::GameEvent;

fn pak() -> Option<std::path::PathBuf> {
    ["main.pak", "../../main.pak", "../../../main.pak"]
        .iter()
        .map(Path::new)
        .find(|p| p.is_file())
        .map(|p| p.to_path_buf())
}

#[test]
fn game_events_map_to_the_cpp_samples() {
    // ref: Board.cpp:5227 SOUND_AWOOGA, 5231 SOUND_SIREN, 5245 SOUND_FINALWAVE,
    // 8479 SOUND_BUZZER, Zombie.cpp:7111/7133 SOUND_GULP, 4833 FOLEY_FLOOP,
    // 6986 SOUND_MINDCONTROLLED, Board.cpp:2055 FOLEY_PLANT
    assert_eq!(game_event_sound(GameEvent::WaveStart), Some("SOUND_AWOOGA"));
    assert_eq!(game_event_sound(GameEvent::FlagWave), Some("SOUND_SIREN"));
    assert_eq!(
        game_event_sound(GameEvent::HugeWave),
        Some("SOUND_HUGE_WAVE")
    );
    assert_eq!(
        game_event_sound(GameEvent::FinalWaveBanner),
        None,
        "the FINAL WAVE banner is a reanimation, not a sample"
    );
    assert_eq!(
        game_event_sound(GameEvent::FinalWave),
        Some("SOUND_FINALWAVE")
    );
    assert_eq!(
        game_event_sound(GameEvent::OutOfMoney),
        Some("SOUND_BUZZER")
    );
    assert_eq!(game_event_sound(GameEvent::PlantEaten), Some("SOUND_GULP"));
    assert_eq!(game_event_sound(GameEvent::ZombieEaten), Some("SOUND_GULP"));
    assert_eq!(game_event_sound(GameEvent::Floop), Some("FOLEY_FLOOP"));
    assert_eq!(
        game_event_sound(GameEvent::MindControl),
        Some("SOUND_MINDCONTROLLED")
    );
    assert_eq!(game_event_sound(GameEvent::Planted), Some("FOLEY_PLANT"));
}

#[test]
fn sound_bank_resolves_the_wave_and_eat_samples() {
    let Some(pak) = pak() else {
        return;
    };
    let store = AssetStore::open(Some(&pak));
    let bank = store.sound_bank();
    assert!(!bank.is_empty(), "the pak declared no sounds");
    for id in [
        "SOUND_AWOOGA",
        "SOUND_SIREN",
        "SOUND_FINALWAVE",
        "SOUND_GULP",
        "SOUND_MINDCONTROLLED",
        "SOUND_BUZZER",
        "SOUND_POINTS",
        "SOUND_DIRT_RISE",
        "SOUND_WINMUSIC",
        "SOUND_LOSEMUSIC",
    ] {
        let bytes = bank.get(id).unwrap_or_else(|| panic!("missing {id}"));
        assert!(!bytes.is_empty(), "{id} is empty");
        assert!(sound_decodes(bytes), "{id} does not decode");
    }
}

#[test]
fn every_foley_sample_id_in_the_bank_decodes() {
    let Some(pak) = pak() else {
        return;
    };
    let store = AssetStore::open(Some(&pak));
    let bank = store.sound_bank();
    // every foley variation a param table names, that the pak actually ships,
    // has to be either decodable or be one of the few formats kira is built
    // without (the shipped `DIAMOND.AU`/`TAPGLASS.AU`; `KiraBackend::play`
    // skips those by returning None, so a silent miss is not a crash)
    let mut resolved = 0;
    let mut decoded = 0;
    for params in pvz_audio::lawn_foley_params() {
        for id in &params.sfx_ids {
            if id.is_empty() {
                continue;
            }
            let Some(bytes) = bank.get(*id) else {
                continue;
            };
            resolved += 1;
            if sound_decodes(bytes) {
                decoded += 1;
            }
        }
    }
    assert!(resolved > 50, "only {resolved} foley samples resolved");
    assert!(
        decoded + 4 >= resolved,
        "only {decoded}/{resolved} foley samples decode"
    );
}

#[test]
fn sound_bank_carries_and_decodes_the_mo3_main_music() {
    let Some(pak) = pak() else {
        return; // no asset bundle: the music path can't be exercised
    };
    let assets = AssetStore::open(Some(&pak));
    let bank = assets.sound_bank();
    let Some(bytes) = bank.get("MAIN_MUSIC") else {
        eprintln!("skip: MAIN_MUSIC absent from the sound bank");
        return;
    };
    assert!(
        bytes.len() >= 8 && &bytes[..3] == b"MO3",
        "MAIN_MUSIC should be a MO3 container"
    );
    let module = pvz_mo3::parse_module(bytes).expect("parse MAIN_MUSIC");
    assert!(module.num_channels >= 1);
    assert!(module.samples.len() > 1);
    let decoded = module.samples[1..]
        .iter()
        .filter(|s| s.data.is_some())
        .count();
    assert!(
        decoded >= 100,
        "only {decoded}/{} samples decoded",
        module.samples.len() - 1
    );
}
