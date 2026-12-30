//! Minimal headless tracker player for pvz-mo3 modules.
//!
//! Drives a Module (order/pattern/notes) and produces a stream of per-tick
//! [Mo3Event]s. It honours a useful subset of the pattern effect commands and
//! instrument properties:
//! - speed (SPD) / tempo (TMP) / volume (VOL),
//! - tone portamento (sliding a voice toward a new note),
//! - vibrato (sine pitch modulation),
//! - the instrument volume envelope (applied per tick).
//!
//! Sequencing is deterministic and testable; actual audio output is a separate
//! concern (a [SampleBackend] implementation in the app crate consumes events).

use pvz_mo3::{EffectCmd, EnvelopeNode, Instrument, ModType, Module, Sample};

/// One note/effect event produced by the player on a tick.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Mo3Event {
    /// Start a voice for a sample on a channel (or retrigger it).
    Play {
        channel: usize,
        sample: u32,
        playback_rate: f32,
        volume: f32,
        pan: f32,
        loop_start: u32,
        loop_end: u32,
    },
    /// Update the playback rate of a running voice (portamento / vibrato).
    Rate { channel: usize, playback_rate: f32 },
    /// Update the volume of a running voice (volume envelope).
    Volume { channel: usize, volume: f32 },
    /// Stop the running voice of a channel (key off / note cut).
    Stop { channel: usize },
}

/// Backend that owns decoded PCM samples and can start/stop/retune/regain voices.
///
/// The app implements this (e.g. on kira) and feeds the player's events into
/// it; kept separate so sequencing stays headless and deterministic.
pub trait SampleBackend {
    /// Provide decoded PCM (interleaved i16) for a sample id.
    fn register_sample(&mut self, id: u32, sample_rate: u32, num_channels: u8, pcm: &[i16]);
    /// Trigger sample id. Returns a handle usable with stop()/set_rate()/set_volume().
    fn play(
        &mut self,
        id: u32,
        playback_rate: f32,
        volume: f32,
        pan: f32,
        loop_start: u32,
        loop_end: u32,
    ) -> Option<u32>;
    /// Retune a running voice (tone portamento / vibrato).
    fn set_rate(&mut self, handle: u32, playback_rate: f32);
    /// Regain a running voice (volume envelope).
    fn set_volume(&mut self, handle: u32, volume: f32);
    fn stop(&mut self, handle: u32);
}

/// Advance one tick of the module and return the note/effect events for it.
pub struct Mo3Player<'a> {
    module: &'a Module,
    order_index: usize,
    row: usize,
    tick: u32,
    speed: u32,
    /// Current tempo (BPM) — the app derives the tick duration from it.
    tempo: u8,
    ch_instr: Vec<u8>,
    ch_active: Vec<bool>,
    ch_vol: Vec<f32>,
    ch_rate: Vec<f32>,
    ch_note: Vec<u8>,
    /// Target note of an in-progress tone portamento (None when idle).
    ch_porta: Vec<Option<u8>>,
    // vibrato state
    ch_vib_depth: Vec<f32>,
    ch_vib_rate: Vec<f32>,
    ch_vib_phase: Vec<f32>,
    // volume envelope state (snapshot of the active voice's envelope nodes)
    ch_env: Vec<Option<Vec<EnvelopeNode>>>,
    ch_env_tick: Vec<u32>,
    /// Order requested by PositionJump (Bxx) on the current row.
    pending_jump: Option<usize>,
    /// Row requested by PatternBreak (Dxx) on the current row.
    pending_break: Option<usize>,
}

impl<'a> Mo3Player<'a> {
    pub fn new(module: &'a Module) -> Self {
        Self::new_at(module, 0)
    }

