//! The end of a level: the last zombie's loot, the award drop, the fade-out
//! and the level-complete latch.
//!
//! Clean-room translation of the adventure half of the C++ level-end chain:
//!
//! * `Zombie::CheckForBoardEdge` (Zombie.cpp:4537-4574) -- a zombie that
//!   reaches the house loses the level,
//! * `Zombie::TrySpawnLevelAward` (7137-7275) -- the award coin, and the
//!   `BOARDRESULT_WON` latch,
//! * `Zombie::DropLoot` (7277-7318) -- the per-zombie money drop,
//! * `Board::RemoveAllZombies` (2640-2651) / `RemoveZombiesForRepick`
//!   (2653-2664),
//! * `Board::FadeOutLevel` (1808-1916) -- the 600-tick wind-down and the
//!   level-award autocollect,
//! * `Board::UpdateLevelEndSequence` (1677-1772) -- the countdown that ends in
//!   `mLevelComplete`,
//! * `Board::AreEnemyZombiesOnScreen` (258-270),
//! * `Zombie::WalkIntoHouse` (9634-9703).
//!
//! The award screen that follows is the app layer's job: this module only
//! decides *when* the level is over and *what* the player was awarded.
//!
//! ## What is not modelled here
//!
//! * the zen-garden present and the chocolate drop of `DropLootPiece`
//!   (Board.cpp:9081-9124) -- the zen garden has no board hook yet, so a roll
//!   the C++ would turn into a present drops nothing in the port,
//! * the survival/last-stand repick stages -- `IsSurvivalStageWithRepick`
//!   needs the challenge layer's stage counter; the adventure path (the one
//!   M5 ships) is exact.

use crate::board::Board;
use crate::enums::{BoardResult, CoinMotion, CoinType, GameMode, ZombieType};
use crate::zombie::Zombie;

/// ref: ZOMBIE_WAVE_WINNER (Zombie.h:82) -- the zombie that walked into the
/// house, and therefore never drops anything again.
pub const ZOMBIE_WAVE_WINNER: i32 = -4;
/// ref: ZOMBIE_WAVE_UI (Zombie.h:81)
pub const ZOMBIE_WAVE_UI: i32 = -3;
/// ref: ZOMBIE_WAVE_CUTSCENE (Zombie.h:80)
pub const ZOMBIE_WAVE_CUTSCENE: i32 = -2;

/// ref: `mBoardFadeOutCounter = 600` (Board.cpp:1884) -- the ordinary fade.
pub const FADE_OUT_TICKS: i32 = 600;
/// ref: 1885-1888 -- the flag levels fade one second faster.
pub const FADE_OUT_TICKS_FLAG: i32 = 500;
/// ref: `mScoreNextMowerCounter = 200` (1892) -- the first bonus mower.
pub const SCORE_MOWER_START: i32 = 200;
/// ref: `mScoreNextMowerCounter = 40` (1757) -- the gap between mowers.
pub const SCORE_MOWER_GAP: i32 = 40;

/// What one end-of-level tick asks the shell to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LevelEndEvent {
    /// ref: `PlaySample(SOUND_LIGHTFILL)` (1742) -- 300 ticks into the fade
    LightFill,
    /// ref: `PlaySample(SOUND_POINTS)` (1762) -- a bonus mower turns into gold
    MowerScore,
    /// ref: `mLevelComplete = true` (1735) -- the app runs CheckForGameEnd
    LevelComplete,
    /// ref: `FadeOutLevel`'s win fanfare (1831-1840)
    WinMusic,
    /// ref: `FadeOutLevel`'s `StopAllMusic` (1828) -- the old tune stops
    /// before the win/final fanfare plays.
    StopAllMusic,
    /// ref: `FOLEY_FINAL_FANFARE` -- the last level, or the last trophy
    FinalFanfare,
    /// ref: `ClearAdviceImmediately` (Board.cpp:1941-1945) -- the shell clears
    /// the advice line
    ClearAdvice,
    /// ref: Board.cpp:1684-1689 / 2700 / 2800 -- Dave enters and starts the
    /// scary-potter stage-clear line with this index
    ScaryPotterDaveTalk(i32),
}

