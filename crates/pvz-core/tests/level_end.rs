//! The end of a level: the award drop, the fade-out and the level-complete
//! latch.
//!
//! Every test pins one step of the C++ chain
//! `Zombie::TrySpawnLevelAward` (7137) -> `Board::FadeOutLevel` (1808) ->
//! `Board::UpdateLevelEndSequence` (1677) -> `mLevelComplete`, because the
//! adventure loop has no other way to end.

use pvz_core::board::Board;
use pvz_core::enums::{
    BackgroundType, BoardResult, CoinMotion, CoinType, GameMode, HelmType, ShieldType,
    ZombieHeight, ZombiePhase, ZombieType,
};
use pvz_core::level_end::{
    self, can_drop_loot, count_untrigger_lawn_mowers, has_level_award_dropped, level_award_coin,
    LevelEndEvent,
};
use pvz_core::rect::Rect;
use pvz_core::zombie::Zombie;

/// A day lawn with the wave plan already filled in: the last wave has spawned,
/// so the award check can fire.
fn finished_board(level: i32) -> Board {
    let mut board = Board::new(BackgroundType::Background1Day, GameMode::GamemodeAdventure);
    board.base.level = level;
    board.first_time_adventure = false;
    board.base.num_waves = 4;
    board.base.current_wave = 4;
    board.init_lawn_mowers(false, false);
    board
}

fn zombie(x: f32, row: i32) -> Zombie {
    Zombie {
        zombie_type: ZombieType::ZombieNormal,
        zombie_phase: ZombiePhase::PhaseZombieNormal,
        zombie_height: ZombieHeight::HeightZombieNormal,
        pos_x: x,
        pos_y: row as f32 * 100.0 + 80.0,
        vel_x: 0.0,
        vel_z: 0.0,
        row,
        altitude: 0.0,
        scale_zombie: 1.0,
        dead: false,
        has_head: true,
        has_arm: true,
        has_object: false,
        in_pool: false,
        on_high_ground: false,
        is_eating: false,
        mind_controlled: false,
        body_health: 270,
        body_max_health: 270,
        helm_type: HelmType::HelmtypeNone,
        helm_health: 0,
        helm_max_health: 0,
        shield_type: ShieldType::ShieldtypeNone,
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
        render_order: 0,
        width: 120,
        height: 120,
        zombie_rect: Rect::new(36, 0, 42, 115),
        zombie_attack_rect: Rect::new(50, 0, 20, 115),
        from_wave: 3,
        zombie_age: 0,
        anim_ticks_per_frame: 12,
        anim_counter: 0,
        frame: 0,
        dropped_loot: false,
        zombie_fade: -1,
        phase_counter: 0,
        flat_tires: false,
        zamboni_wheelie2: false,
        groan_counter: 0,
        variant: false,
        summon_counter: 0,
        follower_zombie_id: [0; 4],
    }
}

// =====================================================================
// The award
// =====================================================================

#[test]
fn the_last_zombie_of_the_last_wave_wins_the_level() {
    // ref: TrySpawnLevelAward (7158-7169) -- the wave count is spent, no
    // enemy zombie is left, so the award fires and the board result is WON
    let mut board = finished_board(3);
    let index = board.zombies.alloc(zombie(400.0, 2)).unwrap().index() as usize;
    // ref: PlayDeathAnim (8963) -- the zombie is dying before DropLoot runs,
    // and AreEnemyZombiesOnScreen skips dying zombies
    board.zombies.get_at_mut(index as u32).unwrap().zombie_phase = ZombiePhase::PhaseZombieDying;
    let award =
        level_end::try_spawn_level_award(&mut board, index, false).expect("the award fires");

    assert_eq!(award.board_result, BoardResult::BoardresultWon);
    assert!(board.base.level_award_spawned);
    assert!(award.removed_all_zombies);
    // the award coin really landed on the board
    assert_eq!(board.coins.size(), 1);
    let coin = board.coins.iter().next().unwrap().1;
    assert!(coin.is_level_award());
}

#[test]
fn a_zombie_before_the_last_wave_does_not_win() {
    // ref: 7158 -- mCurrentWave < mNumWaves blocks the award
    let mut board = finished_board(3);
    board.base.current_wave = 2;
    let index = board.zombies.alloc(zombie(400.0, 2)).unwrap().index() as usize;
    assert!(level_end::try_spawn_level_award(&mut board, index, false).is_none());
    assert!(!board.base.level_award_spawned);
}

