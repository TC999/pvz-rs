//! The tangle kelp's attached grab reanimation (REANIM_TANGLEKELP, anim_grab).
//!
//! ref: Plant::UpdateTanglekelp (Plant.cpp:1209-1227) -- the grab animation is
//! attached to the zombie, plays once-and-hold at 24 fps, and dies with it.

use std::path::Path;

use pvz_app::assets::AssetStore;
use pvz_app::render;
use pvz_app::scene::{AppSession, Scene};
use pvz_core::enums::SeedType;
use pvz_core::plant::{Plant, PlantState};
use pvz_core::reanim_defs;
use pvz_render::Canvas;

fn pak() -> Option<std::path::PathBuf> {
    ["main.pak", "../../main.pak", "../../../main.pak"]
        .iter()
        .map(Path::new)
        .find(|p| p.is_file())
        .map(|p| p.to_path_buf())
}

fn canvas() -> Canvas {
    Canvas::new(800, 600)
}

fn board_session(pak: &Path) -> (AssetStore, AppSession) {
    let store = AssetStore::open(Some(pak));
    let mut session = AppSession::new(None, false, false);
    session.scene = Scene::Playing;
    session.pre_new_game();
    session.scene = Scene::Playing;
    (store, session)
}

#[test]
fn a_grab_animation_attaches_to_the_held_zombie_and_dies_with_the_kelp() {
    let Some(pak) = pak() else {
        return;
    };
    let (mut store, mut session) = board_session(&pak);
    let board = session.board.as_mut().expect("the board is up");
    let zombie_index = board
        .zombies
        .alloc(pvz_core::zombie::Zombie::default())
        .expect("zombie")
        .index();
    let mut kelp = Plant::new(SeedType::SeedTanglekelp, 2, 3, 280, 280);
    kelp.state = PlantState::TanglekelpGrabbing;
    kelp.target_zombie_index = Some(zombie_index as usize);
    board.plants.alloc(kelp).expect("kelp");
    let path = reanim_defs::reanim_file(reanim_defs::ReanimationType::ReanimTanglekelp)
        .expect("the tangle kelp reanimation path");
    let key = format!("{}#zombie:{}:tanglekelp", path, zombie_index);

    let _ = render::build_frame(&mut session, &mut store, canvas());
    let Some(inst) = store.reanim_instance_by_key(&key) else {
        panic!("the grab instance was not spawned");
    };
    assert_eq!(inst.current_layer(), Some("anim_grab"));
    assert!(inst.track_exists("anim_grab"), "the definition carries anim_grab");
    assert_eq!(inst.loop_type, pvz_reanim::ReanimLoopType::PlayOnceAndHold);
    assert_eq!(inst.anim_rate, 24.0);

    let art: Vec<String> = store
        .reanim_instance_by_key(&key)
        .expect("the grab instance")
        .definition
        .tracks
        .iter()
        .flat_map(|t| t.transforms.iter().filter_map(|tr| tr.image.clone()))
        .collect();
    let list = render::build_frame(&mut session, &mut store, canvas());
    let drawn: Vec<String> = list
        .batches
        .iter()
        .filter_map(|batch| list.batch_sprite(batch).map(|sprite| sprite.id.clone()))
        .collect();
    assert!(
        art.iter().any(|id| drawn.contains(id)),
        "the grab animation draws its own art, got {drawn:?}"
    );

    // when the kelp dies the attached instance is pruned
    let board = session.board.as_mut().expect("the board is up");
    for (_, plant) in board.plants.iter_mut() {
        plant.dead = true;
    }
    store.advance_entity_reanims(board);
    assert!(store.reanim_instance_by_key(&key).is_none());
}