/// ref: `Board::HasLevelAwardDropped` (5172-5175).
///
/// The award is "in flight" from the moment the last zombie dies until the
/// board has faded out, and the sun/wave timers stop for all of it.
pub fn has_level_award_dropped(board: &Board) -> bool {
    board.base.level_award_spawned
        || board.base.next_survival_stage_counter > 0
        || board.base.board_fade_out_counter >= 0
}

/// ref: `Board::AreEnemyZombiesOnScreen` (258-270) -- a live, headed,
/// un-mind-controlled zombie anywhere on the board.
pub fn are_enemy_zombies_on_screen(board: &Board) -> bool {
    board
        .zombies
        .iter()
        .any(|(_, z)| !z.dead && z.has_head && !z.is_dead_or_dying() && !z.mind_controlled)
}

/// ref: `Zombie::IsOnBoard` (4284-4293) -- a cut-scene or UI zombie is not
/// part of the level.
pub fn zombie_is_on_board(zombie: &Zombie) -> bool {
    zombie.from_wave != ZOMBIE_WAVE_CUTSCENE && zombie.from_wave != ZOMBIE_WAVE_UI
}

/// ref: `Board::CanDropLoot` (9154-9157) -- the tutorial levels never drop
/// money. The upsell board (the other half of the C++ test) is not modelled.
pub fn can_drop_loot(board: &Board) -> bool {
    !board.first_time_adventure || board.base.level >= 11
}

/// ref: `Board::CountUntriggerLawnMowers` (301-314)
pub fn count_untrigger_lawn_mowers(board: &Board) -> i32 {
    board
        .lawn_mowers
        .iter()
        .filter(|(_, m)| {
            !m.dead
                && m.mower_state != crate::enums::LawnMowerState::MowerTriggered
                && m.mower_state != crate::enums::LawnMowerState::MowerSquished
        })
        .count() as i32
}

/// The award coin `TrySpawnLevelAward` picks for this level.
///
/// ref: Zombie.cpp:7180-7259. Only the adventure arm is exact; the survival /
/// puzzle / challenge arms need the challenge layer.
pub fn level_award_coin(board: &Board, finished_adventure: bool) -> Option<(CoinType, CoinMotion)> {
    let level = board.base.level;
    if board.is_adventure_mode() && level <= 50 {
        // ref: 7188-7191 -- the flag levels hand out a note
        if matches!(level, 9 | 19 | 29 | 39 | 49) {
            return Some((CoinType::CoinNote, CoinMotion::CoinMotionCoin));
        }
        // ref: 7192-7195 -- the final level
        if level == 50 {
            let coin = if finished_adventure {
                CoinType::CoinAwardMoneyBag
            } else {
                CoinType::CoinAwardSilverSunflower
            };
            return Some((coin, CoinMotion::CoinMotionCoin));
        }
        // ref: 7196-7199 -- a replay hands out the money bag
        if finished_adventure {
            return Some((CoinType::CoinAwardMoneyBag, CoinMotion::CoinMotionCoin));
        }
        // ref: 7200-7223 -- the milestone levels and the seed-packet award
        let coin = match level {
            4 => CoinType::CoinShovel,
            14 => CoinType::CoinAlmanac,
            24 => CoinType::CoinCarkeys,
            34 => CoinType::CoinTaco,
            44 => CoinType::CoinWateringCan,
            _ => CoinType::CoinFinalSeedPacket,
        };
        return Some((coin, CoinMotion::CoinMotionCoin));
    }
    if !board.is_adventure_mode() {
        // ref: 7241-7255 -- the challenge modes hand out a trophy or a bag.
        // `HasBeatenChallenge` / `TrophiesNeedForGoldSunflower` need the
        // profile's trophy table, which the board does not carry, so the
        // common case (a first clear) is a trophy.
        return Some((CoinType::CoinTrophy, CoinMotion::CoinMotionCoin));
    }
    None
}