#[test]
fn a_living_zombie_blocks_the_award() {
    // ref: 7158 -- AreEnemyZombiesOnScreen
    let mut board = finished_board(3);
    let index = board.zombies.alloc(zombie(400.0, 2)).unwrap().index() as usize;
    board.zombies.alloc(zombie(600.0, 3)).unwrap();
    assert!(level_end::try_spawn_level_award(&mut board, index, false).is_none());
}

#[test]
fn the_award_only_fires_once() {
    // ref: 7139 -- mBoard->HasLevelAwardDropped() latches it
    let mut board = finished_board(3);
    let index = board.zombies.alloc(zombie(400.0, 2)).unwrap().index() as usize;
    board.zombies.get_at_mut(index as u32).unwrap().zombie_phase = ZombiePhase::PhaseZombieDying;
    assert!(level_end::try_spawn_level_award(&mut board, index, false).is_some());
    assert!(has_level_award_dropped(&board));
    // the award cleared the array, so put a second zombie back and try again
    let again = board.zombies.alloc(zombie(400.0, 1)).unwrap().index() as usize;
    assert!(level_end::try_spawn_level_award(&mut board, again, false).is_none());
}

#[test]
fn the_award_table_follows_the_level() {
    // ref: 7188-7223 -- the milestone coins
    let cases = [
        (9, CoinType::CoinNote),
        (19, CoinType::CoinNote),
        (29, CoinType::CoinNote),
        (39, CoinType::CoinNote),
        (49, CoinType::CoinNote),
        (4, CoinType::CoinShovel),
        (14, CoinType::CoinAlmanac),
        (24, CoinType::CoinCarkeys),
        (34, CoinType::CoinTaco),
        (44, CoinType::CoinWateringCan),
        (3, CoinType::CoinFinalSeedPacket),
        (50, CoinType::CoinAwardSilverSunflower),
    ];
    for (level, expected) in cases {
        let mut board = finished_board(level);
        board.first_time_adventure = true;
        let got = level_award_coin(&board, false).map(|(coin, _)| coin);
        assert_eq!(got, Some(expected), "level {level}");
    }
}

#[test]
fn a_replayed_adventure_hands_out_the_money_bag() {
    // ref: 7192-7199 -- a finished adventure (and level 50's replay) pays money
    let board = finished_board(12);
    assert_eq!(
        level_award_coin(&board, true).map(|(coin, _)| coin),
        Some(CoinType::CoinAwardMoneyBag)
    );
    let mut final_level = finished_board(50);
    final_level.first_time_adventure = true;
    assert_eq!(
        level_award_coin(&final_level, true).map(|(coin, _)| coin),
        Some(CoinType::CoinAwardMoneyBag)
    );
}

// =====================================================================
// The fade-out
// =====================================================================

#[test]
fn the_fade_runs_six_hundred_ticks_and_then_completes() {
    // ref: FadeOutLevel 1884 + UpdateLevelEndSequence 1732-1737
    let mut board = finished_board(3);
    let events = level_end::fade_out_level(&mut board, false);
    assert!(events.contains(&LevelEndEvent::WinMusic));
    assert_eq!(board.base.board_fade_out_counter, 600);

    let mut completed_at = None;
    for tick in 1..=700 {
        let events = level_end::update_level_end_sequence(&mut board, false, false);
        if events.contains(&LevelEndEvent::LevelComplete) {
            completed_at = Some(tick);
            break;
        }
    }
    assert_eq!(
        completed_at,
        Some(600),
        "the level completes after the fade"
    );
    assert!(board.base.level_complete);
}

#[test]
fn a_flag_level_fades_in_five_hundred_ticks() {
    // ref: 1885-1888 -- the flag levels use 500
    let mut board = finished_board(9);
    level_end::fade_out_level(&mut board, false);
    assert_eq!(board.base.board_fade_out_counter, 500);
}

/// ref: `Board::FadeOutLevel` (1826-1841) -- the level tune stops before the
/// one-shot win jingle, and the final level uses the final fanfare instead.
#[test]
fn the_fade_stops_the_music_before_the_win_jingle() {
    let mut board = finished_board(3);
    let events = level_end::fade_out_level(&mut board, false);
    let stop = events
        .iter()
        .position(|e| *e == LevelEndEvent::StopAllMusic);
    let win = events.iter().position(|e| *e == LevelEndEvent::WinMusic);
    assert!(stop.is_some(), "StopAllMusic queued: {events:?}");
    assert!(win.is_some(), "win jingle queued: {events:?}");
    assert!(stop < win, "the tune stops before the jingle: {events:?}");

    // the final level plays FOLEY_FINAL_FANFARE instead of the win jingle
    let mut board = finished_board(50);
    let events = level_end::fade_out_level(&mut board, false);
    assert!(events.contains(&LevelEndEvent::StopAllMusic), "{events:?}");
    assert!(events.contains(&LevelEndEvent::FinalFanfare), "{events:?}");
    assert!(!events.contains(&LevelEndEvent::WinMusic), "{events:?}");
}

