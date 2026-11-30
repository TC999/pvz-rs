//! PvZ-Portable Rust rewrite — `pvz-ui`
//!
//! Widget infrastructure and the M5 screens, rewritten rather than translated
//! (AGENTS.md §6). Layout/data model only: nothing here touches winit, wgpu or
//! any platform API, so the screens stay testable without a window.

pub mod event;
pub mod selector;
pub mod title;
pub mod widget;
pub mod widgets;

pub use event::{MouseButton, Outcome, UiEvent};
