//! MO3 pattern command mapping (effTrans) and per-track event parsing.
//!
//! ref: Load_mo3.cpp:1002-1290 (the command table and the pattern decode loop).

use crate::cursor::Cursor;
use crate::module::{ModType, RowEvent};

/// Build a little-endian u32 from a 4-char magic.
pub(crate) const fn magic_le(s: &[u8; 4]) -> u32 {
    u32::from_le_bytes(*s)
}

/// Standardized effect command. Values are the normalized form of the MO3
/// pattern command (the target of the effTrans table). RowEvent::cmd stores
/// one of these so downstream playback can interpret the event without the raw
/// MO3 number.
/// ref: CMD_* constants (Snd_defs.h), Load_mo3.cpp:1067-1084
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum EffectCmd {
    #[default]
    None,
    Arpeggio,
    PortamentoUp,
    PortamentoDown,
    TonePortamento,
    Vibrato,
    TonePortaVol,
    VibratoVol,
    Tremolo,
    Panning8,
    Offset,
    VolumeSlide,
    PositionJump,
    Volume,
    PatternBreak,
    ModCmdEx,
    Tempo,
    Tremor,
    GlobalVolume,
    GlobalVolSlide,
    KeyOff,
    SetEnvelopePosition,
    PanningSlide,
    Retrig,
    XFinePortaUpDown,
    Speed,
    FineVibrato,
    ChannelVolume,
    ChannelVolSlide,
    S3mCmdEx,
    Panbrello,
    Midi,
    Dummy,
    XParam,
    SmoothMidi,
    DelayCut,
    FineTune,
    FineTuneSmooth,
}

/// The effTrans lookup table, indexed directly by the MO3 command number
/// (0x00..0x39). Entries for commands handled specially elsewhere (note /
/// instrument) are None.
/// ref: Load_mo3.cpp:1067-1084
pub(crate) const EFF_TRANS: [EffectCmd; 0x3A] = {
    use EffectCmd::*;
    [
        None,
        None,
        None, // 0x00..0x02 (note/instr handled separately)
        Arpeggio,
        PortamentoUp,
        PortamentoDown,
        TonePortamento,
        Vibrato,
        TonePortaVol,
        VibratoVol,
        Tremolo,
        Panning8,
        Offset,
        VolumeSlide,
        PositionJump,
        Volume,
        PatternBreak,
        ModCmdEx,
        Tempo,
        Tremor,
        None, // 0x14 volslide (vol column)
        None, // 0x15 volslide (vol column)
        GlobalVolume,
        GlobalVolSlide,
        KeyOff,
        SetEnvelopePosition,
        PanningSlide,
        None, // 0x1B pan slide (vol column)
        Retrig,
        XFinePortaUpDown,
        XFinePortaUpDown,
        None, // 0x1F vibrato speed (vol column)
        None, // 0x20 vibrato depth (vol column)
        Speed,
        VolumeSlide,
        PortamentoDown,
        PortamentoUp,
        Tremor,
        Retrig,
        FineVibrato,
        ChannelVolume,
        ChannelVolSlide,
        PanningSlide,
        S3mCmdEx,
        Tempo,
        GlobalVolSlide,
        Panbrello,
        Midi,
        None,  // 0x30 IT vol column
        None,  // 0x31 IT vol column
        None,  // 0x32 IT vol column
        Dummy, // 0x33
        None,  // 0x34 IT vol column
        XParam,
        SmoothMidi,
        DelayCut,
        FineTune,
        FineTuneSmooth,
    ]
};

/// Note offsets per format; note >= 120 becomes a special marker.
/// ref: Load_mo3.cpp:1086-1090
fn note_offset(mpt: ModType) -> u8 {
    match mpt {
        ModType::It => 1,
        ModType::Mtm => 14,
        _ => 13,
    }
}