    /// Start from a specific order index (drums / tune segments of one file).
    pub fn new_at(module: &'a Module, start_order: usize) -> Self {
        let speed = (module.default_speed.max(1)) as u32;
        let tempo = module.default_tempo;
        let n = module.num_channels as usize;
        Mo3Player {
            module,
            order_index: start_order.min(module.orders.len().saturating_sub(1)),
            row: 0,
            tick: 0,
            speed,
            tempo,
            ch_instr: vec![0; n],
            ch_active: vec![false; n],
            ch_vol: vec![1.0; n],
            ch_rate: vec![0.0; n],
            ch_note: vec![0; n],
            ch_porta: vec![None; n],
            ch_vib_depth: vec![0.0; n],
            ch_vib_rate: vec![0.0; n],
            ch_vib_phase: vec![0.0; n],
            ch_env: vec![None; n],
            ch_env_tick: vec![0; n],
            pending_jump: None,
            pending_break: None,
        }
    }

    pub fn current_row(&self) -> usize {
        self.row
    }

    /// Current order index (feeds MusicStateMachine's order_main).
    pub fn current_order(&self) -> usize {
        self.order_index
    }

    /// Jump to an order (ref: BASS `Mix_ModMusicStreamJumpToOrder`): the next
    /// tick processes row 0 of that order. The night drum stream uses this when
    /// its burst starts (Music.cpp:523 jumps it to order 76 or 77).
    pub fn jump_to_order(&mut self, order: usize) {
        if self.module.orders.is_empty() {
            return;
        }
        self.order_index = order.min(self.module.orders.len() - 1);
        self.row = 0;
        self.tick = 0;
        self.pending_jump = None;
        self.pending_break = None;
    }

    /// Current tempo (BPM); the app times ticks from it.
    pub fn tempo(&self) -> u8 {
        self.tempo
    }

    /// Duration of one tick in seconds at the current tempo (2.5 / BPM).
    pub fn tick_seconds(&self) -> f64 {
        2.5 / self.tempo.max(1) as f64
    }

    /// Advance one tick; row events fire on the first tick of a row.
    pub fn tick(&mut self) -> Vec<Mo3Event> {
        let mut events = if self.tick == 0 {
            self.process_row()
        } else {
            Vec::new()
        };
        events.extend(self.update_portamento());
        events.extend(self.update_vibrato());
        events.extend(self.update_envelope());
        self.tick += 1;
        if self.tick >= self.speed {
            self.tick = 0;
            self.advance();
        }
        events
    }

    fn current_pattern(&self) -> Option<usize> {
        let o = *self.module.orders.get(self.order_index)? as usize;
        (o < self.module.patterns.len()).then_some(o)
    }

    fn advance(&mut self) {
        if self.pending_jump.is_some() || self.pending_break.is_some() {
            let jump = self.pending_jump.take();
            let brk = self.pending_break.take();
            let len = self.module.orders.len();
            if len > 0 {
                let target = match jump {
                    Some(p) if p < len => p,
                    Some(_) => self.module.restart_pos as usize,
                    None => {
                        let next = self.order_index + 1;
                        if next < len {
                            next
                        } else {
                            self.module.restart_pos as usize
                        }
                    }
                };
                self.order_index = target.min(len - 1);
                self.row = brk.unwrap_or(0);
            }
            return;
        }
        let pat = self
            .current_pattern()
            .and_then(|p| self.module.patterns.get(p));
        let rows = pat.map(|p| p.num_rows as usize).unwrap_or(0);
        self.row += 1;
        if self.row >= rows.max(1) {
            self.row = 0;
            self.order_index += 1;
            let len = self.module.orders.len();
            if len > 0 && self.order_index >= len {
                let rp = (self.module.restart_pos as usize).min(len - 1);
                self.order_index = rp;
            }
        }
    }

