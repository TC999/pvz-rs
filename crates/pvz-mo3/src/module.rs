//! In-memory module representation and the MO3 assembly pipeline (ReadMO3).
//!
//! Faithful port of CSoundFile::ReadMO3 (Load_mo3.cpp:838-2041). The module
//! model is independent Rust data (not a copy of OpenMPT's CSoundFile /
//! ModSample / ModCommand): MO3 binary structures from the sibling modules are
//! projected into these types. Sample decoding is kept separate from playback;
//! lossy codecs (Ogg/MP3) are behind a decoder seam (phase-3 wiring).

use crate::container::Mo3ContainerHeader;
use crate::cursor::Cursor;
use crate::envelope::Mo3Envelope;
use crate::header::{Mo3FileHeader, Mo3HeaderFlags};
use crate::instrument::Mo3Instrument;
use crate::sample::{Mo3Sample, Mo3SampleFlags};

use crate::pattern::{parse_pattern_events, EffectCmd};

const ID_VERS: u32 = crate::pattern::magic_le(b"VERS");
const ID_PRHI: u32 = crate::pattern::magic_le(b"PRHI");

/// Top-level parse/load error.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Mo3Error {
    /// Invalid container magic / size / version.
    BadContainer,
    /// Decompressing the music chunk failed.
    Lz(crate::lz::LzDecodeError),
    /// Music chunk ended while reading a header.
    Truncated,
    /// A field hit its format limit (channels/orders/instruments/samples...).
    Limit(&'static str),
    /// Sample uses a codec that is not wired in yet (Ogg/MP3/OPL...).
    UnsupportedCodec(u16),
}

impl From<crate::lz::LzDecodeError> for Mo3Error {
    fn from(e: crate::lz::LzDecodeError) -> Self {
        Mo3Error::Lz(e)
    }
}

impl std::fmt::Display for Mo3Error {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Mo3Error::BadContainer => write!(f, "invalid MO3 container"),
            Mo3Error::Lz(e) => write!(f, "MO3 LZ: {e}"),
            Mo3Error::Truncated => write!(f, "truncated MO3 music chunk"),
            Mo3Error::Limit(what) => write!(f, "MO3 limit exceeded: {what}"),
            Mo3Error::UnsupportedCodec(c) => write!(f, "unsupported MO3 sample codec 0x{c:04X}"),
        }
    }
}

impl std::error::Error for Mo3Error {}

/// Original module type (drives how fields are interpreted).
/// ref: MODTYPE (Snd_defs.h:83) - only the subset MO3 can produce.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ModType {
    #[default]
    Xm,
    It,
    S3m,
    Mod,
    Mtm,
}

impl ModType {
    /// ref: Load_mo3.cpp:890-898 (IT > S3M > MOD > MTM > XM)
    fn from_flags(flags: u32) -> ModType {
        if flags & Mo3HeaderFlags::IS_IT != 0 {
            ModType::It
        } else if flags & Mo3HeaderFlags::IS_S3M != 0 {
            ModType::S3m
        } else if flags & Mo3HeaderFlags::IS_MOD != 0 {
            ModType::Mod
        } else if flags & Mo3HeaderFlags::IS_MTM != 0 {
            ModType::Mtm
        } else {
            ModType::Xm
        }
    }
}

/// Envelope node (tick, value 0..64).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EnvelopeNode {
    pub tick: u16,
    pub value: u8,
}

/// Volume / pan / pitch envelope.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Envelope {
    pub enabled: bool,
    pub sustain: bool,
    pub r#loop: bool,
    pub filter: bool,
    pub carry: bool,
    pub sustain_start: u8,
    pub sustain_end: u8,
    pub loop_start: u8,
    pub loop_end: u8,
    pub nodes: Vec<EnvelopeNode>,
}

/// A note-map / sample pair per key (120 keys for IT/S3M/XM sample modes).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SampleMapEntry {
    /// OpenMPT note number that selects this entry (NOTE_MIN = 1).
    pub note: u16,
    /// Raw MO3 sample number, 0-based; `Module::samples` is 1-based.
    pub sample: u16,
}

/// Instrument: note->sample mapping + envelopes + MIDI/pan/filter settings.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Instrument {
    pub name: String,
    pub filename: String,
    pub sample_map: Vec<SampleMapEntry>,
    pub vol_env: Envelope,
    pub pan_env: Envelope,
    pub pitch_env: Envelope,
    pub fade_out: u16,
    pub nna: u8,
    pub pps: u8,
    pub ppc: u8,
    pub dct: u8,
    pub dca: u8,
    pub global_vol: u8,
    pub panning: Option<u16>, // Some(0..=256) when panning is used
    pub vol_swing: u8,
    pub pan_swing: u8,
    pub cutoff: Option<u8>, // Some when filter enabled
    pub resonance: Option<u8>,
    pub midi_channel: u8,
    pub midi_bank: Option<u8>,
    pub midi_patch: Option<u8>,
    pub midi_bend: u8,
}