/// What one successful `TrySpawnLevelAward` produced.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LevelAward {
    /// ref: `mBoardResult = BOARDRESULT_WON` (7169)
    pub board_result: BoardResult,
    /// the coin the board should spawn, at (center_x, center_y)
    pub coin: Option<(i32, i32, CoinType, CoinMotion)>,
    /// ref: 7175-7178 -- the board clears every zombie before the coin lands
    pub removed_all_zombies: bool,
}

/// ref: `Zombie::TrySpawnLevelAward` (7137-7275).
///
/// Returns `Some` exactly when the award fired, which is also the moment the
/// level is won. The caller stores `board_result` on the app (C++ keeps it in
/// `mApp->mBoardResult`).
pub fn try_spawn_level_award(
    board: &mut Board,
    zombie_index: usize,
    finished_adventure: bool,
) -> Option<LevelAward> {
    let zombie = board.zombies.get_at(zombie_index as u32)?.clone();

    // ref: 7139-7142 -- one award per board, and never for an off-board zombie
    if !zombie_is_on_board(&zombie)
        || has_level_award_dropped(board)
        || board.base.level_complete
        || zombie.dropped_loot
    {
        return None;
    }

    // ref: 7144-7161 -- the boss / scary-potter / continuous gates
    if board.is_final_boss_level() {
        if zombie.zombie_type != ZombieType::ZombieBoss {
            return None;
        }
    } else if board.is_scary_potter_level() {
        // ref: 7151-7157 -- the pot level only awards once the last pot is
        // cleared.
        if !crate::challenge::scary_potter_is_completed_on_board(board) {
            return None;
        }
    } else if board.is_continuous_challenge()
        || board.base.current_wave < board.base.num_waves
        || are_enemy_zombies_on_screen(board)
    {
        return None;
    }

    // ref: 7163-7166 -- whack-a-zombie only awards after the countdown
    if board.is_whack_a_zombie_level() && board.base.zombie_countdown > 0 {
        return None;
    }

    // ref: 7168-7169 -- the latch and the win
    board.base.level_award_spawned = true;

    // ref: 7171-7173 -- the award lands on the zombie's centre
    let rect = zombie.rect();
    let center_x = rect.x + rect.width / 2;
    let center_y = rect.y + rect.height / 2;

    // ref: 7175-7178 -- the board is cleared before the coin appears
    let removed_all_zombies = !is_survival_stage_with_repick(board);
    if removed_all_zombies {
        remove_all_zombies(board, finished_adventure);
    }

    // ref: 7180-7259 -- the coin type, then 7261-7265 its motion. A
    // non-final scary-potter stage pays no coin; it advances the stage.
    let coin = if board.is_scary_potter_level() && !board.is_final_scary_potter_stage() {
        let grid_x = board.pixel_to_grid_x_keep_on_board(zombie.pos_x as i32 + 75, zombie.pos_y as i32);
        crate::challenge::puzzle_phase_complete(board, grid_x, zombie.row);
        None
    } else {
        level_award_coin(board, finished_adventure).map(|(coin_type, motion)| {
            let motion = if zombie.zombie_type == ZombieType::ZombieBoss {
                CoinMotion::CoinMotionFromBoss
            } else {
                motion
            };
            (center_x, center_y, coin_type, motion)
        })
    };

    if let Some((x, y, coin_type, motion)) = coin {
        // ref: TrySpawnLevelAward (Zombie.cpp:7267-7270) -- FOLEY_SPAWN_SUN
        // right before the award coin appears
        board.pending_sounds.push("FOLEY_SPAWN_SUN");
        board.add_coin_at(x, y, coin_type, motion);
    }

    // ref: 7273
    if let Some(slot) = board.zombies.get_at_mut(zombie_index as u32) {
        slot.dropped_loot = true;
    }

    Some(LevelAward {
        board_result: BoardResult::BoardresultWon,
        coin,
        removed_all_zombies,
    })
}

