//! Music tune table and the burst/drum state machine.
//!
//! Clean-room translation of `src/Lawn/System/Music.{h,cpp}`: the
//! `MusicTune`/`MusicFile` enums, the tune -> start-order table from
//! `PlayMusic`, and the pure decision logic of `UpdateMusicBurst`
//! (burst states and drum states driven by frame counters; the number of
//! zombies on screen arrives as a parameter so this stays headless).
//! Actual stream mixing is a backend concern (kira, wired in the app).

/// ref: enum MusicTune (Music.h:36-53)
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[repr(i32)]
pub enum MusicTune {
    None = -1,
    DayGrasswalk = 1,
    NightMoongrains,
    PoolWateryGraves,
    FogRigorMormist,
    RoofGrazeTheRoof,
    ChooseYourSeeds,
    TitleCrazyDaveMainTheme,
    ZenGarden,
    PuzzleCerebrawl,
    MinigameLoonboon,
    Conveyer,
    FinalBossBrainiacManiac,
    CreditsZombiesOnYourLawn,
}

/// ref: enum MusicFile (Music.h:55-63)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum MusicFile {
    None = -1,
    MainMusic = 1,
    Drums,
    Hihats,
    CreditsZombiesOnYourLawn,
}

/// ref: enum MusicBurstState
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BurstState {
    Off,
    Starting,
    On,
    Finishing,
}

/// ref: enum MusicDrumsState
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DrumsState {
    Off,
    OnQueued,
    On,
    OffQueued,
    Fading,
}

/// Per-tune playback plan resolved from `PlayMusic`.
#[derive(Debug, Clone, PartialEq)]
pub struct TunePlan {
    pub tune: MusicTune,
    pub main_file: MusicFile,
    /// Some(file) when a second stream joins (drums of NightMoongrains).
    pub drums_file: Option<MusicFile>,
    pub main_start_order: i32,
    pub drums_start_order: i32,
}

/// Resolve a tune to its playback plan (files + default start orders).
/// `the_offset == -1` selects the per-tune default.
/// // ref: Music::PlayMusic (Music.cpp:265-377)
pub fn tune_plan(tune: MusicTune, the_offset: i32, drums_offset: i32) -> TunePlan {
    let mut main_start_order = the_offset;
    let mut drums_start_order = drums_offset;
    let (main_file, drums_file) = match tune {
        MusicTune::DayGrasswalk => {
            if main_start_order == -1 {
                main_start_order = 0;
            }
            (MusicFile::MainMusic, None)
        }
        MusicTune::NightMoongrains => {
            if main_start_order == -1 {
                main_start_order = 0x30;
                drums_start_order = 0x5C;
            }
            (MusicFile::MainMusic, Some(MusicFile::Drums))
        }
        MusicTune::PoolWateryGraves => {
            if main_start_order == -1 {
                main_start_order = 0x5E;
            }
            (MusicFile::MainMusic, None)
        }
        MusicTune::FogRigorMormist => {
            if main_start_order == -1 {
                main_start_order = 0x7D;
            }
            (MusicFile::MainMusic, None)
        }
        MusicTune::RoofGrazeTheRoof => {
            if main_start_order == -1 {
                main_start_order = 0xB8;
            }
            (MusicFile::MainMusic, None)
        }
        MusicTune::ChooseYourSeeds => {
            if main_start_order == -1 {
                main_start_order = 0x7A;
            }
            (MusicFile::MainMusic, None)
        }
        MusicTune::TitleCrazyDaveMainTheme => {
            if main_start_order == -1 {
                main_start_order = 0x98;
            }
            (MusicFile::MainMusic, None)
        }
        MusicTune::ZenGarden => {
            if main_start_order == -1 {
                main_start_order = 0xDD;
            }
            (MusicFile::MainMusic, None)
        }
        MusicTune::PuzzleCerebrawl => {
            if main_start_order == -1 {
                main_start_order = 0xB1;
            }
            (MusicFile::MainMusic, None)
        }
        MusicTune::MinigameLoonboon => {
            if main_start_order == -1 {
                main_start_order = 0xA6;
            }
            (MusicFile::MainMusic, None)
        }
        MusicTune::Conveyer => {
            if main_start_order == -1 {
                main_start_order = 0xD4;
            }
            (MusicFile::MainMusic, None)
        }
        MusicTune::FinalBossBrainiacManiac => {
            if main_start_order == -1 {
                main_start_order = 0x9E;
            }
            (MusicFile::MainMusic, None)
        }
        MusicTune::CreditsZombiesOnYourLawn => {
            if main_start_order == -1 {
                main_start_order = 0;
            }
            (MusicFile::CreditsZombiesOnYourLawn, None)
        }
        MusicTune::None => (MusicFile::None, None),
    };
    TunePlan {
        tune,
        main_file,
        drums_file,
        main_start_order,
        drums_start_order,
    }
}