    fn process_row(&mut self) -> Vec<Mo3Event> {
        let mut events = Vec::new();
        let Some(pat_idx) = self.current_pattern() else {
            return events;
        };
        let Some(pat) = self.module.patterns.get(pat_idx) else {
            return events;
        };
        for (chn, evs) in pat.events.iter().enumerate() {
            if chn >= self.module.num_channels as usize {
                break;
            }
            let Some(ev) = evs.get(self.row) else {
                continue;
            };
            if let Some(ins) = ev.instr {
                self.ch_instr[chn] = ins;
            }

            let mut porta_requested = false;
            let mut row_volume = false;
            if let Some(cmd) = ev.cmd {
                let p = ev.param.unwrap_or(0);
                match cmd {
                    EffectCmd::Speed => self.speed = (p.max(1)) as u32,
                    EffectCmd::Tempo => self.tempo = p.max(0x20),
                    EffectCmd::Volume => {
                        self.ch_vol[chn] = (p as f32 / 64.0).clamp(0.0, 1.0);
                        row_volume = true;
                    }
                    EffectCmd::TonePortamento => porta_requested = true,
                    // ref: Snd_fx.cpp:4131-4156 (PositionJump / PatternBreak)
                    EffectCmd::PositionJump => {
                        self.pending_jump = Some(p as usize);
                        if matches!(self.module.mod_type, ModType::Xm | ModType::Mod) {
                            self.pending_break = None;
                        }
                    }
                    EffectCmd::PatternBreak => self.pending_break = Some(p as usize),
                    // Vibrato: high nibble depth, low nibble rate.
                    EffectCmd::Vibrato => {
                        self.ch_vib_depth[chn] = (p >> 4) as f32 / 10.0;
                        self.ch_vib_rate[chn] = (p & 0x0F) as f32 / 8.0;
                        self.ch_vib_phase[chn] = 0.0;
                    }
                    _ => {}
                }
            }
            if let Some(vc) = ev.volcmd {
                if let Some(v) = ev.vol {
                    if vc == 0 {
                        // VOLCMD_VOLUME
                        self.ch_vol[chn] = (v as f32 / 64.0).clamp(0.0, 1.0);
                        row_volume = true;
                    }
                }
            }

            let Some(note) = ev.note else { continue };

            if note >= 0xFD {
                if self.ch_active[chn] {
                    events.push(Mo3Event::Stop { channel: chn });
                    self.ch_active[chn] = false;
                    self.ch_porta[chn] = None;
                    self.ch_env[chn] = None;
                }
                continue;
            }

            let instr = self.ch_instr[chn];
            if instr == 0 {
                continue;
            }
            let Some(ins) = self.module.instruments.get(instr as usize - 1) else {
                continue;
            };
            let Some(smp_idx) = map_note_to_sample(ins, note, self.module.mod_type) else {
                continue;
            };
            let Some(sample) = self.module.samples.get(smp_idx) else {
                continue;
            };
            if sample.data.as_ref().is_none_or(|d| d.is_empty()) {
                continue;
            }

            let goal = playback_rate(note);
            if porta_requested && self.ch_active[chn] {
                self.ch_note[chn] = note;
                self.ch_porta[chn] = Some(note);
                continue;
            }

            // A new note without a row volume command takes the sample's
            // default volume (OpenMPT ProcessNote: chn.nVolume = pSmp->nVolume).
            if !row_volume {
                self.ch_vol[chn] = (sample.default_volume as f32 / 256.0).clamp(0.0, 1.0);
            }

            let (loop_start, loop_end) = loop_frames(sample);
            self.ch_note[chn] = note;
            self.ch_rate[chn] = goal;
            self.ch_porta[chn] = None;
            // Arm the volume envelope of the instrument for this voice.
            let env = if ins.vol_env.enabled && !ins.vol_env.nodes.is_empty() {
                Some(ins.vol_env.nodes.clone())
            } else {
                None
            };
            self.ch_env[chn] = env;
            self.ch_env_tick[chn] = 0;
            events.push(Mo3Event::Play {
                channel: chn,
                sample: smp_idx as u32,
                playback_rate: goal,
                volume: self.ch_vol[chn],
                pan: pan_value(sample),
                loop_start,
                loop_end,
            });
            self.ch_active[chn] = true;
        }
        events
    }

    /// Advance tone portamento voices toward their target pitch.
    fn update_portamento(&mut self) -> Vec<Mo3Event> {
        let mut events = Vec::new();
        for chn in 0..self.ch_porta.len() {
            let Some(target) = self.ch_porta[chn] else {
                continue;
            };
            let cur = self.ch_rate[chn];
            let goal = playback_rate(target);
            let diff = goal - cur;
            let next = if diff.abs() < 0.001 {
                goal
            } else {
                cur + diff * 0.0625
            };
            self.ch_rate[chn] = next;
            if next == goal {
                self.ch_porta[chn] = None;
            }
            events.push(Mo3Event::Rate {
                channel: chn,
                playback_rate: next,
            });
        }
        events
    }