#[test]
fn the_fade_collects_every_coin_on_the_board() {
    // ref: 1895-1900 -- TryAutoCollectAfterLevelAward
    let mut board = finished_board(3);
    board.add_coin_at(100, 200, CoinType::CoinGold, CoinMotion::CoinMotionCoin);
    level_end::fade_out_level(&mut board, false);
    for (_, coin) in board.coins.iter() {
        assert!(coin.is_being_collected, "every coin flies to its counter");
    }
}

#[test]
fn the_bonus_mower_turns_into_gold_during_the_fade() {
    // ref: 1755-1771 -- the untriggered mowers become coins
    let mut board = finished_board(12);
    let before = count_untrigger_lawn_mowers(&board);
    assert!(before > 0);
    level_end::fade_out_level(&mut board, false);
    // the mower coin waits 200 ticks (1892)
    let mut saw_mower_coin = false;
    for _ in 0..400 {
        let events = level_end::update_level_end_sequence(&mut board, false, false);
        if events.contains(&LevelEndEvent::MowerScore) {
            saw_mower_coin = true;
            break;
        }
    }
    assert!(saw_mower_coin, "a mower scored during the fade");
    assert_eq!(count_untrigger_lawn_mowers(&board), before - 1);

    // ref: Coin.cpp:360-365 -- the mower coin calls Collect() inside
    // CoinInitialize, so it is already flying to the counter when it spawns.
    let coin = board
        .coins
        .iter()
        .find(|(_, coin)| !coin.dead)
        .map(|(_, coin)| coin)
        .expect("the mower coin is on the board");
    assert_eq!(coin.coin_type, CoinType::CoinGold);
    assert!(coin.is_being_collected, "the mower coin auto-collects");
    assert_eq!(coin.collect_x, coin.pos_x);
    assert_eq!(coin.collect_y, coin.pos_y);
    assert_eq!(board.base.coin_bank_fade_count, 1000, "ShowCoinBank fires");

    // the auto-collected coin reaches the bank and is credited (ScoreCoin)
    for _ in 0..300 {
        board.update(true);
        if board.coins.size() == 0 {
            break;
        }
    }
    assert_eq!(board.coins.size(), 0, "the coin flew to the counter");
    assert_eq!(board.pending_player_coins, 5);
    assert_eq!(board.base.coins_collected, 5);
    assert_eq!(board.base.level_coins_collected, 1);
}

#[test]
fn the_tutorial_levels_drop_no_money() {
    // ref: CanDropLoot (9154-9157) -- first-time levels below 11
    let mut board = finished_board(3);
    board.first_time_adventure = true;
    assert!(!can_drop_loot(&board));
    board.base.level = 11;
    assert!(can_drop_loot(&board));
    board.first_time_adventure = false;
    assert!(can_drop_loot(&board));
}

// =====================================================================
// The loss
// =====================================================================

#[test]
fn a_zombie_at_the_house_edge_loses_the_level() {
    // ref: CheckForBoardEdge (4559-4569) -- BOARD_EDGE = -100
    let mut board = finished_board(3);
    let index = board.zombies.alloc(zombie(-100.0, 2)).unwrap().index() as usize;
    assert!(level_end::check_for_board_edge(&mut board, index));
}

#[test]
fn a_zombie_before_the_edge_does_not() {
    let mut board = finished_board(3);
    let index = board.zombies.alloc(zombie(-99.0, 2)).unwrap().index() as usize;
    assert!(!level_end::check_for_board_edge(&mut board, index));
}

#[test]
fn the_house_walker_is_parked_in_the_house() {
    // ref: WalkIntoHouse (9634-9676) -- the winner sits at y=290 on the lawn
    // backgrounds and stops dropping loot
    let mut board = finished_board(3);
    let index = board.zombies.alloc(zombie(-120.0, 2)).unwrap().index() as usize;
    level_end::walk_into_house(&mut board, index);
    let z = board.zombies.get_at(index as u32).unwrap();
    assert_eq!(z.from_wave, level_end::ZOMBIE_WAVE_WINNER);
    assert_eq!(z.pos_y, 290.0);
    // and a winner never hands out an award
    assert!(level_end::try_spawn_level_award(&mut board, index, false).is_none());
}

// =====================================================================
// The loot
// =====================================================================