/// Burst scheme of a tune. // ref: aBurstScheme (Music.cpp:410-417)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BurstScheme {
    /// Not burstable (title, zen, credits...).
    None,
    /// DayGrasswalk / PoolWateryGraves / FogRigorMormist / RoofGrazeTheRoof:
    /// extra fade track layer.
    Layer,
    /// NightMoongrains: separate drums stream.
    Drums,
}

pub fn burst_scheme(tune: MusicTune) -> BurstScheme {
    match tune {
        MusicTune::DayGrasswalk
        | MusicTune::PoolWateryGraves
        | MusicTune::FogRigorMormist
        | MusicTune::RoofGrazeTheRoof => BurstScheme::Layer,
        MusicTune::NightMoongrains => BurstScheme::Drums,
        _ => BurstScheme::None,
    }
}

/// Pure state machine of the burst/drum logic.
/// // ref: Music state fields (Music.h:94-111)
#[derive(Debug, Clone)]
pub struct MusicStateMachine {
    pub cur_tune: MusicTune,
    pub burst_state: BurstState,
    pub burst_counter: i32,
    pub drums_state: DrumsState,
    pub drums_counter: i32,
    /// ref: mBurstOverride: -1 auto, 1 force-on, 2 force-finish
    pub burst_override: i32,
    pub fade_out_counter: i32,
    pub fade_out_duration: i32,
    /// ref: mQueuedDrumTrackPackedOrder — low 16 bits = music order
    pub queued_drum_order: u32,
    /// Order the drum stream must jump to when the night burst starts
    /// (ref: `aDrumsJumpOrder = (aOrderMain % 2 == 0) ? 76 : 77`).
    drums_jump_order: Option<usize>,
}

impl Default for MusicStateMachine {
    fn default() -> Self {
        Self {
            cur_tune: MusicTune::None,
            burst_state: BurstState::Off,
            burst_counter: 0,
            drums_state: DrumsState::Off,
            drums_counter: 0,
            burst_override: -1,
            fade_out_counter: 0,
            fade_out_duration: 0,
            // ref: Music::Music (Music.cpp:48) -- mQueuedDrumTrackPackedOrder = -1
            queued_drum_order: u32::MAX,
            drums_jump_order: None,
        }
    }
}

impl MusicStateMachine {
    /// ref: StartBurst (Music.cpp:385-392)
    pub fn start_burst(&mut self) {
        if self.burst_state == BurstState::Off {
            self.burst_state = BurstState::Starting;
            self.burst_counter = 400;
        }
    }

    /// ref: FadeOut (Music.cpp:394-401)
    pub fn fade_out(&mut self, duration: i32) {
        if self.cur_tune != MusicTune::None {
            self.fade_out_counter = duration;
            self.fade_out_duration = duration;
        }
    }

