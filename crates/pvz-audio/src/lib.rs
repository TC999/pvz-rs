//! PvZ-Portable Rust rewrite — `pvz-audio`.
//!
//! M2: headless audio decision layer — the foley scheduling of
//! `src/PvzpLib/PvzpFoley.cpp` and the music burst state machine of
//! `src/Lawn/System/Music.cpp`. Audio output goes through the
//! [`foley::SoundBackend`] trait; the kira-backed implementation is wired in
//! the app crate when a sound device is available.

pub mod foley;
pub mod foley_table;
pub mod mo3;
pub mod music;

pub use foley::{
    FoleyFlags, FoleyInstance, FoleyParams, FoleyRng, FoleySystem, FoleyType, SoundBackend,
    MAX_FOLEY_INSTANCES, TOO_RECENT_UPDATES,
};
pub use foley_table::{lawn_foley_params, NUM_FOLEY};
pub use mo3::{Mo3Event, Mo3Player, SampleBackend};
pub use music::{
    burst_scheme, setup_volume_for_tune, tune_plan, BurstScheme, BurstState, DrumsState, MusicFile,
    MusicStateMachine, MusicTune, TunePlan,
};

/// In-memory sound backend for tests: records play/stop/pause calls.
#[derive(Debug, Default)]
pub struct MockBackend {
    /// (handle, sound_id, looping, pitch, stopped, paused)
    pub calls: Vec<MockCall>,
    next_handle: u64,
    /// sounds that report `is_playing == false` (finished) on the next poll
    pub finished: Vec<u64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MockCall {
    pub handle: u64,
    pub sound_id: String,
    pub looping: bool,
    pub pitch: f32,
    pub stopped: bool,
    pub paused: bool,
}

impl MockBackend {
    /// Calls that actually started (not just got stopped).
    pub fn started(&self) -> Vec<&MockCall> {
        self.calls.iter().filter(|c| !c.stopped).collect()
    }
}

impl SoundBackend for MockBackend {
    fn play(&mut self, sound_id: &str, looping: bool, pitch: f32) -> Option<u64> {
        self.next_handle += 1;
        let h = self.next_handle;
        self.calls.push(MockCall {
            handle: h,
            sound_id: sound_id.to_string(),
            looping,
            pitch,
            stopped: false,
            paused: false,
        });
        Some(h)
    }

    fn stop(&mut self, handle: u64) {
        for c in self.calls.iter_mut().rev() {
            if c.handle == handle {
                c.stopped = true;
                break;
            }
        }
    }

    fn set_paused(&mut self, handle: u64, paused: bool) {
        for c in self.calls.iter_mut().rev() {
            if c.handle == handle {
                c.paused = paused;
                break;
            }
        }
    }

