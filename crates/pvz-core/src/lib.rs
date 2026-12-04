//! PvZ-Portable Rust rewrite — `pvz-core`

pub mod board;
pub mod challenge;
pub mod coin;
pub mod grid_item;
pub mod constants;
pub mod curve;
pub mod demo;
pub mod cutscene;
pub mod data_array;
pub mod enums;
pub mod lawn_mower;
pub mod plant;
pub mod plant_table;
pub mod projectile;
pub mod rect;
pub mod reanim_defs;
pub mod replay;
pub mod save;
pub mod rng;
pub mod seed_bank;
pub mod settings;
pub mod zombie;
pub mod zombatar;
pub mod zombie_defs;
pub mod zen_garden;
pub mod zombie_move;

// ref: 整个 src/Lawn 游戏逻辑层将在此 crate 落地（M3）
