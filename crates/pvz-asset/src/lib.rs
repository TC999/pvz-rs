//! PvZ-Portable Rust rewrite — `pvz-asset`
//!
//! Asset loading: `.pak` virtual filesystem, properties XML, definitions.

pub mod catalog;
pub mod decode;
pub mod filter;
pub mod font;
mod pak;
pub mod properties;
pub mod reanim;
pub mod resources;
pub mod strings;

pub use catalog::{decode_rgba, ImageCatalog, ImageEntry};
pub use decode::decode_text;
pub use font::{FontParseError, ImageFontDef};
pub use pak::{
    alpha_image_candidates, probe_image_path, ImageSource, PakCollection, PakError, PakInterface,
    PakRecord, ResourceSource,
};
pub use reanim::{ReanimDefinition, ReanimParseError, ReanimTrack, ReanimTransform};
pub use resources::{ResourceDef, ResourceKind, ResourceManifest, ResourceParseError};
pub use strings::StringTable;