/// Decode a single track into `num_rows` row events for one channel.
/// ref: Load_mo3.cpp:1108-1289
pub(crate) fn parse_pattern_events(
    track: &[u8],
    num_rows: u16,
    _num_channels: u8,
    mod_type: ModType,
) -> Vec<RowEvent> {
    let mut cur = Cursor::new(track);
    let mut rows: Vec<RowEvent> = vec![RowEvent::default(); num_rows as usize];
    let mut row = 0usize;
    let offset = note_offset(mod_type);

    while row < num_rows as usize {
        let Some(b) = cur.read_u8() else { break };
        if b == 0 {
            break;
        }
        let num_cmds = b & 0x0F;
        let rep = (b >> 4) as usize;
        let mut ev = RowEvent::default();

        for _ in 0..num_cmds {
            let (Some(cmd0), Some(cmd1)) = (cur.read_u8(), cur.read_u8()) else {
                break;
            };
            match cmd0 {
                0x01 => {
                    // Note.
                    let raw = cmd1;
                    let note = if raw < 120 {
                        Some(raw.wrapping_add(offset))
                    } else if raw == 0xFF {
                        Some(0xFF) // key off
                    } else if raw == 0xFE {
                        Some(0xFE) // note cut
                    } else {
                        Some(0xFD) // note fade
                    };
                    ev.note = note;
                }
                0x02 => {
                    // Instrument (1-based).
                    ev.instr = Some(cmd1.wrapping_add(1));
                }
                0x0F if cmd1 <= 64 => {
                    // Volume -> volume column where possible.
                    ev.volcmd = Some(0);
                    ev.vol = Some(cmd1);
                }
                0x10 => {
                    // Pattern break: parameter is BCD for every type but IT.
                    // ref: Load_mo3.cpp:1199-1204
                    let param = if mod_type == ModType::It {
                        cmd1
                    } else {
                        ((cmd1 >> 4) * 10) + (cmd1 & 0x0F)
                    };
                    ev.cmd = Some(EffectCmd::PatternBreak);
                    ev.param = Some(param);
                }
                0x12 => {
                    // Combined tempo / speed: below 0x20 it is a speed change.
                    // ref: Load_mo3.cpp:1205-1208
                    ev.cmd = Some(if cmd1 < 0x20 {
                        EffectCmd::Speed
                    } else {
                        EffectCmd::Tempo
                    });
                    ev.param = Some(cmd1);
                }
                other if (other as usize) < EFF_TRANS.len() => {
                    ev.cmd = Some(EFF_TRANS[other as usize]);
                    ev.param = Some(cmd1);
                }
                _ => {}
            }
        }

        let target = (row + rep).min(num_rows as usize);
        while row < target {
            rows[row] = ev;
            row += 1;
        }
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xm_pattern_break_parameter_is_bcd() {
        // one row (rep = 1), one command: effect 0x10 (pattern break), param 0x10.
        let track = [0x11u8, 0x10, 0x10, 0x00];
        let xm = parse_pattern_events(&track, 1, 1, ModType::Xm);
        assert_eq!(xm[0].cmd, Some(EffectCmd::PatternBreak));
        assert_eq!(xm[0].param, Some(10), "0x10 BCD is row 10 in XM");
        let it = parse_pattern_events(&track, 1, 1, ModType::It);
        assert_eq!(it[0].param, Some(16), "IT parameters stay hex");
    }

    #[test]
    fn combined_tempo_speed_splits_on_the_0x20_boundary() {
        let speed = parse_pattern_events(&[0x11, 0x12, 0x10, 0x00], 1, 1, ModType::Xm);
        assert_eq!(speed[0].cmd, Some(EffectCmd::Speed));
        assert_eq!(speed[0].param, Some(0x10));
        let tempo = parse_pattern_events(&[0x11, 0x12, 0x80, 0x00], 1, 1, ModType::Xm);
        assert_eq!(tempo[0].cmd, Some(EffectCmd::Tempo));
        assert_eq!(tempo[0].param, Some(0x80));
    }
}
