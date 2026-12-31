//! PvZ-Portable Rust rewrite -- application assembly.
//!
//! The scene machine lives here (pub for the integration tests); the wgpu
//! shell stays in main.rs.

pub mod assets;
pub mod audio;
pub mod cli;
pub mod clock;
pub mod debug;
pub mod demo;
pub mod paths;
pub mod profile_store;
pub mod render;
pub mod scene;