/// ref: `Board::RemoveAllZombies` (2640-2651) -- every live zombie dies
/// without loot.
pub fn remove_all_zombies(board: &mut Board, finished_adventure: bool) {
    for index in 0..board.zombies.max_used_count() {
        let Some(zombie) = board.zombies.get_at(index) else {
            continue;
        };
        if zombie.dead || zombie.is_dead_or_dying() {
            continue;
        }
        die_no_loot(board, index as usize, finished_adventure);
    }
}

/// ref: `Board::RemoveZombiesForRepick` (2653-2664) -- the mind-controlled
/// zombies past column 720 leave with the stage.
pub fn remove_zombies_for_repick(board: &mut Board, finished_adventure: bool) {
    for index in 0..board.zombies.max_used_count() {
        let Some(zombie) = board.zombies.get_at(index) else {
            continue;
        };
        if zombie.dead || zombie.is_dead_or_dying() {
            continue;
        }
        if zombie.mind_controlled && zombie.pos_x > 720.0 {
            die_no_loot(board, index as usize, finished_adventure);
        }
    }
}

/// ref: `Zombie::DieNoLoot` (7419-7450) -- the death latch plus the level
/// award, without the money drop.
///
/// The reanimation / attachment teardown is view state; the logic half is
/// `mDead = true` followed by `TrySpawnLevelAward` (7428-7429), which is
/// exactly why a zombie killed after the last wave can still win the level.
pub fn die_no_loot(board: &mut Board, zombie_index: usize, finished_adventure: bool) {
    if let Some(slot) = board.zombies.get_at_mut(zombie_index as u32) {
        slot.dead = true;
    }
    try_spawn_level_award(board, zombie_index, finished_adventure);
}

/// ref: `Board::IsSurvivalStageWithRepick` (5162-5165).
///
/// The C++ also requires `!IsFinalSurvivalStage()`; the challenge layer's
/// stage counter is not on the board yet, so the port only distinguishes the
/// mode. An adventure board (the M5 path) is never a repick stage.
fn is_survival_stage_with_repick(board: &Board) -> bool {
    board.is_survival_mode()
}

/// ref: `Zombie::DropLoot` (7277-7318) -- the per-zombie money drop, run
/// after the award check.
pub fn drop_loot(
    board: &mut Board,
    zombie_index: usize,
    finished_adventure: bool,
    packet_upgrades: i32,
) -> bool {
    let Some(zombie) = board.zombies.get_at(zombie_index as u32).cloned() else {
        return false;
    };
    if !zombie_is_on_board(&zombie) {
        return false;
    }

    // ref: 7282 -- AlmanacPlayerDefeatedZombie(mZombieType)
    board.pending_almanac_defeats.push(zombie.zombie_type);
    // ref: 7283-7286 -- the almanac kill counter and the yeti flag
    if zombie.zombie_type == ZombieType::ZombieYeti {
        board.base.killed_yeti = true;
    }

    // ref: 7288 -- the award first; it clears the board when it fires
    try_spawn_level_award(board, zombie_index, finished_adventure);
    if let Some(slot) = board.zombies.get_at_mut(zombie_index as u32) {
        if slot.dropped_loot {
            return true;
        }
    }
    if has_level_award_dropped(board) || !can_drop_loot(board) {
        return false;
    }
    if let Some(slot) = board.zombies.get_at_mut(zombie_index as u32) {
        slot.dropped_loot = true;
    }

    // ref: 7293-7301 -- the value, and the modes that never drop
    let value = crate::zombie_defs::zombie_def(zombie.zombie_type)
        .map(|d| d.zombie_value)
        .unwrap_or(0);
    if board.is_little_trouble_level() && board.rand.next_bounded(4) != 0 {
        return true;
    }
    if board.game_mode == GameMode::GamemodeChallengeZombiquarium || board.is_izombie_level() {
        return true;
    }

    // ref: 7303-7317 -- the drop point and the yeti's four diamonds
    let rect = zombie.rect();
    let center_x = rect.x + rect.width / 2;
    let center_y = rect.y + rect.height / 4;
    if zombie.zombie_type == ZombieType::ZombieYeti {
        // ref: DropLoot (Zombie.cpp:7306-7313) -- the four diamonds share one
        // FOLEY_SPAWN_SUN
        board.pending_sounds.push("FOLEY_SPAWN_SUN");
        for offset in [20, 30, 40, 50] {
            board.add_coin_at(
                center_x - offset,
                center_y,
                CoinType::CoinDiamond,
                CoinMotion::CoinMotionCoin,
            );
        }
        return true;
    }
    drop_loot_piece(board, center_x, center_y, value, packet_upgrades);
    true
}

