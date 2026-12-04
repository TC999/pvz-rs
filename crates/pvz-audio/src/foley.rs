//! Foley sound definitions and playback decision logic.
//!
//! Clean-room translation of `src/PvzpLib/PvzpFoley.{h,cpp}`: the
//! `FoleyType` enum, `gLawnFoleyParamArray` (pitch range, variation sound
//! ids, flags) and the instance scheduling of `PlayFoleyPitch`
//! (too-recent suppression, one-at-a-time refcounting, variation picking
//! with DONT_REPEAT, loop flag).
//!
//! The actual audio output goes through the [`SoundBackend`] trait so the
//! decision layer stays headless-testable and deterministic (M3 replay
//! contract): the RNG is injected rather than global.

/// Max simultaneous instances per foley type. // ref: MAX_FOLEY_INSTANCES
pub const MAX_FOLEY_INSTANCES: usize = 8;
/// Instances younger than this many updates suppress re-play.
/// ref: SoundSystemHasFoleyPlayedTooRecently (< 10 cs)
pub const TOO_RECENT_UPDATES: u64 = 10;

/// Foley behavior flags. // ref: enum FoleyFlags
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct FoleyFlags(pub u32);

impl FoleyFlags {
    pub const LOOP: FoleyFlags = FoleyFlags(1 << 0);
    /// At most 1 instance; replay bumps the refcount and refreshes the time.
    pub const ONE_AT_A_TIME: FoleyFlags = FoleyFlags(1 << 1);
    pub const MUTE_ON_PAUSE: FoleyFlags = FoleyFlags(1 << 2);
    /// Volume follows the music volume instead of the sfx volume.
    pub const USES_MUSIC_VOLUME: FoleyFlags = FoleyFlags(1 << 3);
    /// The picked variation must differ from the previous one.
    pub const DONT_REPEAT: FoleyFlags = FoleyFlags(1 << 4);

    pub fn contains(self, other: FoleyFlags) -> bool {
        self.0 & other.0 == other.0
    }

    /// ref: TestBit(mFoleyFlags, bit)
    pub fn bit(self, idx: u32) -> bool {
        self.0 & (1 << idx) != 0
    }
}

/// ref: enum FoleyType (PvzpFoley.h:44-151)
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[repr(i32)]
pub enum FoleyType {
    Sun = 0,
    Splat,
    Lawnmower,
    Throw,
    SpawnSun,
    Chomp,
    ChompSoft,
    Plant,
    UseShovel,
    Drop,
    Bleep,
    Groan,
    Brains,
    Sukhbir,
    JackInTheBox,
    ArtChallenge,
    Zamboni,
    Thunder,
    Frozen,
    ZombieSplash,
    BowlingImpact,
    Squish,
    TirePop,
    Explosion,
    Slurp,
    LimbsPop,
    PogoZombie,
    SnowPeaSparkles,
    ZombieFalling,
    Puff,
    Fume,
    Coin,
    KernelSplat,
    Digger,
    JackSurprise,
    VaseBreaking,
    PoolCleaner,
    Basketball,
    Ignite,
    Firepea,
    Thump,
    SquashHmm,
    Magnetshroom,
    Butter,
    BungeeScream,
    BossExplosionSmall,
    ShieldHit,
    Swing,
    Bonk,
    Rain,
    DolphinBeforeJumping,
    DolphinAppears,
    PlantWater,
    ZombieEnteringWater,
    GravebusterChomp,
    Cherrybomb,
    JalapenoIgnite,
    ReverseExplosion,
    PlasticHit,
    Winmusic,
    BalloonInflate,
    BigChomp,
    MelonImpact,
    PlantGrow,
    Shoop,
    Juicy,
    NewspaperRarrgh,
    NewspaperRip,
    Floop,
    Coffee,
    LowGroan,
    Prize,
    Yuck,
    Umbrella,
    Grassstep,
    Shovel,
    CobLaunch,
    Watering,
    Polevault,
    GravestoneRumble,
    DirtRise,
    Fertilizer,
    Portal,
    Wakeup,
    Bugspray,
    Scream,
    Paper,
    Moneyfalls,
    Imp,
    HydraulicShort,
    Hydraulic,
    GargantuDeath,
    Ceramic,
    BossBoulderAttack,
    Chime,
    CrazyDaveShort,
    CrazyDaveLong,
    CrazyDaveExtraLong,
    CrazyDaveCrazy,
    Phonograph,
    Dancer,
    FinalFanfare,
    CrazyDaveScream,
    CrazyDaveScream2,
}

