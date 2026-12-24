//! 2-8 (level 18) is the first adventure level with a dancing zombie.
//!
//! The port had not translated `Zombie::UpdateZombieDancer`: the dancer stayed
//! in PHASE_DANCER_DANCING_IN forever and moonwalked off the right edge of the
//! board, so `AreEnemyZombiesOnScreen` never went false and the level's reward
//! card (the Doom-shroom seed packet) never dropped -- the player cleared every
//! wave and the level simply stopped. These tests pin the dance cycle: the
//! moonwalk-in ends, the backup dancers are summoned, and clearing the board
//! finally drops CoinFinalSeedPacket.

use std::path::PathBuf;

use pvz_app::profile_store::ProfileStore;
use pvz_app::scene::{
    apply_exit, route_starting_game, tick, AppSession, Scene, SceneEvent, SceneExit,
};
use pvz_core::enums::{CoinType, ZombiePhase, ZombieType};
use pvz_ui::seed_chooser::{ChooserContext, ChosenSeedState};

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("pvz-rs-{tag}"));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

/// Boot a fresh profile sitting on 2-8 and play through the chooser into the
/// level.
fn into_level_18_playing(tag: &str) -> (AppSession, PathBuf) {
    let dir = temp_dir(tag);
    {
        let mut store = ProfileStore::new(&dir);
        store.load().unwrap();
        let mut penny = store.add_profile("Penny").unwrap();
        penny.level = 18;
        store.save_details(&penny).unwrap();
    }
    let mut session = AppSession::new(None, false, false).boot_with_store(ProfileStore::new(&dir));
    session.scene = Scene::Selector;
    let mut events = Vec::new();
    route_starting_game(&mut session, &mut events);
    let mut guard = 0;
    while session.scene != Scene::SeedChoosing && guard < 4000 {
        tick(&mut session, 1.0, &mut events);
        guard += 1;
    }
    assert_eq!(
        session.scene,
        Scene::SeedChoosing,
        "the seed chooser opens at 2-8"
    );
    let num_packets = session.board.as_ref().unwrap().seed_bank.num_packets;
    for _ in 0..num_packets {
        let pos = {
            let chooser = session.chooser.as_ref().expect("the chooser exists");
            chooser
                .chosen_seeds
                .iter()
                .filter(|c| c.seed_state == ChosenSeedState::SeedInChooser)
                .find(|c| ChooserContext::has_seed_type(&session, c.seed_type))
                .map(|c| (c.x + 25, c.y + 35))
        };
        let Some((x, y)) = pos else { break };
        session.chooser_mouse_move(x, y);
        let _ = session.chooser_mouse_down(x, y);
        for _ in 0..30 {
            session.tick_chooser();
        }
    }
    let (sx, sy) = {
        let chooser = session.chooser.as_ref().unwrap();
        (chooser.start_button.x + 10, chooser.start_button.y + 10)
    };
    assert!(session.chooser_mouse_up(sx, sy), "the bank committed");
    apply_exit(&mut session, SceneExit::SeedsChosen, &mut events);
    let mut guard = 0;
    while session.scene != Scene::Playing && guard < 4000 {
        tick(&mut session, 1.0, &mut events);
        if events.contains(&SceneEvent::StartPlaying) {
            apply_exit(&mut session, SceneExit::IntroFinished, &mut events);
        }
        guard += 1;
    }
    assert_eq!(session.scene, Scene::Playing, "the level starts");
    (session, dir)
}

