// SPDX-License-Identifier: LGPL-3.0-or-later
//! The shell-side audio output: the kira-backed [`SoundBackend`] and the
//! event router that turns the scene's sound events into playback.
//!
//! The headless decision layer lives in `pvz-audio` (`FoleySystem` scheduling
//! and the `Music` tune table). This module is the `pvz-app` half the design
//! called for: it owns the real audio device and maps the resource ids the
//! gameplay code emits (`SOUND_*` samples and `FOLEY_*` foley types) to the
//! OGG files inside `main.pak`.
//!
//! // ref: LawnApp::PlaySample / LawnApp::PlayFoley (LawnApp.cpp) --
//! `PlaySample` is a plain one-shot, `PlayFoley` runs the pvz-audio foley
//! scheduler (pitch jitter, variation picking, ONE_AT_A_TIME refcounts).
//!
//! # What plays today
//!
//! * every one-shot `SOUND_*` the scene emits (wave siren, gulp, buzzer, ...),
//! * every `FOLEY_*` the scene emits through the foley scheduler,
//! * the win/lose/stop music cues the level-end sequence raises,
//! * the layered tracker music: the `MAINMUSIC.MO3` / `MAINMUSIC_HIHATS.MO3`
//!   loops, driven by the headless `Mo3Player` and mixed out through kira
//!   voices (`Mo3Session`). Tunes start through `play_tune` /
//!   `make_sure_music_playing` (the Music::PlayMusic / MakeSureMusicIsPlaying
//!   equivalents).
//!
//! A missing device or an undecodable file is a silent no-op rather than an
//! error, which keeps the headless tests and `--help` honest.

use std::collections::HashMap;
use std::convert::Infallible;
use std::sync::Arc;

use kira::sound::static_sound::{StaticSoundData, StaticSoundHandle};
use kira::sound::streaming::{
    Decoder, StreamingSoundData, StreamingSoundHandle, StreamingSoundSettings,
};
use kira::sound::PlaybackState;
use kira::sound::{EndPosition, PlaybackPosition, Region};
use kira::{
    AudioManager, AudioManagerSettings, Decibels, DefaultBackend, Frame, Panning, PlaybackRate,
    Tween,
};

pub use pvz_audio::foley::FoleyType;
use pvz_audio::foley::{FoleyParams, FoleyRng, FoleySystem, SoundBackend};
use pvz_audio::lawn_foley_params;
use pvz_audio::{tune_plan, Mo3Event, Mo3Player, MusicFile, MusicStateMachine, MusicTune};
use pvz_mo3::parse_module;

/// Convert a linear 0..1 volume to kira decibels, silencing below the floor.
fn linear_to_db(volume: f32) -> f32 {
    let v = volume.clamp(0.0, 1.0);
    if v <= 0.001 {
        // ref: Decibels::SILENCE -- anything at or below -60 dB is silent
        -60.0
    } else {
        (20.0 * v.log10()).clamp(-60.0, 6.0)
    }
}

/// Playback rate for a foley pitch offset.
///
/// // ref: SDLSoundInstance::AdjustPitch (SDLSoundInstance.cpp:184-187) --
/// `mPitch = powf(1.0594630943592953, theNumSteps)`, i.e. the argument is a
/// semitone count (2^(n/12)), not a percentage.
fn pitch_to_rate(pitch: f32) -> f64 {
    1.059_463_094_359_295_3_f64.powf(pitch as f64)
}

/// Decode-probe a sound's bytes without opening an audio device.
///
/// Test/diagnostic helper: proves the pak carries a format the kira backend
/// can decode, independent of whether a device exists on this machine.
pub fn sound_decodes(bytes: &[u8]) -> bool {
    let cursor = std::io::Cursor::new(bytes.to_vec());
    StaticSoundData::from_cursor(cursor).is_ok()
}