/// Sample: header + decoded PCM (None until the data pass).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Sample {
    pub name: String,
    pub filename: String,
    /// Effective middle-C sample rate in Hz, after folding in the format's
    /// finetune/transpose (see `convert_sample`).
    pub c5_speed: u32,
    /// Raw transpose byte from the MO3 sample header; already folded into
    /// `c5_speed` for XM/MOD/MTM samples, kept for diagnostics.
    pub transpose: i8,
    pub default_volume: u16,
    pub panning: Option<u16>,
    pub length: u32,
    pub loop_start: u32,
    pub loop_end: u32,
    pub flags: u16,
    pub vib_type: u8,
    pub vib_sweep: u8,
    pub vib_depth: u8,
    pub vib_rate: u8,
    pub global_vol: u8,
    pub sustain_start: u32,
    pub sustain_end: u32,
    pub compressed_size: i32,
    pub encoder_delay: u16,
    /// Decoded interleaved PCM. 8-bit is widened to i16.
    pub data: Option<Vec<i16>>,
}

impl Sample {
    pub fn is_16bit(&self) -> bool {
        self.flags & Mo3SampleFlags::SMP16_BIT != 0
    }
    pub fn is_stereo(&self) -> bool {
        self.flags & Mo3SampleFlags::SMP_STEREO != 0
    }
    pub fn compression(&self) -> u16 {
        self.flags & Mo3SampleFlags::SMP_COMPRESSION_MASK
    }
    pub fn num_channels(&self) -> u8 {
        if self.is_stereo() {
            2
        } else {
            1
        }
    }
}

/// One decoded pattern row (a single channel's event).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RowEvent {
    pub note: Option<u8>,
    pub instr: Option<u8>,
    pub volcmd: Option<u8>,
    pub vol: Option<u8>,
    pub cmd: Option<EffectCmd>,
    pub param: Option<u8>,
}

/// A pattern: num_rows rows x num_channels channels.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Pattern {
    pub num_rows: u16,
    pub events: Vec<Vec<RowEvent>>, // events[channel][row]
}

/// Fully assembled module.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Module {
    pub mod_type: ModType,
    pub num_channels: u8,
    pub restart_pos: u16,
    pub num_instruments: u16,
    pub num_samples: u16,
    pub default_speed: u8,
    pub default_tempo: u8,
    pub song_name: String,
    pub message: String,
    pub orders: Vec<u8>,
    pub patterns: Vec<Pattern>,
    pub instruments: Vec<Instrument>,
    pub samples: Vec<Sample>,
    pub linear_slides: bool,
    pub s3m_amiga_limits: bool,
    pub s3m_fast_slides: bool,
    pub it_old_effects: bool,
    pub it_compat_gxx: bool,
    pub ext_filter_range: bool,
    pub mod_vblank: bool,
    pub default_global_volume: u16,
    pub sample_preamp: u32,
    pub rows_per_beat: u8,
    pub rows_per_measure: u8,
    pub made_with_tracker: String,
}

