//! PvZ-Portable Rust rewrite — `pvz-asset`
//!
//! Asset loading: `.pak` virtual filesystem, properties XML, definitions.

mod pak;

pub use pak::{PakCollection, PakError, PakInterface, PakRecord};
