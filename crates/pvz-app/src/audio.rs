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
//! * the win/lose/stop music cues the level-end sequence raises.
//!
//! The looping level music (`MAINMUSIC.MO3`) needs libopenmpt (AGENTS.md
//! "MO3 用 libopenmpt-sys（feature 可选，可后置）"), so it is intentionally not
//! started yet; a missing device or an undecodable file is a silent no-op
//! rather than an error, which keeps the headless tests and `--help` honest.

use std::collections::HashMap;

use kira::sound::static_sound::{StaticSoundData, StaticSoundHandle};
use kira::sound::PlaybackState;
use kira::{AudioManager, AudioManagerSettings, DefaultBackend, Tween};

pub use pvz_audio::foley::FoleyType;
use pvz_audio::foley::{FoleyParams, FoleyRng, FoleySystem, SoundBackend};
use pvz_audio::lawn_foley_params;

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
        let Self { foley, params, .. } = self;
        foley.release_finished_instances(params);
        foley.backend.prune_finished();
    }

    /// ref: LawnApp::PlaySample / LawnApp::PlayFoley -- a scene sound id.
    ///
    /// `FOLEY_*` runs the foley scheduler; any other id is a raw one-shot
    /// sample (the `SOUND_*` table). Unknown ids are ignored.
    pub fn play(&mut self, name: &str) {
        if let Some(foley_type) = FoleyType::from_cpp_name(name) {
            self.foley.update_count = self.update_count;
            let Self { foley, params, rng, .. } = self;
            foley.play_foley(params, foley_type, rng);
        } else {
            self.foley.backend.play(name, false, 0.0);
        }
    }

    /// Stop one foley type (e.g. the sod roll's FOLEY_DIGGER).
    pub fn stop_foley(&mut self, foley_type: FoleyType) {
        self.foley.stop_foley(foley_type);
    }

    /// ref: the scene's music cues (WIN/LOSE/STOP).
    pub fn music(&mut self, name: &str) {
        match name {
            "STOP_MUSIC" => self.foley.backend.stop_music(),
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
    pub fn stop_music(&mut self) {
        self.foley.backend.stop_music();
    }
}