/// Parse a complete MO3 file (container + music chunk + sample data).
/// ref: CSoundFile::ReadMO3 (Load_mo3.cpp:838-2041)
pub fn parse_module(bytes: &[u8]) -> Result<Module, Mo3Error> {
    let mut cur = Cursor::new(bytes);
    let container = Mo3ContainerHeader::parse(&mut cur).ok_or(Mo3Error::Truncated)?;
    if !container.validate() {
        return Err(Mo3Error::BadContainer);
    }
    let version = container.version;

    // v>=5 stores the compressed music-chunk size right after the container.
    let mut compressed_size: Option<usize> = None;
    if version >= 5 {
        compressed_size = Some(cur.read_u32_le().ok_or(Mo3Error::Truncated)? as usize);
    }
    let lz_start = cur.position();

    // Decompress the music chunk.
    let reserve = 1024 * 1024;
    let lz_src = &bytes[lz_start..];
    let mut lz = crate::lz::Mo3Lz::new(lz_src, container.music_size as usize, reserve);
    let music = loop {
        lz.fill(container.music_size as usize)?;
        if lz.broken() {
            return Err(Mo3Error::Lz(crate::lz::LzDecodeError::Corrupt));
        }
        if lz.complete() {
            break lz.output().to_vec();
        }
        if lz.source_position() >= lz_src.len() {
            return Err(Mo3Error::Lz(crate::lz::LzDecodeError::Eof));
        }
    };
    let lz_consumed = lz.source_position();

    // Sample-data start inside the file:
    // - v>=5: 12-byte header (8 container + 4 compressed size) + compressed size
    // - v<5 : right after the LZ stream ends (SourcePosition).
    let sample_start = match compressed_size {
        Some(cs) => lz_start + cs,
        None => lz_start + lz_consumed,
    };

    let mut mc = Cursor::new(&music);
    let song_name = read_null(&mut mc, 4096).ok_or(Mo3Error::Truncated)?;
    let song_message = read_null(&mut mc, 65536).ok_or(Mo3Error::Truncated)?;

    let header = Mo3FileHeader::parse(&mut mc).ok_or(Mo3Error::Truncated)?;
    if header.num_channels == 0
        || header.num_channels > 64
        || header.restart_pos > header.num_orders
        || header.num_instruments >= 256
        || header.num_samples >= 4000
    {
        return Err(Mo3Error::Limit("header"));
    }

    let mod_type = ModType::from_flags(header.flags);
    let linear_slides = header.has_flag(Mo3HeaderFlags::LINEAR_SLIDES);
    let default_speed = if header.default_speed != 0 {
        header.default_speed
    } else {
        6
    };
    let default_tempo = if header.default_tempo != 0 {
        header.default_tempo
    } else {
        125
    };

    let default_global_volume = match mod_type {
        ModType::It => (header.global_vol.min(128) as u16) * 2,
        ModType::S3m => (header.global_vol.min(64) as u16) * 4,
        _ => 128,
    };
    let sample_preamp = if header.sample_volume < 0 {
        (header.sample_volume as i32 + 52) as u32
    } else {
        ((header.sample_volume as f64 * 3.1 / 20.0).exp()) as u32 + 51
    };

    // Order list (0xFF = separator, 0xFE = end).
    let mut orders = Vec::with_capacity(header.num_orders as usize);
    for _ in 0..header.num_orders {
        orders.push(mc.read_u8().ok_or(Mo3Error::Truncated)?);
    }

    // Track assignments for all patterns.
    let n_track_assign = (header.num_patterns as usize)
        .checked_mul(header.num_channels as usize)
        .and_then(|v| v.checked_mul(2))
        .ok_or(Mo3Error::Limit("track assign"))?;
    let track_assign = mc.read_bytes(n_track_assign).ok_or(Mo3Error::Truncated)?;
    let mut ta = Cursor::new(&track_assign);

    let n_pat_len = (header.num_patterns as usize)
        .checked_mul(2)
        .ok_or(Mo3Error::Limit("pattern length"))?;
    let pat_len = mc.read_bytes(n_pat_len).ok_or(Mo3Error::Truncated)?;
    let mut pl = Cursor::new(&pat_len);

    // Track data.
    let mut tracks: Vec<Vec<u8>> = Vec::with_capacity(header.num_tracks as usize);
    for _ in 0..header.num_tracks {
        let len = mc.read_u32_le().ok_or(Mo3Error::Truncated)? as usize;
        if len >= 0x20_0000 {
            return Err(Mo3Error::Limit("track size"));
        }
        tracks.push(mc.read_bytes(len).ok_or(Mo3Error::Truncated)?);
    }

    // Patterns.
    let mut patterns = Vec::with_capacity(header.num_patterns as usize);
    for _ in 0..header.num_patterns {
        let num_rows = pl.read_u16_le().ok_or(Mo3Error::Truncated)?;
        let mut events = vec![Vec::new(); header.num_channels as usize];
        for ev in events.iter_mut() {
            let track_index = ta.read_u16_le().ok_or(Mo3Error::Truncated)? as usize;
            if track_index >= tracks.len() {
                continue;
            }
            *ev = parse_pattern_events(
                &tracks[track_index],
                num_rows,
                header.num_channels,
                mod_type,
            );
        }
        patterns.push(Pattern { num_rows, events });
    }

    // Instruments.
    let is_sample_mode =
        mod_type != ModType::Xm && !header.has_flag(Mo3HeaderFlags::INSTRUMENT_MODE);
    let mut instruments = Vec::new();
    for _ in 1..=header.num_instruments {
        let name = read_null(&mut mc, 256).ok_or(Mo3Error::Truncated)?;
        let filename = if version >= 5 {
            read_null(&mut mc, 256).ok_or(Mo3Error::Truncated)?
        } else {
            String::new()
        };
        let ins = Mo3Instrument::parse(&mut mc).ok_or(Mo3Error::Truncated)?;
        if !is_sample_mode {
            instruments.push(convert_instrument(&ins, name, filename, mod_type));
        }
    }

    // Sample headers.
    let mut samples = Vec::with_capacity(header.num_samples as usize + 1);
    samples.push(Sample::default()); // slot 0 unused (1-based)
    let frequency_is_hertz = version >= 5 || !linear_slides;
    let mut shared_ogg: Vec<i16> = Vec::with_capacity(header.num_samples as usize + 1);
    shared_ogg.push(0);
    for _ in 1..=header.num_samples {
        let name = read_null(&mut mc, 256).ok_or(Mo3Error::Truncated)?;
        let filename = if version >= 5 {
            read_null(&mut mc, 256).ok_or(Mo3Error::Truncated)?
        } else {
            String::new()
        };
        let smp = Mo3Sample::parse(&mut mc).ok_or(Mo3Error::Truncated)?;
        let sh = if version >= 5 && smp.compression() == Mo3SampleFlags::SMP_SHARED_OGG {
            mc.read_i16_le().ok_or(Mo3Error::Truncated)?
        } else {
            0
        };
        shared_ogg.push(sh);
        samples.push(convert_sample(
            &smp,
            name,
            filename,
            mod_type,
            frequency_is_hertz,
        ));
    }

    // Post-header chunks (v>=5 metadata).
    let mut rows_per_beat = 0u8;
    let mut rows_per_measure = 0u8;
    let mut made_with_tracker = String::new();
    while mc.can_read(8) {
        let id = mc.read_u32_le().ok_or(Mo3Error::Truncated)?;
        let len = mc.read_u32_le().ok_or(Mo3Error::Truncated)? as usize;
        if len >= container.music_size as usize
            || (container.music_size as usize - len) < mc.position()
        {
            return Err(Mo3Error::Limit("chunk length"));
        }
        let chunk = mc.read_bytes(len).ok_or(Mo3Error::Truncated)?;
        match id {
            ID_VERS => {
                let mut cc = Cursor::new(&chunk);
                match mod_type {
                    ModType::It => {
                        let _cwtv = cc.read_u16_le();
                        let _cmwt = cc.read_u16_le();
                    }
                    ModType::S3m => {
                        let _cwtv = cc.read_u16_le();
                    }
                    ModType::Xm => {
                        let _ = read_upto(&mut cc, 32);
                    }
                    ModType::Mtm => {
                        if let Some(v) = cc.read_u8() {
                            made_with_tracker = format!("MultiTracker {}.{}", v >> 4, v & 0x0F);
                        }
                    }
                    _ => {}
                }
            }
            ID_PRHI => {
                let mut cc = Cursor::new(&chunk);
                rows_per_beat = cc.read_u8().unwrap_or(0);
                rows_per_measure = cc.read_u8().unwrap_or(0);
            }
            _ => {}
        }
    }

    let made_with_tracker = if made_with_tracker.is_empty() {
        format!("MO3 v{version}")
    } else {
        format!("MO3 v{version} ({made_with_tracker})")
    };

    let mut module = Module {
        mod_type,
        num_channels: header.num_channels,
        restart_pos: header.restart_pos,
        num_instruments: header.num_instruments,
        num_samples: header.num_samples,
        default_speed,
        default_tempo,
        song_name,
        message: song_message,
        orders,
        patterns,
        instruments,
        samples,
        linear_slides,
        s3m_amiga_limits: mod_type == ModType::S3m
            && header.has_flag(Mo3HeaderFlags::S3M_AMIGA_LIMITS),
        s3m_fast_slides: mod_type == ModType::S3m
            && header.has_flag(Mo3HeaderFlags::S3M_FAST_SLIDES),
        it_old_effects: mod_type == ModType::It && !header.has_flag(Mo3HeaderFlags::IT_OLD_FX),
        it_compat_gxx: mod_type == ModType::It && !header.has_flag(Mo3HeaderFlags::IT_COMPAT_GXX),
        ext_filter_range: header.has_flag(Mo3HeaderFlags::EXT_FILTER_RANGE),
        mod_vblank: header.has_flag(Mo3HeaderFlags::MOD_VBLANK),
        default_global_volume,
        sample_preamp,
        rows_per_beat,
        rows_per_measure,
        made_with_tracker,
    };

    // Sample data pass.
    decode_sample_data(bytes, sample_start, &header, version, &mut module)?;

    Ok(module)
}