#[test]
fn the_money_drop_only_fires_once_per_zombie() {
    // ref: DropLoot (7289-7292) -- mDroppedLoot latches
    let mut board = finished_board(12);
    board.base.current_wave = 1; // no award yet
    let index = board.zombies.alloc(zombie(400.0, 2)).unwrap().index() as usize;
    level_end::drop_loot(&mut board, index, false, 0);
    let first = board.coins.size();
    assert!(board.zombies.get_at(index as u32).unwrap().dropped_loot);
    // ref: Zombie.cpp:7282 -- DropLoot queues the almanac defeat
    assert_eq!(
        board.pending_almanac_defeats,
        vec![ZombieType::ZombieNormal]
    );
    level_end::drop_loot(&mut board, index, false, 0);
    assert_eq!(board.coins.size(), first, "no second drop");
}

#[test]
fn the_yeti_drops_four_diamonds() {
    // ref: 7306-7312
    let mut board = finished_board(12);
    board.base.current_wave = 1;
    let mut yeti = zombie(400.0, 2);
    yeti.zombie_type = ZombieType::ZombieYeti;
    let index = board.zombies.alloc(yeti).unwrap().index() as usize;
    level_end::drop_loot(&mut board, index, false, 0);
    assert_eq!(board.coins.size(), 4);
    for (_, coin) in board.coins.iter() {
        assert_eq!(coin.coin_type, CoinType::CoinDiamond);
    }
    assert!(board.base.killed_yeti);
}

#[test]
fn a_dead_zombie_still_hands_out_the_award() {
    // ref: DieNoLoot (7428-7429) -- the death latch runs TrySpawnLevelAward,
    // which is why the final kill wins the level
    let mut board = finished_board(3);
    let index = board.zombies.alloc(zombie(400.0, 2)).unwrap().index() as usize;
    level_end::die_no_loot(&mut board, index, false);
    assert!(board.zombies.get_at(index as u32).unwrap().dead);
    assert!(board.base.level_award_spawned);
}

#[test]
fn a_collected_award_coin_starts_the_fade() {
    // ref: Coin.cpp:1158-1224 -- a picked-up award coin calls FadeOutLevel
    // through the board's CoinBoard hook, queuing the win music once.
    let mut board = finished_board(3);
    board.base.board_fade_out_counter = -1;
    board.finished_adventure = false;
    board.base.score_next_mower_counter = 0;
    let mut coin = pvz_core::coin::Coin::default();
    coin.initialize(
        400.0,
        200.0,
        CoinType::CoinFinalSeedPacket,
        CoinMotion::CoinMotionCoin,
    );
    let id = board.add_coin(coin).unwrap();
    // pick it up and let one collected tick run
    if let Some(c) = board.coins.get_at_mut(id.index()) {
        c.is_being_collected = true;
        c.collect_x = c.pos_x;
        c.collect_y = c.pos_y;
    }
    if let Some(mut c) = board.coins.get_at(id.index()).cloned() {
        c.update(&mut board, true);
    }
    // fade_out_level fired: the counter is set and the win music queued
    assert!(board.base.board_fade_out_counter >= 0, "the fade started");
    assert_eq!(
        board.pending_level_end_events,
        vec![
            pvz_core::level_end::LevelEndEvent::StopAllMusic,
            pvz_core::level_end::LevelEndEvent::WinMusic
        ],
        "the tune is stopped, then the win music is queued once"
    );
}

#[test]
fn a_blown_away_balloon_leaving_the_board_drops_the_award() {
    // ref: Zombie::UpdateZombiePosition (Zombie.cpp:4260-4268) -- a balloon
    // blown off the right edge by the blover runs DieWithLoot, whose
    // TrySpawnLevelAward is the only way the level ends. The position update
    // reports that moment as Some(false); when the caller ignored it the
    // balloon stayed off-screen forever and 4-4 never dropped its taco.
    let mut board = finished_board(34);
    let mut balloon = zombie(840.0, 2);
    balloon.zombie_type = ZombieType::ZombieBalloon;
    balloon.zombie_phase = ZombiePhase::PhaseBalloonFlying;
    balloon.blowing_away = true;
    let index = board.zombies.alloc(balloon).unwrap().index() as usize;

    for _ in 0..10 {
        let mut z = board.zombies.get_at(index as u32).unwrap().clone();
        z.update(&mut board, index);
        if let Some(slot) = board.zombies.get_at_mut(index as u32) {
            *slot = z;
        }
        if board.base.level_award_spawned {
            break;
        }
    }

    assert!(
        board.base.level_award_spawned,
        "the blown-away last zombie still hands out the award"
    );
    assert_eq!(board.coins.size(), 1);
    let coin = board.coins.iter().next().unwrap().1;
    assert_eq!(coin.coin_type, CoinType::CoinTaco);
    assert!(board.zombies.get_at(index as u32).unwrap().dead);
}
