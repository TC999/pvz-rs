//! Play a decoded MO3 module through kira.
//!
//! End-to-end playback slice: pvz_mo3 decodes Module + PCM, pvz_audio's
//! Mo3Player sequences notes through the SampleBackend trait, and this example
//! implements that backend on kira (PCM Decoder + AudioManager). Requires a
//! real audio device (cpal).
//!
//! Usage: cargo run -p pvz-audio --example kira_play -- <file.mo3> [seconds]

use std::collections::HashMap;
use std::convert::Infallible;
use std::sync::Arc;
use std::time::Duration;

use kira::{
    sound::streaming::{Decoder, StreamingSoundData, StreamingSoundHandle, StreamingSoundSettings},
    AudioManager, AudioManagerSettings, Decibels, DefaultBackend, Frame, Panning, PlaybackRate,
    Tween,
};
use pvz_audio::{Mo3Player, SampleBackend};
use pvz_mo3::parse_module;

/// Feeds a decoded PCM sample (interleaved i16) to kira as a Decoder.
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

/// SampleBackend implemented on kira. StreamingSoundData is not Clone, so the
/// PCM is cached and a fresh stream is built on every note-on.
struct KiraBackend {
    manager: AudioManager<DefaultBackend>,
    sounds: HashMap<u32, (u32, u8, Arc<Vec<i16>>)>,
    handles: HashMap<u32, StreamingSoundHandle<Infallible>>,
    next: u32,
}

impl SampleBackend for KiraBackend {
    fn register_sample(&mut self, id: u32, sample_rate: u32, channels: u8, pcm: &[i16]) {
        self.sounds
            .insert(id, (sample_rate, channels, Arc::new(pcm.to_vec())));
    }

    fn play(
        &mut self,
        id: u32,
        rate: f32,
        vol: f32,
        pan: f32,
        _loop_start: u32,
        _loop_end: u32,
    ) -> Option<u32> {
        let (srate, chans, pcm) = self.sounds.get(&id)?;
        let dec = PcmDecoder {
            data: pcm.clone(),
            channels: *chans,
            sample_rate: *srate,
            pos: 0,
        };
        // amplitude 0..1 -> decibels (silence floor at -60 dB).
        let db = Decibels((vol.max(1e-5)).log10() * 20.0);
        let settings = StreamingSoundSettings::new()
            .volume(db)
            .panning(Panning(pan));
        let sd = StreamingSoundData::from_decoder(dec).with_settings(settings);
        let mut handle = self.manager.play(sd).ok()?;
        handle.set_playback_rate(PlaybackRate(rate as f64), Tween::default());
        let h = self.next;
        self.next += 1;
        self.handles.insert(h, handle);
        Some(h)
    }

    fn set_rate(&mut self, handle: u32, rate: f32) {
        if let Some(h) = self.handles.get_mut(&handle) {
            h.set_playback_rate(PlaybackRate(rate as f64), Tween::default());
        }
    }

    fn set_volume(&mut self, handle: u32, volume: f32) {
        if let Some(h) = self.handles.get_mut(&handle) {
            h.set_volume(
                Decibels((volume.max(1e-5)).log10() * 20.0),
                Tween::default(),
            );
        }
    }

    fn stop(&mut self, handle: u32) {
        if let Some(mut h) = self.handles.remove(&handle) {
            h.stop(Tween::default());
        }
    }
}

fn main() {
    let mut args = std::env::args().skip(1);
    let path = args
        .next()
        .unwrap_or_else(|| "target/mo3_test/mainmusic.mo3".to_string());
    let seconds = args
        .next()
        .and_then(|s| s.parse::<u64>().ok())
        .unwrap_or(10);

    let bytes = std::fs::read(&path).expect("read mo3 file");
    let module = parse_module(&bytes).expect("parse module");

    let manager =
        AudioManager::new(AudioManagerSettings::default()).expect("open audio device (cpal)");
    let mut backend = KiraBackend {
        manager,
        sounds: HashMap::new(),
        handles: HashMap::new(),
        next: 0,
    };

    // Register every decoded sample.
    for (i, s) in module.samples.iter().enumerate() {
        if i == 0 {
            continue;
        }
        if let Some(pcm) = &s.data {
            backend.register_sample(i as u32, s.freq_finetune, s.num_channels(), pcm);
        }
    }
    let registered = module.samples[1..]
        .iter()
        .filter(|s| s.data.is_some())
        .count();
    println!(
        "song={:?} ch={} samples={registered}/{} registered",
        module.song_name,
        module.num_channels,
        module.samples.len() - 1
    );

    // Sequence one tick per frame; tick duration derived from tempo.
    let tick_ms = (2500 / module.default_tempo.max(1) as u64).max(1);
    let mut player = Mo3Player::new(&module);
    let mut ch_handles: Vec<Option<u32>> = vec![None; module.num_channels as usize];
    let ticks = (seconds * 1000) / tick_ms;
    for _ in 0..ticks {
        for e in player.tick() {
            match e {
                pvz_audio::Mo3Event::Play {
                    channel,
                    sample,
                    playback_rate,
                    volume,
                    pan,
                    ..
                } => {
                    if let Some(h) = ch_handles[channel] {
                        backend.stop(h);
                    }
                    ch_handles[channel] = backend.play(sample, playback_rate, volume, pan, 0, 0);
                }
                pvz_audio::Mo3Event::Rate {
                    channel,
                    playback_rate,
                } => {
                    if let Some(h) = ch_handles[channel] {
                        backend.set_rate(h, playback_rate);
                    }
                }
                pvz_audio::Mo3Event::Volume { channel, volume } => {
                    if let Some(h) = ch_handles[channel] {
                        backend.set_volume(h, volume);
                    }
                }
                pvz_audio::Mo3Event::Stop { channel } => {
                    if let Some(h) = ch_handles[channel] {
                        backend.stop(h);
                        ch_handles[channel] = None;
                    }
                }
            }
        }
        std::thread::sleep(Duration::from_millis(tick_ms));
    }
    println!("played ~{seconds}s ({} ticks at {tick_ms}ms)", ticks);
}
