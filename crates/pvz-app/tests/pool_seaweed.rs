//! Pool-grave seaweed particles ride their zombie body track, not (0, 0).
//!
//! Repro: the three PARTICLE_ZOMBIE_SEAWEED systems of a pool rise were queued
//! at (0, 0, 0) with no track attachment, so the seaweed clump drew near the
//! top-left of the board (over the seed bank's sun counter).

use std::path::{Path, PathBuf};

use pvz_app::assets::AssetStore;
use pvz_app::scene::{AppSession, Scene};
use pvz_core::enums::{ParticleEffect, ZombieType};

fn pak() -> Option<PathBuf> {
    ["main.pak", "../../main.pak", "../../../main.pak"]
        .iter()
        .map(Path::new)
        .find(|p| p.is_file())
        .map(|p| p.to_path_buf())
}

fn pool_board_session(level: i32, pak: &Path) -> (AppSession, AssetStore) {
    let store = AssetStore::open(Some(pak));
    let mut session = AppSession::new(None, false, false);
    session.level = level;
    session.scene = Scene::Playing;
    session.pre_new_game();
    session.scene = Scene::Playing;
    if let Some(board) = session.board.as_mut() {
        board.offset_x = 0;
    }
    (session, store)
}

fn first_pool_square(board: &pvz_core::board::Board) -> (i32, i32) {
    for row in 0..6 {
        for col in 0..9 {
            if board.is_pool_square(col, row) {
                return (col, row);
            }
        }
    }
    panic!("the level has a pool square");
}

#[test]
fn a_pool_grave_seaweed_particle_rides_the_body_track() {
    let Some(pak) = pak() else {
        return;
    };
    let (mut session, mut store) = pool_board_session(22, &pak);
    let source = pvz_asset::ResourceSource {
        pak: store.pak(),
        dir: None,
    };
    assert!(
        session.load_particle_definitions(&source) > 0,
        "the pak carries the particle definitions"
    );
    let (_, row) = {
        let board = session.board.as_ref().expect("board");
        first_pool_square(board)
    };
    let pos_x = 400.0f32;
    let pos_y = session
        .board
        .as_ref()
        .expect("board")
        .pos_y_based_on_row(pos_x, row);
    let mut zombie = pvz_core::zombie::Zombie::default();
    zombie.pos_x = pos_x;
    zombie.pos_y = pos_y;
    zombie.row = row;
    zombie.in_pool = true;
    zombie.altitude = -40.0;
    zombie.from_wave = 0;
    let zombie_index = session
        .board
        .as_mut()
        .expect("board")
        .zombies
        .alloc(zombie)
        .expect("zombie")
        .index();

    // ref: RiseFromGrave 8224 + AttachParticleToTrack -- the head seaweed
    // rides anim_head1 with a (30, 20) offset
    let track = "anim_head1";
    let offset_x = 30.0;
    let offset_y = 20.0;
    session
        .board
        .as_mut()
        .expect("board")
        .add_track_particle(
            ParticleEffect::ParticleZombieSeaweed,
            zombie_index,
            track,
            offset_x,
            offset_y,
        );
    assert_eq!(session.drain_particle_requests(), 1);
    assert_eq!(session.particle_tracks.len(), 1, "the track attachment is recorded");
    let system_id = session.particle_tracks[0].system_id;
    session.sync_particle_tracks(&mut store);
    let center = session
        .particles
        .systems()
        .iter()
        .find(|system| system.id == system_id)
        .and_then(|system| system.emitters.first())
        .map(|emitter| emitter.system_center)
        .expect("the particle system has an emitter");
    assert!(
        center != [0.0, 0.0],
        "the seaweed must not stay at the board origin (got {center:?})"
    );

    // the same attachment overlay product the C++ Attachment uses
    let path = pvz_core::reanim_defs::reanim_file(pvz_core::reanim_defs::zombie_reanim(
        ZombieType::ZombieNormal,
    ))
    .expect("zombie reanim path");
    let key = format!("{}#zombie:{}", path, zombie_index);
    let reanim = store
        .reanim_instance_by_key(&key)
        .expect("the sync seeded the zombie reanim instance");
    let track_index = reanim.find_track_index(track).expect("anim_head1 exists");
    let base = reanim
        .get_track_base_pose_matrix(track_index)
        .apply(offset_x, offset_y);
    let world = reanim.attachment_overlay_matrix(track_index).apply(base.0, base.1);
    assert!(
        (center[0] - world.0).abs() < 1e-3 && (center[1] - world.1).abs() < 1e-3,
        "seaweed center {center:?} != track point ({}, {})",
        world.0,
        world.1
    );
    // the track point is near the zombie's head, not the screen origin
    assert!(
        world.0 > pos_x - 20.0 && world.1 > 80.0,
        "the head track lands on the zombie (got {world:?})"
    );

    // ref: Zombie::DieNoLoot (Zombie.cpp:7419-7426) + Reanimation::ReanimationDie
    // (Reanimator.cpp:1098-1111) -- the body reanimation (and its track
    // attachments) is removed when the zombie dies; the seaweed must vanish
    // with the model instead of lingering on the lawn
    session
        .board
        .as_mut()
        .expect("board")
        .zombies
        .get_at_mut(zombie_index)
        .expect("zombie")
        .dead = true;
    session.sync_particle_tracks(&mut store);
    assert!(
        !session.particles.has_system(system_id),
        "the seaweed particle dies with its zombie"
    );
    assert!(
        session.particle_tracks.is_empty(),
        "no track attachment survives its zombie"
    );
}

#[test]
fn a_scaled_seaweed_request_scales_the_spawned_system() {
    let Some(pak) = pak() else {
        return;
    };
    let (mut session, store) = pool_board_session(22, &pak);
    let source = pvz_asset::ResourceSource {
        pak: store.pak(),
        dir: None,
    };
    assert!(
        session.load_particle_definitions(&source) > 0,
        "the pak carries the particle definitions"
    );
    let zombie_index = session
        .board
        .as_mut()
        .expect("board")
        .zombies
        .alloc(pvz_core::zombie::Zombie::default())
        .expect("zombie")
        .index();
    session
        .board
        .as_mut()
        .expect("board")
        .add_track_particle_scaled(
            ParticleEffect::ParticleZombieSeaweed,
            zombie_index,
            "anim_head1",
            30.0,
            20.0,
            0.5,
        );
    assert_eq!(session.drain_particle_requests(), 1);
    let system_id = session.particle_tracks[0].system_id;
    let system = session
        .particles
        .systems()
        .iter()
        .find(|system| system.id == system_id)
        .expect("the seaweed system spawned");
    assert!(
        system
            .emitters
            .iter()
            .all(|emitter| emitter.scale_override == 0.5),
        "OverrideParticleScale (Zombie.cpp:8212) must shrink the seaweed"
    );
}