/// ref: `Board::DropLootPiece` (9036-9152) -- the money roll.
///
/// The zen-garden present and the chocolate branches (9081-9124) are not
/// modelled: the zen garden has no board hook yet, so those thresholds map to
/// "nothing dropped". The money thresholds are kept verbatim so a given RNG
/// draw picks the same coin it would in the C++.
pub fn drop_loot_piece(
    board: &mut Board,
    pos_x: i32,
    pos_y: i32,
    drop_factor: i32,
    packet_upgrades: i32,
) {
    let mut drop_hit = board.rand.next_bounded(30000) as i32;

    // ref: 9055-9058 -- level 11's guaranteed first coin
    if board.first_time_adventure
        && board.base.level == 11
        && !board.base.dropped_first_coin
        && board.base.current_wave > 5
    {
        drop_hit = 1000;
    }
    // ref: 9059-9062
    if board.game_mode == GameMode::GamemodeChallengeColumn {
        drop_hit *= 5;
    }

    // ref: 9064-9076 -- whack-a-zombie drops a sun trio
    if board.is_whack_a_zombie_level() {
        let sun_chance_max = if board.base.sun_money > 500 {
            2800
        } else if board.base.sun_money > 350 {
            3100
        } else if board.base.sun_money > 200 {
            3700
        } else {
            5000
        };
        if drop_hit >= 2500 * drop_factor && drop_hit <= sun_chance_max * drop_factor {
            for offset in [20, 40, 60] {
                board.add_coin_at(
                    pos_x - offset,
                    pos_y,
                    CoinType::CoinSun,
                    CoinMotion::CoinMotionCoin,
                );
            }
            return;
        }
    }

    // ref: 9078-9079 -- a long survival run stops dropping
    if board.base.total_spawned_waves > 70 {
        return;
    }

    // ref: 9081-9133 -- the thresholds. The present and chocolate branches
    // collapse to zero chance here (see the module note), so the diamond
    // window starts right after them.
    let diamond_chance = 14;
    let gold_chance = 250;
    let silver_chance = 2500;
    let coin_type = if drop_hit < diamond_chance * drop_factor {
        // ref: 9121-9124 -- without the packet upgrade the diamond slot is gold
        if packet_upgrades < 1 {
            CoinType::CoinGold
        } else {
            CoinType::CoinDiamond
        }
    } else if drop_hit < gold_chance * drop_factor {
        CoinType::CoinGold
    } else if drop_hit < silver_chance * drop_factor {
        CoinType::CoinSilver
    } else {
        return;
    };

    // ref: 9135-9136 -- wall-nut bowling never drops money
    if board.is_wallnut_bowling_level()
        && matches!(coin_type, CoinType::CoinGold | CoinType::CoinSilver)
    {
        return;
    }

    // ref: 9149-9151 -- the coin spawns 40 px left of the drop point and the
    // first-coin lesson latch flips once the drop really happens.
    board.add_coin_at(pos_x - 40, pos_y, coin_type, CoinMotion::CoinMotionCoin);
    board.base.dropped_first_coin = true;
}