    /// One tick of `UpdateMusicBurst` (Music.cpp:403-560).
    /// `zombies_on_screen` replaces the mBoard->CountZombiesOnScreen() query;
    /// `order_main` replaces GetMusicOrder(main) (the app reads it from the
    /// backend; tests advance it manually).
    /// Returns (drums_volume, fade_track_volume, main_track_volume).
    pub fn update_burst(&mut self, zombies_on_screen: i32, order_main: u32) -> (f32, f32, f32) {
        let scheme = burst_scheme(self.cur_tune);
        if scheme == BurstScheme::None {
            return (0.0, 0.0, 1.0);
        }

        if self.burst_counter > 0 {
            self.burst_counter -= 1;
        }
        if self.drums_counter > 0 {
            self.drums_counter -= 1;
        }

        let mut fade_volume = 0.0f32;
        let mut main_volume = 1.0f32;
        match self.burst_state {
            BurstState::Off => {
                if zombies_on_screen >= 10 || self.burst_override == 1 {
                    self.start_burst();
                }
            }
            BurstState::Starting => {
                if scheme == BurstScheme::Layer {
                    // linear ramp 0->1 across the 400-tick window
                    fade_volume = linear_curve(400, 0, self.burst_counter, 0.0, 1.0);
                    if self.burst_counter == 100 {
                        self.drums_state = DrumsState::OnQueued;
                        self.queued_drum_order = order_main;
                    } else if self.burst_counter == 0 {
                        self.burst_state = BurstState::On;
                        self.burst_counter = 800;
                    }
                } else {
                    // Drums scheme
                    match self.drums_state {
                        DrumsState::Off => {
                            self.drums_state = DrumsState::OnQueued;
                            self.queued_drum_order = order_main;
                            self.burst_counter = 400;
                        }
                        DrumsState::OnQueued => {
                            self.burst_counter = 400;
                        }
                        _ => {
                            main_volume = linear_curve(400, 0, self.burst_counter, 1.0, 0.0);
                            if self.burst_counter == 0 {
                                self.burst_state = BurstState::On;
                                self.burst_counter = 800;
                            }
                        }
                    }
                }
            }
            BurstState::On => {
                fade_volume = 1.0;
                if scheme == BurstScheme::Drums {
                    main_volume = 0.0;
                }
                if self.burst_counter == 0
                    && ((zombies_on_screen < 4 && self.burst_override == -1)
                        || self.burst_override == 2)
                {
                    if scheme == BurstScheme::Layer {
                        self.burst_state = BurstState::Finishing;
                        self.burst_counter = 800;
                        self.drums_state = DrumsState::OffQueued;
                        self.queued_drum_order = order_main;
                    } else {
                        self.burst_state = BurstState::Finishing;
                        self.burst_counter = 1100;
                        self.drums_state = DrumsState::Fading;
                        self.drums_counter = 800;
                    }
                }
            }
            BurstState::Finishing => {
                if scheme == BurstScheme::Layer {
                    fade_volume = linear_curve(800, 0, self.burst_counter, 1.0, 0.0);
                } else {
                    main_volume = linear_curve(400, 0, self.burst_counter, 0.0, 1.0);
                }
                if self.burst_counter == 0 && self.drums_state == DrumsState::Off {
                    self.burst_state = BurstState::Off;
                }
            }
        }

        // ref: lines 502-547 — drum stream transitions driven by order alignment
        let mut drums_volume = 0.0f32;
        let order_queued = self.queued_drum_order & 0xFFFF;
        let order_main_low = order_main & 0xFFFF;
        match self.drums_state {
            DrumsState::OnQueued => {
                if order_main_low != order_queued {
                    drums_volume = 1.0;
                    self.drums_state = DrumsState::On;
                    // ref: Music.cpp:523 -- the night drum stream jumps to
                    // one of the two drum pattern orders on its first beat.
                    if scheme == BurstScheme::Drums {
                        self.drums_jump_order = Some(if order_main_low % 2 == 0 { 76 } else { 77 });
                    }
                }
            }
            DrumsState::On => {
                drums_volume = 1.0;
            }
            DrumsState::OffQueued => {
                drums_volume = 1.0;
                if order_main_low != order_queued && scheme == BurstScheme::Layer {
                    self.drums_state = DrumsState::Fading;
                    self.drums_counter = 50;
                }
            }
            DrumsState::Fading => {
                drums_volume = if scheme == BurstScheme::Drums {
                    linear_curve(800, 0, self.drums_counter, 1.0, 0.0)
                } else {
                    linear_curve(50, 0, self.drums_counter, 1.0, 0.0)
                };
                if self.drums_counter == 0 {
                    self.drums_state = DrumsState::Off;
                }
            }
            DrumsState::Off => {}
        }
        (drums_volume, fade_volume, main_volume)
    }

