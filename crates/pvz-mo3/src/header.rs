//! The 422-byte MO3 module header (music data header).
//! ref: struct MO3FileHeader (Load_mo3.cpp:67-109)

use crate::cursor::Cursor;

/// Bit flags in `Mo3FileHeader::flags`.
/// ref: enum MO3HeaderFlags (Load_mo3.cpp:69-88)
pub struct Mo3HeaderFlags;
impl Mo3HeaderFlags {
    pub const LINEAR_SLIDES: u32 = 0x0001;
    pub const IS_S3M: u32 = 0x0002;
    pub const S3M_FAST_SLIDES: u32 = 0x0004;
    /// Not XM; if none of S3M/MOD/IT set, it is an MTM.
    pub const IS_MTM: u32 = 0x0008;
    pub const S3M_AMIGA_LIMITS: u32 = 0x0010;
    pub const IS_MOD: u32 = 0x0080;
    pub const IS_IT: u32 = 0x0100;
    pub const INSTRUMENT_MODE: u32 = 0x0200;
    pub const IT_COMPAT_GXX: u32 = 0x0400;
    pub const IT_OLD_FX: u32 = 0x0800;
    pub const MODPLUG_MODE: u32 = 0x0001_0000;
    /// Always set; internal BASS flag to designate modules.
    pub const UNKNOWN: u32 = 0x0002_0000;
    pub const MOD_VBLANK: u32 = 0x0008_0000;
    pub const HAS_PLUGINS: u32 = 0x0010_0000;
    pub const EXT_FILTER_RANGE: u32 = 0x0020_0000;
}

/// 422-byte MO3 module header, read straight off the unpacked music chunk.
/// ref: struct MO3FileHeader (Load_mo3.cpp:67-109)
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mo3FileHeader {
    pub num_channels: u8, // 1..=64
    pub num_orders: u16,
    pub restart_pos: u16,
    pub num_patterns: u16,
    pub num_tracks: u16,
    pub num_instruments: u16,
    pub num_samples: u16,
    pub default_speed: u8,
    pub default_tempo: u8,
    pub flags: u32,
    pub global_vol: u8,       // 0..128 (IT), 0..64 (S3M)
    pub pan_separation: u8,   // 0..128 (IT)
    pub sample_volume: i8,    // only used in IT
    pub chn_volume: [u8; 64], // 0..64
    pub chn_pan: [u8; 64],    // 0..256, 127 = surround
    pub sfx_macros: [u8; 16],
    pub fixed_macros: [[u8; 2]; 128],
}

impl Mo3FileHeader {
    /// Serialized size in bytes.
    /// ref: MPT_BINARY_STRUCT(MO3FileHeader, 422)
    pub const SIZE: usize = 422;

    /// Parse from a cursor; consumes exactly SIZE bytes on success.
    pub fn parse(cur: &mut Cursor) -> Option<Self> {
        // Scalar fields first, then the fixed-size arrays (layout order of
        // struct MO3FileHeader, Load_mo3.cpp:90-106).
        let num_channels = cur.read_u8()?;
        let num_orders = cur.read_u16_le()?;
        let restart_pos = cur.read_u16_le()?;
        let num_patterns = cur.read_u16_le()?;
        let num_tracks = cur.read_u16_le()?;
        let num_instruments = cur.read_u16_le()?;
        let num_samples = cur.read_u16_le()?;
        let default_speed = cur.read_u8()?;
        let default_tempo = cur.read_u8()?;
        let flags = cur.read_u32_le()?;
        let global_vol = cur.read_u8()?;
        let pan_separation = cur.read_u8()?;
        let sample_volume = cur.read_i8()?;

        let mut chn_volume = [0u8; 64];
        for v in chn_volume.iter_mut() {
            *v = cur.read_u8()?;
        }
        let mut chn_pan = [0u8; 64];
        for v in chn_pan.iter_mut() {
            *v = cur.read_u8()?;
        }
        let mut sfx_macros = [0u8; 16];
        for v in sfx_macros.iter_mut() {
            *v = cur.read_u8()?;
        }
        let mut fixed_macros = [[0u8; 2]; 128];
        for m in fixed_macros.iter_mut() {
            m[0] = cur.read_u8()?;
            m[1] = cur.read_u8()?;
        }
        Some(Mo3FileHeader {
            num_channels,
            num_orders,
            restart_pos,
            num_patterns,
            num_tracks,
            num_instruments,
            num_samples,
            default_speed,
            default_tempo,
            flags,
            global_vol,
            pan_separation,
            sample_volume,
            chn_volume,
            chn_pan,
            sfx_macros,
            fixed_macros,
        })
    }