    fn is_playing(&self, handle: u64) -> bool {
        !self.finished.contains(&handle)
    }
}

/// Fixed-sequence RNG for deterministic tests.
pub struct SeqRng(pub Vec<f32>);

impl FoleyRng for SeqRng {
    fn rand(&mut self, _range: f32) -> f32 {
        if self.0.is_empty() {
            0.0
        } else {
            self.0.remove(0)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use foley::FoleySystem;

    fn sunflower_params() -> Vec<FoleyParams> {
        // two-entry param table: Sun (1 variation), Splat (3 variations + DONT_REPEAT)
        vec![
            FoleyParams {
                foley_type: FoleyType::Sun,
                pitch_range: 10.0,
                sfx_ids: vec!["SOUND_POINTS"],
                flags: FoleyFlags::default(),
            },
            FoleyParams {
                foley_type: FoleyType::Splat,
                pitch_range: 10.0,
                sfx_ids: vec!["SOUND_SPLAT", "SOUND_SPLAT2", "SOUND_SPLAT3"],
                flags: FoleyFlags(1 << 4), // DONT_REPEAT
            },
        ]
    }

    #[derive(Default)]
    struct FixedRng(f32);
    impl FoleyRng for FixedRng {
        fn rand(&mut self, range: f32) -> f32 {
            self.0.min(range - 1.0).max(0.0)
        }
    }

    #[test]
    fn foley_cpp_names_resolve() {
        // every param-table type round-trips through its C++ spelling
        for p in lawn_foley_params() {
            assert_eq!(
                FoleyType::from_cpp_name(p.foley_type.cpp_name()),
                Some(p.foley_type),
                "{} did not round-trip",
                p.foley_type.cpp_name()
            );
        }
        assert_eq!(
            FoleyType::from_cpp_name("FOLEY_FINAL_FANFARE"),
            Some(FoleyType::FinalFanfare)
        );
        assert_eq!(
            FoleyType::from_cpp_name("FOLEY_PLANT"),
            Some(FoleyType::Plant)
        );
        assert_eq!(
            FoleyType::from_cpp_name("FOLEY_JACKINTHEBOX"),
            Some(FoleyType::JackInTheBox)
        );
        assert_eq!(FoleyType::from_cpp_name("FOLEY_NOPE"), None);
        assert_eq!(FoleyType::FinalFanfare.cpp_name(), "FOLEY_FINAL_FANFARE");
        assert_eq!(FoleyType::Sun.cpp_name(), "FOLEY_SUN");
    }

    #[test]
    fn lawn_table_aligns_with_enum_order() {
        let params = lawn_foley_params();
        assert_eq!(params.len(), NUM_FOLEY);
        assert_eq!(NUM_FOLEY, 104);
        for (i, p) in params.iter().enumerate() {
            assert_eq!(p.foley_type as usize, i, "entry {} out of order", i);
            assert!(!p.sfx_ids.is_empty(), "entry {} has no sounds", i);
        }
        // spot checks from the C++ table
        assert_eq!(params[0].sfx_ids, vec!["SOUND_POINTS"]);
        assert!((params[0].pitch_range - 10.0).abs() < 1e-5);
        assert_eq!(
            params[1].sfx_ids,
            vec!["SOUND_SPLAT", "SOUND_SPLAT2", "SOUND_SPLAT3"]
        );
        // FOLEY_JACKINTHEBOX flags = 7 (LOOP | ONE_AT_A_TIME | MUTE_ON_PAUSE)
        assert_eq!(params[14].foley_type, FoleyType::JackInTheBox);
        assert!(params[14].flags.contains(FoleyFlags::LOOP));
        assert!(params[14].flags.contains(FoleyFlags::ONE_AT_A_TIME));
        assert!(params[14].flags.contains(FoleyFlags::MUTE_ON_PAUSE));
        // FOLEY_RAIN flags = 5 (LOOP | MUTE_ON_PAUSE); RAIN is index 49
        assert_eq!(params[49].foley_type, FoleyType::Rain);
        assert!(params[49].flags.contains(FoleyFlags::LOOP));
        assert!(params[49].flags.contains(FoleyFlags::MUTE_ON_PAUSE));
        // FOLEY_DANCER flags = 6 (ONE_AT_A_TIME | MUTE_ON_PAUSE); index 100
        assert_eq!(params[100].foley_type, FoleyType::Dancer);
        assert!(params[100].flags.contains(FoleyFlags::ONE_AT_A_TIME));
        assert!(params[100].flags.contains(FoleyFlags::MUTE_ON_PAUSE));
    }

    #[test]
    fn play_foley_picks_sound_and_sets_instance() {
        let params = sunflower_params();
        let mut sys = FoleySystem::new(MockBackend::default(), params.len());
        sys.play_foley(&params, FoleyType::Sun, &mut FixedRng(5.0));
        let started = sys.backend.started();
        assert_eq!(started.len(), 1);
        assert_eq!(started[0].sound_id, "SOUND_POINTS");
        assert!((started[0].pitch - 5.0).abs() < 1e-5);
        assert!(sys.is_foley_playing(FoleyType::Sun));
    }

    #[test]
    fn too_recent_suppression() {
        let params = sunflower_params();
        let mut sys = FoleySystem::new(MockBackend::default(), params.len());
        sys.play_foley(&params, FoleyType::Sun, &mut FixedRng(0.0));
        // within the 10-update window a second play is suppressed
        sys.update_count = 5;
        sys.play_foley(&params, FoleyType::Sun, &mut FixedRng(0.0));
        assert_eq!(sys.backend.started().len(), 1);
        // after the window it plays again
        sys.update_count = 20;
        sys.play_foley(&params, FoleyType::Sun, &mut FixedRng(0.0));
        assert_eq!(sys.backend.started().len(), 2);
    }

    #[test]
    fn dont_repeat_excludes_last_variation() {
        let params = sunflower_params();
        let mut sys = FoleySystem::new(MockBackend::default(), params.len());
        // roll 0 first → variation 0 (SOUND_SPLAT)
        sys.play_foley(&params, FoleyType::Splat, &mut SeqRng(vec![0.0, 0.0]));
        // next roll 0 must be redirected (variation 0 excluded → picks from {1,2} → index roll 0 → 1)
        sys.update_count = 100;
        sys.play_foley(&params, FoleyType::Splat, &mut SeqRng(vec![0.0, 0.0]));
        let ids: Vec<&str> = sys
            .backend
            .started()
            .iter()
            .map(|c| c.sound_id.as_str())
            .collect();
        assert_eq!(ids[0], "SOUND_SPLAT");
        assert_eq!(ids[1], "SOUND_SPLAT2");
    }

    #[test]
    fn stop_foley_clears_instances() {
        let params = sunflower_params();
        let mut sys = FoleySystem::new(MockBackend::default(), params.len());
        sys.play_foley(&params, FoleyType::Sun, &mut FixedRng(0.0));
        assert!(sys.is_foley_playing(FoleyType::Sun));
        sys.stop_foley(FoleyType::Sun);
        assert!(!sys.is_foley_playing(FoleyType::Sun));
        assert!(sys.backend.calls.iter().any(|c| c.stopped));
    }

    #[test]
    fn one_at_a_time_bumps_refcount() {
        // param table must cover the enum index (JackInTheBox = 14)
        let mut params = Vec::new();
        for i in 0..15 {
            params.push(FoleyParams {
                foley_type: FoleyType::Sun,
                pitch_range: 0.0,
                sfx_ids: vec!["SOUND_DUMMY"],
                flags: FoleyFlags::default(),
            });
            let _ = i;
        }
        params[14] = FoleyParams {
            foley_type: FoleyType::JackInTheBox,
            pitch_range: 0.0,
            sfx_ids: vec!["SOUND_JACKINTHEBOX"],
            flags: FoleyFlags(1 << 1), // ONE_AT_A_TIME
        };
        let mut sys = FoleySystem::new(MockBackend::default(), params.len());
        sys.update_count = 100;
        sys.play_foley(&params, FoleyType::JackInTheBox, &mut FixedRng(0.0));
        sys.update_count = 200;
        sys.play_foley(&params, FoleyType::JackInTheBox, &mut FixedRng(0.0));
        // only ONE start; the second play bumped the refcount instead
        assert_eq!(sys.backend.started().len(), 1);
        assert_eq!(sys.refcount_sum(FoleyType::JackInTheBox), 2);
    }

    #[test]
    fn game_pause_freezes_only_the_mute_on_pause_instances() {
        // ref: PvzpFoley::GamePause (PvzpFoley.cpp:327-359) -- entering the
        // pause freezes the MUTE_ON_PAUSE instances and leaves the rest alone;
        // leaving it wakes the frozen ones.
        let params = vec![
            FoleyParams {
                foley_type: FoleyType::Sun,
                pitch_range: 0.0,
                sfx_ids: vec!["SOUND_POINTS"],
                flags: FoleyFlags::default(),
            },
            FoleyParams {
                foley_type: FoleyType::Splat,
                pitch_range: 0.0,
                sfx_ids: vec!["SOUND_SPLAT"],
                flags: FoleyFlags::MUTE_ON_PAUSE,
            },
        ];
        let mut sys = FoleySystem::new(MockBackend::default(), params.len());
        sys.play_foley(&params, FoleyType::Sun, &mut FixedRng(0.0));
        sys.play_foley(&params, FoleyType::Splat, &mut FixedRng(0.0));
        sys.game_pause(true, &params);
        let paused: Vec<bool> = sys.backend.calls.iter().map(|c| c.paused).collect();
        assert_eq!(paused, vec![false, true], "only the MUTE_ON_PAUSE one freezes");
        sys.game_pause(false, &params);
        assert!(
            sys.backend.calls.iter().all(|c| !c.paused),
            "the resume wakes the frozen instance"
        );
    }

    #[test]
    fn cancel_paused_foley_drops_only_the_frozen_instances() {
        // ref: PvzpFoley::CancelPausedFoley (PvzpFoley.cpp:362-379) -- the
        // Restart / Main Menu paths drop what the pause froze; the ordinary
        // sounds keep playing.
        let params = vec![
            FoleyParams {
                foley_type: FoleyType::Sun,
                pitch_range: 0.0,
                sfx_ids: vec!["SOUND_POINTS"],
                flags: FoleyFlags::default(),
            },
            FoleyParams {
                foley_type: FoleyType::Splat,
                pitch_range: 0.0,
                sfx_ids: vec!["SOUND_SPLAT"],
                flags: FoleyFlags::MUTE_ON_PAUSE,
            },
        ];
        let mut sys = FoleySystem::new(MockBackend::default(), params.len());
        sys.play_foley(&params, FoleyType::Sun, &mut FixedRng(0.0));
        sys.play_foley(&params, FoleyType::Splat, &mut FixedRng(0.0));
        sys.game_pause(true, &params);
        sys.cancel_paused_foley();
        assert!(!sys.is_foley_playing(FoleyType::Splat), "the frozen foley is dropped");
        assert!(sys.is_foley_playing(FoleyType::Sun), "the other foley stays");
        assert!(
            sys.backend.calls.iter().any(|c| c.stopped && c.paused),
            "the backend handle was stopped"
        );
    }
}