/// Feeds a decoded MO3 sample (interleaved i16 PCM) to kira as a streaming Decoder.
struct PcmDecoder {
    data: Arc<Vec<i16>>,
    channels: u8,
    sample_rate: u32,
    pos: usize,
}
impl Decoder for PcmDecoder {
    type Error = Infallible;
    fn sample_rate(&self) -> u32 {
        self.sample_rate
    }
    fn num_frames(&self) -> usize {
        self.data.len() / self.channels as usize
    }
    fn decode(&mut self) -> Result<Vec<Frame>, Self::Error> {
        const CHUNK: usize = 2048;
        let mut out = Vec::with_capacity(CHUNK);
        let ch = self.channels as usize;
        for _ in 0..CHUNK {
            if self.pos >= self.data.len() {
                break;
            }
            let l = self.data[self.pos];
            let r = if ch >= 2 { self.data[self.pos + 1] } else { l };
            self.pos += ch;
            out.push(Frame {
                left: l as f32 / 32768.0,
                right: r as f32 / 32768.0,
            });
        }
        Ok(out)
    }
    fn seek(&mut self, index: usize) -> Result<usize, Self::Error> {
        self.pos = (index * self.channels as usize).min(self.data.len());
        Ok(index)
    }
}

/// kira-backed [`SoundBackend`].
///
/// Holds the device, the encoded sound bank (id -> OGG bytes read from the
/// pak), a lazily filled decode cache and the live handles. With no audio
/// device `manager` is `None` and every call degrades to a no-op.
pub struct KiraBackend {
    manager: Option<AudioManager<DefaultBackend>>,
    /// encoded OGG/other bytes, keyed by the upper-case resource id
    bank: HashMap<String, Vec<u8>>,
    /// decoded static sounds (decoded on first play, then reused)
    decoded: HashMap<String, StaticSoundData>,
    /// our handle id -> kira handle
    playing: HashMap<u64, StaticSoundHandle>,
    next_handle: u64,
    sfx_volume: f32,
    music_volume: f32,
    /// the live looping music stream (one at a time)
    music: Option<u64>,
    /// decoded MO3 sample PCM (interleaved i16), keyed by MO3 sample index
    mo3_samples: HashMap<u32, (u32, u8, Arc<Vec<i16>>)>,
    /// our handle id -> kira streaming handle for MO3 voices
    mo3_handles: HashMap<u32, StreamingSoundHandle<Infallible>>,
    mo3_next: u32,
}

impl KiraBackend {
    /// Build the backend. A machine with no audio device keeps running.
    pub fn new(bank: HashMap<String, Vec<u8>>) -> Self {
        let manager = match AudioManager::<DefaultBackend>::new(AudioManagerSettings::default()) {
            Ok(manager) => Some(manager),
            Err(err) => {
                tracing::warn!(?err, "no audio device; sound stays silent");
                None
            }
        };
        Self {
            manager,
            bank,
            decoded: HashMap::new(),
            playing: HashMap::new(),
            next_handle: 0,
            sfx_volume: 1.0,
            music_volume: 1.0,
            music: None,
            mo3_samples: HashMap::new(),
            mo3_handles: HashMap::new(),
            mo3_next: 0,
        }
    }

    /// True when a real audio device was opened.
    pub fn has_device(&self) -> bool {
        self.manager.is_some()
    }

    /// Number of encoded sounds the pak provided (test/diagnostic accessor).
    pub fn bank_len(&self) -> usize {
        self.bank.len()
    }

    /// Update the music/sfx volumes (linear 0..1).
    pub fn set_volumes(&mut self, music: f32, sfx: f32) {
        self.music_volume = music;
        self.sfx_volume = sfx;
    }

    fn lookup_key(id: &str) -> String {
        id.to_ascii_uppercase()
    }

    /// Decode a sound once and cache it. Returns a clone ready to hand to kira.
    fn decode(&mut self, id: &str) -> Option<StaticSoundData> {
        let key = Self::lookup_key(id);
        if let Some(data) = self.decoded.get(&key) {
            return Some(data.clone());
        }
        let bytes = self.bank.get(&key)?.clone();
        let cursor = std::io::Cursor::new(bytes);
        match StaticSoundData::from_cursor(cursor) {
            Ok(data) => {
                self.decoded.insert(key, data.clone());
                Some(data)
            }
            Err(err) => {
                tracing::debug!(id = %key, ?err, "could not decode sound");
                None
            }
        }
    }

