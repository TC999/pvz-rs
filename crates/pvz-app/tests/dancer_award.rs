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