#[test]
fn level_18_dancer_dances_summons_backups_and_award_appears() {
    let (mut session, dir) = into_level_18_playing("dancer-award");
    let mut seen_phases: Vec<ZombiePhase> = Vec::new();
    let mut first_counter = None;
    let mut first_x = None;
    let mut snap_x = None;
    let mut snap_tick = None;
    let mut first_backup_tick = None;
    let mut max_backups = 0usize;
    let mut kill_all = false;
    let mut spawned = false;
    let mut ticks = 0;
    while ticks < 40000 && session.scene == Scene::Playing && !spawned {
        tick(&mut session, 1.0, &mut Vec::new());
        ticks += 1;
        let Some(board) = session.board.as_mut() else {
            break;
        };
        for (_, z) in board
            .zombies
            .iter()
            .filter(|(_, z)| z.zombie_type == ZombieType::ZombieDancer)
        {
            if first_counter.is_none() && z.zombie_phase == ZombiePhase::PhaseDancerDancingIn {
                first_counter = Some(z.phase_counter);
                first_x = Some(z.pos_x);
            }
            if z.zombie_phase == ZombiePhase::PhaseDancerSnappingFingers && snap_tick.is_none() {
                snap_tick = Some(ticks);
                snap_x = Some(z.pos_x);
            }
            if seen_phases.last() != Some(&z.zombie_phase) {
                seen_phases.push(z.zombie_phase);
            }
        }
        let backups = board
            .zombies
            .iter()
            .filter(|(_, z)| {
                z.zombie_type == ZombieType::ZombieBackupDancer && !z.dead && !z.is_dead_or_dying()
            })
            .count();
        max_backups = max_backups.max(backups);
        if backups >= 1 && first_backup_tick.is_none() {
            first_backup_tick = Some(ticks);
        }
        // once the band is on the lawn and the dance cycle has resumed, wipe
        // everything the way a strong defence would; before that the dancer
        // and its backups must survive so the hold can finish
        if !kill_all && backups >= 1 && seen_phases.contains(&ZombiePhase::PhaseDancerDancingLeft) {
            kill_all = true;
        }
        let count = board.zombies.max_used_count();
        for index in 0..count {
            let Some(z) = board.zombies.get_at(index) else {
                continue;
            };
            if z.dead || z.is_dead_or_dying() {
                continue;
            }
            if !kill_all
                && matches!(
                    z.zombie_type,
                    ZombieType::ZombieDancer | ZombieType::ZombieBackupDancer
                )
            {
                continue;
            }
            board.on_zombie_died(index as usize, 0);
        }
        if kill_all && board.base.level_award_spawned {
            spawned = true;
        }
    }
    let first_counter = first_counter.expect("a dancing zombie spawned at 2-8");
    assert!(
        (298..=311).contains(&first_counter),
        "the moonwalk-in starts at 300 + Rand(12) ticks, got {first_counter}"
    );
    // ref: Zombie.cpp:4127-4147 -- the anim_moonwalk `_ground` track moves
    // backwards, and `mPosX += aSpeed` walks the dancer INTO the lawn. Before
    // the fix the port added a positive speed and moonwalked off the right edge.
    let first_x = first_x.expect("the dancer appeared");
    let snap_x = snap_x.expect("the dancer reached the finger snap");
    assert!(
        snap_x < first_x,
        "the moonwalk-in walks the dancer into the lawn: first_x={first_x}, snap_x={snap_x}"
    );
    assert!(
        snap_x < 700.0,
        "the dancer summons from inside the lawn (mPosX < 700), got {snap_x}"
    );
    // ref: UpdateZombieDancer (2983-2996) -- anim_point is 9 frames at 24 fps,
    // so the snap's first loop ends ~38 ticks after it starts (the port used the
    // full 164-frame timeline and waited 684 ticks).
    let snap_tick = snap_tick.expect("the snap started");
    let first_backup_tick = first_backup_tick.expect("the backups arrived");
    assert!(
        first_backup_tick - snap_tick <= 60,
        "the backups arrive one anim_point loop after the snap: snap@{snap_tick} backups@{first_backup_tick}"
    );
    assert!(
        seen_phases.contains(&ZombiePhase::PhaseDancerSnappingFingers),
        "the moonwalk-in ends in the finger snap: {seen_phases:?}"
    );
    assert!(
        seen_phases.contains(&ZombiePhase::PhaseDancerSnappingFingersHold),
        "the snap holds while the backups rise: {seen_phases:?}"
    );
    assert!(
        seen_phases.contains(&ZombiePhase::PhaseDancerDancingLeft),
        "the dance cycle resumes after the hold: {seen_phases:?}"
    );
    assert!(
        max_backups >= 3,
        "the dancer summoned backup dancers, saw {max_backups}"
    );
    assert!(
        spawned,
        "the reward card dropped after the board was cleared (ticks={ticks})"
    );
    let coin = session
        .board
        .as_ref()
        .unwrap()
        .coins
        .iter()
        .find(|(_, c)| c.coin_type == CoinType::CoinFinalSeedPacket)
        .map(|(_, c)| c.coin_type);
    assert_eq!(
        coin,
        Some(CoinType::CoinFinalSeedPacket),
        "2-8's reward is the Doom-shroom seed packet"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn level_18_reward_is_the_final_seed_packet() {
    let (mut session, dir) = into_level_18_playing("award-18");
    let mut spawned = false;
    let mut ticks = 0;
    while ticks < 40000 && session.scene == Scene::Playing && !spawned {
        tick(&mut session, 1.0, &mut Vec::new());
        ticks += 1;
        let Some(board) = session.board.as_mut() else {
            break;
        };
        let count = board.zombies.max_used_count();
        for index in 0..count {
            let alive = board
                .zombies
                .get_at(index)
                .map(|z| !z.dead && !z.is_dead_or_dying())
                .unwrap_or(false);
            if alive {
                board.on_zombie_died(index as usize, 0);
            }
        }
        if board.base.level_award_spawned {
            spawned = true;
        }
    }
    assert!(spawned, "the level's award fired (ticks={ticks})");
    let coins: Vec<CoinType> = session
        .board
        .as_ref()
        .unwrap()
        .coins
        .iter()
        .map(|(_, c)| c.coin_type)
        .collect();
    assert!(
        coins.contains(&CoinType::CoinFinalSeedPacket),
        "the award is a seed packet, got {coins:?}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn level_18_dancer_resummons_backups_quickly() {
    let (mut session, dir) = into_level_18_playing("dancer-resummon");
    let mut backups = 0usize;
    let mut ticks = 0;
    // run until the first band is on the lawn and the dance cycle is back
    while ticks < 20000 {
        tick(&mut session, 1.0, &mut Vec::new());
        ticks += 1;
        let Some(board) = session.board.as_mut() else {
            break;
        };
        kill_non_dancers(board);
        backups = living_backups(board);
        let dancing_left = board.zombies.iter().any(|(_, z)| {
            z.zombie_type == ZombieType::ZombieDancer
                && z.zombie_phase == ZombiePhase::PhaseDancerDancingLeft
        });
        if backups >= 3 && dancing_left {
            break;
        }
    }
    assert!(backups >= 3, "the first band arrived (ticks={ticks})");
    // kill the whole band and free its slots, the way ProcessDeleteQueue does
    // once the corpses have faded; the leader still points at the stale ids,
    // so NeedsMoreBackupDancers turns true
    let freed = {
        let board = session.board.as_mut().unwrap();
        let ids: Vec<u32> = board
            .zombies
            .iter()
            .filter(|(_, z)| z.zombie_type == ZombieType::ZombieBackupDancer)
            .map(|(id, _)| id.0)
            .collect();
        for id in &ids {
            board.zombies.free(pvz_core::data_array::DataArrayId(*id));
        }
        ids.len()
    };
    assert!(freed >= 3, "freed the band's slots, got {freed}");
    let rearm_tick = ticks;
    let mut resummon_tick = None;
    while ticks < rearm_tick + 2000 && resummon_tick.is_none() {
        tick(&mut session, 1.0, &mut Vec::new());
        ticks += 1;
        let Some(board) = session.board.as_mut() else {
            break;
        };
        kill_non_dancers(board);
        if living_backups(board) >= 1 {
            resummon_tick = Some(ticks);
        }
    }
    let resummon_tick = resummon_tick.expect("the dancer summoned another band");
    let delay = resummon_tick - rearm_tick;
    // ref: UpdateZombieDancer -- summon_counter = 100, then wait for
    // GetDancerFrame()==12 (460-tick cycle), then one anim_point loop (38
    // ticks): the longest wait is ~600 ticks (the 684-tick anim_point bug
    // pushed it past 1200).
    assert!(
        delay <= 700,
        "the second band arrives promptly, waited {delay} ticks"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

fn living_backups(board: &pvz_core::board::Board) -> usize {
    board
        .zombies
        .iter()
        .filter(|(_, z)| {
            z.zombie_type == ZombieType::ZombieBackupDancer && !z.dead && !z.is_dead_or_dying()
        })
        .count()
}

/// Kill everything except the dancer pair (the test's stand-in defence).
fn kill_non_dancers(board: &mut pvz_core::board::Board) {
    let count = board.zombies.max_used_count();
    for index in 0..count {
        let Some(z) = board.zombies.get_at(index) else {
            continue;
        };
        if z.dead || z.is_dead_or_dying() {
            continue;
        }
        if matches!(
            z.zombie_type,
            ZombieType::ZombieDancer | ZombieType::ZombieBackupDancer
        ) {
            continue;
        }
        board.on_zombie_died(index as usize, 0);
    }
}