pub use FoleyType::*;

/// static per-type parameters. // ref: class FoleyParams
#[derive(Debug, Clone)]
pub struct FoleyParams {
    pub foley_type: FoleyType,
    /// Random pitch jitter range (Sexy::Rand units, percent-ish).
    pub pitch_range: f32,
    /// Up to 10 variation sound ids, `""` terminates the list.
    /// ref: mSfxID[10] (nullptr-terminated)
    pub sfx_ids: Vec<&'static str>,
    pub flags: FoleyFlags,
}

/// One live (or reusable) instance slot. // ref: class FoleyInstance
#[derive(Debug, Clone, Default)]
pub struct FoleyInstance {
    /// Backend handle; None = free slot.
    pub instance: Option<u64>,
    pub ref_count: i32,
    pub paused: bool,
    /// Update count when playback started.
    pub start_time: u64,
}

/// The foley scheduler. // ref: class PvzpFoley
#[derive(Debug)]
pub struct FoleySystem<B: SoundBackend> {
    pub backend: B,
    pub update_count: u64,
    type_data: Vec<FoleyTypeDataEntry>,
}

#[derive(Debug, Clone)]
struct FoleyTypeDataEntry {
    instances: Vec<FoleyInstance>,
    last_variation_played: i32,
}

impl FoleyTypeDataEntry {
    fn new() -> Self {
        Self {
            instances: (0..MAX_FOLEY_INSTANCES)
                .map(|_| FoleyInstance::default())
                .collect(),
            last_variation_played: -1,
        }
    }
}

/// Deterministic RNG port used for variation/pitch rolls.
/// M3 wires the MTRand port (`pvz-core`) into this; tests use a fixed seq.
pub trait FoleyRng {
    /// ref: Sexy::Rand(theRange) — an integer roll in [0, theRange)
    fn rand(&mut self, range: f32) -> f32;
}

/// Sound output abstraction. The kira-backed implementation lives in the app
/// crate; tests use an in-memory mock.
pub trait SoundBackend {
    /// Start playing `sound_id`; returns a backend handle.
    /// `looping` repeats until [`Self::stop`]; `pitch` is a percent offset
    /// (0 = normal, matching C++ AdjustPitch units).
    fn play(&mut self, sound_id: &str, looping: bool, pitch: f32) -> Option<u64>;
    fn stop(&mut self, handle: u64);
    fn set_paused(&mut self, handle: u64, paused: bool);
    fn is_playing(&self, handle: u64) -> bool;
}

impl<B: SoundBackend> FoleySystem<B> {
    pub fn new(backend: B, param_count: usize) -> Self {
        Self {
            backend,
            update_count: 0,
            type_data: (0..param_count)
                .map(|_| FoleyTypeDataEntry::new())
                .collect(),
        }
    }

    /// ref: SoundSystemReleaseFinishedInstances
    pub fn release_finished_instances(&mut self, params: &[FoleyParams]) {
        for (type_idx, entry) in self.type_data.iter_mut().enumerate() {
            let _ = params.get(type_idx);
            for inst in &mut entry.instances {
                if inst.ref_count == 0 {
                    continue;
                }
                if !inst.paused {
                    if let Some(h) = inst.instance {
                        if !self.backend.is_playing(h) {
                            self.backend.stop(h);
                            inst.instance = None;
                            inst.ref_count = 0;
                        }
                    }
                }
            }
        }
    }

    /// ref: SoundSystemHasFoleyPlayedTooRecently
    fn has_played_too_recently(&self, type_idx: usize) -> bool {
        let entry = &self.type_data[type_idx];
        entry.instances.iter().any(|i| {
            i.ref_count != 0 && self.update_count.saturating_sub(i.start_time) < TOO_RECENT_UPDATES
        })
    }

    fn find_instance(&self, type_idx: usize) -> Option<usize> {
        self.type_data[type_idx]
            .instances
            .iter()
            .position(|i| i.ref_count > 0)
    }

    fn get_free_instance(&self, type_idx: usize) -> Option<usize> {
        self.type_data[type_idx]
            .instances
            .iter()
            .position(|i| i.ref_count == 0)
    }

