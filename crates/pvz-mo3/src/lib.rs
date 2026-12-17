//! PvZ-Portable Rust rewrite — pvz-mo3.
//!
//! Clean-room, memory-safe port of the MO3 module loader
//! (openmpt/soundlib/Load_mo3.cpp and its MO3-specific helpers). Un4seen MO3
//! is the container used for PvZ music (mainmusic.mo3, mainmusic_hihats.mo3).
//!
//! Layering (sample decoding is deliberately separated from tracker playback):
//! - container/header/envelope/instrument/sample — MO3 binary structures.
//! - lz — the MO3 LZ decompressor (MO3FileReaderBuffer).
//! - delta — delta / delta-prediction sample unpacking.
//! - module — the in-memory module representation (planned in phase 3).
//!
//! Decoding of lossy codecs (Ogg Vorbis / MP3 / OPL) and the final module
//! reassembly live behind this crate's interfaces and are wired in later phases.

pub mod cursor;

pub mod container;
pub mod delta;
pub mod envelope;
pub mod header;
pub mod instrument;
pub mod lz;
pub mod module;
pub mod mp3;
pub mod ogg;
pub mod pattern;
pub mod sample;

pub use container::Mo3ContainerHeader;
pub use delta::{
    unpack_mo3_delta_16, unpack_mo3_delta_8, unpack_mo3_delta_prediction_16,
    unpack_mo3_delta_prediction_8,
};
pub use envelope::{Mo3Envelope, Mo3EnvelopeFlags};
pub use header::{Mo3FileHeader, Mo3HeaderFlags};
pub use instrument::{Mo3Instrument, Mo3InstrumentFlags};
pub use lz::{LzDecodeError, Mo3Lz, UnpackedBuffer};
pub use module::{
    parse_module, Envelope, EnvelopeNode, Instrument, Mo3Error, ModType, Module, Pattern, RowEvent,
    Sample, SampleMapEntry,
};
pub use pattern::EffectCmd;
pub use sample::{Mo3Sample, Mo3SampleFlags};

/// The MO3 magic bytes: "MO3".
pub const MO3_MAGIC: [u8; 3] = *b"MO3";
/// Upper bound on the unpacked music-data size (safeguard against the LZ
/// window blowing up a few dozen bytes into gigabyte ranges).
/// ref: Load_mo3.cpp:810
pub const MAX_MUSIC_SIZE: u32 = 0x2000_0000;
