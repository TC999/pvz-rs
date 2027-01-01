//! The chew foley rides the eating reanimation's hand keyframes.
//!
//! // ref: Zombie::Animate (4993-4997) -- the C++ checks ShouldTriggerTimedEvent
//! on the body reanimation's left / right hand times and calls AnimateChewSound.
//! The port drives that from the per-entity reanimation instance (assets.rs
//! drive_zombie_chew_sounds), so this test walks the real reanimation frames
//! until the timed event fires.

use std::path::Path;

use pvz_app::assets::AssetStore;
use pvz_app::render;
use pvz_app::scene::{AppSession, Scene};
use pvz_core::enums::{BackgroundType, SeedType, ZombieType};
use pvz_render::Canvas;

fn pak() -> Option<std::path::PathBuf> {
    ["main.pak", "../../main.pak", "../../../main.pak"]
        .iter()
        .map(Path::new)
        .find(|p| p.is_file())
        .map(|p| p.to_path_buf())
}

#[test]
fn an_eating_zombie_plays_the_chew_foley_on_the_hand_keyframe() {
    let Some(pak) = pak() else {
        return;
    };
    let mut store = AssetStore::open(Some(&pak));
    let mut session = AppSession::new(None, false, false);
    session.scene = Scene::Playing;
    session.pre_new_game();
    session.scene = Scene::Playing;
    let index = {
        let board = session.board.as_mut().expect("the board is up");
        board.base.background = BackgroundType::Background1Day;
        board.base.level = 1;
        let plant_index = pvz_core::gameplay::add_plant(
            board,
            2,
            2,
            SeedType::SeedSunflower,
            SeedType::SeedNone,
        )
        .expect("planted");
        let (plant_x, col, row) = {
            let plant = board.plants.get_at(plant_index as u32).expect("plant");
            (plant.x, plant.plant_col, plant.row)
        };
        let mut zombie = pvz_core::gameplay::initialize_zombie(
            board,
            ZombieType::ZombieNormal,
            row,
            0,
            false,
        );
        zombie.pos_x = plant_x as f32 - 40.0;
        zombie.pos_y = board.grid_to_pixel_y(col, row) as f32;
        zombie.is_eating = true;
        board.zombies.alloc(zombie).expect("zombie slot").index()
    };
    assert_eq!(index, 0);
    // the first frame creates the `zombie:0` instance and starts anim_eat
    let _ = render::build_frame(&mut session, &mut store, Canvas::new(800, 600));
    let mut sounds: Vec<&'static str> = Vec::new();
    for _ in 0..200 {
        store.update_reanim_instances(false);
        let _ = render::build_frame(&mut session, &mut store, Canvas::new(800, 600));
        if let Some(board) = session.board.as_mut() {
            sounds.extend(store.advance_entity_reanims(board));
        }
        if sounds.contains(&"FOLEY_CHOMP") {
            break;
        }
    }
    assert!(
        sounds.contains(&"FOLEY_CHOMP"),
        "an eating zombie should chomp on its hand keyframe, got {sounds:?}"
    );
}

#[test]
fn a_wall_nut_being_chewed_gets_the_soft_chomp() {
    let Some(pak) = pak() else {
        return;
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
        let plant_index = pvz_core::gameplay::add_plant(
            board,
            2,
            2,
            SeedType::SeedWallnut,
            SeedType::SeedNone,
        )
        .expect("planted");
        let (plant_x, col, row) = {
            let plant = board.plants.get_at(plant_index as u32).expect("plant");
            (plant.x, plant.plant_col, plant.row)
        };
        let mut zombie = pvz_core::gameplay::initialize_zombie(
            board,
            ZombieType::ZombieNormal,
            row,
            0,
            false,
        );
        zombie.pos_x = plant_x as f32 - 40.0;
        zombie.pos_y = board.grid_to_pixel_y(col, row) as f32;
        zombie.is_eating = true;
        board.zombies.alloc(zombie).expect("zombie slot");
    }
    let _ = render::build_frame(&mut session, &mut store, Canvas::new(800, 600));
    let mut sounds: Vec<&'static str> = Vec::new();
    for _ in 0..200 {
        store.update_reanim_instances(false);
        let _ = render::build_frame(&mut session, &mut store, Canvas::new(800, 600));
        if let Some(board) = session.board.as_mut() {
            sounds.extend(store.advance_entity_reanims(board));
        }
        if sounds.contains(&"FOLEY_CHOMP_SOFT") {
            break;
        }
    }
    assert!(
        sounds.contains(&"FOLEY_CHOMP_SOFT"),
        "a wall-nut takes the soft chomp, got {sounds:?}"
    );
}