    /// Start one sound and register its handle. `looping` repeats the whole
    /// sound; `pitch` is a semitone offset; `volume` is linear 0..1.
    fn start(&mut self, id: &str, looping: bool, pitch: f32, volume: f32) -> Option<u64> {
        let mut data = self.decode(id)?;
        data = data
            .playback_rate(pitch_to_rate(pitch))
            .volume(linear_to_db(volume));
        if looping {
            data = data.loop_region(..);
        }
        let manager = self.manager.as_mut()?;
        match manager.play(data) {
            Ok(handle) => {
                self.next_handle += 1;
                let h = self.next_handle;
                self.playing.insert(h, handle);
                Some(h)
            }
            Err(err) => {
                tracing::debug!(id = %id, ?err, "could not start sound");
                None
            }
        }
    }

    /// Start the looping music stream, replacing any current one.
    pub fn play_music(&mut self, id: &str) -> bool {
        self.stop_music();
        let volume = self.music_volume;
        match self.start(id, true, 0.0, volume) {
            Some(h) => {
                self.music = Some(h);
                true
            }
            None => false,
        }
    }

    /// Stop the looping music stream.
    pub fn stop_music(&mut self) {
        if let Some(h) = self.music.take() {
            self.stop(h);
        }
    }

    /// Drop handles that finished on their own (one-shot samples).
    pub fn prune_finished(&mut self) {
        let done: Vec<u64> = self
            .playing
            .iter()
            .filter(|(_, h)| h.state() == PlaybackState::Stopped)
            .map(|(id, _)| *id)
            .collect();
        for id in done {
            self.playing.remove(&id);
        }
    }

    /// Register one decoded MO3 sample PCM for the tracker playback path.
    pub fn mo3_register(&mut self, id: u32, sample_rate: u32, channels: u8, pcm: &[i16]) {
        self.mo3_samples
            .insert(id, (sample_rate, channels, Arc::new(pcm.to_vec())));
    }

    /// Trigger an MO3 voice on kira (a fresh streaming sound per note-on).
    pub fn mo3_play(
        &mut self,
        id: u32,
        rate: f32,
        vol: f32,
        pan: f32,
        loop_start: u32,
        loop_end: u32,
    ) -> Option<u32> {
        let (srate, chans, pcm) = self.mo3_samples.get(&id)?;
        let dec = PcmDecoder {
            data: pcm.clone(),
            channels: *chans,
            sample_rate: *srate,
            pos: 0,
        };
        let loop_region = (loop_end > loop_start).then(|| Region {
            start: PlaybackPosition::Samples(loop_start as usize),
            end: EndPosition::Custom(PlaybackPosition::Samples(loop_end as usize)),
        });
        let settings = StreamingSoundSettings::new()
            .volume(Decibels(linear_to_db(vol)))
            .panning(Panning(pan))
            .loop_region(loop_region);
        let sd = StreamingSoundData::from_decoder(dec).with_settings(settings);
        let manager = self.manager.as_mut()?;
        let mut handle = manager.play(sd).ok()?;
        handle.set_playback_rate(PlaybackRate(rate as f64), Tween::default());
        self.mo3_next += 1;
        let h = self.mo3_next;
        self.mo3_handles.insert(h, handle);
        Some(h)
    }

    /// Stop one MO3 voice by our handle.
    pub fn mo3_stop(&mut self, handle: u32) {
        if let Some(mut h) = self.mo3_handles.remove(&handle) {
            h.stop(Tween::default());
        }
    }

    /// Retune a running MO3 voice (tone portamento).
    pub fn mo3_set_rate(&mut self, handle: u32, rate: f32) {
        if let Some(h) = self.mo3_handles.get_mut(&handle) {
            h.set_playback_rate(PlaybackRate(rate as f64), Tween::default());
        }
    }