    /// Advance vibrato (sine pitch modulation around the base rate).
    fn update_vibrato(&mut self) -> Vec<Mo3Event> {
        let mut events = Vec::new();
        for chn in 0..self.ch_vib_depth.len() {
            let depth = self.ch_vib_depth[chn];
            if depth <= 0.0 || !self.ch_active[chn] {
                continue;
            }
            self.ch_vib_phase[chn] += self.ch_vib_rate[chn].max(0.01);
            let offset = (self.ch_vib_phase[chn].sin() * depth) + 1.0;
            let base = self.ch_rate[chn];
            events.push(Mo3Event::Rate {
                channel: chn,
                playback_rate: base * offset,
            });
        }
        events
    }

    /// Advance the instrument volume envelope of each active voice.
    fn update_envelope(&mut self) -> Vec<Mo3Event> {
        let mut events = Vec::new();
        for chn in 0..self.ch_env.len() {
            let Some(nodes) = &self.ch_env[chn] else {
                continue;
            };
            self.ch_env_tick[chn] += 1;
            let t = self.ch_env_tick[chn];
            let vol = envelope_value(nodes, t);
            events.push(Mo3Event::Volume {
                channel: chn,
                volume: self.ch_vol[chn] * vol,
            });
        }
        events
    }
}

/// Linear interpolation of an envelope at tick t (0..64 volume).
fn envelope_value(nodes: &[EnvelopeNode], t: u32) -> f32 {
    if nodes.is_empty() {
        return 1.0;
    }
    let last = nodes[nodes.len() - 1].tick as u32;
    let t = t.min(last);
    for w in nodes.windows(2) {
        let a = w[0];
        let b = w[1];
        if t >= a.tick as u32 && t < b.tick as u32 {
            let span = (b.tick as u32 - a.tick as u32).max(1);
            let f = (t - a.tick as u32) as f32 / span as f32;
            return (a.value as f32 + (b.value as f32 - a.value as f32) * f) / 64.0;
        }
    }
    nodes[nodes.len() - 1].value as f32 / 64.0
}

/// Map a note to a 1-based sample index via the instrument's note map.
fn map_note_to_sample(ins: &Instrument, note: u8, mpt: ModType) -> Option<usize> {
    let idx = match mpt {
        // XM sample maps sit at Keyboard[i + 12], and Keyboard is indexed by
        // note - NOTE_MIN; so map index = note - (12 + NOTE_MIN).
        ModType::Xm => note.checked_sub(13)? as usize,
        _ => note.checked_sub(1)? as usize,
    };
    // SampleMapEntry::sample is the raw MO3 sample number (0-based); the
    // module's sample slots are 1-based (slot 0 is unused). ref: OpenMPT
    // MO3Instrument::ConvertToMPT does the same `sampleMap[i][1] + 1`.
    Some(ins.sample_map.get(idx)?.sample as usize + 1)
}

/// Playback rate relative to the sample's C-5 speed.
/// NOTE_MIDDLEC is 61 in OpenMPT (NOTE_MIN = 1, C-5 = 1 + 5 * 12).
fn playback_rate(note: u8) -> f32 {
    2.0f32.powf((note as f32 - 61.0) / 12.0)
}

/// Normalized pan (-1..1, 0 = center) from the sample's 0..256 panning.
fn pan_value(sample: &Sample) -> f32 {
    match sample.panning {
        Some(p) => (p as f32 / 128.0) - 1.0,
        None => 0.0,
    }
}

