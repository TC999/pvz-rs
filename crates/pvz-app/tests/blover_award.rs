//! 4-4 (level 34) ends only after the blover blows the last balloon off the
//! lawn.
//!
//! The port ignored `UpdateZombiePosition`'s `Some(false)` -- the C++ runs
//! `DieWithLoot` when a blover-blown zombie drifts past x=850. A balloon the
//! player cleared with the blover therefore stayed on the board forever, so
//! `AreEnemyZombiesOnScreen` never went false and 4-4 never dropped its award
//! (the magic taco).

use pvz_app::scene::{tick, AppSession, Scene};
use pvz_core::enums::{CoinType, ZombieType};

#[test]
fn a_blown_away_balloon_ends_level_34_with_the_taco() {
    let mut session = AppSession::new(None, false, false);
    session.level = 34;
    session.scene = Scene::Playing;
    session.pre_new_game();
    session.scene = Scene::Playing;

    let mut ticks = 0;
    while ticks < 60000 {
        if let Some(board) = session.board.as_mut() {
            // kill every grounded zombie, the way a strong defence would; the
            // flying balloons are left to the blover gust below
            let count = board.zombies.max_used_count();
            for index in 0..count {
                let Some(z) = board.zombies.get_at(index) else {
                    continue;
                };
                if z.dead || z.is_dead_or_dying() {
                    continue;
                }
                if z.zombie_type == ZombieType::ZombieBalloon {
                    // ref: Plant::BlowAwayFliers (Plant.cpp:4258-4276) -- the
                    // blover's gust once the balloon is on screen
                    if z.pos_x < 800.0 {
                        if let Some(slot) = board.zombies.get_at_mut(index) {
                            slot.blowing_away = true;
                        }
                    }
                    continue;
                }
                board.on_zombie_died(index as usize, 0);
            }
        }
        tick(&mut session, 1.0, &mut Vec::new());
        ticks += 1;
        if let Some(board) = session.board.as_ref() {
            if board.base.level_award_spawned {
                break;
            }
        }
        if session.scene != Scene::Playing {
            break;
        }
    }

    let board = session
        .board
        .as_ref()
        .expect("the board stays up until the award");
    assert!(
        board.base.level_award_spawned,
        "the blown balloon still drops the award (ticks={ticks})"
    );
    assert!(
        board
            .coins
            .iter()
            .any(|(_, c)| c.coin_type == CoinType::CoinTaco),
        "4-4's award is the magic taco"
    );
}