    /// Adjust the volume of a running MO3 voice (volume envelope).
    pub fn mo3_set_volume(&mut self, handle: u32, volume: f32) {
        if let Some(h) = self.mo3_handles.get_mut(&handle) {
            h.set_volume(Decibels(linear_to_db(volume)), Tween::default());
        }
    }
}

impl SoundBackend for KiraBackend {
    fn play(&mut self, sound_id: &str, looping: bool, pitch: f32) -> Option<u64> {
        let volume = self.sfx_volume;
        self.start(sound_id, looping, pitch, volume)
    }

    fn stop(&mut self, handle: u64) {
        if let Some(mut h) = self.playing.remove(&handle) {
            h.stop(Tween::default());
        }
    }

    fn set_paused(&mut self, handle: u64, paused: bool) {
        if let Some(h) = self.playing.get_mut(&handle) {
            if paused {
                h.pause(Tween::default());
            } else {
                h.resume(Tween::default());
            }
        }
    }

    fn is_playing(&self, handle: u64) -> bool {
        self.playing
            .get(&handle)
            .map(|h| h.state() != PlaybackState::Stopped)
            .unwrap_or(false)
    }
}

/// Deterministic shell RNG for the foley pitch/variation rolls.
///
/// Uses xorshift64* so the same session replays the same sound sequence; it
/// never touches `board.rand`, so audio stays out of the gameplay determinism
/// contract (AGENTS.md §5.4).
pub struct ShellRng(u64);

impl ShellRng {
    pub fn new(seed: u64) -> Self {
        Self(seed.max(1))
    }
}

impl FoleyRng for ShellRng {
    fn rand(&mut self, range: f32) -> f32 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        let v = x.wrapping_mul(0x2545_F491_4F6C_DD1D);
        let span = if range <= 0.0 { 1.0 } else { range };
        (((v >> 33) as f64) % span as f64) as f32
    }
}

/// The app's audio endpoint: the foley scheduler plus its kira backend.
pub struct AudioSystem {
    foley: FoleySystem<KiraBackend>,
    params: Vec<FoleyParams>,
    rng: ShellRng,
    update_count: u64,
    /// true when a real device is open
    live: bool,
    /// layered tracker music sessions: main melody + drums (same file, offset
    /// order) + hihats
    main_music: Option<Mo3Session>,
    drums: Option<Mo3Session>,
    hihats: Option<Mo3Session>,
    /// the PvZ burst/drums music state machine (volume routing)
    music_machine: MusicStateMachine,
    /// zombies on screen, fed by the scene for burst decisions
    zombies_on_screen: i32,
}

impl AudioSystem {
    /// Build the system from the resolved sound bank.
    pub fn new(bank: HashMap<String, Vec<u8>>) -> Self {
        let params = lawn_foley_params();
        let backend = KiraBackend::new(bank);
        let live = backend.has_device();
        let count = params.len();
        Self {
            foley: FoleySystem::new(backend, count),
            params,
            rng: ShellRng::new(0x9E37_79B9_7F4A_7C15),
            update_count: 0,
            live,
            main_music: None,
            drums: None,
            hihats: None,
            music_machine: MusicStateMachine::default(),
            zombies_on_screen: 0,
        }
    }

    /// True when a real audio device is open.
    pub fn is_live(&self) -> bool {
        self.live
    }

    /// How many sounds the pak supplied (diagnostic).
    pub fn bank_len(&self) -> usize {
        self.foley.backend.bank_len()
    }

    pub fn set_volumes(&mut self, music: f32, sfx: f32) {
        self.foley.backend.set_volumes(music, sfx);
    }

