//! The charred-corpse animation a burn leaves behind (Zombie::ApplyBurn).
//!
//! The port used to collapse the burn into the ordinary death pipeline, so
//! the renderer played the head-leaving `anim_death` instead of the original
//! black charred body that crumbles once and disappears. These tests drive
//! the live shell path: the board queues the corpse, the draw path spawns a
//! one-shot `REANIM_PLAY_ONCE` instance, and the entry retires when it ends.

use std::path::Path;

use pvz_app::assets::AssetStore;
use pvz_app::render;
use pvz_app::scene::{AppSession, Scene};
use pvz_core::enums::{ZombiePhase, ZombieType};
use pvz_core::zombie::Zombie;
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

fn zombie() -> Zombie {
    Zombie {
        pos_x: 500.0,
        pos_y: 300.0,
        row: 2,
        render_order: 12345,
        body_health: 270,
        body_max_health: 270,
        ..Zombie::default()
    }
}

#[test]
fn the_burn_draws_the_charred_animation_then_retires_it() {
    let Some(pak) = pak() else {
        return;
    };
    let (mut store, mut session) = board_session(&pak);
    let board = session.board.as_mut().expect("the board is up");
    let id = board.zombies.alloc(zombie()).expect("zombie alloc");
    let index = id.index();
    board.apply_burn_to_zombie(index as usize);
    assert_eq!(board.charred_reanims.len(), 1);
    let entry = board.charred_reanims[0].clone();
    assert!(
        board.zombies.get_at(index).map(|z| z.dead).unwrap_or(true),
        "DieWithLoot removes the zombie body at once"
    );
    let path = pvz_core::reanim_defs::reanim_file(entry.corpse.reanim_type)
        .expect("the charred reanimation file");
    let key = format!("{}#charred:{}", path, entry.id);

    // first frame: the preload registers the charred art and the draw spawns
    // the instance from the whole definition
    let _ = render::build_frame(&mut session, &mut store, canvas());
    let Some(inst) = store.reanim_instance_by_key(&key) else {
        panic!("the charred instance was not spawned");
    };
    assert_eq!(inst.loop_type, pvz_reanim::ReanimLoopType::PlayOnce);
    assert_eq!(inst.current_layer(), None, "the whole definition plays");
    assert!(!inst.dead);

    let charred_art: Vec<String> = store
        .reanim_instance_by_key(&key)
        .expect("the charred instance")
        .definition
        .tracks
        .iter()
        .flat_map(|t| t.transforms.iter().filter_map(|tr| tr.image.clone()))
        .collect();

    // frame 2 actually paints one of the charred art ids
    let list = render::build_frame(&mut session, &mut store, canvas());
    let drawn: Vec<String> = list
        .batches
        .iter()
        .filter_map(|batch| list.batch_sprite(batch).map(|sprite| sprite.id.clone()))
        .collect();
    assert!(
        charred_art.iter().any(|id| drawn.contains(id)),
        "the charred animation draws its own art, got {drawn:?}"
    );

    // the one-shot plays to its end and marks itself dead
    let mut ticks = 0;
    while store
        .reanim_instance_by_key(&key)
        .is_some_and(|inst| !inst.dead)
        && ticks < 2000
    {
        store.update_reanim_instances(false);
        ticks += 1;
    }
    assert!(
        store
            .reanim_instance_by_key(&key)
            .is_some_and(|inst| inst.dead),
        "the crumble plays once and ends"
    );
    assert!(
        ticks > 0 && ticks < 2000,
        "a finite crumble, got {ticks} ticks"
    );

    // the shell retires the finished entry, exactly like the C++ effect system
    let board = session.board.as_mut().expect("the board is up");
    store.retire_charred_reanims(board);
    assert!(board.charred_reanims.is_empty());
    assert!(store.reanim_instance_by_key(&key).is_none());
}

#[test]
fn every_charred_definition_loads_and_plays_once() {
    let Some(pak) = pak() else {
        return;
    };
    let mut store = AssetStore::open(Some(&pak));
    use pvz_core::reanim_defs::ReanimationType;
    let types = [
        ReanimationType::ReanimZombieCharred,
        ReanimationType::ReanimZombieCharredImp,
        ReanimationType::ReanimZombieCharredDigger,
        ReanimationType::ReanimZombieCharredZamboni,
        ReanimationType::ReanimZombieCharredCatapult,
        ReanimationType::ReanimZombieCharredGargantuar,
    ];
    for (i, reanim_type) in types.into_iter().enumerate() {
        let path = pvz_core::reanim_defs::reanim_file(reanim_type).expect("charred path");
        let tag = format!("probe:{i}");
        let inst = store
            .spawn_effect_reanim(path, &tag, 1.0, None, &[])
            .expect("the charred definition loads");
        assert_eq!(inst.loop_type, pvz_reanim::ReanimLoopType::PlayOnce);
        assert!(inst.frame_count > 1, "{path} has a crumble span");
        assert!(
            !inst
                .draw_commands(pvz_reanim::RENDER_GROUP_NORMAL)
                .is_empty(),
            "{path} draws"
        );
    }
}

#[test]
fn the_gargantuar_charred_corpse_blanks_its_imp_tracks() {
    let Some(pak) = pak() else {
        return;
    };
    let mut store = AssetStore::open(Some(&pak));
    let path = pvz_core::reanim_defs::reanim_file(
        pvz_core::reanim_defs::ReanimationType::ReanimZombieCharredGargantuar,
    )
    .expect("charred gargantuar path");
    let inst = store
        .spawn_effect_reanim(path, "probe:gaunt", 1.0, None, &["impblink", "imphead"])
        .expect("the definition loads");
    assert_eq!(inst.image_override("impblink"), Some("IMAGE_BLANK"));
    assert_eq!(inst.image_override("imphead"), Some("IMAGE_BLANK"));
}

#[test]
fn a_frozen_burn_body_never_gets_a_charred_corpse() {
    let Some(pak) = pak() else {
        return;
    };
    let (mut store, mut session) = board_session(&pak);
    let board = session.board.as_mut().expect("the board is up");
    let mut bungee = zombie();
    bungee.zombie_type = ZombieType::ZombieBungee;
    bungee.zombie_phase = ZombiePhase::PhaseZombieNormal;
    bungee.body_health = 500;
    bungee.body_max_health = 500;
    let id = board.zombies.alloc(bungee).expect("zombie alloc");
    board.apply_burn_to_zombie(id.index() as usize);
    assert!(
        board.charred_reanims.is_empty(),
        "the frozen burn body keeps its own animation"
    );
    let zombie = board.zombies.get_at(id.index()).expect("the slot");
    assert_eq!(zombie.zombie_phase, ZombiePhase::PhaseZombieBurned);
    assert_eq!(zombie.phase_counter, 300);
    assert!(!zombie.dead);
    // the draw path paints it through the zombie item, not a charred one
    let _ = render::build_frame(&mut session, &mut store, canvas());
    let count = store
        .reanim_instance_keys("reanim/Zombie_charred.reanim")
        .len();
    assert_eq!(count, 0, "no charred instance for a frozen burn body");
}
