//! The adventure loop driven through the scene machine.
//!
//! These are the app-level checks: the level the selector starts really has a
//! lawn, a sun meter and a wave plan, and the first zombie walks in on the
//! countdown the C++ uses.

use pvz_app::scene::{
    apply_exit, selector_adventure_clicked, tick, AppSession, Scene, SceneEvent, SceneExit,
};

fn into_playing(level: i32) -> AppSession {
    let mut s = AppSession::new(None, false, false);
    s.level = level;
    let mut events = Vec::new();
    apply_exit(&mut s, SceneExit::TitleDone, &mut events);
    assert!(selector_adventure_clicked(&mut s, &mut events));
    apply_exit(&mut s, SceneExit::AdventureSelected, &mut events);
    let mut ticks = 0;
    while s.scene != Scene::Playing && ticks < 20000 {
        tick(&mut s, 1.0, &mut events);
        ticks += 1;
        if events.contains(&SceneEvent::StartPlaying) {
            apply_exit(&mut s, SceneExit::IntroFinished, &mut events);
        }
    }
    assert_eq!(s.scene, Scene::Playing, "reached playing in {ticks} ticks");
    s
}

#[test]
fn the_started_level_has_a_wave_plan() {
    // ref: Board::InitLevel (1338) -- InitZombieWaves fills mNumWaves
    let s = into_playing(1);
    let board = s.board.as_ref().unwrap();
    assert_eq!(board.base.num_waves, 4, "level 1 has 4 waves");
    assert_eq!(board.base.current_wave, 0);
    assert_eq!(
        board.base.sun_money, 150,
        "the first level opens with 150 sun"
    );
    assert_eq!(
        board.plant_row(2),
        pvz_core::enums::PlantRowType::PlantrowNormal
    );
}

#[test]
fn the_level_starts_with_its_seed_packets() {
    // ref: 1376-1385 -- the bank is laid out even before the chooser runs.
    // Level 6 stays under the level-7 chooser gate, so the intro runs straight
    // into play.
    let s = into_playing(6);
    let board = s.board.as_ref().unwrap();
    // ref: GetSeedsAvailable (2254-2264) -- level 6 has unlocked five seeds, so
    // GetNumSeedsInBank (8562-8622) caps the bank at five packets
    assert_eq!(board.seed_bank.num_packets, 5);
    assert_eq!(board.seed_packets[0].x, 85);
    assert_eq!(board.seed_packets[0].y, 8);
    assert_eq!(board.seed_packets[1].x, 85 + 59);
}

#[test]
fn the_first_zombie_arrives_on_the_countdown() {
    // ref: ZOMBIE_COUNTDOWN_FIRST_WAVE (1800) -- the wave timer runs at 100 Hz
    let mut s = into_playing(1);
    assert_eq!(s.board.as_ref().unwrap().zombies.size(), 0);
    let mut ticks = 0;
    while s.board.as_ref().unwrap().zombies.size() == 0 && ticks < 4000 {
        tick(&mut s, 1.0, &mut Vec::new());
        ticks += 1;
    }
    assert!(ticks < 4000, "a zombie spawned after {ticks} ticks");
    // the first wave's countdown is 1800 ticks of board time
    assert!(
        (1790..=1810).contains(&ticks),
        "the first zombie arrived at tick {ticks}, expected ~1800"
    );
}

#[test]
fn a_sky_sun_drops_during_play() {
    // ref: UpdateSunSpawning -- the first sky sun lands 425..700 ticks in
    let mut s = into_playing(6);
    let mut ticks = 0;
    while s.board.as_ref().unwrap().coins.size() == 0 && ticks < 1500 {
        tick(&mut s, 1.0, &mut Vec::new());
        ticks += 1;
    }
    assert!(ticks < 1500, "a sun dropped after {ticks} ticks");
    let coin = s.board.as_ref().unwrap().coins.iter().next().unwrap().1;
    assert!(coin.is_sun());
}

#[test]
fn the_wave_counter_climbs_to_the_level_total() {
    // ref: SpawnZombieWave (4949) -- one wave per countdown expiry
    let mut s = into_playing(1);
    let total = s.board.as_ref().unwrap().base.num_waves;
    let mut ticks = 0;
    while s.board.as_ref().unwrap().base.current_wave < total && ticks < 60000 {
        tick(&mut s, 1.0, &mut Vec::new());
        ticks += 1;
    }
    assert_eq!(
        s.board.as_ref().unwrap().base.current_wave,
        total,
        "all {total} waves spawned within {ticks} ticks"
    );
    assert!(s.board.as_ref().unwrap().zombies.size() > 0);
}