    /// Advance the scheduler: age the too-recent window and free ended sounds.
    pub fn tick(&mut self) {
        self.update_count = self.update_count.wrapping_add(1);
        self.foley.update_count = self.update_count;
        // drive each tracker layer (note events -> kira voices)
        if let Some(m) = self.main_music.as_mut() {
            m.tick(&mut self.foley.backend);
        }
        if let Some(d) = self.drums.as_mut() {
            d.tick(&mut self.foley.backend);
        }
        if let Some(h) = self.hihats.as_mut() {
            h.tick(&mut self.foley.backend);
        }
        // MusicStateMachine routes the burst/drums volumes to the main layer.
        let main_order = self
            .main_music
            .as_ref()
            .map(|m| m.current_order())
            .unwrap_or(0);
        let (drums_vol, fade_vol, main_vol) = self
            .music_machine
            .update_burst(self.zombies_on_screen, main_order as u32);
        if let Some(m) = self.main_music.as_mut() {
            m.set_volume((main_vol * fade_vol).clamp(0.0, 1.0));
        }
        if let Some(d) = self.drums.as_mut() {
            d.set_volume(drums_vol.clamp(0.0, 1.0));
        }
        let Self { foley, params, .. } = self;
        foley.release_finished_instances(params);
        foley.backend.prune_finished();
    }

    /// Feed the number of zombies on screen (burst decisions); the scene sets it.
    pub fn set_zombies_on_screen(&mut self, n: i32) {
        self.zombies_on_screen = n;
    }

    /// ref: LawnApp::PlaySample / LawnApp::PlayFoley -- a scene sound id.
    ///
    /// `FOLEY_*` runs the foley scheduler; any other id is a raw one-shot
    /// sample (the `SOUND_*` table). Unknown ids are ignored.
    pub fn play(&mut self, name: &str) {
        if let Some(foley_type) = FoleyType::from_cpp_name(name) {
            self.foley.update_count = self.update_count;
            let Self {
                foley, params, rng, ..
            } = self;
            foley.play_foley(params, foley_type, rng);
        } else {
            self.foley.backend.play(name, false, 0.0);
        }
    }

    /// Stop one foley type (e.g. the sod roll's FOLEY_DIGGER).
    pub fn stop_foley(&mut self, foley_type: FoleyType) {
        self.foley.stop_foley(foley_type);
    }

    /// ref: PvzpSoundSystem::IsFoleyPlaying -- the store's bubble holds while
    /// Dave's voice line is still audible.
    pub fn is_foley_playing(&self, foley_type: FoleyType) -> bool {
        self.foley.is_foley_playing(foley_type)
    }

    /// ref: the scene's music cues (WIN/LOSE/STOP).
    pub fn music(&mut self, name: &str) {
        match name {
            "ZEN_GARDEN" => self.play_tune(MusicTune::ZenGarden),
            "CHOOSE_YOUR_SEEDS" => self.play_tune(MusicTune::ChooseYourSeeds),
            "MAIN_MUSIC" => self.start_tracker("MAIN_MUSIC", MusicLayer::Main),
            "MAINMUSIC_HIHATS" => self.start_tracker("MAINMUSIC_HIHATS", MusicLayer::Hihats),
            "STOP_MUSIC" => {
                self.main_music = None;
                self.drums = None;
                self.hihats = None;
                self.foley.backend.stop_music();
                // ref: StopAllMusic (Music.cpp:217) -- clears the current tune so
                // a later make_sure_music_playing sees it as not playing.
                self.music_machine.cur_tune = MusicTune::None;
            }
            "WIN_MUSIC" => {
                // ref: Board.cpp:1839 -- PlayFoley(FOLEY_WINMUSIC), whose foley
                // flags are 8 (ONE_AT_A_TIME) -- a *one-shot* victory jingle, not
                // a looping music stream. Playing it through `play_music` (looping)
                // made the fanfare repeat forever after clearing a level.
                self.foley.backend.play("SOUND_WINMUSIC", false, 0.0);
            }
            "LOSE_MUSIC" => {
                // ref: Board.cpp:5117 -- PlaySample(SOUND_LOSEMUSIC): also one-shot.
                self.foley.backend.play("SOUND_LOSEMUSIC", false, 0.0);
            }
            other => {
                // a direct sound id (already SOUND_*/FOLEY_* prefixed) or a bare
                // name that maps onto the SOUND_ table
                let id = if other.starts_with("SOUND_") || other.starts_with("FOLEY_") {
                    other.to_string()
                } else {
                    format!("SOUND_{}", other.to_ascii_uppercase())
                };
                self.foley.backend.play_music(&id);
            }
        }
    }