/// Read a null-terminated string (consumes terminator).
fn read_null(cur: &mut Cursor, max: usize) -> Option<String> {
    cur.read_null_string(max)
}

/// Read up to n bytes as a (possibly truncated) string.
fn read_upto(cur: &mut Cursor, n: usize) -> Option<String> {
    let b = cur.read_bytes(n)?;
    Some(String::from_utf8_lossy(&b).into_owned())
}

/// Convert an MO3 instrument header into the module representation.
/// ref: MO3Instrument::ConvertToMPT (Load_mo3.cpp:195-260)
fn convert_instrument(
    ins: &Mo3Instrument,
    name: String,
    filename: String,
    mpt: ModType,
) -> Instrument {
    let mut sample_map = Vec::with_capacity(120);
    if mpt == ModType::Xm {
        for (i, sm) in ins.sample_map.iter().enumerate().take(96) {
            sample_map.push(SampleMapEntry {
                // Keyboard[i + 12] corresponds to note (i + 12) + NOTE_MIN.
                note: (i + 13) as u16,
                sample: sm[1],
            });
        }
    } else {
        for sm in &ins.sample_map {
            sample_map.push(SampleMapEntry {
                note: sm[0].wrapping_add(1),
                sample: sm[1],
            });
        }
    }
    let panning = if ins.panning <= 256 {
        Some(ins.panning)
    } else {
        None
    };
    Instrument {
        name,
        filename,
        sample_map,
        vol_env: convert_envelope(&ins.vol_env),
        pan_env: convert_envelope(&ins.pan_env),
        pitch_env: convert_envelope(&ins.pitch_env),
        fade_out: ins.fade_out,
        nna: ins.nna,
        pps: ins.pps,
        ppc: ins.ppc,
        dct: ins.dct,
        dca: ins.dca,
        global_vol: ins.global_vol,
        panning,
        vol_swing: ins.vol_swing.min(100) as u8,
        pan_swing: (ins.pan_swing.min(256) / 4) as u8,
        cutoff: if ins.cutoff & 0x80 != 0 {
            Some(ins.cutoff & 0x7F)
        } else {
            None
        },
        resonance: if ins.resonance & 0x80 != 0 {
            Some(ins.resonance & 0x7F)
        } else {
            None
        },
        midi_channel: ins.midi_channel,
        midi_bank: if ins.midi_bank < 128 {
            Some(ins.midi_bank + 1)
        } else {
            None
        },
        midi_patch: if ins.midi_patch < 128 {
            Some(ins.midi_patch + 1)
        } else {
            None
        },
        midi_bend: ins.midi_bend,
    }
}