/// ref: `Board::FadeOutLevel` (1808-1916) -- the wind-down the award starts.
///
/// Returns the music/fanfare the shell should play.
pub fn fade_out_level(board: &mut Board, finished_adventure: bool) -> Vec<LevelEndEvent> {
    let mut events = Vec::new();
    // ref: 1810-1815 -- a fade outside SCENE_PLAYING completes at once
    // (the app layer passes `scene_playing` through `update_level_end_sequence`)
    if board.base.board_fade_out_counter >= 0 {
        return events;
    }

    // ref: 1818-1821 + 1843-1860 -- a non-final scary-potter stage does not
    // fade: it starts the 500-tick stage-clear timer and clears the advice in
    // adventure mode. The minted sound effect is suppressed for this branch.
    if board.is_scary_potter_level() && !board.is_final_scary_potter_stage() {
        board.base.next_survival_stage_counter = 500;
        events.push(LevelEndEvent::ClearAdvice);
        return events;
    }

    // ref: 1826-1841 -- StopAllMusic, then the win jingle: the final boss
    // level (and the last gold-sunflower trophy, which reads the profile's
    // trophy table) uses FOLEY_FINAL_FANFARE instead of FOLEY_WINMUSIC.
    events.push(LevelEndEvent::StopAllMusic);
    if board.is_adventure_mode() && board.base.level == 50 {
        events.push(LevelEndEvent::FinalFanfare);
    } else {
        events.push(LevelEndEvent::WinMusic);
    }

    // ref: 1879-1893 -- the ordinary adventure fade
    board.base.board_fade_out_counter = if matches!(board.base.level, 9 | 19 | 29 | 39 | 49) {
        FADE_OUT_TICKS_FLAG
    } else {
        FADE_OUT_TICKS
    };
    if can_drop_loot(board) {
        board.base.score_next_mower_counter = SCORE_MOWER_START;
    }
    let _ = finished_adventure;

    // ref: 1895-1900 -- every coin on the board flies to its counter
    let coin_indices: Vec<u32> = board
        .coins
        .iter()
        .filter(|(_, c)| !c.dead)
        .map(|(id, _)| id.index())
        .collect();
    for index in coin_indices {
        if let Some(coin) = board.coins.get_at_mut(index) {
            if !coin.is_being_collected {
                coin.is_being_collected = true;
                coin.collect_x = coin.pos_x;
                coin.collect_y = coin.pos_y;
            }
        }
    }
    events
}