    /// Stop the looping music stream.
    /// // ref: StopAllMusic (Music.cpp:207-228)
    pub fn stop_music(&mut self) {
        self.main_music = None;
        self.drums = None;
        self.hihats = None;
        self.foley.backend.stop_music();
        self.music_machine.cur_tune = MusicTune::None;
    }

    /// Start the MO3 tracker music (MAIN_MUSIC) from the sound bank.
    fn start_tracker(&mut self, key: &str, layer: MusicLayer) {
        let Some(bytes) = self.foley.backend.bank.get(key).cloned() else {
            tracing::warn!("{key} not in the sound bank; music stays silent");
            return;
        };
        let Some(session) = Mo3Session::load(&bytes) else {
            tracing::warn!("{key} is not a decodable MO3; music stays silent");
            return;
        };
        session.register_samples(&mut self.foley.backend);
        match layer {
            MusicLayer::Main => self.main_music = Some(session),
            MusicLayer::Hihats => self.hihats = Some(session),
        }
    }

    /// Start the MO3 music for a tune (files + start orders from tune_plan).
    /// // ref: Music::PlayMusic (Music.cpp:265-377)
    pub fn play_tune(&mut self, tune: MusicTune) {
        let plan = tune_plan(tune, -1, -1);
        self.music_machine.cur_tune = tune;
        if let Some(s) =
            self.load_tracker(music_file_bank_key(plan.main_file), plan.main_start_order)
        {
            self.main_music = Some(s);
        }
        if let Some(df) = plan.drums_file {
            if let Some(s) = self.load_tracker(music_file_bank_key(df), plan.drums_start_order) {
                self.drums = Some(s);
            }
        }
        // hihats: the independent percussion layer of mainmusic_hihats.mo3.
        if let Some(s) = self.load_tracker("MAINMUSIC_HIHATS", 0) {
            self.hihats = Some(s);
        }
    }

    /// Make sure the requested tune is the one playing, restarting only when
    /// something else (or nothing) is on.
    ///
    /// // ref: Music::MakeSureMusicIsPlaying (Music.cpp:582-589) -- if
    /// `cur_tune` already matches, the tracker keeps running untouched; used
    /// by the title music chain (GameSelector.cpp:283 and the store/almanac
    /// returns at 1237/1243) so the title theme keeps playing across the
    /// selector and its overlays.
    pub fn make_sure_music_playing(&mut self, tune: MusicTune) {
        if self.music_machine.cur_tune != tune {
            self.play_tune(tune);
        }
    }

    fn load_tracker(&mut self, key: &str, start_order: i32) -> Option<Mo3Session> {
        let bytes = self.foley.backend.bank.get(key)?.clone();
        Mo3Session::load_at(&bytes, start_order.max(0) as usize)
    }
}

/// The sound-bank key for a MusicFile. Drums share mainmusic.mo3 (different
/// order segment); credits music is an OGG. // ref: gMusicFileData (Music.cpp)
fn music_file_bank_key(f: MusicFile) -> &'static str {
    match f {
        MusicFile::MainMusic => "MAIN_MUSIC",
        MusicFile::Drums => "MAIN_MUSIC",
        MusicFile::Hihats => "MAINMUSIC_HIHATS",
        MusicFile::CreditsZombiesOnYourLawn => "ZOMBIES_ON_YOUR_LAWN",
        MusicFile::None => "",
    }
}

/// Which tracker music layer a cue targets.
enum MusicLayer {
    Main,
    Hihats,
}