/// Convert an MO3 envelope into the module representation.
/// ref: MO3Envelope::ConvertToMPT (Load_mo3.cpp:132-151)
fn convert_envelope(env: &Mo3Envelope) -> Envelope {
    use crate::envelope::Mo3EnvelopeFlags as F;
    let n = (env.num_nodes.min(25)) as usize;
    let mut nodes = Vec::with_capacity(n);
    let mut last_tick: i32 = -1;
    for pt in env.points.iter().take(n) {
        let tick = pt[0] as i32;
        let tick = if tick > last_tick {
            tick
        } else {
            last_tick + 1
        };
        last_tick = tick;
        nodes.push(EnvelopeNode {
            tick: tick as u16,
            value: pt[1].clamp(0, 64) as u8,
        });
    }
    Envelope {
        enabled: env.flags & F::ENABLED != 0,
        sustain: env.flags & F::SUSTAIN != 0,
        r#loop: env.flags & F::LOOP != 0,
        filter: env.flags & F::FILTER != 0,
        carry: env.flags & F::CARRY != 0,
        sustain_start: env.sustain_start,
        sustain_end: env.sustain_end,
        loop_start: env.loop_start,
        loop_end: env.loop_end,
        nodes,
    }
}

/// Effective middle-C sample rate in Hz.
///
/// MO3 stores a Hertz rate for IT/S3M (when v5+ or no linear slides) and a
/// finetune byte (+ transpose) for XM/MOD/MTM; the latter has to be folded
/// into a rate the same way OpenMPT does before playback can treat every
/// sample uniformly.
/// ref: Load_mo3.cpp:304-320, ModSample::TransposeToFrequency (ModSample.cpp:557)
fn effective_c5_speed(smp: &Mo3Sample, mpt: ModType, frequency_is_hertz: bool) -> u32 {
    match mpt {
        ModType::It | ModType::S3m => {
            if frequency_is_hertz {
                smp.freq_finetune
            } else {
                (8363.0 * 2f64.powf((smp.freq_finetune as i32 + 1408) as f64 / 1536.0)).round()
                    as u32
            }
        }
        _ => {
            // nFineTune = (int8)freqFinetune - 128 for every type but MTM.
            let fine =
                (smp.freq_finetune as u8).wrapping_sub(if mpt == ModType::Mtm { 0 } else { 128 })
                    as i8 as i32;
            let semis_x128 = smp.transpose as i32 * 128 + fine;
            (8363.0 * 2f64.powf(semis_x128 as f64 / 1536.0)).round() as u32
        }
    }
}

