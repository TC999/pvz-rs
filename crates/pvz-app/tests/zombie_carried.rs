//! The two carried-object zombies: the flag zombie's flag reanimation and
//! the pole vaulter's pole (Zombie.cpp:581-597, DropPole 3478-3486).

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

fn canvas() -> Canvas {
    Canvas::new(800, 600)
}

fn zombie(zombie_type: ZombieType) -> pvz_core::zombie::Zombie {
    let mut z = pvz_core::zombie::Zombie {
        zombie_type,
        zombie_phase: ZombiePhase::PhaseZombieNormal,
        zombie_height: pvz_core::enums::ZombieHeight::HeightZombieNormal,
        pos_x: 300.0,
        pos_y: 280.0,
        vel_x: 0.5,
        vel_z: 0.0,
        row: 2,
        altitude: 0.0,
        scale_zombie: 1.0,
        dead: false,
        has_head: true,
        has_arm: true,
        has_object: true,
        in_pool: false,
        on_high_ground: false,
        is_eating: false,
        mind_controlled: false,
        body_health: 500,
        body_max_health: 500,
        helm_type: pvz_core::enums::HelmType::HelmtypeNone,
        helm_health: 0,
        helm_max_health: 0,
        shield_type: pvz_core::enums::ShieldType::ShieldtypeNone,
        shield_health: 0,
        shield_max_health: 0,
        flying_health: 0,
        flying_max_health: 0,
        just_got_shot_counter: 0,
        shield_just_got_shot_counter: 0,
        shield_recoil_counter: 0,
        chilled_counter: 0,
        buttered_counter: 0,
        ice_trap_counter: 0,
        blowing_away: false,
        target_col: -1,
        related_zombie_id: 0,
        width: 40,
        height: 40,
        render_order: 0,
        zombie_rect: pvz_core::rect::Rect::new(36, 0, 42, 115),
        zombie_attack_rect: pvz_core::rect::Rect::new(50, 0, 20, 115),
        from_wave: 1,
        zombie_age: 0,
        dropped_loot: false,
        anim_ticks_per_frame: 12,
        anim_counter: 0,
        frame: 0,
        zombie_fade: -1,
        phase_counter: 0,
        flat_tires: false,
        zamboni_wheelie2: false,
        groan_counter: 0,
        variant: false,
        summon_counter: 0,
        follower_zombie_id: [0; 4],
    };
    if zombie_type == ZombieType::ZombiePolevaulter {
        z.zombie_phase = ZombiePhase::PhasePolevaulterPreVault;
    }
    z
}

fn board_session(pak: &Path, zombies: Vec<pvz_core::zombie::Zombie>) -> (AssetStore, AppSession) {
    let store = AssetStore::open(Some(pak));
    let mut session = AppSession::new(None, false, false);
    session.scene = Scene::Playing;
    session.pre_new_game();
    session.scene = Scene::Playing;
    let board = session.board.as_mut().expect("the board is up");
    board.base.background = pvz_core::enums::BackgroundType::Background1Day;
    board.base.level = 1;
    for z in zombies {
        let _ = board.zombies.alloc(z);
    }
    (store, session)
}

fn drawn_ids(list: &pvz_render::RenderList) -> Vec<String> {
    list.batches
        .iter()
        .filter_map(|batch| list.batch_sprite(batch).map(|s| s.id.clone()))
        .collect()
}

#[test]
fn the_flag_zombie_carries_its_flag() {
    let Some(pak) = pak() else {
        return;
    };
    let (mut store, mut session) = board_session(&pak, vec![zombie(ZombieType::ZombieFlag)]);
    // the first frame loads the flag definition; the second draws it
    let _ = render::build_frame(&mut session, &mut store, canvas());
    let list = render::build_frame(&mut session, &mut store, canvas());
    let ids = drawn_ids(&list);
    assert!(
        ids.iter().any(|id| id.contains("ZOMBIE_FLAG")),
        "the flag reanimation paints its flag/pole art, got {ids:?}"
    );
}

