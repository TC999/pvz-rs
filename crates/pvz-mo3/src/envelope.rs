//! MO3 envelope (volume / pan / pitch).
//! ref: struct MO3Envelope (Load_mo3.cpp:112-154)

use crate::cursor::Cursor;

/// Bit flags in `Mo3Envelope::flags`.
/// ref: enum MO3EnvelopeFlags (Load_mo3.cpp:114-120)
pub struct Mo3EnvelopeFlags;
impl Mo3EnvelopeFlags {
    pub const ENABLED: u8 = 0x01;
    pub const SUSTAIN: u8 = 0x02;
    pub const LOOP: u8 = 0x04;
    pub const FILTER: u8 = 0x10;
    pub const CARRY: u8 = 0x20;
}

/// 106-byte MO3 envelope. `points[i] = (tick, value)`.
/// ref: struct MO3Envelope (Load_mo3.cpp:112-154)
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mo3Envelope {
    pub flags: u8,
    pub num_nodes: u8,
    pub sustain_start: u8,
    pub sustain_end: u8,
    pub loop_start: u8,
    pub loop_end: u8,
    pub points: [[i16; 2]; 25],
}

impl Mo3Envelope {
    /// ref: MPT_BINARY_STRUCT(MO3Envelope, 106)
    pub const SIZE: usize = 106;

    pub fn parse(cur: &mut Cursor) -> Option<Self> {
        let mut points = [[0i16; 2]; 25];
        for p in points.iter_mut() {
            p[0] = cur.read_i16_le()?;
            p[1] = cur.read_i16_le()?;
        }
        Some(Mo3Envelope {
            flags: cur.read_u8()?,
            num_nodes: cur.read_u8()?,
            sustain_start: cur.read_u8()?,
            sustain_end: cur.read_u8()?,
            loop_start: cur.read_u8()?,
            loop_end: cur.read_u8()?,
            points,
        })
    }
}