/// An active MO3 tracker music session (owns the decoded module and the
/// headless player; kira voices are issued on tick through KiraBackend).
struct Mo3Session {
    player: Mo3Player<'static>,
    handles: Vec<Option<u32>>,
    _module: &'static pvz_mo3::Module,
    /// per-layer volume applied to every note/volume event (MusicStateMachine)
    layer_volume: f32,
}
impl Mo3Session {
    fn load(bytes: &[u8]) -> Option<Self> {
        Self::load_at(bytes, 0)
    }
    fn load_at(bytes: &[u8], start_order: usize) -> Option<Self> {
        let module: &'static pvz_mo3::Module = Box::leak(Box::new(parse_module(bytes).ok()?));
        let n = module.num_channels as usize;
        Some(Mo3Session {
            player: Mo3Player::new_at(module, start_order),
            handles: vec![None; n],
            _module: module,
            layer_volume: 1.0,
        })
    }
    fn set_volume(&mut self, v: f32) {
        self.layer_volume = v;
    }
    fn current_order(&self) -> usize {
        self.player.current_order()
    }
    fn register_samples(&self, backend: &mut KiraBackend) {
        for (i, s) in self._module.samples.iter().enumerate() {
            if i == 0 {
                continue;
            }
            if let Some(pcm) = &s.data {
                backend.mo3_register(i as u32, s.freq_finetune, s.num_channels(), pcm);
            }
        }
    }
    fn tick(&mut self, backend: &mut KiraBackend) {
        for e in self.player.tick() {
            match e {
                Mo3Event::Play {
                    channel,
                    sample,
                    playback_rate,
                    volume,
                    pan,
                    loop_start,
                    loop_end,
                } => {
                    if let Some(h) = self.handles[channel] {
                        backend.mo3_stop(h);
                    }
                    self.handles[channel] = backend.mo3_play(
                        sample,
                        playback_rate,
                        volume * self.layer_volume,
                        pan,
                        loop_start,
                        loop_end,
                    );
                }
                Mo3Event::Rate {
                    channel,
                    playback_rate,
                } => {
                    if let Some(h) = self.handles[channel] {
                        backend.mo3_set_rate(h, playback_rate);
                    }
                }
                Mo3Event::Volume { channel, volume } => {
                    if let Some(h) = self.handles[channel] {
                        backend.mo3_set_volume(h, volume * self.layer_volume);
                    }
                }
                Mo3Event::Stop { channel } => {
                    if let Some(h) = self.handles[channel] {
                        backend.mo3_stop(h);
                        self.handles[channel] = None;
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// make_sure_music_playing is idempotent: asking for the already-playing
    /// tune leaves the tracker untouched (no re-decode). With an empty bank the
    /// tracker cannot load, so cur_tune is the only observable.
    /// // ref: Music::MakeSureMusicIsPlaying (Music.cpp:582-589)
    #[test]
    fn make_sure_music_playing_is_idempotent() {
        let mut audio = AudioSystem::new(HashMap::new());
        let tune = MusicTune::TitleCrazyDaveMainTheme;
        // first ask: nothing is playing, so it arms the tune
        audio.make_sure_music_playing(tune);
        assert_eq!(audio.music_machine.cur_tune, tune);
        // second ask: same tune already armed -> no re-play
        audio.make_sure_music_playing(tune);
        assert_eq!(audio.music_machine.cur_tune, tune);
    }

    /// A different tune forces a restart; the new tune replaces the old one.
    #[test]
    fn make_sure_music_playing_switches_tune() {
        let mut audio = AudioSystem::new(HashMap::new());
        audio.make_sure_music_playing(MusicTune::TitleCrazyDaveMainTheme);
        audio.make_sure_music_playing(MusicTune::ZenGarden);
        assert_eq!(audio.music_machine.cur_tune, MusicTune::ZenGarden);
    }

    /// STOP_MUSIC clears the current tune (ref: StopAllMusic, Music.cpp:217)
    /// so a later make_sure_music_playing sees it as not playing.
    #[test]
    fn stop_music_clears_the_current_tune() {
        let mut audio = AudioSystem::new(HashMap::new());
        audio.make_sure_music_playing(MusicTune::TitleCrazyDaveMainTheme);
        audio.music("STOP_MUSIC");
        assert_eq!(audio.music_machine.cur_tune, MusicTune::None);
        // and the next make_sure re-arms it
        audio.make_sure_music_playing(MusicTune::TitleCrazyDaveMainTheme);
        assert_eq!(
            audio.music_machine.cur_tune,
            MusicTune::TitleCrazyDaveMainTheme
        );
    }
}
