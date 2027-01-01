//! The zombie fall foley rides the death animation's timed event.
//!
//! // ref: Zombie::UpdateDeath (Zombie.cpp:9094-9202) -- ShouldTriggerTimedEvent
//! at aFallTime plays FOLEY_ZOMBIE_FALLING (plus FOLEY_THUMP for a
//! gargantuar). The port reads the same timed event from the per-entity
//! reanimation instance (assets.rs drive_zombie_death_fall_sounds).

use std::path::Path;

use pvz_app::assets::AssetStore;
use pvz_app::render;
use pvz_app::scene::{AppSession, Scene};
use pvz_core::enums::{BackgroundType, ZombiePhase, ZombieType};
use pvz_render::Canvas;

fn pak() -> Option<std::path::PathBuf> {
    ["main.pak", "../../main.pak", "../../../main.pak"]
        .iter()
        .map(Path::new)
        .find(|p| p.is_file())
        .map(|p| p.to_path_buf())
}

fn dying_zombie_sounds(zombie_type: ZombieType) -> Vec<&'static str> {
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
        let mut zombie = pvz_core::gameplay::initialize_zombie(board, zombie_type, 2, 0, false);
        zombie.zombie_phase = ZombiePhase::PhaseZombieDying;
        board.zombies.alloc(zombie).expect("zombie slot");
    }
    let _ = render::build_frame(&mut session, &mut store, Canvas::new(800, 600));
    let mut sounds: Vec<&'static str> = Vec::new();
    for _ in 0..400 {
        store.update_reanim_instances(false);
        let _ = render::build_frame(&mut session, &mut store, Canvas::new(800, 600));
        if let Some(board) = session.board.as_mut() {
            sounds.extend(store.advance_entity_reanims(board));
        }
        if sounds.contains(&"FOLEY_ZOMBIE_FALLING") {
            break;
        }
    }
    sounds
}

#[test]
fn a_dying_zombie_plays_the_fall_foley_on_the_death_keyframe() {
    if pak().is_none() {
        return;
    }
    let sounds = dying_zombie_sounds(ZombieType::ZombieNormal);
    assert!(
        sounds.contains(&"FOLEY_ZOMBIE_FALLING"),
        "a dying body should hit the ground, got {sounds:?}"
    );
    assert!(!sounds.contains(&"FOLEY_THUMP"), "a plain zombie has no thump");
}

#[test]
fn a_dying_gargantuar_plays_the_fall_foley_and_the_thump() {
    if pak().is_none() {
        return;
    }
    let sounds = dying_zombie_sounds(ZombieType::ZombieGargantuar);
    assert!(
        sounds.contains(&"FOLEY_ZOMBIE_FALLING"),
        "a dying gargantuar hits the ground, got {sounds:?}"
    );
    assert!(
        sounds.contains(&"FOLEY_THUMP"),
        "the gargantuar adds the thump, got {sounds:?}"
    );
}