/// ref: `Board::UpdateLevelEndSequence` (1677-1772) -- one tick of the
/// wind-down. Emits `LevelComplete` on the tick the level really ends.
pub fn update_level_end_sequence(
    board: &mut Board,
    finished_adventure: bool,
    dave_on_screen: bool,
) -> Vec<LevelEndEvent> {
    let mut events = Vec::new();
    let _ = finished_adventure;

    // ref: 1679-1726 -- the survival stage counter (paused while Dave talks in
    // the scary-potter adventure)
    if board.base.next_survival_stage_counter > 0 {
        if !crate::challenge::is_scary_potter_dave_talking(board, dave_on_screen) {
            board.base.next_survival_stage_counter -= 1;
            if board.is_adventure_mode()
                && board.is_scary_potter_level()
                && board.base.next_survival_stage_counter == 300
            {
                let talk = if board.challenge.survival_stage == 0 {
                    2700
                } else {
                    2800
                };
                events.push(LevelEndEvent::ScaryPotterDaveTalk(talk));
                events.extend(crate::challenge::puzzle_next_stage_clear(board));
                board.base.next_survival_stage_counter = 100;
            }
        }
        if board.base.next_survival_stage_counter == 0 {
            if board.is_scary_potter_level() {
                if board.is_adventure_mode() {
                    return events;
                }
                if !board.is_final_scary_potter_stage() {
                    events.extend(crate::challenge::puzzle_next_stage_clear(board));
                    crate::challenge::scary_potter_populate_board(board);
                }
                return events;
            }
            // ref: 1720-1724 -- the adventure board completes
            board.base.level_complete = true;
            remove_zombies_for_repick(board, finished_adventure);
            return events;
        }
    }

    // ref: 1729-1730 -- nothing to fade
    if board.base.board_fade_out_counter < 0 {
        return events;
    }

    // ref: 1732-1737
    board.base.board_fade_out_counter -= 1;
    if board.base.board_fade_out_counter == 0 {
        board.base.level_complete = true;
        events.push(LevelEndEvent::LevelComplete);
        return events;
    }
    // ref: 1738-1744 -- the light fill, except on the flag levels
    if board.base.board_fade_out_counter == 300
        && !matches!(board.base.level, 9 | 19 | 29 | 39 | 49)
    {
        events.push(LevelEndEvent::LightFill);
    }

    // ref: 1746-1753 -- one bonus mower every 40 ticks
    if board.base.score_next_mower_counter > 0 {
        board.base.score_next_mower_counter -= 1;
        if board.base.score_next_mower_counter > 0 {
            return events;
        }
    }

    // ref: 1755-1771 -- the next untriggered mower turns into a gold coin
    if can_drop_loot(board) {
        board.base.score_next_mower_counter = SCORE_MOWER_GAP;
        // the lookup ends before the coin is added: the arrays are separate
        // fields but the borrow checker cannot see that through the helper
        let mower = bottom_untriggered_mower(board);
        if let Some((mower_id, x, y)) = mower {
            board.add_coin_at(
                x as i32,
                y as i32,
                CoinType::CoinGold,
                CoinMotion::CoinMotionLawnmowerCoin,
            );
            events.push(LevelEndEvent::MowerScore);
            if let Some(slot) = board.lawn_mowers.try_get_mut(mower_id) {
                slot.dead = true;
            }
        }
    }
    events
}

/// ref: `Board::GetBottomLawnMower` (1659-1675) -- the lowest row's live,
/// untriggered mower, with the coin position the C++ computes (1761).
fn bottom_untriggered_mower(board: &Board) -> Option<(crate::data_array::DataArrayId, f32, f32)> {
    let mut best: Option<(crate::data_array::DataArrayId, f32, f32, i32)> = None;
    for (id, m) in board.lawn_mowers.iter() {
        if m.dead
            || m.mower_state == crate::enums::LawnMowerState::MowerTriggered
            || m.mower_state == crate::enums::LawnMowerState::MowerSquished
        {
            continue;
        }
        if best.map(|(_, _, _, row)| m.row > row).unwrap_or(true) {
            best = Some((id, m.pos_x + 40.0, m.pos_y + 40.0, m.row));
        }
    }
    best.map(|(id, x, y, _)| (id, x, y))
}

