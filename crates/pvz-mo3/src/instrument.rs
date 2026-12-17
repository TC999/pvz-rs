//! MO3 instrument header (826 bytes).
//! ref: struct MO3Instrument (Load_mo3.cpp:157-263)

use crate::cursor::Cursor;
use crate::envelope::Mo3Envelope;

/// Bit flags in `Mo3Instrument::flags`.
/// ref: enum MO3InstrumentFlags (Load_mo3.cpp:159-163)
pub struct Mo3InstrumentFlags;
impl Mo3InstrumentFlags {
    pub const PLAY_ON_MIDI: u32 = 0x01;
    pub const MUTE: u32 = 0x02;
}

/// XM instrument auto-vibrato settings (applies to all samples of the instr.).
/// ref: struct XMVibratoSettings (Load_mo3.cpp:170-176)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Mo3XmVibrato {
    pub vtype: u8,
    pub sweep: u8,
    pub depth: u8,
    pub rate: u8,
}

/// 826-byte MO3 instrument header.
/// ref: struct MO3Instrument (Load_mo3.cpp:157-263)
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mo3Instrument {
    pub flags: u32,
    pub sample_map: [[u16; 2]; 120], // (note_map, sample) pairs
    pub vol_env: Mo3Envelope,
    pub pan_env: Mo3Envelope,
    pub pitch_env: Mo3Envelope,
    pub vibrato: Mo3XmVibrato, // XM
    pub fade_out: u16,
    pub midi_channel: u8,
    pub midi_bank: u8,
    pub midi_patch: u8,
    pub midi_bend: u8,
    pub global_vol: u8, // 0..128
    pub panning: u16,   // 0..256 if enabled, 0xFFFF otherwise
    pub nna: u8,
    pub pps: u8,
    pub ppc: u8,
    pub dct: u8,
    pub dca: u8,
    pub vol_swing: u16, // 0..100
    pub pan_swing: u16, // 0..256
    pub cutoff: u8,     // 0..127, +128 if enabled
    pub resonance: u8,  // 0..127, +128 if enabled
}

impl Mo3Instrument {
    /// ref: MPT_BINARY_STRUCT(MO3Instrument, 826)
    pub const SIZE: usize = 826;

    pub fn parse(cur: &mut Cursor) -> Option<Self> {
        let flags = cur.read_u32_le()?;
        let mut sample_map = [[0u16; 2]; 120];
        for s in sample_map.iter_mut() {
            s[0] = cur.read_u16_le()?;
            s[1] = cur.read_u16_le()?;
        }
        let vol_env = Mo3Envelope::parse(cur)?;
        let pan_env = Mo3Envelope::parse(cur)?;
        let pitch_env = Mo3Envelope::parse(cur)?;
        let vibrato = Mo3XmVibrato {
            vtype: cur.read_u8()?,
            sweep: cur.read_u8()?,
            depth: cur.read_u8()?,
            rate: cur.read_u8()?,
        };
        let fade_out = cur.read_u16_le()?;
        let midi_channel = cur.read_u8()?;
        let midi_bank = cur.read_u8()?;
        let midi_patch = cur.read_u8()?;
        let midi_bend = cur.read_u8()?;
        let global_vol = cur.read_u8()?;
        let panning = cur.read_u16_le()?;
        let nna = cur.read_u8()?;
        let pps = cur.read_u8()?;
        let ppc = cur.read_u8()?;
        let dct = cur.read_u8()?;
        let dca = cur.read_u8()?;
        let vol_swing = cur.read_u16_le()?;
        let pan_swing = cur.read_u16_le()?;
        let cutoff = cur.read_u8()?;
        let resonance = cur.read_u8()?;
        Some(Mo3Instrument {
            flags,
            sample_map,
            vol_env,
            pan_env,
            pitch_env,
            vibrato,
            fade_out,
            midi_channel,
            midi_bank,
            midi_patch,
            midi_bend,
            global_vol,
            panning,
            nna,
            pps,
            ppc,
            dct,
            dca,
            vol_swing,
            pan_swing,
            cutoff,
            resonance,
        })
    }

    #[inline]
    pub fn has_flag(&self, flag: u32) -> bool {
        self.flags & flag != 0
    }
}
