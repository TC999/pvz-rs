//! The cob cannon's attack foley rides its reanimation timed events.
//!
//! ref: Plant::UpdateCobCannon (Plant.cpp:1668-1705) -- FOLEY_SHOOP at 0.5 s
//! of the loading animation (anim_charge) and FOLEY_COB_LAUNCH at 0.48 s of
//! the firing animation (anim_shooting). The port reads the same timed event
//! from the per-entity reanimation instance (assets.rs
//! drive_plant_timed_sounds).

use std::path::Path;

use pvz_app::assets::AssetStore;
use pvz_app::render;
use pvz_app::scene::{AppSession, Scene};
use pvz_core::enums::{BackgroundType, SeedType};
use pvz_core::plant::PlantState;
use pvz_render::Canvas;

fn pak() -> Option<std::path::PathBuf> {
    ["main.pak", "../../main.pak", "../../../main.pak"]
        .iter()
        .map(Path::new)
        .find(|p| p.is_file())
        .map(|p| p.to_path_buf())
}

/// Put a cob cannon on the board, force it into `state`, let the renderer
/// create its `plant:{index}` instance and collect the timed foleys it
/// raises over one animation cycle.
fn cob_cannon_sounds(state: PlantState, shooting_counter: i32) -> Vec<&'static str> {
    let Some(pak) = pak() else {
        return Vec::new();
    };
    let mut store = AssetStore::open(Some(&pak));
    let mut session = AppSession::new(None, false, false);
    session.scene = Scene::Playing;
    session.pre_new_game();
    session.scene = Scene::Playing;
    {
        let board = session.board.as_mut().expect("the board is up");
        board.base.background = BackgroundType::Background1Day;
        board.base.level = 1;
        let index =
            pvz_core::gameplay::add_plant(board, 2, 2, SeedType::SeedCobcannon, SeedType::SeedNone)
                .expect("cob cannon planted");
        let plant = board.plants.get_at_mut(index as u32).expect("plant");
        plant.state = state;
        plant.state_countdown = 0;
        plant.shooting_counter = shooting_counter;
    }
    let _ = render::build_frame(&mut session, &mut store, Canvas::new(800, 600));
    let wanted = match state {
        PlantState::CobcannonLoading => "FOLEY_SHOOP",
        PlantState::CobcannonFiring => "FOLEY_COB_LAUNCH",
        _ => "",
    };
    let mut sounds: Vec<&'static str> = Vec::new();
    for _ in 0..400 {
        store.update_reanim_instances(false);
        let _ = render::build_frame(&mut session, &mut store, Canvas::new(800, 600));
        if let Some(board) = session.board.as_mut() {
            sounds.extend(store.advance_entity_reanims(board));
        }
        if sounds.contains(&wanted) {
            break;
        }
    }
    sounds
}

#[test]
fn loading_cob_cannon_plays_the_shoop_on_the_charge_keyframe() {
    if pak().is_none() {
        return;
    }
    let sounds = cob_cannon_sounds(PlantState::CobcannonLoading, 0);
    assert!(
        sounds.contains(&"FOLEY_SHOOP"),
        "the loading cob cannon should shoop, got {sounds:?}"
    );
    assert!(
        !sounds.contains(&"FOLEY_COB_LAUNCH"),
        "no launch foley while loading, got {sounds:?}"
    );
}

#[test]
fn firing_cob_cannon_plays_the_launch_on_the_shoot_keyframe() {
    if pak().is_none() {
        return;
    }
    let sounds = cob_cannon_sounds(PlantState::CobcannonFiring, 206);
    assert!(
        sounds.contains(&"FOLEY_COB_LAUNCH"),
        "the firing cob cannon should launch, got {sounds:?}"
    );
    assert!(
        !sounds.contains(&"FOLEY_SHOOP"),
        "no charge foley while firing, got {sounds:?}"
    );
}
