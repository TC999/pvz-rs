//! PvZ-Portable Rust rewrite — `pvz-ui`
//!
//! Widget infrastructure and the M5 screens, rewritten rather than translated
//! (AGENTS.md §6). Layout/data model only: nothing here touches winit, wgpu or
//! any platform API, so the screens stay testable without a window.

pub mod achievements;
pub mod almanac;
pub mod almanac_draw;
pub mod award;
pub mod board_hud;
pub mod challenge_screen;
pub mod crazy_dave;
pub mod dialog;
pub mod draw_packet;
pub mod entity_anim;
pub mod entity_draw;
pub mod event;
pub mod imitater_dialog;
pub mod message;
pub mod options_draw;
pub mod pool_effect;
pub mod seed_bank_draw;
pub mod seed_chooser;
pub mod seed_chooser_draw;
pub mod selector;
pub mod store;
pub mod store_draw;
pub mod string_format;
pub mod title;
pub mod tooltip;
pub mod user_dialog;
pub mod widget;
pub mod widgets;
pub mod zen_draw;
pub mod zombatar_screen;

pub use event::{MouseButton, Outcome, UiEvent};