#[test]
fn the_flag_draws_between_the_hand_and_the_body_tracks_that_follow_it() {
    // ref: Reanimation::DrawRenderGroup (Reanimator.cpp:937-949) -- the flag
    // is attached to the body's Zombie_flaghand track, so it paints when that
    // track comes up in definition order: after the hand and before the neck /
    // head tracks that follow. Drawing it after the whole body put the flag
    // on top of the zombie.
    let Some(pak) = pak() else {
        return;
    };
    let (mut store, mut session) = board_session(&pak, vec![zombie(ZombieType::ZombieFlag)]);
    let _ = render::build_frame(&mut session, &mut store, canvas());
    let list = render::build_frame(&mut session, &mut store, canvas());
    let ids = drawn_ids(&list);
    let flag_at = ids
        .iter()
        .position(|id| id.contains("ZOMBIE_FLAGPOLE") || id.contains("ZOMBIE_FLAG1"))
        .unwrap_or_else(|| panic!("the flag art is missing, got {ids:?}"));
    let head_at = ids
        .iter()
        .position(|id| id.contains("ZOMBIE_HEAD"))
        .unwrap_or_else(|| panic!("the body head is missing, got {ids:?}"));
    assert!(
        flag_at < head_at,
        "the flag must sit under the body tracks after the hand: flag {flag_at}, head {head_at}, got {ids:?}"
    );
}

#[test]
fn the_pole_vaulter_holds_its_pole_until_the_vault() {
    let Some(pak) = pak() else {
        return;
    };
    let (mut store, mut session) = board_session(&pak, vec![zombie(ZombieType::ZombiePolevaulter)]);
    let _ = render::build_frame(&mut session, &mut store, canvas());
    let list = render::build_frame(&mut session, &mut store, canvas());
    let ids = drawn_ids(&list);
    assert!(
        ids.iter().any(|id| id.contains("POLEVAULTER_POLE")),
        "the running pole vaulter shows its pole, got {ids:?}"
    );

    // mid-vault the pole is gone (ref: DropPole 3478-3486)
    {
        let board = session.board.as_mut().expect("the board is up");
        let slot = board.zombies.get_at_mut(0).expect("the zombie is there");
        slot.zombie_phase = ZombiePhase::PhasePolevaulterInVault;
        slot.has_object = false;
    }
    let list = render::build_frame(&mut session, &mut store, canvas());
    let ids = drawn_ids(&list);
    assert!(
        !ids.iter().any(|id| id.contains("POLEVAULTER_POLE")),
        "the pole is dropped once the vault starts, got {ids:?}"
    );
}

#[test]
fn the_newspaper_zombie_draws_its_paper_until_it_is_torn() {
    let Some(pak) = pak() else {
        return;
    };
    let mut z = zombie(ZombieType::ZombieNewspaper);
    z.zombie_phase = ZombiePhase::PhaseNewspaperReading;
    z.shield_type = pvz_core::enums::ShieldType::ShieldtypeNewspaper;
    z.shield_health = 150;
    z.shield_max_health = 150;
    let (mut store, mut session) = board_session(&pak, vec![z]);

    // the first frame loads the reanimation; the second paints it
    let _ = render::build_frame(&mut session, &mut store, canvas());
    let list = render::build_frame(&mut session, &mut store, canvas());
    let ids = drawn_ids(&list);
    assert!(
        ids.iter().any(|id| id.contains("PAPER_PAPER")),
        "the held newspaper draws in the shield group, got {ids:?}"
    );
    assert!(
        ids.iter().any(|id| id.contains("PAPER_HANDS")),
        "the hands holding it draw in the over-shield group, got {ids:?}"
    );

    // ref: DropShield (7557-7565) -- tearing the paper clears the shield
    {
        let board = session.board.as_mut().expect("the board is up");
        let slot = board.zombies.get_at_mut(0).expect("the zombie is there");
        slot.shield_type = pvz_core::enums::ShieldType::ShieldtypeNone;
        slot.zombie_phase = ZombiePhase::PhaseNewspaperMaddening;
    }
    let list = render::build_frame(&mut session, &mut store, canvas());
    let ids = drawn_ids(&list);
    assert!(
        !ids.iter().any(|id| id.contains("PAPER_PAPER")),
        "the torn paper disappears, got {ids:?}"
    );
}
