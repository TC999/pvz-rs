//! The pool cleaner as the shell sees it: the store purchase picks the mower
//! type on the pool rows, and the rendered layer follows the pool state.
//!
//! ref: LawnMower.cpp:52-55 (type), 63-79 (anim_land), 110-124 (anim_water /
//! anim_land), 155-167 (anim_suck / anim_landsuck).

use std::path::{Path, PathBuf};

use pvz_app::assets::AssetStore;
use pvz_app::render;
use pvz_app::scene::{AppSession, Scene};
use pvz_core::enums::{LawnMowerState, LawnMowerType, MowerHeight, PlantRowType, StoreItem};
use pvz_core::lawn_mower::PoolCleanerAnim;
use pvz_core::save::player::PlayerInfo;
use pvz_render::Canvas;

fn pak() -> Option<PathBuf> {
    ["main.pak", "../../main.pak", "../../../main.pak"]
        .iter()
        .map(Path::new)
        .find(|p| p.is_file())
        .map(|p| p.to_path_buf())
}

fn pool_session(level: i32, pool_cleaner: bool, pak: &Path) -> AppSession {
    let mut player = PlayerInfo::new();
    if pool_cleaner {
        player.purchases[StoreItem::StoreItemPoolCleaner as usize] = 1;
    }
    let mut session = AppSession::new(Some(player), false, false);
    session.level = level;
    session.scene = Scene::Playing;
    session.pre_new_game();
    session.scene = Scene::Playing;
    if let Some(board) = session.board.as_mut() {
        board.offset_x = 0;
    }
    let _ = pak;
    session
}

fn pool_mower_slot(session: &AppSession) -> (i32, u32) {
    let board = session.board.as_ref().expect("board");
    for (id, mower) in board.lawn_mowers.iter() {
        if mower.mower_type == LawnMowerType::LawnmowerPool {
            return (mower.row, id.index());
        }
    }
    panic!("no pool cleaner on the board");
}

#[test]
fn the_pool_cleaner_purchase_controls_the_pool_row_mowers() {
    let Some(pak) = pak() else {
        return;
    };
    // 3-1 (level 21) is the day pool; the pool rows get cleaners when bought
    let session = pool_session(21, true, &pak);
    let board = session.board.as_ref().expect("board");
    let mut pool_rows = 0;
    for (_, mower) in board.lawn_mowers.iter() {
        if board.plant_row(mower.row) == PlantRowType::PlantrowPool {
            assert_eq!(mower.mower_type, LawnMowerType::LawnmowerPool);
            pool_rows += 1;
        }
    }
    assert!(pool_rows > 0, "the pool rows have mowers");

    let session = pool_session(21, false, &pak);
    let board = session.board.as_ref().expect("board");
    for (_, mower) in board.lawn_mowers.iter() {
        if board.plant_row(mower.row) == PlantRowType::PlantrowPool {
            assert_eq!(mower.mower_type, LawnMowerType::LawnmowerLawn);
        }
    }
}

#[test]
fn the_pool_cleaner_draws_and_switches_to_anim_water_when_submerged() {
    let Some(pak) = pak() else {
        return;
    };
    let mut session = pool_session(21, true, &pak);
    let mut store = AssetStore::open(Some(&pak));
    let (_row, slot) = pool_mower_slot(&session);
    {
        let board = session.board.as_mut().expect("board");
        let mower = board.lawn_mowers.get_at_mut(slot).expect("mower");
        mower.visible = true;
        mower.pos_x = 150.0;
        mower.mower_state = LawnMowerState::MowerTriggered;
        mower.mower_height = MowerHeight::MowerHeightLand;
        mower.pool_anim = PoolCleanerAnim::Land;
    }
    let list = render::build_frame(&mut session, &mut store, Canvas::new(800, 600));
    let ids: Vec<&str> = list
        .batches
        .iter()
        .filter_map(|batch| list.batch_sprite(batch).map(|s| s.id.as_str()))
        .collect();
    assert!(
        ids.iter()
            .any(|id| id.starts_with("IMAGE_REANIM_POOLCLEANER")),
        "the pool cleaner body draws (got {ids:?})"
    );
    let key = format!("reanim/PoolCleaner.reanim#mower:{slot}");
    let keys = store.reanim_instance_keys("reanim/PoolCleaner.reanim");
    assert!(keys.contains(&key), "mower instance keys {keys:?}");
    {
        let inst = store.reanim_instance_by_key(&key).expect("instance");
        assert_eq!(inst.current_layer(), Some("anim_land"));
        assert_eq!(inst.anim_rate, 35.0, "the pool cleaner rolls at 35 fps");
    }

    // submerge: UpdatePool switches the layer to anim_water (LawnMower.cpp:110-111)
    {
        let board = session.board.as_mut().expect("board");
        let mower = board.lawn_mowers.get_at_mut(slot).expect("mower");
        mower.mower_height = MowerHeight::MowerHeightInPool;
        mower.pool_anim = PoolCleanerAnim::Water;
    }
    let _list = render::build_frame(&mut session, &mut store, Canvas::new(800, 600));
    {
        let inst = store.reanim_instance_by_key(&key).expect("instance");
        assert_eq!(inst.current_layer(), Some("anim_water"));
    }

    // vacuuming: the one-shot layers (LawnMower.cpp:155-167)
    {
        let board = session.board.as_mut().expect("board");
        let mower = board.lawn_mowers.get_at_mut(slot).expect("mower");
        mower.pool_anim = PoolCleanerAnim::Suck;
    }
    let _list = render::build_frame(&mut session, &mut store, Canvas::new(800, 600));
    {
        let inst = store.reanim_instance_by_key(&key).expect("instance");
        assert_eq!(inst.current_layer(), Some("anim_suck"));
        assert_eq!(inst.loop_type, pvz_reanim::ReanimLoopType::PlayOnceAndHold);
    }
}
