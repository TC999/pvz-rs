//! Balloon zombie drawing: the balloon shows while flying, the pop plays the
//! balloon burst, and the landed zombie stays a balloon zombie instead of
//! turning into an ordinary one. // ref: Zombie.cpp:619-634, 1642-1649

use std::path::Path;

use pvz_app::assets::AssetStore;
use pvz_app::render;
use pvz_app::scene::{AppSession, Scene};
use pvz_core::enums::{ZombiePhase, ZombieType};
use pvz_render::Canvas;

fn pak() -> Option<std::path::PathBuf> {
    ["main.pak", "../../main.pak", "../../../main.pak"]
        .iter()
        .map(Path::new)
        .find(|p| p.is_file())
        .map(|p| p.to_path_buf())
}

fn zombie(phase: ZombiePhase) -> pvz_core::zombie::Zombie {
    pvz_core::zombie::Zombie {
        zombie_type: ZombieType::ZombieBalloon,
        zombie_phase: phase,
        pos_x: 300.0,
        pos_y: 280.0,
        row: 2,
        altitude: if phase == ZombiePhase::PhaseBalloonFlying {
            25.0
        } else {
            0.0
        },
        flying_health: 20,
        flying_max_health: 20,
        ..Default::default()
    }
}

fn board_session(pak: &Path, zombie: pvz_core::zombie::Zombie) -> (AssetStore, AppSession) {
    let store = AssetStore::open(Some(pak));
    let mut session = AppSession::new(None, false, false);
    session.scene = Scene::Playing;
    session.pre_new_game();
    session.scene = Scene::Playing;
    let board = session.board.as_mut().expect("the board is up");
    board.base.background = pvz_core::enums::BackgroundType::Background1Day;
    board.base.level = 1;
    let _ = board.zombies.alloc(zombie);
    (store, session)
}

fn frame_ids(store: &mut AssetStore, session: &mut AppSession) -> Vec<String> {
    // the first frame loads the balloon definition; the second draws it
    let _ = render::build_frame(session, store, Canvas::new(800, 600));
    let list = render::build_frame(session, store, Canvas::new(800, 600));
    list.batches
        .iter()
        .filter_map(|batch| list.batch_sprite(batch).map(|s| s.id.clone()))
        .collect()
}

fn has(ids: &[String], needle: &str) -> bool {
    ids.iter().any(|id| id.contains(needle))
}

#[test]
fn a_flying_balloon_zombie_draws_its_balloon_and_propeller() {
    // ref: ZombieInitialize 619-639 -- the flying pose is the anim_idle layer,
    // the only layer that carries the balloon tracks (frames 0..=30), plus the
    // separate `propeller` attachment on the `hat` track
    let Some(pak) = pak() else {
        return;
    };
    let (mut store, mut session) =
        board_session(&pak, zombie(ZombiePhase::PhaseBalloonFlying));
    let ids = frame_ids(&mut store, &mut session);
    for part in [
        "BALLOON_TOP",
        "BALLOON_BOTTOM",
        "BALLOON_STRING",
        "BALLOON_HAT",
        "BALLOON_PROPELLER",
        "BALLOON_HEAD",
    ] {
        assert!(
            has(&ids, part),
            "the flying balloon zombie is missing {part}, got {ids:?}"
        );
    }
}

#[test]
fn a_popping_balloon_zombie_draws_the_balloon_burst() {
    // ref: LandFlyer 1648 -- anim_pop's first frame is the burst sprite; the
    // balloon itself is already blank there
    let Some(pak) = pak() else {
        return;
    };
    let (mut store, mut session) =
        board_session(&pak, zombie(ZombiePhase::PhaseBalloonPopping));
    let ids = frame_ids(&mut store, &mut session);
    assert!(
        has(&ids, "BALLOON_POP"),
        "the popping balloon zombie is missing the burst art, got {ids:?}"
    );
    assert!(
        !has(&ids, "BALLOON_TOP"),
        "the balloon should already be gone while popping, got {ids:?}"
    );
}

#[test]
fn a_landed_balloon_zombie_stays_a_balloon_zombie() {
    // ref: UpdateZombieFlyer 1672-1680 + Zombie_balloon.reanim anim_walk --
    // after the pop the balloon tracks are blank, but the body is still the
    // balloon zombie's: its head, not the ordinary zombie's
    let Some(pak) = pak() else {
        return;
    };
    let (mut store, mut session) =
        board_session(&pak, zombie(ZombiePhase::PhaseBalloonWalking));
    let ids = frame_ids(&mut store, &mut session);
    assert!(
        has(&ids, "BALLOON_HEAD"),
        "the landed balloon zombie lost its own body, got {ids:?}"
    );
    assert!(
        !has(&ids, "BALLOON_TOP") && !has(&ids, "BALLOON_BOTTOM") && !has(&ids, "BALLOON_STRING"),
        "the landed balloon zombie still draws a balloon, got {ids:?}"
    );
    assert!(
        !has(&ids, "REANIM_ZOMBIE_HEAD"),
        "the landed balloon zombie turned into an ordinary zombie, got {ids:?}"
    );
}