/// Convert an MO3 sample header into the module representation.
/// ref: MO3Sample::ConvertToMPT (Load_mo3.cpp:304-348)
fn convert_sample(
    smp: &Mo3Sample,
    name: String,
    filename: String,
    mpt: ModType,
    frequency_is_hertz: bool,
) -> Sample {
    let c5_speed = effective_c5_speed(smp, mpt, frequency_is_hertz);
    let panning = if smp.panning <= 256 {
        Some(smp.panning)
    } else {
        None
    };
    let global_vol = smp.global_vol;
    Sample {
        name,
        filename,
        c5_speed,
        transpose: smp.transpose,
        default_volume: (smp.default_volume.min(64) as u16) * 4,
        panning,
        length: smp.length,
        loop_start: smp.loop_start,
        loop_end: smp.loop_end,
        flags: smp.flags,
        vib_type: smp.vib_type,
        vib_sweep: smp.vib_sweep,
        vib_depth: smp.vib_depth,
        vib_rate: smp.vib_rate,
        global_vol,
        sustain_start: smp.sustain_start,
        sustain_end: smp.sustain_end,
        compressed_size: smp.compressed_size,
        encoder_delay: smp.encoder_delay,
        data: None,
    }
}

/// Decode all sample data.
/// ref: Load_mo3.cpp:1582-2041
fn decode_sample_data(
    bytes: &[u8],
    sample_start: usize,
    _header: &Mo3FileHeader,
    version: u8,
    module: &mut Module,
) -> Result<(), Mo3Error> {
    let mut cur = Cursor::with_pos(bytes, sample_start);
    // First pass: read chunks for compressed samples; uncompressed read inline.
    let mut chunks: Vec<Option<Vec<u8>>> = Vec::with_capacity(module.num_samples as usize + 1);
    chunks.push(None);
    for smp in 1..=module.num_samples as usize {
        let s = &module.samples[smp];
        if s.compression() == 0 && s.compressed_size == 0 {
            // Uncompressed: read directly.
            let sample = decode_uncompressed(&mut cur, s)?;
            module.samples[smp].data = Some(sample);
            chunks.push(None);
        } else if s.compressed_size > 0 {
            let chunk = cur
                .read_bytes(s.compressed_size as usize)
                .ok_or(Mo3Error::Truncated)?;
            chunks.push(Some(chunk));
        } else {
            chunks.push(None);
        }
    }
    // Second pass: compressed / duplicate / delta etc.
    for smp in 1..=module.num_samples as usize {
        let csize = module.samples[smp].compressed_size;
        if csize < 0 && (smp as i32 + csize) > 0 {
            // Duplicate another sample.
            // ref: Load_mo3.cpp:1625-1630 -> ModSample::CopyWaveform: the
            // waveform and its 16-bit/stereo format come from the source, and
            // the destination length grows to the source length when its own
            // header declared none.
            let src = (smp as i32 + csize) as usize;
            if src < module.samples.len() {
                let (src_data, src_len, src_flags) = {
                    let s = &module.samples[src];
                    (s.data.clone(), s.length, s.flags)
                };
                let fmt = Mo3SampleFlags::SMP16_BIT | Mo3SampleFlags::SMP_STEREO;
                let dst = &mut module.samples[smp];
                dst.data = src_data;
                dst.length = dst.length.max(src_len);
                dst.flags = (dst.flags & !fmt) | (src_flags & fmt);
            }
            continue;
        }
        let Some(chunk) = &chunks[smp] else { continue };
        if module.samples[smp].length == 0 {
            continue;
        }
        let comp = module.samples[smp].compression();
        let smp16 = module.samples[smp].is_16bit();
        let chans = module.samples[smp].num_channels() as usize;
        let length = module.samples[smp].length as usize;

        match comp {
            Mo3SampleFlags::SMP_DELTA_COMPRESSION => {
                if smp16 {
                    let mut out = vec![0i16; length.saturating_mul(chans)];
                    crate::delta::unpack_mo3_delta_16(&mut out, chunk, length, chans)
                        .map_err(|_| Mo3Error::Truncated)?;
                    module.samples[smp].data = Some(out);
                } else {
                    let mut out = vec![0i16; length.saturating_mul(chans)];
                    let mut tmp = vec![0i8; length.saturating_mul(chans)];
                    crate::delta::unpack_mo3_delta_8(&mut tmp, chunk, length, chans)
                        .map_err(|_| Mo3Error::Truncated)?;
                    for (i, t) in tmp.iter().enumerate() {
                        out[i] = (*t as i16) << 8;
                    }
                    module.samples[smp].data = Some(out);
                }
            }
            Mo3SampleFlags::SMP_DELTA_PREDICTION => {
                if smp16 {
                    let mut out = vec![0i16; length.saturating_mul(chans)];
                    crate::delta::unpack_mo3_delta_prediction_16(&mut out, chunk, length, chans)
                        .map_err(|_| Mo3Error::Truncated)?;
                    module.samples[smp].data = Some(out);
                } else {
                    let mut out = vec![0i16; length.saturating_mul(chans)];
                    let mut tmp = vec![0i8; length.saturating_mul(chans)];
                    crate::delta::unpack_mo3_delta_prediction_8(&mut tmp, chunk, length, chans)
                        .map_err(|_| Mo3Error::Truncated)?;
                    for (i, t) in tmp.iter().enumerate() {
                        out[i] = (*t as i16) << 8;
                    }
                    module.samples[smp].data = Some(out);
                }
            }
            Mo3SampleFlags::SMP_COMPRESSION_OGG => {
                // Ogg Vorbis: decode to i16, then clamp to the declared length.
                match crate::ogg::decode_ogg_to_i16(chunk, chans) {
                    Ok(mut out) => {
                        out.truncate(length.saturating_mul(chans));
                        module.samples[smp].data = Some(out);
                    }
                    Err(_) => module.samples[smp].data = None,
                }
            }
            Mo3SampleFlags::SMP_COMPRESSION_MPEG => {
                // MPEG (MP3): drop LAME info frame + trim encoder delay.
                match crate::mp3::decode_mp3_to_i16(chunk, module.samples[smp].encoder_delay) {
                    Ok(mut out) => {
                        out.truncate(length.saturating_mul(chans));
                        module.samples[smp].data = Some(out);
                    }
                    Err(_) => module.samples[smp].data = None,
                }
            }
            _ => {
                // OPL / shared Ogg not wired yet: left undecoded.
                module.samples[smp].data = None;
            }
        }
    }
    let _ = version;
    Ok(())
}

