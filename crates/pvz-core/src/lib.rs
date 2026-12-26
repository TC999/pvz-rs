//! PvZ-Portable Rust rewrite — `pvz-core`

pub mod board;
pub mod board_services;
pub mod board_update;
pub mod challenge;
pub mod challenge_defs;
pub mod coin;
pub mod constants;
pub mod curve;
pub mod cutscene;
pub mod data_array;
pub mod demo;
pub mod enums;
pub mod fog;
pub mod gameplay;
pub mod grid_item;
pub mod lawn_mower;
pub mod level_end;
pub mod level_init;
pub mod message;
pub mod plant;
pub mod plant_table;
pub mod projectile;
pub mod reanim_defs;
pub mod rect;
pub mod replay;
pub mod rng;
pub mod save;
pub mod seed_bank;
pub mod settings;
pub mod zen_garden;
pub mod zen_runtime;
pub mod zombatar;
pub mod zombie;
pub mod zombie_defs;
pub mod zombie_move;

// ref: 整个 src/Lawn 游戏逻辑层将在此 crate 落地（M3）