/// Loop region in sample frames; returns zeros when not looping.
fn loop_frames(sample: &Sample) -> (u32, u32) {
    const SMP_LOOP: u16 = 0x0010;
    if sample.flags & SMP_LOOP != 0 {
        // Real mainmusic.mo3 declares loop points on empty samples; clamp the
        // region to the waveform and drop it when nothing is left (OpenMPT
        // ignores loop points past the sample end).
        let start = sample.loop_start.min(sample.length);
        let end = sample.loop_end.min(sample.length);
        if end > start {
            return (start, end);
        }
    }
    (0, 0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use pvz_mo3::{EffectCmd, Envelope, EnvelopeNode, Pattern, RowEvent, SampleMapEntry};

    fn module_with(events: Vec<Vec<RowEvent>>, num_rows: u16) -> Module {
        let sample = Sample {
            default_volume: 256,
            c5_speed: 4186,
            length: 4096,
            data: Some(vec![0i16; 4096]),
            ..Default::default()
        };
        let mut ins = Instrument::default();
        let mut map = vec![SampleMapEntry { note: 0, sample: 0 }; 96];
        map[35] = SampleMapEntry {
            note: 48,
            sample: 0,
        };
        map[47] = SampleMapEntry {
            note: 60,
            sample: 0,
        };
        map[48] = SampleMapEntry {
            note: 61,
            sample: 0,
        };
        ins.sample_map = map;
        Module {
            mod_type: ModType::Xm,
            num_channels: 1,
            default_speed: 6,
            default_tempo: 125,
            orders: vec![0],
            samples: vec![Sample::default(), sample],
            instruments: vec![ins],
            patterns: vec![Pattern { num_rows, events }],
            ..Default::default()
        }
    }

    fn note_on() -> RowEvent {
        RowEvent {
            note: Some(48),
            instr: Some(1),
            ..Default::default()
        }
    }

    #[test]
    fn triggers_note_on_row_start() {
        let module = module_with(vec![vec![note_on()]], 1);
        let mut p = Mo3Player::new(&module);
        let ev = p.tick();
        assert_eq!(ev.len(), 1);
        match ev[0] {
            Mo3Event::Play {
                sample,
                playback_rate,
                volume,
                ..
            } => {
                assert_eq!(sample, 1);
                let exp = 2.0f32.powf((48.0 - 61.0) / 12.0);
                assert!((playback_rate - exp).abs() < 1e-5);
                assert!((volume - 1.0).abs() < 1e-5);
            }
            _ => panic!("expected Play"),
        }
    }

    #[test]
    fn keyoff_stops_voice() {
        let events = vec![vec![
            note_on(),
            RowEvent {
                note: Some(0xFE),
                ..Default::default()
            },
        ]];
        let module = module_with(events, 2);
        let mut p = Mo3Player::new(&module);
        p.tick();
        let mut stops = 0usize;
        for _ in 0..6 {
            for e in p.tick() {
                if let Mo3Event::Stop { .. } = e {
                    stops += 1;
                }
            }
        }
        assert_eq!(stops, 1, "key off stopped the voice");
    }

    #[test]
    fn speed_command_shortens_the_row() {
        let ev = RowEvent {
            note: Some(48),
            instr: Some(1),
            cmd: Some(EffectCmd::Speed),
            param: Some(3),
            ..Default::default()
        };
        let module = module_with(vec![vec![ev]], 1);
        let mut p = Mo3Player::new(&module);
        let mut plays = 0usize;
        for _ in 0..4 {
            plays += p.tick().len();
        }
        assert_eq!(plays, 2, "speed 3 wraps the row after 3 ticks");
    }

    #[test]
    fn volume_command_is_applied() {
        let ev = RowEvent {
            note: Some(48),
            instr: Some(1),
            cmd: Some(EffectCmd::Volume),
            param: Some(32),
            ..Default::default()
        };
        let module = module_with(vec![vec![ev]], 1);
        let mut p = Mo3Player::new(&module);
        let ev = p.tick();
        match ev[0] {
            Mo3Event::Play { volume, .. } => assert!((volume - 0.5).abs() < 1e-4),
            _ => panic!("expected Play"),
        }
    }

    #[test]
    fn tone_portamento_slides_rate() {
        let row0 = [note_on()];
        let row1 = [RowEvent {
            note: Some(60),
            cmd: Some(EffectCmd::TonePortamento),
            param: Some(0x05),
            ..Default::default()
        }];
        let module = module_with(vec![vec![row0[0], row1[0]]], 2);
        let mut p = Mo3Player::new(&module);
        assert_eq!(p.tick().len(), 1, "row0: note on");
        let mut rates = 0usize;
        for _ in 0..6 {
            for e in p.tick() {
                if let Mo3Event::Rate { playback_rate, .. } = e {
                    assert!(playback_rate > 0.4 && playback_rate <= 1.0);
                    rates += 1;
                }
            }
        }
        assert!(rates >= 1, "portamento emitted Rate events");
    }

    #[test]
    fn vibrato_modulates_rate() {
        // note + vibrato (depth 3, rate 1); expect Rate events that wobble
        let ev = RowEvent {
            note: Some(48),
            instr: Some(1),
            cmd: Some(EffectCmd::Vibrato),
            param: Some(0x31), // depth 3 << 4 | rate 1
            ..Default::default()
        };
        let module = module_with(vec![vec![ev]], 1);
        let mut p = Mo3Player::new(&module);
        let base = 2.0f32.powf((48.0 - 61.0) / 12.0);
        let mut wobbled = false;
        for _ in 0..24 {
            for e in p.tick() {
                if let Mo3Event::Rate { playback_rate, .. } = e {
                    if (playback_rate - base).abs() > 0.01 {
                        wobbled = true;
                    }
                }
            }
        }
        assert!(wobbled, "vibrato modulated the rate away from base");
    }

    #[test]
    fn volume_envelope_applies() {
        // instrument with a decaying volume envelope 64 -> 0 over 16 ticks
        let mut module = module_with(vec![vec![note_on()]], 1);
        module.instruments[0].vol_env = Envelope {
            enabled: true,
            nodes: vec![
                EnvelopeNode { tick: 0, value: 64 },
                EnvelopeNode { tick: 16, value: 0 },
            ],
            ..Default::default()
        };
        let mut p = Mo3Player::new(&module);
        p.tick(); // row0: Play, envelope tick 0
        let mut vol_events = 0usize;
        let mut last = 1.0f32;
        // 4 ticks keep us inside the single row (speed 6), so the envelope
        // only decays and does not wrap to a retrigger.
        for _ in 0..4 {
            for e in p.tick() {
                if let Mo3Event::Volume { volume, .. } = e {
                    assert!(volume <= last, "volume decays");
                    last = volume;
                    vol_events += 1;
                }
            }
        }
        assert!(vol_events >= 1, "envelope emitted Volume events");
        assert!(last < 1.0, "envelope lowered the volume");
    }

    #[test]
    fn middle_c_plays_at_unity_rate() {
        // NOTE_MIDDLEC = 61: C-5 plays the sample at its C5 speed.
        let ev = RowEvent {
            note: Some(61),
            instr: Some(1),
            ..Default::default()
        };
        let module = module_with(vec![vec![ev]], 1);
        let mut p = Mo3Player::new(&module);
        match p.tick()[0] {
            Mo3Event::Play { playback_rate, .. } => {
                assert!((playback_rate - 1.0).abs() < 1e-5, "got {playback_rate}");
            }
            _ => panic!("expected Play"),
        }
    }

    #[test]
    fn tick_seconds_follows_tempo() {
        let mut module = module_with(vec![vec![note_on()]], 1);
        module.default_tempo = 125;
        assert!((Mo3Player::new(&module).tick_seconds() - 0.02).abs() < 1e-9);
        let ev = RowEvent {
            note: Some(48),
            instr: Some(1),
            cmd: Some(EffectCmd::Tempo),
            param: Some(150),
            ..Default::default()
        };
        let mut module = module_with(vec![vec![ev]], 1);
        module.default_speed = 1;
        let mut p = Mo3Player::new(&module);
        p.tick();
        assert_eq!(p.tempo(), 150);
        assert!((p.tick_seconds() - 2.5 / 150.0).abs() < 1e-9);
    }

    #[test]
    fn pattern_break_jumps_to_row() {
        let break_row = RowEvent {
            cmd: Some(EffectCmd::PatternBreak),
            param: Some(2),
            ..Default::default()
        };
        let mut module = module_with(
            vec![vec![
                break_row,
                RowEvent::default(),
                note_on(),
                RowEvent::default(),
            ]],
            4,
        );
        module.default_speed = 1;
        let mut p = Mo3Player::new(&module);
        assert!(p.tick().is_empty());
        assert_eq!(p.current_row(), 2);
        assert!(matches!(p.tick()[0], Mo3Event::Play { .. }));
    }

    #[test]
    fn position_jump_moves_to_order() {
        let jump = RowEvent {
            cmd: Some(EffectCmd::PositionJump),
            param: Some(1),
            ..Default::default()
        };
        let mut module = module_with(vec![vec![jump]], 1);
        module.orders = vec![0, 1];
        module.patterns.push(Pattern {
            num_rows: 1,
            events: vec![vec![note_on()]],
        });
        module.default_speed = 1;
        let mut p = Mo3Player::new(&module);
        p.tick();
        assert_eq!(p.current_order(), 1);
        assert_eq!(p.current_row(), 0);
        assert!(matches!(p.tick()[0], Mo3Event::Play { .. }));
    }

    #[test]
    fn pattern_break_at_the_last_order_wraps_to_restart() {
        let brk = RowEvent {
            cmd: Some(EffectCmd::PatternBreak),
            param: Some(1),
            ..Default::default()
        };
        let mut module = module_with(vec![vec![brk, RowEvent::default(), RowEvent::default()]], 3);
        module.orders = vec![0];
        module.default_speed = 1;
        let mut p = Mo3Player::new(&module);
        p.tick();
        assert_eq!(p.current_order(), 0, "wrapped to restart_pos");
        assert_eq!(p.current_row(), 1, "break row is kept across the wrap");
    }

    #[test]
    fn jump_to_order_repositions_and_plays_the_new_row() {
        let mut module = module_with(vec![vec![note_on()]], 1);
        module.orders = vec![0, 0, 0];
        let mut p = Mo3Player::new(&module);
        p.jump_to_order(2);
        assert_eq!(p.current_order(), 2);
        assert_eq!(p.current_row(), 0);
        assert!(matches!(p.tick()[0], Mo3Event::Play { .. }));
        // out-of-range jumps clamp to the last order
        p.jump_to_order(999);
        assert_eq!(p.current_order(), 2);
    }

    #[test]
    fn sample_default_volume_and_row_override() {
        let mut module = module_with(vec![vec![note_on()]], 1);
        module.samples[1].default_volume = 64;
        let mut p = Mo3Player::new(&module);
        match p.tick()[0] {
            Mo3Event::Play { volume, .. } => assert!((volume - 0.25).abs() < 1e-4),
            _ => panic!("expected Play"),
        }
        let ev = RowEvent {
            note: Some(48),
            instr: Some(1),
            volcmd: Some(0),
            vol: Some(32),
            ..Default::default()
        };
        let mut module = module_with(vec![vec![ev]], 1);
        module.samples[1].default_volume = 64;
        let mut p = Mo3Player::new(&module);
        match p.tick()[0] {
            Mo3Event::Play { volume, .. } => assert!((volume - 0.5).abs() < 1e-4),
            _ => panic!("expected Play"),
        }
    }

    #[test]
    fn empty_samples_do_not_trigger() {
        let mut module = module_with(vec![vec![note_on()]], 1);
        module.samples[1].data = Some(Vec::new());
        let mut p = Mo3Player::new(&module);
        assert!(p.tick().iter().all(|e| !matches!(e, Mo3Event::Play { .. })));
    }

    #[test]
    fn loop_region_is_clamped_to_sample_length() {
        let mut module = module_with(vec![vec![note_on()]], 1);
        module.samples[1].flags |= 0x0010;
        module.samples[1].loop_start = 900;
        module.samples[1].loop_end = 5000;
        let mut p = Mo3Player::new(&module);
        match p.tick()[0] {
            Mo3Event::Play {
                loop_start,
                loop_end,
                ..
            } => assert_eq!((loop_start, loop_end), (900, 4096)),
            _ => panic!("expected Play"),
        }
    }
}