    /// ref: PvzpFoley::PlayFoley (PvzpFoley.cpp:301-308)
    /// `rng` rolls the pitch jitter; variation picking uses the same RNG
    /// (deterministic replay contract, M3 wires the MTRand port in).
    pub fn play_foley(
        &mut self,
        params: &[FoleyParams],
        foley_type: FoleyType,
        rng: &mut dyn FoleyRng,
    ) {
        let type_idx = foley_type as usize;
        let Some(p) = params.get(type_idx) else {
            return;
        };
        self.release_finished_instances(params);

        let pitch = if p.pitch_range != 0.0 {
            rng.rand(p.pitch_range)
        } else {
            0.0
        };
        self.play_foley_pitch(params, foley_type, pitch, rng);
    }

    /// ref: PlayFoleyPitch core (PvzpFoley.cpp:247-299)
    pub fn play_foley_pitch(
        &mut self,
        params: &[FoleyParams],
        foley_type: FoleyType,
        pitch: f32,
        rng: &mut dyn FoleyRng,
    ) {
        let type_idx = foley_type as usize;
        let Some(p) = params.get(type_idx) else {
            return;
        };
        self.release_finished_instances(params);

        // non-looping sounds may not overlap within the too-recent window
        if self.has_played_too_recently(type_idx) && !p.flags.contains(FoleyFlags::LOOP) {
            return;
        }

        // ref: FOLEYFLAGS_ONE_AT_A_TIME handling (lines 254-263)
        if p.flags.contains(FoleyFlags::ONE_AT_A_TIME) {
            if let Some(i) = self.find_instance(type_idx) {
                let inst = &mut self.type_data[type_idx].instances[i];
                inst.ref_count += 1;
                inst.start_time = self.update_count;
                return;
            }
        }

        let Some(slot) = self.get_free_instance(type_idx) else {
            return; // all instances in use
        };

        // variation picking, honoring DONT_REPEAT // ref: lines 268-283
        let mut variations: Vec<usize> = Vec::new();
        for (i, sfx) in p.sfx_ids.iter().enumerate().take(10) {
            if p.flags.contains(FoleyFlags::DONT_REPEAT)
                && self.type_data[type_idx].last_variation_played == i as i32
            {
                continue;
            }
            if sfx.is_empty() {
                break; // nullptr terminator
            }
            variations.push(i);
        }
        if variations.is_empty() {
            return;
        }
        // ref: PvzpPickFromArray → theArray[Rand(theCount)]
        let pick = rng.rand(variations.len() as f32) as usize;
        let variation = variations[pick.min(variations.len() - 1)];
        let sound_id = p.sfx_ids[variation];
        self.type_data[type_idx].last_variation_played = variation as i32;

        let is_looping = p.flags.contains(FoleyFlags::LOOP);
        let handle = self.backend.play(sound_id, is_looping, pitch);
        let Some(handle) = handle else {
            return;
        };
        let inst = &mut self.type_data[type_idx].instances[slot];
        inst.instance = Some(handle);
        inst.ref_count = 1;
        inst.start_time = self.update_count;
        inst.paused = false;
    }

    /// ref: PvzpFoley::StopFoley (lines 310-326)
    pub fn stop_foley(&mut self, foley_type: FoleyType) {
        let type_idx = foley_type as usize;
        for inst in &mut self.type_data[type_idx].instances {
            if inst.ref_count > 0 {
                if let Some(h) = inst.instance {
                    self.backend.stop(h);
                }
                inst.instance = None;
                inst.ref_count = 0;
                inst.paused = false;
            }
        }
    }

    /// Total live refcount of a type (test/diagnostic accessor).
    pub fn refcount_sum(&self, foley_type: FoleyType) -> i32 {
        self.type_data[foley_type as usize]
            .instances
            .iter()
            .map(|i| i.ref_count)
            .sum()
    }

    /// ref: PvzpFoley::IsFoleyPlaying
    pub fn is_foley_playing(&self, foley_type: FoleyType) -> bool {
        self.find_instance(foley_type as usize).is_some()
    }

    /// ref: PvzpFoley::GamePause
    pub fn game_pause(&mut self, entering_pause: bool, params: &[FoleyParams]) {
        for (type_idx, entry) in self.type_data.iter_mut().enumerate() {
            let mute_on_pause = params
                .get(type_idx)
                .map(|p| p.flags.bit(2))
                .unwrap_or(false);
            for inst in &mut entry.instances {
                if inst.ref_count > 0 {
                    if entering_pause {
                        if let Some(h) = inst.instance {
                            if mute_on_pause {
                                self.backend.set_paused(h, true);
                                inst.paused = true;
                            }
                        }
                    } else if inst.paused {
                        if let Some(h) = inst.instance {
                            self.backend.set_paused(h, false);
                        }
                        inst.paused = false;
                    }
                }
            }
        }
    }
}
