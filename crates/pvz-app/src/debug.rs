// SPDX-License-Identifier: LGPL-3.0-or-later
//! Developer tools, active only with `-debug`. Output goes to stderr.

use crate::scene::{AppSession, Scene};
use pvz_core::enums::{GameMode, ZombieType};
use std::collections::HashMap;
use winit::keyboard::{Key, NamedKey};

const HELP: &str = "\
[debug] F1 help | F2 pause | F3 step 1 tick | F4 speed 1/2/4/8
[debug] F5 inspect cell under mouse | F6 board summary | F7 trace state changes
[debug] F8 spawn zombie in mouse row | F9 next zombie type | F10 +1000 sun";

#[derive(Debug, Default)]
pub struct DebugTools {
    pub enabled: bool,
    paused: bool,
    step: bool,
    speed: u32,
    trace: bool,
    spawn_type: i32,
    jump: Option<(GameMode, i32)>,
    /// (is_zombie, id) -> last seen state
    last: HashMap<(bool, u32), String>,
}

impl DebugTools {
    pub fn new(enabled: bool, level: Option<i32>, mode: Option<i32>) -> Self {
        let jump = (level.is_some() || mode.is_some()).then(|| {
            let mode = mode
                .and_then(|m| GameMode::try_from(m).ok())
                .unwrap_or(GameMode::GamemodeAdventure);
            (mode, level.unwrap_or(1).clamp(1, 50))
        });
        if enabled {
            eprintln!("{HELP}");
        }
        Self {
            enabled,
            speed: 1,
            jump,
            ..Self::default()
        }
    }

    /// Run the pending jump once the title screen has its loader art.
    pub fn apply_jump(&mut self, session: &mut AppSession) {
        if session.scene != Scene::Title || !session.title.loader_screen_loaded {
            return;
        }
        if let Some((mode, level)) = self.jump.take() {
            eprintln!("[debug] jump to {mode:?}, level {level}");
            session.game_mode = mode;
            session.level = level;
            session.pre_new_game();
        }
    }

    /// How many logic ticks to run this frame.
    pub fn ticks(&mut self, due: u32) -> u32 {
        if !self.enabled {
            due
        } else if self.paused {
            u32::from(std::mem::take(&mut self.step))
        } else {
            due * self.speed
        }
    }

    /// Returns true when the key was a debug key.
    pub fn key(&mut self, key: &Key, session: &mut AppSession, mouse: (i32, i32)) -> bool {
        if !self.enabled {
            return false;
        }
        let Key::Named(named) = key else {
            return false;
        };
        match named {
            NamedKey::F1 => eprintln!("{HELP}"),
            NamedKey::F2 => {
                self.paused = !self.paused;
                eprintln!("[debug] paused = {}", self.paused);
            }
            NamedKey::F3 => {
                self.paused = true;
                self.step = true;
            }
            NamedKey::F4 => {
                self.speed = if self.speed >= 8 { 1 } else { self.speed * 2 };
                eprintln!("[debug] speed x{}", self.speed);
            }
            NamedKey::F5 => inspect(session, mouse),
            NamedKey::F6 => summary(session),
            NamedKey::F7 => {
                self.trace = !self.trace;
                self.last.clear();
                eprintln!("[debug] trace = {}", self.trace);
            }
            NamedKey::F8 => self.spawn(session, mouse),
            NamedKey::F9 => {
                self.spawn_type += 1;
                if ZombieType::try_from(self.spawn_type).is_err() {
                    self.spawn_type = 0;
                }
                if let Ok(kind) = ZombieType::try_from(self.spawn_type) {
                    eprintln!("[debug] zombie type = {kind:?}");
                }
            }
            NamedKey::F10 => {
                if let Some(board) = session.board.as_mut() {
                    board.base.sun_money += 1000;
                }
            }
            _ => return false,
        }
        true
    }

    fn spawn(&mut self, session: &mut AppSession, (x, y): (i32, i32)) {
        if session.scene != Scene::Playing {
            return;
        }
        let Some(board) = session.board.as_mut() else {
            return;
        };
        let row = board.pixel_to_grid_y(x, y);
        let Ok(kind) = ZombieType::try_from(self.spawn_type) else {
            return;
        };
        if row < 0 {
            eprintln!("[debug] move the mouse onto the lawn first");
            return;
        }
        let wave = board.base.current_wave;
        let spawned = pvz_core::gameplay::add_zombie_in_row(board, kind, row, wave);
        eprintln!("[debug] spawn {kind:?} in row {row}: {spawned:?}");
    }

    /// Call after every logic tick: prints phase / state transitions.
    pub fn after_tick(&mut self, session: &AppSession) {
        if !self.trace {
            return;
        }
        let Some(board) = session.board.as_ref() else {
            return;
        };
        let zombies = board.zombies.iter().map(|(id, z)| {
            let state = format!("{:?} eating={}", z.zombie_phase, z.is_eating);
            let name = format!("{:?} row={} x={:.0}", z.zombie_type, z.row, z.pos_x);
            ((true, id.0), name, state)
        });
        let plants = board.plants.iter().map(|(id, p)| {
            let state = format!("{:?} asleep={}", p.state, p.is_asleep);
            let name = format!("{:?} row={} col={}", p.seed_type, p.row, p.plant_col);
            ((false, id.0), name, state)
        });
        for (key, name, state) in zombies.chain(plants) {
            if self.last.get(&key) != Some(&state) {
                let tick = board.base.main_counter;
                eprintln!("[trace {tick}] {name} #{}: {state}", key.1);
                self.last.insert(key, state);
            }
        }
    }
}

fn inspect(session: &AppSession, (x, y): (i32, i32)) {
    let Some(board) = session.board.as_ref() else {
        eprintln!("[debug] no board");
        return;
    };
    let (col, row) = (board.pixel_to_grid_x(x), board.pixel_to_grid_y(x, y));
    eprintln!("[debug] mouse=({x},{y}) col={col} row={row}");
    for (id, plant) in board.plants.iter() {
        if !plant.dead && plant.row == row && plant.plant_col == col {
            eprintln!("plant #{}: {plant:#?}", id.0);
        }
    }
    for (id, zombie) in board.zombies.iter() {
        let dx = x as f32 - zombie.pos_x;
        if !zombie.dead && zombie.row == row && (0.0..120.0).contains(&dx) {
            eprintln!("zombie #{}: {zombie:#?}", id.0);
        }
    }
}

fn summary(session: &AppSession) {
    eprintln!("[debug] scene={:?}", session.scene);
    let Some(board) = session.board.as_ref() else {
        return;
    };
    let b = &board.base;
    eprintln!(
        "mode={:?} level={} sun={} wave={}/{} next_wave_in={}",
        board.game_mode, b.level, b.sun_money, b.current_wave, b.num_waves, b.zombie_countdown
    );
    for (id, z) in board.zombies.iter().filter(|(_, z)| !z.dead) {
        eprintln!(
            "  Z#{} {:?} row={} x={:.0} {:?} hp={}/{}",
            id.0, z.zombie_type, z.row, z.pos_x, z.zombie_phase, z.body_health, z.body_max_health
        );
    }
    for (id, p) in board.plants.iter().filter(|(_, p)| !p.dead) {
        eprintln!(
            "  P#{} {:?} row={} col={} {:?} hp={} launch={}",
            id.0, p.seed_type, p.row, p.plant_col, p.state, p.plant_health, p.launch_counter
        );
    }
}