    /// ref: MusicUpdate fade part (Music.cpp:562-574);
    /// returns Some(volume) while fading, None when idle. StopAllMusic fires
    /// when the counter hits zero (cur_tune reset by the caller).
    pub fn update_fade(&mut self) -> Option<f32> {
        if self.fade_out_counter > 0 {
            self.fade_out_counter -= 1;
            if self.fade_out_counter == 0 {
                None
            } else {
                Some(linear_curve(
                    self.fade_out_duration,
                    0,
                    self.fade_out_counter,
                    1.0,
                    0.0,
                ))
            }
        } else {
            None
        }
    }

    /// ref: MakeSureMusicIsPlaying — true when a (re)start is needed.
    pub fn needs_switch(&self, tune: MusicTune) -> bool {
        self.cur_tune != tune
    }

    /// Take the pending night drum-stream jump order (see `drums_jump_order`).
    pub fn take_drums_jump(&mut self) -> Option<usize> {
        self.drums_jump_order.take()
    }

    /// ref: Music::StopAllMusic (Music.cpp:207-228) -- reset the scheduling
    /// state (the shell also drops the tracker sessions).
    pub fn stop_all(&mut self) {
        self.cur_tune = MusicTune::None;
        self.queued_drum_order = u32::MAX; // C++ mQueuedDrumTrackPackedOrder = -1
        self.burst_state = BurstState::Off;
        self.drums_state = DrumsState::Off;
        self.fade_out_counter = 0;
        self.fade_out_duration = 0;
        self.drums_jump_order = None;
    }
}

/// Per-channel volume for the main music stream (`Music::SetupVolumeForTune`).
///
/// ref: Music.cpp:118-173. `aMainEnd` channels play at 1.0; the drum channel
/// group plays at `drums_volume`, the hihat group at `hihats_volume` (max of
/// both when a channel is in both groups); channels outside every group are
/// silent. Tunes with no scheme keep all 30 channels at 1.0.
pub fn setup_volume_for_tune(
    tune: MusicTune,
    drums_volume: f32,
    hihats_volume: f32,
) -> [f32; 30] {
    const TRACK_COUNT: usize = 30;
    let (main_end, drums, hihats): (usize, Option<(usize, usize)>, &[(usize, usize)]) = match tune {
        MusicTune::DayGrasswalk => (23, Some((24, 26)), &[(27, 27)]),
        MusicTune::PoolWateryGraves => (17, Some((18, 28)), &[(18, 24), (29, 29)]),
        MusicTune::FogRigorMormist => (15, Some((16, 22)), &[(23, 23)]),
        MusicTune::RoofGrazeTheRoof => (17, Some((18, 20)), &[(21, 21)]),
        _ => (29, None, &[]),
    };
    let mut volumes = [0.0f32; TRACK_COUNT];
    for (track, volume) in volumes.iter_mut().enumerate() {
        if track <= main_end {
            *volume = 1.0;
            continue;
        }
        let is_drums = drums.is_some_and(|(start, end)| track >= start && track <= end);
        let is_hihats = hihats
            .iter()
            .any(|&(start, end)| track >= start && track <= end);
        *volume = match (is_drums, is_hihats) {
            (true, true) => drums_volume.max(hihats_volume),
            (true, false) => drums_volume,
            (false, true) => hihats_volume,
            (false, false) => 0.0,
        };
    }
    volumes
}