/// Read an uncompressed PCM sample (8/16-bit, LE, signed; mono or stereo split).
/// ref: SampleIO(...).ReadSample (Load_mo3.cpp:1606-1611)
fn decode_uncompressed(cur: &mut Cursor, s: &Sample) -> Result<Vec<i16>, Mo3Error> {
    let length = s.length as usize;
    let chans = s.num_channels() as usize;
    let n = length.saturating_mul(chans);
    if s.is_16bit() {
        let mut out = Vec::with_capacity(n);
        for _ in 0..n {
            out.push(cur.read_i16_le().ok_or(Mo3Error::Truncated)?);
        }
        Ok(out)
    } else {
        let mut out = Vec::with_capacity(n);
        for _ in 0..n {
            let b = cur.read_u8().ok_or(Mo3Error::Truncated)?;
            out.push((b as i8 as i16) << 8);
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Literal-only LZ encoding: first byte verbatim, then 8-literal groups of
    /// (control byte 0x00, 8 data bytes). Mirrors what the decoder consumes.
    fn encode_lz(data: &[u8]) -> Vec<u8> {
        let mut out = Vec::with_capacity(data.len() + 16);
        if data.is_empty() {
            return out;
        }
        out.push(data[0]);
        let mut i = 1usize;
        while i < data.len() {
            let group = (data.len() - i).min(8);
            out.push(0x00);
            for _ in 0..group {
                out.push(data[i]);
                i += 1;
            }
        }
        out
    }

    fn make_header() -> Vec<u8> {
        let mut h = Vec::with_capacity(422);
        h.push(1); // num_channels
        h.extend_from_slice(&1u16.to_le_bytes()); // num_orders
        h.extend_from_slice(&0u16.to_le_bytes()); // restart_pos
        h.extend_from_slice(&1u16.to_le_bytes()); // num_patterns
        h.extend_from_slice(&1u16.to_le_bytes()); // num_tracks
        h.extend_from_slice(&0u16.to_le_bytes()); // num_instruments
        h.extend_from_slice(&0u16.to_le_bytes()); // num_samples
        h.push(6); // default_speed
        h.push(125); // default_tempo
        h.extend_from_slice(&0u32.to_le_bytes()); // flags: XM
        h.push(128); // global_vol
        h.push(128); // pan_separation
        h.push(0i8 as u8); // sample_volume
        h.extend_from_slice(&[0u8; 64]); // chn_volume
        h.extend_from_slice(&[0u8; 64]); // chn_pan
        h.extend_from_slice(&[0u8; 16]); // sfx_macros
        h.extend_from_slice(&[0u8; 256]); // fixed_macros
        assert_eq!(h.len(), 422);
        h
    }

    /// Build a minimal XM MO3 (v0, no samples, 1 pattern, 1 row).
    fn build_minimal_mo3() -> Vec<u8> {
        let mut music: Vec<u8> = Vec::new();
        music.extend_from_slice(b"test\0".as_slice()); // song name
        music.push(0); // empty message
        music.extend_from_slice(&make_header());
        music.push(0); // order[0] = 0
        music.extend_from_slice(&[0u8, 0]); // track assignment: pattern0/ch0 -> track 0
        music.extend_from_slice(&1u16.to_le_bytes()); // pattern 0 length = 1 row
        music.extend_from_slice(&1u32.to_le_bytes()); // track 0 length
        music.push(0x00); // track 0 data: empty event (end marker)

        let lz = encode_lz(&music);

        let mut file = Vec::new();
        file.extend_from_slice(b"MO3"); // magic
        file.push(0); // version (v<5)
        file.extend_from_slice(&(music.len() as u32).to_le_bytes()); // music_size
        file.extend_from_slice(&lz);
        file
    }

    #[test]
    fn parse_minimal_xm_module() {
        let file = build_minimal_mo3();
        let module = parse_module(&file).expect("parse");
        assert_eq!(module.song_name, "test");
        assert_eq!(module.mod_type, ModType::Xm);
        assert_eq!(module.num_channels, 1);
        assert_eq!(module.default_speed, 6);
        assert_eq!(module.default_tempo, 125);
        assert_eq!(module.orders, vec![0]);
        assert_eq!(module.patterns.len(), 1);
        assert_eq!(module.patterns[0].num_rows, 1);
        assert!(module.instruments.is_empty());
        // samples contains only the unused slot 0
        assert_eq!(module.samples.len(), 1);
        assert!(module.samples[0].data.is_none());
    }

    #[test]
    fn reject_bad_magic() {
        let mut file = build_minimal_mo3();
        file[0] = b'X';
        let err = parse_module(&file).unwrap_err();
        assert_eq!(err, Mo3Error::BadContainer);
    }

    #[test]
    fn reject_version_over_5() {
        let mut file = build_minimal_mo3();
        file[3] = 6;
        let err = parse_module(&file).unwrap_err();
        assert_eq!(err, Mo3Error::BadContainer);
    }

    fn raw_sample(freq_finetune: u32, transpose: i8) -> Mo3Sample {
        Mo3Sample {
            freq_finetune,
            transpose,
            default_volume: 64,
            panning: 0xFFFF,
            length: 0,
            loop_start: 0,
            loop_end: 0,
            flags: 0,
            vib_type: 0,
            vib_sweep: 0,
            vib_depth: 0,
            vib_rate: 0,
            global_vol: 0,
            sustain_start: 0,
            sustain_end: 0,
            compressed_size: 0,
            encoder_delay: 0,
        }
    }

    #[test]
    fn xm_sample_c5_speed_folds_finetune_and_transpose() {
        // ref: Load_mo3.cpp:316-319: freqFinetune is a finetune byte and
        // transpose a relative tone; ModSample::TransposeToFrequency turns
        // both into the rate played at C-5.
        let s = raw_sample(228, 52);
        let rate = effective_c5_speed(&s, ModType::Xm, false);
        assert!((rate as i64 - 176_370).abs() < 100, "got {rate}");
        // finetune 128 (0) and no transpose plays at the default 8363 Hz.
        assert_eq!(
            effective_c5_speed(&raw_sample(128, 0), ModType::Xm, false),
            8363
        );
    }

    #[test]
    fn it_sample_rates_are_hertz_only_when_the_file_says_so() {
        let s = raw_sample(22050, 0);
        assert_eq!(effective_c5_speed(&s, ModType::It, true), 22050);
        // legacy linear-slide files store a finetune-like value (Load_mo3.cpp:313)
        let legacy = effective_c5_speed(&raw_sample(0, 0), ModType::It, false);
        assert!((legacy as i64 - 15_787).abs() < 5, "got {legacy}");
    }
}