    #[inline]
    pub fn has_flag(&self, flag: u32) -> bool {
        self.flags & flag != 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cursor::Cursor;

    #[test]
    fn size_is_422() {
        assert_eq!(Mo3FileHeader::SIZE, 422);
    }

    #[test]
    fn parse_roundtrip_preserves_fields() {
        // A hand-built 422-byte header with recognizable values, in the
        // exact struct order: scalars then arrays.
        let mut full: Vec<u8> = Vec::with_capacity(422);
        full.push(6); // num_channels
        full.extend_from_slice(&8u16.to_le_bytes()); // num_orders
        full.extend_from_slice(&2u16.to_le_bytes()); // restart_pos
        full.extend_from_slice(&4u16.to_le_bytes()); // num_patterns
        full.extend_from_slice(&3u16.to_le_bytes()); // num_tracks
        full.extend_from_slice(&1u16.to_le_bytes()); // num_instruments
        full.extend_from_slice(&2u16.to_le_bytes()); // num_samples
        full.push(7); // default_speed
        full.push(125); // default_tempo
        full.extend_from_slice(
            &(Mo3HeaderFlags::IS_IT | Mo3HeaderFlags::LINEAR_SLIDES).to_le_bytes(),
        );
        full.push(128); // global_vol
        full.push(128); // pan_separation
        full.push(-5i8 as u8); // sample_volume
        for i in 0..64 {
            full.push(i);
        }
        for i in 0..64 {
            full.push(128u8.wrapping_sub(i as u8));
        }
        full.extend_from_slice(&[0u8; 16]); // sfx_macros
        for _ in 0..128 {
            full.extend_from_slice(&[0xAA, 0xBB]);
        }
        assert_eq!(full.len(), 422);

        let mut cur = Cursor::new(&full);
        let h = Mo3FileHeader::parse(&mut cur).expect("parse");
        assert_eq!(h.num_channels, 6);
        assert_eq!(h.num_orders, 8);
        assert_eq!(h.restart_pos, 2);
        assert_eq!(h.num_patterns, 4);
        assert_eq!(h.num_tracks, 3);
        assert_eq!(h.num_instruments, 1);
        assert_eq!(h.num_samples, 2);
        assert_eq!(h.default_speed, 7);
        assert_eq!(h.default_tempo, 125);
        assert!(h.has_flag(Mo3HeaderFlags::IS_IT));
        assert!(h.has_flag(Mo3HeaderFlags::LINEAR_SLIDES));
        assert!(!h.has_flag(Mo3HeaderFlags::IS_S3M));
        assert_eq!(h.global_vol, 128);
        assert_eq!(h.pan_separation, 128);
        assert_eq!(h.sample_volume, -5);
        assert_eq!(h.chn_volume[1], 1);
        assert_eq!(h.chn_pan[63], 128u8.wrapping_sub(63));
        assert_eq!(h.fixed_macros[127], [0xAA, 0xBB]);
        assert_eq!(cur.position(), 422);
    }

    #[test]
    fn parse_short_input_fails() {
        let mut cur = Cursor::new(&[0u8; 20]);
        assert!(Mo3FileHeader::parse(&mut cur).is_none());
    }
}