/// ref: PvzpAnimateCurveFloat with CURVE_LINEAR: a full linear lerp across
/// [theTimeStart, theTimeEnd] evaluated at theTimeAge.
fn linear_curve(time_start: i32, time_end: i32, time_age: i32, start: f32, end: f32) -> f32 {
    let span = (time_start - time_end) as f32;
    if span <= 0.0 {
        return end;
    }
    // theTimeAge counts DOWN from time_start to time_end
    let t = (time_start - time_age) as f32 / span;
    start + t * (end - start)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tune_default_orders_match_cpp() {
        // ref: PlayMusic switch defaults
        assert_eq!(
            tune_plan(MusicTune::DayGrasswalk, -1, -1).main_start_order,
            0
        );
        let night = tune_plan(MusicTune::NightMoongrains, -1, -1);
        assert_eq!(night.main_start_order, 0x30);
        assert_eq!(night.drums_start_order, 0x5C);
        assert_eq!(night.drums_file, Some(MusicFile::Drums));
        assert_eq!(
            tune_plan(MusicTune::PoolWateryGraves, -1, -1).main_start_order,
            0x5E
        );
        assert_eq!(
            tune_plan(MusicTune::FogRigorMormist, -1, -1).main_start_order,
            0x7D
        );
        assert_eq!(
            tune_plan(MusicTune::RoofGrazeTheRoof, -1, -1).main_start_order,
            0xB8
        );
        assert_eq!(
            tune_plan(MusicTune::ChooseYourSeeds, -1, -1).main_start_order,
            0x7A
        );
        assert_eq!(
            tune_plan(MusicTune::TitleCrazyDaveMainTheme, -1, -1).main_start_order,
            0x98
        );
        assert_eq!(
            tune_plan(MusicTune::ZenGarden, -1, -1).main_start_order,
            0xDD
        );
        assert_eq!(
            tune_plan(MusicTune::PuzzleCerebrawl, -1, -1).main_start_order,
            0xB1
        );
        assert_eq!(
            tune_plan(MusicTune::MinigameLoonboon, -1, -1).main_start_order,
            0xA6
        );
        assert_eq!(
            tune_plan(MusicTune::Conveyer, -1, -1).main_start_order,
            0xD4
        );
        assert_eq!(
            tune_plan(MusicTune::FinalBossBrainiacManiac, -1, -1).main_start_order,
            0x9E
        );
        assert_eq!(
            tune_plan(MusicTune::CreditsZombiesOnYourLawn, -1, -1).main_file,
            MusicFile::CreditsZombiesOnYourLawn
        );
        // explicit offsets override the defaults
        assert_eq!(
            tune_plan(MusicTune::DayGrasswalk, 42, -1).main_start_order,
            42
        );
    }

    #[test]
    fn burst_triggers_and_recovers_layer_scheme() {
        let mut m = MusicStateMachine {
            cur_tune: MusicTune::DayGrasswalk,
            ..Default::default()
        };
        assert_eq!(burst_scheme(MusicTune::DayGrasswalk), BurstScheme::Layer);

        // 9 zombies: no burst
        m.update_burst(9, 0);
        assert_eq!(m.burst_state, BurstState::Off);
        // 10 zombies: burst starts
        m.update_burst(10, 0);
        assert_eq!(m.burst_state, BurstState::Starting);
        assert_eq!(m.burst_counter, 400);

        // run the Starting window with an advancing music order; at counter==100
        // the drums queue on, and they flip ON when the order moves
        let mut order: u32 = 10;
        let mut saw_drums_queued = false;
        let mut saw_drums_on = false;
        for _ in 0..500 {
            order += 1;
            let (drums_v, _, _) = m.update_burst(10, order);
            if m.drums_state == DrumsState::OnQueued {
                saw_drums_queued = true;
            }
            if m.drums_state == DrumsState::On {
                saw_drums_on = true;
                assert!((drums_v - 1.0).abs() < 1e-4);
            }
            if m.burst_state == BurstState::On {
                break;
            }
        }
        assert!(saw_drums_queued);
        assert!(saw_drums_on);
        assert_eq!(m.burst_state, BurstState::On);
        assert_eq!(m.burst_counter, 800);

        // On state holds while zombies >= 4
        m.update_burst(10, order);
        assert_eq!(m.burst_state, BurstState::On);

        // drain the remaining On counter, then drop below 4
        for _ in 0..801 {
            order += 1;
            m.update_burst(10, order);
        }
        let (_, _, _) = m.update_burst(3, order);
        assert_eq!(m.burst_state, BurstState::Finishing);
        assert_eq!(m.burst_counter, 800);

        // run out the Finishing window → back to Off
        for _ in 0..802 {
            order += 1;
            m.update_burst(0, order);
            if m.burst_state == BurstState::Off {
                break;
            }
        }
        assert_eq!(m.burst_state, BurstState::Off);
    }

    #[test]
    fn drums_scheme_switches_main_off() {
        let mut m = MusicStateMachine {
            cur_tune: MusicTune::NightMoongrains,
            ..Default::default()
        };
        assert_eq!(burst_scheme(MusicTune::NightMoongrains), BurstScheme::Drums);

        let mut order: u32 = 1;
        m.update_burst(10, order); // Off → StartBurst (counter 400)
        let mut main_hit_zero = false;
        let mut main_reached_on = false;
        for _ in 0..800 {
            order += 1;
            let (_, _, main_v) = m.update_burst(10, order);
            if m.burst_state == BurstState::On {
                if main_reached_on {
                    // from the tick after entering On, main is muted
                    main_hit_zero = true;
                    assert!((main_v - 0.0).abs() < 1e-4, "drums scheme mutes main");
                    break;
                }
                main_reached_on = true;
            }
        }
        assert!(main_hit_zero, "burst should reach On within the window");
    }

    #[test]
    fn fade_out_counts_down_to_stop() {
        let mut m = MusicStateMachine {
            cur_tune: MusicTune::TitleCrazyDaveMainTheme,
            ..Default::default()
        };
        m.fade_out(10);
        let mut volumes = Vec::new();
        for _ in 0..11 {
            if let Some(v) = m.update_fade() {
                volumes.push(v);
            }
        }
        // 9 audible ticks then the stop tick (None at counter 0)
        assert_eq!(volumes.len(), 9);
        assert!(volumes[0] < 1.0 && volumes[0] > 0.8);
        assert!(volumes[8] < 0.2);
        assert_eq!(m.fade_out_counter, 0);
    }

    #[test]
    fn non_burstable_tunes_ignore_burst() {
        let mut m = MusicStateMachine {
            cur_tune: MusicTune::ZenGarden,
            ..Default::default()
        };
        let (drums, fade, main) = m.update_burst(50, 0);
        assert_eq!(m.burst_state, BurstState::Off);
        assert!((drums - 0.0).abs() < 1e-6);
        assert!((fade - 0.0).abs() < 1e-6);
        assert!((main - 1.0).abs() < 1e-6);
    }

    #[test]
    fn setup_volume_for_tune_matches_the_channel_groups() {
        // Day: main 0..23, drums 24..26, hihats 27, unassigned 28/29 silent.
        let day = setup_volume_for_tune(MusicTune::DayGrasswalk, 0.25, 0.75);
        assert!(day[..=23].iter().all(|v| (*v - 1.0).abs() < 1e-6));
        assert!((day[24] - 0.25).abs() < 1e-6);
        assert!((day[26] - 0.25).abs() < 1e-6);
        assert!((day[27] - 0.75).abs() < 1e-6);
        assert_eq!(day[28], 0.0);
        assert_eq!(day[29], 0.0);

        // Pool: main 0..17, drums 18..28, hihats 18..24 + 29 (overlap takes max).
        let pool = setup_volume_for_tune(MusicTune::PoolWateryGraves, 0.25, 0.75);
        assert!(pool[..=17].iter().all(|v| (*v - 1.0).abs() < 1e-6));
        for v in &pool[18..=24] {
            assert!((*v - 0.75).abs() < 1e-6, "overlap takes max");
        }
        for v in &pool[25..=28] {
            assert!((*v - 0.25).abs() < 1e-6);
        }
        assert!((pool[29] - 0.75).abs() < 1e-6);

        // Fog: main 0..15, drums 16..22, hihats 23.
        let fog = setup_volume_for_tune(MusicTune::FogRigorMormist, 0.25, 0.75);
        assert!(fog[..=15].iter().all(|v| (*v - 1.0).abs() < 1e-6));
        assert!(fog[16..=22].iter().all(|v| (*v - 0.25).abs() < 1e-6));
        assert!((fog[23] - 0.75).abs() < 1e-6);
        assert!(fog[24..].iter().all(|v| *v == 0.0));

        // Roof: main 0..17, drums 18..20, hihats 21.
        let roof = setup_volume_for_tune(MusicTune::RoofGrazeTheRoof, 0.25, 0.75);
        assert!(roof[..=17].iter().all(|v| (*v - 1.0).abs() < 1e-6));
        assert!(roof[18..=20].iter().all(|v| (*v - 0.25).abs() < 1e-6));
        assert!((roof[21] - 0.75).abs() < 1e-6);
        assert!(roof[22..].iter().all(|v| *v == 0.0));

        // Title and other default tunes: every channel at 1.0.
        let title = setup_volume_for_tune(MusicTune::TitleCrazyDaveMainTheme, 0.25, 0.75);
        assert!(title.iter().all(|v| (*v - 1.0).abs() < 1e-6));
    }

    #[test]
    fn night_burst_requests_a_76_or_77_drum_jump() {
        // ref: Music.cpp:523 -- (aOrderMain % 2 == 0) ? 76 : 77
        for (order, expected) in [(12u32, 76usize), (13, 77)] {
            let mut m = MusicStateMachine {
                cur_tune: MusicTune::NightMoongrains,
                ..Default::default()
            };
            let start = order - 1;
            m.update_burst(10, start); // Off -> Starting
            m.update_burst(10, start); // Starting -> Drums OnQueued at `start`
            m.update_burst(10, start); // keeps the queued order
            m.update_burst(10, order); // order differs -> On + jump request
            assert_eq!(m.drums_state, DrumsState::On, "drum stream starts");
            assert_eq!(m.take_drums_jump(), Some(expected));
            assert_eq!(m.take_drums_jump(), None, "the jump is consumed once");
        }
    }

    #[test]
    fn stop_all_resets_burst_and_fade_state() {
        let mut m = MusicStateMachine {
            cur_tune: MusicTune::NightMoongrains,
            ..Default::default()
        };
        for _ in 0..20 {
            m.update_burst(10, 2);
        }
        m.fade_out(50);
        m.stop_all();
        assert_eq!(m.cur_tune, MusicTune::None);
        assert_eq!(m.burst_state, BurstState::Off);
        assert_eq!(m.drums_state, DrumsState::Off);
        assert_eq!(m.fade_out_counter, 0);
        assert_eq!(m.fade_out_duration, 0);
        assert_eq!(m.queued_drum_order, u32::MAX);
        assert_eq!(m.take_drums_jump(), None);
    }
}
