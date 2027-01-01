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
//! * the tracker music: `MAINMUSIC.MO3` (the tune streams, plus the drum stream
//!   at another start order for the night tunes), driven by the headless
//!   `Mo3Player` and mixed out through kira voices (`Mo3Session`). Tunes start
//!   through `play_tune` / `make_sure_music_playing` (the Music::PlayMusic /
//!   MakeSureMusicIsPlaying equivalents). Hi-hats are channels inside
//!   mainmusic.mo3; `mainmusic_hihats.mo3` is not a layer Music.cpp ever plays.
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
use pvz_audio::{
    burst_scheme, setup_volume_for_tune, tune_plan, BurstScheme, Mo3Event, Mo3Player, MusicFile,
    MusicStateMachine, MusicTune,
};
use pvz_mo3::parse_module;

/// The game logic tick length (100 Hz); `AudioSystem::tick` runs once per logic
/// tick, and tracker ticks are derived from the accumulated game time.
const LOGIC_TICK_SECONDS: f64 = 0.010;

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

    /// Freeze or wake one MO3 voice. The tracker keeps sequencing on the shell
    /// side, so a paused tune stops advancing and every live voice is paused
    /// in place -- the C++ `Mix_PauseMusic` on `MUSIC_FILE_MAIN`/`_DRUMS`
    /// (Music.cpp:641-644).
    pub fn mo3_set_paused(&mut self, handle: u32, paused: bool) {
        if let Some(h) = self.mo3_handles.get_mut(&handle) {
            if paused {
                h.pause(Tween::default());
            } else {
                h.resume(Tween::default());
            }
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
    /// tracker music sessions: the tune's main stream and, for the night tunes,
    /// the drum stream (same mainmusic.mo3 at a different start order)
    main_music: Option<Mo3Session>,
    drums: Option<Mo3Session>,
    /// the PvZ burst/drums music state machine (volume routing)
    music_machine: MusicStateMachine,
    /// zombies on screen, fed by the scene for burst decisions
    zombies_on_screen: i32,
    /// ref: Music::mPaused (Music.h:108) -- GameMusicPause(true) freezes the
    /// tracker clock and the live voices; false means the tune is running.
    music_paused: bool,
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
            music_machine: MusicStateMachine::default(),
            zombies_on_screen: 0,
            music_paused: false,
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
        // drive each tracker layer (note events -> kira voices). While the
        // tune is paused the clock stays frozen: the C++ pauses the stream
        // and resumes it at the same order (Music.cpp:624-669).
        if !self.music_paused {
            if let Some(m) = self.main_music.as_mut() {
                m.advance(&mut self.foley.backend, LOGIC_TICK_SECONDS);
            }
            if let Some(d) = self.drums.as_mut() {
                d.advance(&mut self.foley.backend, LOGIC_TICK_SECONDS);
            }
        }

        // ref: Music::MusicUpdate (Music.cpp:562-575): the fade runs first and
        // StopAllMusic fires when its counter reaches zero.
        let fade_level = if self.music_machine.fade_out_counter > 0 {
            match self.music_machine.update_fade() {
                Some(level) => Some(level),
                None => {
                    self.stop_music();
                    None
                }
            }
        } else {
            None
        };

        // MusicStateMachine routes the burst/drums volumes. For the layer
        // schemes the second value is the **hihats channel group** volume (see
        // setup_volume_for_tune), not a main-stream multiplier: the old
        // `main_vol * fade_vol` silenced every non-burst tune.
        // ref: Music::MusicUpdate (Music.cpp:576-579) -- UpdateMusicBurst is
        // skipped while the board is paused, so the burst clocks and volume
        // routing freeze along with the tune.
        if !self.music_paused {
            let main_order = self
                .main_music
                .as_ref()
                .map(|m| m.current_order())
                .unwrap_or(0);
            let mix = self.tracker_mix(main_order as u32, fade_level);
            self.apply_tracker_mix(&mix);
        }
        let Self { foley, params, .. } = self;
        foley.release_finished_instances(params);
        foley.backend.prune_finished();
    }

    /// Compute the tracker layer volumes and transition requests for this tick
    /// (already scaled by the music volume setting, like C++ `Mix_VolumeMusic`).
    fn tracker_mix(&mut self, order_main: u32, fade_level: Option<f32>) -> TrackerMix {
        let tune = self.music_machine.cur_tune;
        let scheme = burst_scheme(tune);
        let (drums_vol, hihats_vol, main_vol) = self
            .music_machine
            .update_burst(self.zombies_on_screen, order_main);
        let music = self.foley.backend.music_volume.clamp(0.0, 1.0);
        // C++ MusicUpdate applies the fade to the main stream; UpdateMusicBurst
        // then overwrites that stream volume for the drum scheme
        // (Music.cpp:555 `SetSongVolume(main, aMainTrackVolume)`).
        let main_stream = match scheme {
            BurstScheme::Drums => main_vol,
            _ => fade_level.unwrap_or(main_vol),
        };
        TrackerMix {
            tune,
            scheme,
            main_stream: (main_stream * music).clamp(0.0, 1.0),
            drums_stream: (drums_vol * music).clamp(0.0, 1.0),
            drums_group: drums_vol,
            hihats_group: hihats_vol,
            drums_jump: self.music_machine.take_drums_jump(),
        }
    }

    fn apply_tracker_mix(&mut self, mix: &TrackerMix) {
        let Self {
            foley,
            main_music,
            drums,
            ..
        } = self;
        match mix.scheme {
            BurstScheme::Layer => {
                if let Some(m) = main_music.as_mut() {
                    let channels =
                        setup_volume_for_tune(mix.tune, mix.drums_group, mix.hihats_group);
                    m.set_channel_volumes(&mut foley.backend, &channels);
                    m.set_volume(&mut foley.backend, mix.main_stream);
                }
            }
            BurstScheme::Drums => {
                if let Some(m) = main_music.as_mut() {
                    m.set_channel_volumes(&mut foley.backend, &[1.0; 30]);
                    m.set_volume(&mut foley.backend, mix.main_stream);
                }
                if let Some(d) = drums.as_mut() {
                    if let Some(order) = mix.drums_jump {
                        d.jump_to_order(order);
                    }
                    d.set_volume(&mut foley.backend, mix.drums_stream);
                }
            }
            BurstScheme::None => {
                if let Some(m) = main_music.as_mut() {
                    m.set_channel_volumes(&mut foley.backend, &[1.0; 30]);
                    m.set_volume(&mut foley.backend, mix.main_stream);
                }
            }
        }
    }

    /// ref: Music::FadeOut (Music.cpp:394-401): fade the main stream out over
    /// `ticks` logic updates; StopAllMusic fires when the counter reaches zero.
    pub fn fade_out_music(&mut self, ticks: i32) {
        self.music_machine.fade_out(ticks);
    }

    /// ref: Board::Pause (Board.cpp:4661-4662) -- the two audible halves of a
    /// board pause: PvzpFoley::GamePause (PvzpFoley.cpp:327-359) freezes the
    /// mute-on-pause foley instances and Music::GameMusicPause
    /// (Music.cpp:624-669) freezes the background tune.
    pub fn game_pause(&mut self, entering_pause: bool) {
        let Self { foley, params, .. } = self;
        foley.game_pause(entering_pause, params);
        self.game_music_pause(entering_pause);
    }

    /// ref: Music::GameMusicPause (Music.cpp:624-669).
    ///
    /// The port keeps the tracker player alive at the exact order/row instead
    /// of remembering PauseOffset and restarting the stream, so resuming is a
    /// plain wake-up.
    pub fn game_music_pause(&mut self, entering_pause: bool) {
        if entering_pause {
            if !self.music_paused && self.music_machine.cur_tune != MusicTune::None {
                self.set_tracker_paused(true);
                self.music_paused = true;
            }
        } else if self.music_paused {
            self.set_tracker_paused(false);
            self.music_paused = false;
        }
    }

    /// Pause/resume every live voice of the tracker sessions in place.
    fn set_tracker_paused(&mut self, paused: bool) {
        let Self {
            foley,
            main_music,
            drums,
            ..
        } = self;
        for session in [main_music.as_mut(), drums.as_mut()].into_iter().flatten() {
            for handle in session.handles.iter().flatten() {
                foley.backend.mo3_set_paused(*handle, paused);
            }
        }
    }

    /// True while GameMusicPause(true) holds the tune frozen (diagnostics/tests).
    pub fn is_music_paused(&self) -> bool {
        self.music_paused
    }

    /// ref: PvzpFoley::CancelPausedFoley (PvzpFoley.cpp:362-379) -- the Restart
    /// Level and Back To Main paths drop the foley that the pause froze
    /// instead of waking it for the next level.
    pub fn cancel_paused_foley(&mut self) {
        self.foley.cancel_paused_foley();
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
            // ref: CutScene.cpp:930/950 -- MakeSureMusicIsPlaying, idempotent:
            // the song keeps its position when the tune is already playing.
            "ZEN_GARDEN" => self.make_sure_music_playing(MusicTune::ZenGarden),
            "CHOOSE_YOUR_SEEDS" => self.make_sure_music_playing(MusicTune::ChooseYourSeeds),
            "MAIN_MUSIC" => self.start_tracker("MAIN_MUSIC"),
            "STOP_MUSIC" => self.stop_music(),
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
        self.stop_tracker_sessions();
        self.foley.backend.stop_music();
        // ref: StopAllMusic (Music.cpp:207-228) -- clears the tune and the
        // burst/fade scheduling state so a later tune starts clean.
        self.music_machine.stop_all();
        // nothing is left to freeze once the sessions are gone
        self.music_paused = false;
    }

    /// Stop every tracker voice and drop the sessions (the MO3 half of
    /// StopAllMusic). Dropping a session alone would leave its kira streaming
    /// voices running in the backend, so the handles have to be stopped first.
    fn stop_tracker_sessions(&mut self) {
        let sessions = [self.main_music.take(), self.drums.take()];
        for session in sessions.into_iter().flatten() {
            for handle in session.handles.into_iter().flatten() {
                self.foley.backend.mo3_stop(handle);
            }
        }
    }

    /// Start the raw MAIN_MUSIC cue (legacy MusicChange path): mainmusic.mo3
    /// from its first order, replacing the current main stream.
    fn start_tracker(&mut self, key: &str) {
        let Some(bytes) = self.foley.backend.bank.get(key).cloned() else {
            tracing::warn!("{key} not in the sound bank; music stays silent");
            return;
        };
        let Some(session) = Mo3Session::load(&bytes) else {
            tracing::warn!("{key} is not a decodable MO3; music stays silent");
            return;
        };
        session.register_samples(&mut self.foley.backend);
        if let Some(old) = self.main_music.replace(session) {
            for handle in old.handles.into_iter().flatten() {
                self.foley.backend.mo3_stop(handle);
            }
        }
    }

    /// Start the MO3 music for a tune (files + start orders from tune_plan).
    /// // ref: Music::MakeSureMusicIsPlaying (Music.cpp:586-587) calls
    /// StopAllMusic before PlayMusic; Music::PlayMusic (Music.cpp:265-377).
    pub fn play_tune(&mut self, tune: MusicTune) {
        self.stop_tracker_sessions();
        // ref: Music::PlayMusic (Music.cpp:226) -- a new tune clears the pause
        // flag, otherwise a tune started while the menu held the old one
        // paused would never advance.
        self.music_paused = false;
        // ref: MakeSureMusicIsPlaying -- StopAllMusic precedes PlayMusic, which
        // resets the burst/drums/fade counters for the new tune.
        self.music_machine.stop_all();
        let plan = tune_plan(tune, -1, -1);
        self.music_machine.cur_tune = tune;
        if let Some(session) =
            self.load_tracker(music_file_bank_key(plan.main_file), plan.main_start_order)
        {
            // Register the decoded PCM with the backend. Without this the
            // player emits Play events but mo3_play cannot find the sample and
            // silently drops every voice (the title theme was silent).
            session.register_samples(&mut self.foley.backend);
            self.main_music = Some(session);
        }
        if let Some(df) = plan.drums_file {
            if let Some(session) =
                self.load_tracker(music_file_bank_key(df), plan.drums_start_order)
            {
                session.register_samples(&mut self.foley.backend);
                self.drums = Some(session);
            }
        }
        // No hihats session: Music.cpp never loads mainmusic_hihats.mo3. The
        // hihat tracks are channels inside mainmusic.mo3 (SetupVolumeForTune
        // addresses them by channel index), so the main session already
        // sequences them. Starting a second hihats file doubled them and, at
        // the title (main order 0x98 vs hihats order 0), bled the day theme's
        // tambourine over the title theme.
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

/// Volumes and transition requests for the tracker layers in one tick.
struct TrackerMix {
    tune: MusicTune,
    scheme: BurstScheme,
    /// main session stream volume (music setting included)
    main_stream: f32,
    /// separate night drum-session stream volume (music setting included)
    drums_stream: f32,
    /// drums channel-group volume for the main session (layer scheme)
    drums_group: f32,
    /// hihats channel-group volume for the main session (layer scheme)
    hihats_group: f32,
    /// pending night drum-stream jump order
    drums_jump: Option<usize>,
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

/// An active MO3 tracker music session (owns the decoded module and the
/// headless player; kira voices are issued on tick through KiraBackend).
struct Mo3Session {
    player: Mo3Player<'static>,
    handles: Vec<Option<u32>>,
    _module: &'static pvz_mo3::Module,
    /// stream volume of this session (MusicStateMachine / user music setting)
    layer_volume: f32,
    /// per-channel volume (SetupVolumeForTune channel groups)
    channel_volume: Vec<f32>,
    /// per-channel volume of the last note/envelope event, before layer/channel
    /// scaling; lets a volume change be re-applied to a running voice
    ch_event_volume: Vec<f32>,
    /// seconds banked toward the next tracker tick (see `advance`)
    accum: f64,
}
impl Mo3Session {
    fn load(bytes: &[u8]) -> Option<Self> {
        Self::load_at(bytes, 0)
    }
    fn load_at(bytes: &[u8], start_order: usize) -> Option<Self> {
        let module: &'static pvz_mo3::Module = Box::leak(Box::new(parse_module(bytes).ok()?));
        Some(Self::from_module(module, start_order))
    }
    fn from_module(module: &'static pvz_mo3::Module, start_order: usize) -> Self {
        let n = module.num_channels as usize;
        Mo3Session {
            player: Mo3Player::new_at(module, start_order),
            handles: vec![None; n],
            _module: module,
            layer_volume: 1.0,
            channel_volume: vec![1.0; n],
            ch_event_volume: vec![1.0; n],
            accum: 0.0,
        }
    }
    fn effective_volume(&self, channel: usize, event_volume: f32) -> f32 {
        (event_volume * self.layer_volume * self.channel_volume[channel]).clamp(0.0, 1.0)
    }
    fn apply_voice_volume(&self, backend: &mut KiraBackend, channel: usize) {
        if let Some(Some(handle)) = self.handles.get(channel) {
            let volume = self.effective_volume(channel, self.ch_event_volume[channel]);
            backend.mo3_set_volume(*handle, volume);
        }
    }
    /// Set the stream volume; running voices follow immediately (C++ channel
    /// and stream volumes apply to notes already sounding).
    fn set_volume(&mut self, backend: &mut KiraBackend, v: f32) {
        let v = v.clamp(0.0, 1.0);
        if (self.layer_volume - v).abs() > 1e-9 {
            self.layer_volume = v;
            for channel in 0..self.handles.len() {
                self.apply_voice_volume(backend, channel);
            }
        }
    }
    /// Set the per-channel volumes (the tune's `SetupVolumeForTune` channel
    /// groups). Channels past the supplied slice keep 1.0.
    fn set_channel_volumes(&mut self, backend: &mut KiraBackend, volumes: &[f32]) {
        for channel in 0..self.channel_volume.len() {
            let v = volumes.get(channel).copied().unwrap_or(1.0).clamp(0.0, 1.0);
            if (self.channel_volume[channel] - v).abs() > 1e-6 {
                self.channel_volume[channel] = v;
                self.apply_voice_volume(backend, channel);
            }
        }
    }
    /// Jump the player to an order (the night drum stream's burst jump).
    fn jump_to_order(&mut self, order: usize) {
        self.player.jump_to_order(order);
        self.accum = 0.0;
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
                backend.mo3_register(i as u32, s.c5_speed, s.num_channels(), pcm);
            }
        }
    }
    /// Advance by `dt_seconds` of game time, firing tracker ticks when they
    /// fall due. One tracker tick lasts 2.5 / BPM seconds; the game logic runs
    /// at 100 Hz, so ticking the player once per logic tick would play the
    /// music at the wrong rate (2.5 / 125 = 20 ms per tick at 125 BPM, not 10).
    fn advance(&mut self, backend: &mut KiraBackend, dt_seconds: f64) {
        self.accum += dt_seconds;
        loop {
            let tick_seconds = self.player.tick_seconds();
            if self.accum + 1e-12 < tick_seconds {
                break;
            }
            self.accum -= tick_seconds;
            self.tick(backend);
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
                    self.ch_event_volume[channel] = volume;
                    let volume = self.effective_volume(channel, volume);
                    self.handles[channel] =
                        backend.mo3_play(sample, playback_rate, volume, pan, loop_start, loop_end);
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
                    self.ch_event_volume[channel] = volume;
                    let volume = self.effective_volume(channel, volume);
                    if let Some(h) = self.handles[channel] {
                        backend.mo3_set_volume(h, volume);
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

    /// One tracker tick is 2.5 / BPM seconds (20 ms at 125 BPM), not one
    /// 100 Hz logic tick: two 10 ms steps must advance the player once, not
    /// twice. (Ticking on every logic tick played the music at the wrong rate.)
    #[test]
    fn tracker_ticks_are_tempo_timed() {
        use pvz_mo3::{ModType, Module, Pattern, RowEvent};
        let module: &'static Module = Box::leak(Box::new(Module {
            mod_type: ModType::Xm,
            num_channels: 1,
            default_speed: 1,
            default_tempo: 125,
            orders: vec![0, 0],
            patterns: vec![Pattern {
                num_rows: 1,
                events: vec![vec![RowEvent::default()]],
            }],
            ..Module::default()
        }));
        let mut session = Mo3Session::from_module(module, 0);
        let mut backend = KiraBackend::new(HashMap::new());
        session.advance(&mut backend, 0.010);
        assert_eq!(
            session.current_order(),
            0,
            "10 ms is half a tick at 125 BPM"
        );
        session.advance(&mut backend, 0.010);
        assert_eq!(
            session.current_order(),
            1,
            "the second 10 ms fires the tick"
        );
    }

    /// ref: Board::Pause (Board.cpp:4661-4662) -> Music::GameMusicPause
    /// (Music.cpp:624-669) -- the pause menu freezes the tracker where it is
    /// and returning to the game continues from the same order/row.
    #[test]
    fn game_pause_freezes_and_resumes_the_tracker() {
        use pvz_mo3::{ModType, Module, Pattern, RowEvent};
        let module: &'static Module = Box::leak(Box::new(Module {
            mod_type: ModType::Xm,
            num_channels: 1,
            default_speed: 1,
            default_tempo: 125,
            orders: vec![0, 0, 0, 0],
            patterns: vec![Pattern {
                num_rows: 1,
                events: vec![vec![RowEvent::default()]],
            }],
            ..Module::default()
        }));
        let mut audio = AudioSystem::new(HashMap::new());
        audio.music_machine.cur_tune = MusicTune::DayGrasswalk;
        audio.main_music = Some(Mo3Session::from_module(module, 0));
        // 20 ms per row at 125 BPM: two 10 ms logic ticks move the order on
        audio.tick();
        audio.tick();
        let before = audio.main_music.as_ref().unwrap().current_order();
        assert_ne!(before, 0, "the tune advances while playing");
        audio.game_pause(true);
        assert!(audio.is_music_paused());
        for _ in 0..50 {
            audio.tick();
        }
        assert_eq!(
            audio.main_music.as_ref().unwrap().current_order(),
            before,
            "a paused tune keeps its order"
        );
        audio.game_pause(false);
        assert!(!audio.is_music_paused());
        audio.tick();
        audio.tick();
        assert_ne!(
            audio.main_music.as_ref().unwrap().current_order(),
            before,
            "the resume continues the tune from where it stopped"
        );
    }

    fn main_pak() -> Option<std::path::PathBuf> {
        if let Ok(p) = std::env::var("PVZ_MAIN_PAK") {
            let p = std::path::PathBuf::from(p);
            return p.exists().then_some(p);
        }
        ["main.pak", "../../main.pak", "../../../main.pak"]
            .iter()
            .map(std::path::Path::new)
            .find(|p| p.is_file())
            .map(std::path::Path::to_path_buf)
    }

    fn real_audio() -> Option<AudioSystem> {
        let pak = main_pak()?;
        let store = crate::assets::AssetStore::open(Some(&pak));
        Some(AudioSystem::new(store.sound_bank()))
    }

    /// Route the scene's music events the way `main.rs::apply_scene_events` does.
    fn apply_music_events(audio: &mut AudioSystem, events: &[crate::scene::SceneEvent]) {
        for e in events {
            match e {
                crate::scene::SceneEvent::Tune(t) => audio.play_tune(*t),
                crate::scene::SceneEvent::EnsureTune(t) => audio.make_sure_music_playing(*t),
                crate::scene::SceneEvent::MusicChange("STOP_MUSIC") => audio.music("STOP_MUSIC"),
                _ => {}
            }
        }
    }

    /// The Title screen's background music. The first title tick emits
    /// `Tune(TitleCrazyDaveMainTheme)`; the shell starts it with `play_tune`,
    /// which per Music.cpp:324-329 plays mainmusic.mo3 from order 0x98. The
    /// title loop (patterns 106..109) has notes on channels 0..17 only, so no
    /// drum stream or hihats layer may join it; and the decoded samples must be
    /// registered with the backend or every Play event is dropped silently.
    #[test]
    fn title_screen_bgm_plays_the_title_theme() {
        let Some(mut audio) = real_audio() else {
            eprintln!("skip: main.pak not found");
            return;
        };
        let mut scene = crate::scene::AppSession::new(None, false, false);
        let mut events = Vec::new();
        crate::scene::tick(&mut scene, 1.0, &mut events);
        let tunes: Vec<MusicTune> = events
            .iter()
            .filter_map(|e| match e {
                crate::scene::SceneEvent::Tune(t) => Some(*t),
                _ => None,
            })
            .collect();
        assert_eq!(
            tunes,
            vec![MusicTune::TitleCrazyDaveMainTheme],
            "the first title tick starts the title theme"
        );
        apply_music_events(&mut audio, &events);

        assert_eq!(
            audio.music_machine.cur_tune,
            MusicTune::TitleCrazyDaveMainTheme
        );
        assert!(audio.drums.is_none(), "the title has no drum stream");
        // The main layer must stay audible: the title has no burst scheme, so
        // its layer volume is the music setting alone.
        audio.set_volumes(0.85, 1.0);
        let mix = audio.tracker_mix(0x98, None);
        assert!(
            (mix.main_stream - 0.85).abs() < 1e-6,
            "main layer volume {}",
            mix.main_stream
        );
        assert_eq!(mix.drums_stream, 0.0);

        let main = audio.main_music.as_ref().expect("mainmusic session");
        assert_eq!(
            main.current_order(),
            0x98,
            "title theme starts at order 0x98"
        );

        // The decoded PCM actually reached the kira backend: every non-empty
        // sample is registered with its C5 speed.
        let module = main._module;
        let mut registered = 0usize;
        for (i, s) in module.samples.iter().enumerate().skip(1) {
            if s.data.as_ref().is_some_and(|d| !d.is_empty()) {
                let (rate, _ch, pcm) = audio
                    .foley
                    .backend
                    .mo3_samples
                    .get(&(i as u32))
                    .unwrap_or_else(|| panic!("sample {i} was not registered"));
                assert_eq!(*rate, s.c5_speed);
                assert!(!pcm.is_empty());
                registered += 1;
            }
        }
        assert!(registered > 100, "only {registered} samples registered");

        // Sequence the theme for 600 ticks: notes must come out on the
        // musical channels only, without leaving the first title order
        // (pattern 106 has 256 rows).
        let main = audio.main_music.as_mut().unwrap();
        let mut plays = 0usize;
        let mut max_channel = 0usize;
        for _ in 0..600 {
            for e in main.player.tick() {
                if let Mo3Event::Play { channel, .. } = e {
                    plays += 1;
                    max_channel = max_channel.max(channel);
                }
            }
        }
        assert!(plays > 0, "the title theme produced no notes");
        assert!(
            max_channel <= 17,
            "the title theme triggered percussion channel {max_channel}"
        );
        assert_eq!(main.current_order(), 0x98);
        assert!(main.player.current_row() > 0, "the rows advance");
    }

    /// The selector holds the title theme: every selector tick emits
    /// EnsureTune(Title) (GameSelector.cpp:283) and the audio side must leave
    /// the running session untouched (no restart, no re-decode).
    #[test]
    fn selector_keeps_the_title_theme_running() {
        let Some(mut audio) = real_audio() else {
            eprintln!("skip: main.pak not found");
            return;
        };
        let mut scene = crate::scene::AppSession::new(None, false, false);
        let mut events = Vec::new();
        crate::scene::tick(&mut scene, 1.0, &mut events);
        apply_music_events(&mut audio, &events);

        let row_before = {
            let main = audio.main_music.as_mut().unwrap();
            for _ in 0..300 {
                for _ in main.player.tick() {}
            }
            main.player.current_row()
        };
        let session_ptr = audio.main_music.as_ref().unwrap() as *const Mo3Session;

        let mut events = Vec::new();
        crate::scene::apply_exit(&mut scene, crate::scene::SceneExit::TitleDone, &mut events);
        assert_eq!(scene.scene, crate::scene::Scene::Selector);
        for _ in 0..3 {
            crate::scene::tick(&mut scene, 1.0, &mut events);
        }
        let ensured = events
            .iter()
            .filter(|e| {
                matches!(
                    e,
                    crate::scene::SceneEvent::EnsureTune(MusicTune::TitleCrazyDaveMainTheme)
                )
            })
            .count();
        assert!(ensured >= 3, "selector holds the title theme: {ensured}");
        apply_music_events(&mut audio, &events);

        let main = audio.main_music.as_ref().expect("still playing");
        assert_eq!(
            audio.music_machine.cur_tune,
            MusicTune::TitleCrazyDaveMainTheme
        );
        assert!(
            std::ptr::eq(main, session_ptr),
            "EnsureTune restarted the session"
        );
        assert_eq!(main.player.current_row(), row_before);
    }

    /// Changing tunes stops the previous layers: the night tune's drum stream
    /// must not survive into the title theme, and STOP_MUSIC drops everything.
    #[test]
    fn switching_tunes_stops_the_previous_layers() {
        let Some(mut audio) = real_audio() else {
            eprintln!("skip: main.pak not found");
            return;
        };
        audio.play_tune(MusicTune::NightMoongrains);
        assert_eq!(audio.main_music.as_ref().unwrap().current_order(), 0x30);
        assert!(audio.drums.is_some(), "night adds the drum stream");
        audio.play_tune(MusicTune::TitleCrazyDaveMainTheme);
        assert_eq!(audio.main_music.as_ref().unwrap().current_order(), 0x98);
        assert!(audio.drums.is_none(), "the night drum stream is stopped");
        audio.music("STOP_MUSIC");
        assert!(audio.main_music.is_none());
        assert!(audio.drums.is_none());
        assert_eq!(audio.music_machine.cur_tune, MusicTune::None);
    }

    /// The state machine's second value is the hihats channel-group volume,
    /// not a multiplier on the main stream. Multiplying the main layer by it
    /// (as the port used to) silenced every non-burst tune, because the fade
    /// track idles at 0.0 there -- and the title tune has no burst scheme at
    /// all, so the whole title background music came out at 0.0 gain.
    #[test]
    fn non_burst_tunes_keep_the_main_layer_audible() {
        let mut audio = AudioSystem::new(HashMap::new());
        audio.play_tune(MusicTune::TitleCrazyDaveMainTheme);
        audio.set_volumes(0.5, 1.0);
        let mix = audio.tracker_mix(0, None);
        assert!(
            (mix.main_stream - 0.5).abs() < 1e-6,
            "main layer volume {}",
            mix.main_stream
        );
        assert_eq!(mix.drums_stream, 0.0, "the title has no drum layer");
        audio.set_volumes(0.0, 1.0);
        assert_eq!(
            audio.tracker_mix(0, None).main_stream,
            0.0,
            "music volume 0 mutes"
        );
    }

    /// End-to-end: after one logic tick the title theme must actually have
    /// live kira voices at a non-zero layer volume. This is the regression
    /// guard for the main-layer volume being multiplied by the idle fade
    /// track (0.0), which made the title screen silent.
    #[test]
    fn title_theme_starts_live_voices_with_a_non_zero_volume() {
        let Some(mut audio) = real_audio() else {
            eprintln!("skip: main.pak not found");
            return;
        };
        audio.play_tune(MusicTune::TitleCrazyDaveMainTheme);
        audio.set_volumes(0.85, 1.0);
        // 2.5 / 183 BPM is 13.7 ms, so the first tracker tick is due on the
        // second 10 ms logic step.
        audio.tick();
        audio.tick();
        let main = audio.main_music.as_ref().expect("title session");
        assert!(
            (main.layer_volume - 0.85).abs() < 1e-6,
            "title layer volume {}",
            main.layer_volume
        );
        if audio.is_live() {
            assert!(
                !audio.foley.backend.mo3_handles.is_empty(),
                "no kira voice started for the title theme"
            );
        }
        audio.stop_music();
    }

    /// Day (layer scheme): main channels 0..23 stay at 1.0 while the drum and
    /// hihat groups start silent; channels 28/29 are always muted.
    #[test]
    fn day_theme_routes_the_drum_and_hihat_channel_groups() {
        let Some(mut audio) = real_audio() else {
            eprintln!("skip: main.pak not found");
            return;
        };
        audio.play_tune(MusicTune::DayGrasswalk);
        audio.set_volumes(0.0, 1.0); // keep the test silent
                                     // 2.5 / 183 BPM is 13.7 ms: the second 10 ms tick fires the first tick.
        audio.tick();
        audio.tick();
        let main = audio.main_music.as_ref().expect("day session");
        assert_eq!(main.current_order(), 0);
        for (ch, volume) in main.channel_volume.iter().enumerate().take(24) {
            assert!(
                (*volume - 1.0).abs() < 1e-6,
                "day main channel {ch} volume {volume}"
            );
        }
        for (ch, volume) in main.channel_volume.iter().enumerate().skip(24) {
            assert_eq!(*volume, 0.0, "day channel {ch} must start silent");
        }
        assert_eq!(main.layer_volume, 0.0, "music volume 0 mutes the stream");
    }

    /// The fade event (`MusicFadeOut` 150/200/250) only lowers the main stream
    /// volume; StopAllMusic fires when the counter reaches zero.
    #[test]
    fn fade_out_stops_the_tune_when_the_counter_reaches_zero() {
        let mut audio = AudioSystem::new(HashMap::new());
        audio.make_sure_music_playing(MusicTune::TitleCrazyDaveMainTheme);
        audio.fade_out_music(2);
        audio.tick();
        assert_eq!(
            audio.music_machine.cur_tune,
            MusicTune::TitleCrazyDaveMainTheme,
            "still fading after one tick"
        );
        audio.tick();
        assert_eq!(
            audio.music_machine.cur_tune,
            MusicTune::None,
            "the fade counter reaching zero stops the music"
        );
    }

    /// The night drum stream must jump to the burst order (76/77) when the
    /// burst request is applied; the initial 0x5C order has no drum content.
    #[test]
    fn night_drum_session_jumps_to_the_burst_order() {
        use pvz_mo3::{ModType, Module, Pattern, RowEvent};
        let module: &'static Module = Box::leak(Box::new(Module {
            mod_type: ModType::Xm,
            num_channels: 1,
            default_speed: 1,
            default_tempo: 125,
            orders: vec![0; 100],
            patterns: vec![Pattern {
                num_rows: 1,
                events: vec![vec![RowEvent::default()]],
            }],
            ..Module::default()
        }));
        let mut audio = AudioSystem::new(HashMap::new());
        audio.drums = Some(Mo3Session::from_module(module, 0x5C));
        let mix = TrackerMix {
            tune: MusicTune::NightMoongrains,
            scheme: BurstScheme::Drums,
            main_stream: 1.0,
            drums_stream: 1.0,
            drums_group: 1.0,
            hihats_group: 0.0,
            drums_jump: Some(76),
        };
        audio.apply_tracker_mix(&mix);
        assert_eq!(audio.drums.as_ref().unwrap().current_order(), 76);
    }
}
