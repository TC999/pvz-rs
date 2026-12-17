//! MO3 sample header (41 bytes).
//! ref: struct MO3Sample (Load_mo3.cpp:266-351)

use crate::cursor::Cursor;

/// Bit flags in `Mo3Sample::flags`.
/// ref: enum MO3SampleFlags (Load_mo3.cpp:268-283)
pub struct Mo3SampleFlags;
impl Mo3SampleFlags {
    pub const SMP16_BIT: u16 = 0x0001;
    pub const SMP_LOOP: u16 = 0x0010;
    pub const SMP_PINGPONG_LOOP: u16 = 0x0020;
    pub const SMP_SUSTAIN: u16 = 0x0100;
    pub const SMP_SUSTAIN_PINGPONG: u16 = 0x0200;
    pub const SMP_STEREO: u16 = 0x0400;
    /// MPEG 1.0 / 2.0 / 2.5 sample.
    pub const SMP_COMPRESSION_MPEG: u16 = 0x1000;
    /// Ogg sample.
    pub const SMP_COMPRESSION_OGG: u16 = 0x1000 | 0x2000;
    /// Ogg sample with shared vorbis header.
    pub const SMP_SHARED_OGG: u16 = 0x1000 | 0x2000 | 0x4000;
    /// Deltas + compression.
    pub const SMP_DELTA_COMPRESSION: u16 = 0x2000;
    /// Delta prediction + compression.
    pub const SMP_DELTA_PREDICTION: u16 = 0x4000;
    /// OPL patch data.
    pub const SMP_OPL_INSTRUMENT: u16 = 0x8000;
    /// Mask selecting the compression codec bits.
    pub const SMP_COMPRESSION_MASK: u16 = 0xF000;
}

/// 41-byte MO3 sample header.
/// ref: struct MO3Sample (Load_mo3.cpp:266-351)
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mo3Sample {
    /// Frequency in S3M and IT, finetune (0..255) in MOD/MTM/XM.
    pub freq_finetune: u32,
    pub transpose: i8,
    pub default_volume: u8, // 0..64
    pub panning: u16,       // 0..256 if enabled, 0xFFFF otherwise
    pub length: u32,
    pub loop_start: u32,
    pub loop_end: u32,
    pub flags: u16,
    pub vib_type: u8,
    pub vib_sweep: u8,
    pub vib_depth: u8,
    pub vib_rate: u8,
    /// 0..64 in IT; in XM this is the instrument number.
    pub global_vol: u8,
    pub sustain_start: u32,
    pub sustain_end: u32,
    /// Negative => duplicate of sample (this + offset).
    pub compressed_size: i32,
    /// MP3: skip first n bytes of decoded output. Ogg: shared Ogg header size.
    pub encoder_delay: u16,
}

impl Mo3Sample {
    /// ref: MPT_BINARY_STRUCT(MO3Sample, 41)
    pub const SIZE: usize = 41;

    pub fn parse(cur: &mut Cursor) -> Option<Self> {
        Some(Mo3Sample {
            freq_finetune: cur.read_u32_le()?,
            transpose: cur.read_i8()?,
            default_volume: cur.read_u8()?,
            panning: cur.read_u16_le()?,
            length: cur.read_u32_le()?,
            loop_start: cur.read_u32_le()?,
            loop_end: cur.read_u32_le()?,
            flags: cur.read_u16_le()?,
            vib_type: cur.read_u8()?,
            vib_sweep: cur.read_u8()?,
            vib_depth: cur.read_u8()?,
            vib_rate: cur.read_u8()?,
            global_vol: cur.read_u8()?,
            sustain_start: cur.read_u32_le()?,
            sustain_end: cur.read_u32_le()?,
            compressed_size: cur.read_i32_le()?,
            encoder_delay: cur.read_u16_le()?,
        })
    }

    #[inline]
    pub fn compression(&self) -> u16 {
        self.flags & Mo3SampleFlags::SMP_COMPRESSION_MASK
    }
}