/// ref: `Zombie::CheckForBoardEdge` (4537-4574) -- the lose trigger.
///
/// Returns `true` when this zombie reached the house (the caller then runs
/// `ZombiesWon`). A backwards walker that leaves the right edge simply dies.
pub fn check_for_board_edge(board: &mut Board, zombie_index: usize) -> bool {
    let Some(zombie) = board.zombies.get_at(zombie_index as u32).cloned() else {
        return false;
    };
    if zombie.dead {
        return false;
    }

    // ref: 4539-4543 -- a backwards walker off the right edge dies quietly
    if zombie.is_walking_backwards() && zombie.pos_x > 850.0 {
        if let Some(slot) = board.zombies.get_at_mut(zombie_index as u32) {
            slot.dead = true;
        }
        return false;
    }

    // ref: 4545-4557 -- the per-type edge
    let edge = match zombie.zombie_type {
        ZombieType::ZombieGargantuar
        | ZombieType::ZombieRedeyeGargantuar
        | ZombieType::ZombiePolevaulter => -150,
        ZombieType::ZombieCatapult | ZombieType::ZombieFootball | ZombieType::ZombieZamboni => -175,
        ZombieType::ZombieBackupDancer | ZombieType::ZombieDancer | ZombieType::ZombieSnorkel => {
            -130
        }
        _ => crate::constants::BOARD_EDGE,
    };

    // ref: 4559-4569 -- a headed zombie that reaches the edge wins
    if zombie.pos_x <= edge as f32 && zombie.has_head {
        if board.is_izombie_level() {
            if let Some(slot) = board.zombies.get_at_mut(zombie_index as u32) {
                slot.dead = true;
            }
            return false;
        }
        return true;
    }
    false
}

/// ref: `Zombie::WalkIntoHouse` (9634-9703) -- park the winner in the house
/// so the zombies-won cut scene draws it there.
pub fn walk_into_house(board: &mut Board, zombie_index: usize) {
    let stage = board.stage;
    let background = board.base.background;
    let Some(zombie) = board.zombies.get_at_mut(zombie_index as u32) else {
        return;
    };
    zombie.from_wave = ZOMBIE_WAVE_WINNER;

    // ref: 9640-9644 -- a vaulting pole vaulter lands first
    if zombie.zombie_phase == crate::enums::ZombiePhase::PhasePolevaulterPreVault {
        zombie.zombie_phase = crate::enums::ZombiePhase::PhasePolevaulterPostVault;
    }

    // ref: 9646-9676 -- the lawn backgrounds
    if matches!(
        background,
        crate::enums::BackgroundType::Background1Day
            | crate::enums::BackgroundType::Background2Night
            | crate::enums::BackgroundType::Background3Pool
            | crate::enums::BackgroundType::Background4Fog
    ) {
        zombie.pos_y = 290.0;
        zombie.render_order =
            Board::make_render_order(crate::enums::RenderLayer::RenderLayerZombie, 2, 0);
        if matches!(
            zombie.zombie_type,
            ZombieType::ZombieGargantuar | ZombieType::ZombieRedeyeGargantuar
        ) {
            zombie.pos_y += 30.0;
        } else if zombie.zombie_phase == crate::enums::ZombiePhase::PhasePolevaulterPreVault {
            zombie.pos_x += 35.0;
        } else if zombie.zombie_type == ZombieType::ZombieZamboni {
            zombie.pos_y += 15.0;
        }
        // ref: 9665-9675 -- the pool levels pull the winner left
        if stage.has_pool() {
            if zombie.zombie_type == ZombieType::ZombieFootball {
                zombie.pos_x -= 10.0;
            } else {
                zombie.pos_x -= 80.0;
            }
        }
    } else {
        // ref: 9677-9702 -- the roof levels send it down the chimney
        zombie.pos_x = -180.0;
        zombie.pos_y = 250.0;
        zombie.zombie_height = crate::enums::ZombieHeight::HeightInToChimney;
        zombie.render_order =
            Board::make_render_order(crate::enums::RenderLayer::RenderLayerGraveStone, 0, 2);
        if matches!(
            zombie.zombie_type,
            ZombieType::ZombieGargantuar | ZombieType::ZombieRedeyeGargantuar
        ) {
            zombie.pos_y += 5.0;
        } else if zombie.zombie_type == ZombieType::ZombieFootball {
            zombie.pos_x -= 14.0;
        } else if zombie.zombie_type == ZombieType::ZombieZamboni {
            zombie.pos_x -= 28.0;
        }
    }
}
