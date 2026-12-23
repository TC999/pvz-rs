//! Headless "play a level" driver: proves the whole level-end chain runs.
//!
//!   cargo run -q -p pvz-app --example play_level -- 1 60000
//!
//! It boots an adventure board through the real scene machine, plants a few
//! peashooters, collects every coin the way a player click does, and prints the
//! board state every 1000 ticks. The run ends when the scene leaves
//! `Scene::Playing`; with a win that is the award note, with a loss the
//! zombies-won cut scene.
//!
//! The point is to exercise the wiring a manual playthrough uses:
//! kill -> `TrySpawnLevelAward` -> award coin -> click -> fade -> 600 ticks ->
//! `mLevelComplete` -> `CheckForGameEnd`.

use pvz_app::scene::{
    apply_exit, selector_adventure_clicked, tick, AppSession, Scene, SceneEvent, SceneExit,
};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let level: i32 = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(1);
    let max_ticks: i32 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(60000);
    // "cheat" kills the last wave by hand (the way a strong defence would), so
    // the run exercises the award coin -> fade -> level-complete chain without
    // having to play the lawn perfectly
    let cheat = args.get(3).map(|s| s == "cheat").unwrap_or(false);
    // "rich" starts with enough sun to plant a full defence immediately
    let rich = args.get(3).map(|s| s == "rich").unwrap_or(false);

    let mut session = AppSession::new(None, false, false);
    // no profile: the tutorial path (levels 1..6) skips the seed chooser, which
    // is what a fresh install plays; the award screen still opens because
    // `finish_level` treats a missing profile as a first-time adventure
    session.level = level;

    let mut events = Vec::new();
    apply_exit(&mut session, SceneExit::TitleDone, &mut events);
    if !selector_adventure_clicked(&mut session, &mut events) {
        eprintln!("selector did not start a game");
        return;
    }
    apply_exit(&mut session, SceneExit::AdventureSelected, &mut events);

    let mut guard = 0;
    while session.scene != Scene::Playing && guard < 20000 {
        tick(&mut session, 1.0, &mut events);
        guard += 1;
        if events.contains(&SceneEvent::StartPlaying) {
            apply_exit(&mut session, SceneExit::IntroFinished, &mut events);
        }
    }
    if session.scene != Scene::Playing {
        eprintln!("never reached playing (scene at {guard})");
        return;
    }

    let mut planted = 0;
    let mut last_report = 0;
    // a rich board plants its full defence at once, which is how a real player
    // plays after the first level or two
    if rich {
        if let Some(board) = session.board.as_mut() {
            board.base.sun_money = 5000;
        }
    }
    let mut clicked = 0;
    let mut missed = 0;
    for frame in 0..max_ticks {
        // 1) collect every coin the way a click does
        let clicks: Vec<(i32, i32)> = {
            let Some(board) = session.board.as_ref() else {
                break;
            };
            board
                .coins
                .iter()
                .filter(|(_, coin)| !coin.dead && !coin.is_being_collected && coin.fade_count == 0)
                .map(|(_, coin)| {
                    let rect = coin.rect();
                    (rect.x + rect.width / 2, rect.y + rect.height / 2)
                })
                .collect()
        };
        for (x, y) in clicks {
            if let Some(board) = session.board.as_mut() {
                let outcome = pvz_core::gameplay::board_mouse_down(board, x, y);
                if outcome == pvz_core::gameplay::ClickOutcome::CollectedCoin {
                    clicked += 1;
                } else {
                    missed += 1;
                }
            }
        }

        // 2) plant peashooters across the lawn while there is sun
        if let Some(board) = session.board.as_mut() {
            let cost = 100;
            if planted < 12 && board.base.sun_money >= cost && !board.base.level_award_spawned {
                let row = planted % 6;
                let col = 1 + planted / 6;
                // add_plant takes (grid_x, grid_y) -- column first
                pvz_core::gameplay::add_plant(
                    board,
                    col,
                    row,
                    pvz_core::enums::SeedType::SeedPeashooter,
                    pvz_core::enums::SeedType::SeedNone,
                );
                board.base.sun_money -= cost;
                planted += 1;
            }
        }

        // optional: an invincible defence -- every zombie dies on the tick it
        // would otherwise eat or reach the house, so the waves still run their
        // natural course
        if cheat {
            if let Some(board) = session.board.as_mut() {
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
            }
        }

        tick(&mut session, 1.0, &mut events);

        if frame - last_report >= 1000 {
            last_report = frame;
            if let Some(board) = session.board.as_ref() {
                let first_coin = board.coins.iter().next().map(|(_, c)| {
                    format!(
                        "{:?} pos=({:.0},{:.0}) collected={} fade={} dead={} scale={:.2}",
                        c.coin_type,
                        c.pos_x,
                        c.pos_y,
                        c.is_being_collected,
                        c.fade_count,
                        c.dead,
                        c.scale
                    )
                });
                let first_zombie = board.zombies.iter().next().map(|(_, z)| {
                    format!(
                        "{:?} row={} x={:.0} hp={} phase={:?}",
                        z.zombie_type, z.row, z.pos_x, z.body_health, z.zombie_phase
                    )
                });
                println!(
                    "t={frame} scene={:?} wave={}/{} zombies={} coins={} shots={} sun={} award={} fade={} complete={} clicked={clicked} missed={missed}",
                    session.scene,
                    board.base.current_wave,
                    board.base.num_waves,
                    board.zombies.size(),
                    board.coins.size(),
                    board.projectiles.size(),
                    board.base.sun_money,
                    board.base.level_award_spawned,
                    board.base.board_fade_out_counter,
                    board.base.level_complete,
                );
                if let Some(c) = first_coin {
                    println!("    coin: {c}");
                }
                if let Some(z) = first_zombie {
                    println!("    zombie: {z}");
                }
                let first_plant = board.plants.iter().next().map(|(_, p)| {
                    format!(
                        "{:?} row={} col={} x={} state={:?} launch={} shoot={}",
                        p.seed_type,
                        p.row,
                        p.plant_col,
                        p.x,
                        p.state,
                        p.launch_counter,
                        p.shooting_counter
                    )
                });
                if let Some(p) = first_plant {
                    println!("    plant: {p} (plants={})", board.plants.size());
                }
            }
        }

        if session.scene != Scene::Playing {
            println!("left playing at t={frame}: scene={:?}", session.scene);
            break;
        }
    }

    if let Some(award) = session.award.as_ref() {
        println!("award screen: {:?} level={}", award.award_type, award.level);
    }
    if let Some(board) = session.board.as_ref() {
        println!(
            "final: award_spawned={} fade={} complete={} coins={}",
            board.base.level_award_spawned,
            board.base.board_fade_out_counter,
            board.base.level_complete,
            board.coins.size(),
        );
    }
    println!(
        "scene={:?} player_level={:?}",
        session.scene,
        session.player.as_ref().map(|p| p.level)
    );
}
