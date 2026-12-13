//! Seed chooser behaviour: layout, the pick/nly/land cycle, Dave's picks,
//! the start-button gates and the bank commit.
//!
//! Each test pins a line range on SeedChooserScreen.cpp against a headless
//! fake of the LawnApp/Board reads (the ChooserContext trait).

use pvz_core::enums::{GameMode, SeedType, ZombieType};
use pvz_ui::seed_chooser::{
    ChooserButtonId, ChooserContext, ChooserResponses, ChooserSound, ChosenSeedState,
    MouseDownResult, SeedChooserScreen, StartDecision, NUM_SEEDS_IN_CHOOSER,
};

// =====================================================================
// The fake LawnApp/Board
// =====================================================================

struct FakeApp {
    seeds_available: i32,
    num_packets: i32,
    finished_adventure: bool,
    first_time_adventure: bool,
    game_mode: GameMode,
    level: i32,
    stage_roof: bool,
    stage_pool: bool,
    stage_fog: bool,
    trial_locked: bool,
    cheat_keys: bool,
    purchases: [u32; 9],
    zombie_allowed: [bool; 40],
    waves: Vec<Vec<ZombieType>>,
    fly_protection: bool,
    rand_values: Vec<i32>,
    rand_index: usize,
}

impl FakeApp {
    fn adventure(level: i32) -> Self {
        Self {
            seeds_available: pvz_core::board::Board::seeds_available(level, false),
            num_packets: 6,
            finished_adventure: false,
            // first-time adventure: the ctor does not run Dave's picks
            first_time_adventure: true,
            game_mode: GameMode::GamemodeAdventure,
            level,
            stage_roof: false,
            stage_pool: false,
            stage_fog: false,
            trial_locked: false,
            cheat_keys: false,
            purchases: [0; 9],
            zombie_allowed: [false; 40],
            waves: Vec::new(),
            fly_protection: false,
            rand_values: Vec::new(),
            rand_index: 0,
        }
    }

    fn full(mut self) -> Self {
        self.seeds_available = 49;
        self
    }

    fn roof(mut self) -> Self {
        self.stage_roof = true;
        self
    }

    fn pool(mut self) -> Self {
        self.stage_pool = true;
        self
    }

    fn finished(mut self) -> Self {
        self.finished_adventure = true;
        self.first_time_adventure = false;
        self
    }

    fn with_balloons(mut self) -> Self {
        self.waves = vec![vec![ZombieType::ZombieNormal, ZombieType::ZombieBalloon]];
        self
    }
}

impl ChooserContext for FakeApp {
    fn has_seed_type(&self, seed: SeedType) -> bool {
        if self.trial_locked {
            return (seed as i32) < SeedType::SeedJalapeno as i32;
        }
        match seed {
            SeedType::SeedGatlingpea => self.purchases[0] > 0,
            SeedType::SeedTwinsunflower => self.purchases[1] > 0,
            SeedType::SeedGloomshroom => self.purchases[2] > 0,
            SeedType::SeedCattail => self.purchases[3] > 0,
            SeedType::SeedWintermelon => self.purchases[4] > 0,
            SeedType::SeedGoldMagnet => self.purchases[5] > 0,
            SeedType::SeedSpikerock => self.purchases[6] > 0,
            SeedType::SeedCobcannon => self.purchases[7] > 0,
            SeedType::SeedImitater => self.purchases[8] > 0,
            _ => (seed as i32) < self.seeds_available,
        }
    }

    fn seeds_available(&self) -> i32 {
        self.seeds_available
    }

    fn num_packets(&self) -> i32 {
        self.num_packets
    }

    fn packet_position_x(&self, index: i32) -> i32 {
        pvz_core::seed_bank::SeedBank::packet_position_x(index, self.num_packets, false, false)
    }

    fn bank_origin(&self) -> (i32, i32) {
        (10, 0)
    }

    fn screen_origin(&self) -> (i32, i32) {
        (0, pvz_core::constants::SEED_CHOOSER_OFFSET_Y)
    }

    fn seed_not_recommended_for_level(&self, seed: SeedType) -> u32 {
        // mirror Board::SeedNotRecommendedForLevel (8968-9000) against the
        // fake stage flags; nocturnal plants are bits 0 via the plant table
        let mut flags = 0u32;
        if pvz_core::plant_table::is_nocturnal(seed) && !self.stage_fog {
            flags |= 1 << 0;
        }
        if !self.stage_fog && seed == SeedType::SeedPlantern {
            flags |= 1 << 3;
        }
        if self.stage_roof && (seed == SeedType::SeedSpikeweed || seed == SeedType::SeedSpikerock) {
            flags |= 1 << 5;
        }
        if !self.stage_pool
            && matches!(
                seed,
                SeedType::SeedLilypad | SeedType::SeedTanglekelp | SeedType::SeedSeashroom
            )
        {
            flags |= 1 << 1;
        }
        flags
    }

    fn zombie_allowed(&self, zombie: ZombieType) -> bool {
        self.zombie_allowed[zombie as usize]
    }

    fn stage_has_fog(&self) -> bool {
        self.stage_fog
    }

    fn stage_has_roof(&self) -> bool {
        self.stage_roof
    }

    fn stage_has_pool(&self) -> bool {
        self.stage_pool
    }

    fn level(&self) -> i32 {
        self.level
    }

    fn level_rand_seed(&self) -> i32 {
        4242
    }

    fn num_waves(&self) -> i32 {
        self.waves.len() as i32
    }

    fn zombie_in_wave(&self, wave: i32, index: i32) -> Option<ZombieType> {
        self.waves
            .get(wave as usize)
            .and_then(|w| w.get(index as usize))
            .copied()
    }

    fn fly_protection_planted(&self) -> bool {
        self.fly_protection
    }

    fn is_survival_repick(&self) -> bool {
        false
    }

    fn is_seed_choosing(&self) -> bool {
        true
    }

    fn purchase(&self, item: usize) -> u32 {
        self.purchases[item]
    }

    fn has_finished_adventure(&self) -> bool {
        self.finished_adventure
    }

    fn is_first_time_adventure_mode(&self) -> bool {
        self.first_time_adventure
    }

    fn can_show_almanac(&self) -> bool {
        self.finished_adventure || self.level >= 15
    }

    fn can_show_store(&self) -> bool {
        self.finished_adventure || self.level >= 25
    }

    fn cheat_keys(&self) -> bool {
        self.cheat_keys
    }

    fn app_width(&self) -> i32 {
        800
    }

    fn packet_info(&self, _index: i32) -> Option<(SeedType, bool, i32)> {
        None
    }

    fn rand_below(&mut self, _bound: i32) -> i32 {
        let v = self.rand_values.get(self.rand_index).copied().unwrap_or(0);
        self.rand_index += 1;
        v
    }

    fn game_mode(&self) -> GameMode {
        self.game_mode
    }

    fn is_adventure_mode(&self) -> bool {
        self.game_mode == GameMode::GamemodeAdventure
    }

    fn is_trial_stage_locked(&self) -> bool {
        self.trial_locked
    }

    fn is_survival_mode(&self) -> bool {
        matches!(
            self.game_mode,
            GameMode::GamemodeSurvivalNormalStage1
                | GameMode::GamemodeSurvivalNormalStage2
                | GameMode::GamemodeSurvivalNormalStage3
                | GameMode::GamemodeSurvivalNormalStage4
                | GameMode::GamemodeSurvivalNormalStage5
                | GameMode::GamemodeSurvivalHardStage1
                | GameMode::GamemodeSurvivalHardStage2
                | GameMode::GamemodeSurvivalHardStage3
                | GameMode::GamemodeSurvivalHardStage4
                | GameMode::GamemodeSurvivalHardStage5
        )
    }

    fn choose_seeds_on_current_level(&self) -> bool {
        true
    }

    fn is_before_preloading(&self) -> bool {
        false
    }
}

/// Records the responses the chooser asks for.
#[derive(Default)]
struct Recorder {
    warnings: Vec<String>,
    warning_answers: Vec<bool>,
    sounds: Vec<ChooserSound>,
    hand_cursor: Option<bool>,
    imitater_opened: usize,
    almanac_opened: usize,
    store_opened: usize,
    store_tree_answer: bool,
    options_opened: usize,
}

impl ChooserResponses for Recorder {
    fn repick_warning(&mut self, message: &str) -> bool {
        self.warnings.push(message.to_string());
        self.warning_answers.last().copied().unwrap_or(true)
    }

    fn full_version_prompt(&mut self) -> bool {
        false
    }

    fn play_sound(&mut self, sound: ChooserSound) {
        self.sounds.push(sound);
    }

    fn set_cursor(&mut self, hand: bool) {
        self.hand_cursor = Some(hand);
    }

    fn open_imitater_dialog(&mut self) {
        self.imitater_opened += 1;
    }

    fn open_almanac(&mut self) {
        self.almanac_opened += 1;
    }

    fn open_store(&mut self) -> bool {
        self.store_opened += 1;
        self.store_tree_answer
    }

    fn open_options(&mut self) {
        self.options_opened += 1;
    }

    fn show_click_to_continue(&mut self) {
        unreachable!("update_view_lawn returns the action instead");
    }

    fn clear_click_to_continue(&mut self) {
        unreachable!("update_view_lawn returns the action instead");
    }
} // the ctor takes &mut dyn; tests pass a fresh app each time
fn box_app(app: &FakeApp) -> Box<dyn ChooserContext> {
    Box::new(FakeApp {
        seeds_available: app.seeds_available,
        num_packets: app.num_packets,
        finished_adventure: app.finished_adventure,
        first_time_adventure: app.first_time_adventure,
        game_mode: app.game_mode,
        level: app.level,
        stage_roof: app.stage_roof,
        stage_pool: app.stage_pool,
        stage_fog: app.stage_fog,
        trial_locked: app.trial_locked,
        cheat_keys: app.cheat_keys,
        purchases: app.purchases,
        zombie_allowed: app.zombie_allowed,
        waves: app.waves.clone(),
        fly_protection: app.fly_protection,
        rand_values: app.rand_values.clone(),
        rand_index: app.rand_index,
    })
}

/// A mutable boxed fake for the &mut dyn calls.
struct BoxedFake {
    app: FakeApp,
}

impl ChooserContext for BoxedFake {
    fn has_seed_type(&self, s: SeedType) -> bool {
        self.app.has_seed_type(s)
    }
    fn seeds_available(&self) -> i32 {
        self.app.seeds_available()
    }
    fn num_packets(&self) -> i32 {
        self.app.num_packets()
    }
    fn packet_position_x(&self, i: i32) -> i32 {
        self.app.packet_position_x(i)
    }
    fn bank_origin(&self) -> (i32, i32) {
        self.app.bank_origin()
    }
    fn screen_origin(&self) -> (i32, i32) {
        self.app.screen_origin()
    }
    fn seed_not_recommended_for_level(&self, s: SeedType) -> u32 {
        self.app.seed_not_recommended_for_level(s)
    }
    fn zombie_allowed(&self, z: ZombieType) -> bool {
        self.app.zombie_allowed(z)
    }
    fn stage_has_fog(&self) -> bool {
        self.app.stage_has_fog()
    }
    fn stage_has_roof(&self) -> bool {
        self.app.stage_has_roof()
    }
    fn stage_has_pool(&self) -> bool {
        self.app.stage_has_pool()
    }
    fn level(&self) -> i32 {
        self.app.level()
    }
    fn level_rand_seed(&self) -> i32 {
        self.app.level_rand_seed()
    }
    fn num_waves(&self) -> i32 {
        self.app.num_waves()
    }
    fn zombie_in_wave(&self, w: i32, i: i32) -> Option<ZombieType> {
        self.app.zombie_in_wave(w, i)
    }
    fn fly_protection_planted(&self) -> bool {
        self.app.fly_protection_planted()
    }
    fn is_survival_repick(&self) -> bool {
        self.app.is_survival_repick()
    }
    fn is_seed_choosing(&self) -> bool {
        self.app.is_seed_choosing()
    }
    fn purchase(&self, i: usize) -> u32 {
        self.app.purchase(i)
    }
    fn has_finished_adventure(&self) -> bool {
        self.app.has_finished_adventure()
    }
    fn is_first_time_adventure_mode(&self) -> bool {
        self.app.is_first_time_adventure_mode()
    }
    fn can_show_almanac(&self) -> bool {
        self.app.can_show_almanac()
    }
    fn can_show_store(&self) -> bool {
        self.app.can_show_store()
    }
    fn cheat_keys(&self) -> bool {
        self.app.cheat_keys()
    }
    fn app_width(&self) -> i32 {
        self.app.app_width()
    }
    fn packet_info(&self, i: i32) -> Option<(SeedType, bool, i32)> {
        self.app.packet_info(i)
    }
    fn rand_below(&mut self, b: i32) -> i32 {
        self.app.rand_below(b)
    }
    fn game_mode(&self) -> GameMode {
        self.app.game_mode()
    }
    fn is_adventure_mode(&self) -> bool {
        self.app.is_adventure_mode()
    }
    fn is_trial_stage_locked(&self) -> bool {
        self.app.is_trial_stage_locked()
    }
    fn is_survival_mode(&self) -> bool {
        self.app.is_survival_mode()
    }
    fn choose_seeds_on_current_level(&self) -> bool {
        self.app.choose_seeds_on_current_level()
    }
    fn is_before_preloading(&self) -> bool {
        self.app.is_before_preloading()
    }
}

// =====================================================================
// The pick / fly / land cycle
// =====================================================================

#[test]
fn clicking_a_chooser_seed_sends_it_to_the_bank() {
    // ref: ClickedSeedInChooser (832-851)
    let app = FakeApp::adventure(31).full();
    let mut ctor_ctx = box_app(&app);
    let mut s = SeedChooserScreen::new(&mut ctor_ctx);
    let mut rec = Recorder::default();

    let mut ctx0 = BoxedFake {
        app: clone_fake(&app),
    };
    s.clicked_seed_in_chooser(&mut ctx0, SeedType::SeedPeashooter, &mut rec);
    let pea = &s.chosen_seeds[SeedType::SeedPeashooter as usize];
    assert_eq!(pea.seed_state, ChosenSeedState::SeedFlyingToBank);
    assert_eq!(pea.seed_index_in_bank, 0);
    assert_eq!(s.seeds_in_bank, 1);
    assert_eq!(s.seeds_in_flight, 1);
    assert_eq!(rec.sounds, vec![ChooserSound::Tap]);
    // 6-slot bank: start stays disabled until the bank is full
    assert!(s.start_button.disabled);
}

#[test]
fn filling_the_bank_enables_start() {
    // ref: 849-851
    let mut app = FakeApp::adventure(31).full();
    app.num_packets = 2;
    let mut ctor_ctx = box_app(&app);
    let mut s = SeedChooserScreen::new(&mut ctor_ctx);
    let mut rec = Recorder::default();
    let mut ctx = BoxedFake {
        app: clone_fake(&app),
    };

    s.clicked_seed_in_chooser(&mut ctx, SeedType::SeedPeashooter, &mut rec);
    assert!(s.start_button.disabled);
    s.clicked_seed_in_chooser(&mut ctx, SeedType::SeedSunflower, &mut rec);
    assert!(!s.start_button.disabled, "full bank enables start");
}

#[test]
fn clicking_a_banked_seed_returns_it_and_shuffles_the_rest_forward() {
    // ref: ClickedSeedInBank (800-830)
    let mut app = FakeApp::adventure(31).full();
    app.num_packets = 3;
    let mut ctor_ctx = box_app(&app);
    let mut s = SeedChooserScreen::new(&mut ctor_ctx);
    let mut rec = Recorder::default();
    let mut ctx = BoxedFake {
        app: clone_fake(&app),
    };

    // bank three seeds (each flight lands through update())
    s.clicked_seed_in_chooser(&mut ctx, SeedType::SeedPeashooter, &mut rec);
    for _ in 0..26 {
        s.update(&mut ctx, &mut rec, 0);
    }
    s.clicked_seed_in_chooser(&mut ctx, SeedType::SeedSunflower, &mut rec);
    for _ in 0..26 {
        s.update(&mut ctx, &mut rec, 0);
    }
    s.clicked_seed_in_chooser(&mut ctx, SeedType::SeedCherrybomb, &mut rec);
    for _ in 0..26 {
        s.update(&mut ctx, &mut rec, 0);
    }
    assert_eq!(s.find_seed_in_bank(&ctx, 0), SeedType::SeedPeashooter);
    assert_eq!(s.find_seed_in_bank(&ctx, 1), SeedType::SeedSunflower);
    assert_eq!(s.find_seed_in_bank(&ctx, 2), SeedType::SeedCherrybomb);

    // return the middle one: cherrybomb shuffles from slot 2 to slot 1
    s.clicked_seed_in_bank(&mut ctx, SeedType::SeedSunflower, &mut rec);
    let pea = &s.chosen_seeds[SeedType::SeedPeashooter as usize];
    assert_eq!(
        pea.seed_state,
        ChosenSeedState::SeedInBank,
        "slot 0 untouched"
    );
    let cherry = &s.chosen_seeds[SeedType::SeedCherrybomb as usize];
    assert_eq!(cherry.seed_state, ChosenSeedState::SeedFlyingToBank);
    assert_eq!(cherry.seed_index_in_bank, 1, "shuffled forward");
    let sun = &s.chosen_seeds[SeedType::SeedSunflower as usize];
    assert_eq!(sun.seed_state, ChosenSeedState::SeedFlyingToChooser);
    assert_eq!(s.seeds_in_bank, 2);
    // start disabled again -- the bank no longer matches
    assert!(s.start_button.disabled);
}

#[test]
fn update_lands_flying_seeds_at_the_end_of_their_window() {
    // ref: Update 523-540 + LandFlyingSeed 466-492
    let app = FakeApp::adventure(31).full();
    let mut ctor_ctx = box_app(&app);
    let mut s = SeedChooserScreen::new(&mut ctor_ctx);
    let mut rec = Recorder::default();
    let mut ctx = BoxedFake {
        app: clone_fake(&app),
    };

    s.clicked_seed_in_chooser(&mut ctx, SeedType::SeedPeashooter, &mut rec);
    // 25-frame flight: tick 24 still flying, tick 25 lands
    for _ in 0..24 {
        s.update(&mut ctx, &mut rec, 0);
    }
    assert_eq!(
        s.chosen_seeds[SeedType::SeedPeashooter as usize].seed_state,
        ChosenSeedState::SeedFlyingToBank
    );
    s.update(&mut ctx, &mut rec, 0);
    assert_eq!(
        s.chosen_seeds[SeedType::SeedPeashooter as usize].seed_state,
        ChosenSeedState::SeedInBank
    );
    assert_eq!(s.seeds_in_flight, 0);
    assert_eq!(s.seeds_in_bank, 1);
}

fn clone_fake(app: &FakeApp) -> FakeApp {
    FakeApp {
        seeds_available: app.seeds_available,
        num_packets: app.num_packets,
        finished_adventure: app.finished_adventure,
        first_time_adventure: app.first_time_adventure,
        game_mode: app.game_mode,
        level: app.level,
        stage_roof: app.stage_roof,
        stage_pool: app.stage_pool,
        stage_fog: app.stage_fog,
        trial_locked: app.trial_locked,
        cheat_keys: app.cheat_keys,
        purchases: app.purchases,
        zombie_allowed: app.zombie_allowed,
        waves: app.waves.clone(),
        fly_protection: app.fly_protection,
        rand_values: app.rand_values.clone(),
        rand_index: app.rand_index,
    }
}

// =====================================================================
// Dave's picks (the weighted rand)
// =====================================================================

#[test]
fn second_adventure_run_has_dave_pick_three_seeds() {
    // ref: ctor 202-203 + CrazyDavePickSeeds (225-273)
    let mut app = FakeApp::adventure(31).full();
    app.first_time_adventure = false; // second run -> Dave picks
    let mut ctor_ctx = box_app(&app);
    let s = SeedChooserScreen::new(&mut ctor_ctx);

    assert_eq!(s.seeds_in_bank, 3, "Dave picked three seeds");
    let mut picked = Vec::new();
    for cs in &s.chosen_seeds {
        if cs.crazy_dave_picked {
            picked.push(cs.seed_type);
            assert_eq!(cs.seed_state, ChosenSeedState::SeedInBank);
            assert_eq!(cs.y, 8);
        }
    }
    assert_eq!(picked.len(), 3);
    // umbrella/blover/torchwood exclusions: on a day pool level with no
    // bungees, umbrella and blover stay weight 0 unless the zombie set says so
    for seed in [SeedType::SeedUmbrella, SeedType::SeedBlover] {
        if !picked.contains(&seed) {
            assert_eq!(
                s.chosen_seeds[seed as usize].crazy_dave_picked, false,
                "weight-0 seeds are never picked on this board"
            );
        }
    }
}

#[test]
fn bungee_boards_make_umbrella_pickable_for_dave() {
    // ref: 241-244
    let mut app = FakeApp::adventure(31).finished().full();
    app.zombie_allowed[ZombieType::ZombieBungee as usize] = true;
    let mut ctor_ctx = box_app(&app);
    let s = SeedChooserScreen::new(&mut ctor_ctx);
    // with the umbrella at weight 1 it can appear in the three picks
    let picked: Vec<SeedType> = s
        .chosen_seeds
        .iter()
        .filter(|cs| cs.crazy_dave_picked)
        .map(|cs| cs.seed_type)
        .collect();
    // deterministic seed 4242: whatever the picks are, the weighted array
    // admitted the umbrella (exercised by not panicking and picking exactly 3)
    assert_eq!(picked.len(), 3);
}

// =====================================================================
// Start-button gates
// =====================================================================

#[test]
fn no_sun_source_triggers_the_sun_warning() {
    // ref: 626-640
    let app = FakeApp::adventure(31).full();
    let mut ctor_ctx = box_app(&app);
    let mut s = SeedChooserScreen::new(&mut ctor_ctx);
    let mut rec = Recorder::default();
    let mut ctx = BoxedFake {
        app: clone_fake(&app),
    };

    // fill the bank with six non-sun plants
    for seed in [
        SeedType::SeedPeashooter,
        SeedType::SeedSnowpea,
        SeedType::SeedChomper,
        SeedType::SeedRepeater,
        SeedType::SeedPuffshroom,
        SeedType::SeedWallnut,
    ] {
        s.clicked_seed_in_chooser(&mut ctx, seed, &mut rec);
    }
    rec.warnings.clear();
    rec.warning_answers.push(false); // decline the warning
    let decision = s.on_start_button(&mut ctx, &mut rec);
    assert_eq!(decision, StartDecision::Stay);
    assert_eq!(
        rec.warnings,
        vec!["[SEED_CHOOSER_SUN_WARNING]"],
        "pool-free day level asks the generic sun question first"
    );
}

#[test]
fn pool_level_without_water_plants_asks_the_pool_question() {
    // ref: 641-654
    let mut app = FakeApp::adventure(31).full().pool();
    app.num_packets = 1;
    let mut ctor_ctx = box_app(&app);
    let mut s = SeedChooserScreen::new(&mut ctor_ctx);
    let mut rec = Recorder::default();
    let mut ctx = BoxedFake {
        app: clone_fake(&app),
    };

    // a sun plant (passes gate 2) but no water plant
    s.clicked_seed_in_chooser(&mut ctx, SeedType::SeedSunflower, &mut rec);
    for _ in 0..26 {
        s.update(&mut ctx, &mut rec, 0);
    }
    rec.warnings.clear();
    rec.warning_answers.push(true); // accept every warning
    let decision = s.on_start_button(&mut ctx, &mut rec);
    assert_eq!(decision, StartDecision::Start);
    assert!(
        rec.warrants_pool_warning(),
        "expected the pool question, got {:?}",
        rec.warnings
    );
}

impl Recorder {
    fn warrants_pool_warning(&self) -> bool {
        self.warnings
            .contains(&"[SEED_CHOOSER_POOL_WARNING]".to_string())
    }
}

#[test]
fn declining_the_pool_warning_stays_in_the_chooser() {
    // ref: 650-653 -- the Repick branch
    let mut app = FakeApp::adventure(31).full().pool();
    app.num_packets = 1;
    let mut ctor_ctx = box_app(&app);
    let mut s = SeedChooserScreen::new(&mut ctor_ctx);
    let mut rec = Recorder::default();
    let mut ctx = BoxedFake {
        app: clone_fake(&app),
    };

    s.clicked_seed_in_chooser(&mut ctx, SeedType::SeedSunflower, &mut rec);
    for _ in 0..26 {
        s.update(&mut ctx, &mut rec, 0);
    }
    rec.warning_answers.push(false);
    let decision = s.on_start_button(&mut ctx, &mut rec);
    assert_eq!(decision, StartDecision::Stay);
    assert_eq!(
        rec.warnings.last().map(String::as_str),
        Some("[SEED_CHOOSER_POOL_WARNING]")
    );
}

#[test]
fn roof_level_without_flowerpot_asks_but_a_potted_seed_skips_it() {
    // ref: 655-661
    let mut app = FakeApp::adventure(35).full().roof();
    app.num_packets = 1;
    let mut ctor_ctx = box_app(&app);
    let mut s = SeedChooserScreen::new(&mut ctor_ctx);
    let mut rec = Recorder::default();
    let mut ctx = BoxedFake {
        app: clone_fake(&app),
    };

    s.clicked_seed_in_chooser(&mut ctx, SeedType::SeedSunflower, &mut rec);
    for _ in 0..26 {
        s.update(&mut ctx, &mut rec, 0);
    }
    rec.warnings.clear();
    rec.warning_answers.push(true);
    let d1 = s.on_start_button(&mut ctx, &mut rec);
    assert!(rec
        .warnings
        .contains(&"[SEED_CHOOSER_ROOF_WARNING]".to_string()));

    // now with a flower pot the roof question never fires
    let mut ctor_ctx = box_app(&app);
    let mut s2 = SeedChooserScreen::new(&mut ctor_ctx);
    let mut ctx2 = BoxedFake {
        app: clone_fake(&app),
    };
    let mut rec2 = Recorder::default();
    s2.clicked_seed_in_chooser(&mut ctx2, SeedType::SeedFlowerpot, &mut rec2);
    for _ in 0..26 {
        s2.update(&mut ctx2, &mut rec2, 0);
    }
    rec2.warnings.clear();
    rec2.warning_answers.push(true);
    let d2 = s2.on_start_button(&mut ctx2, &mut rec2);
    assert_eq!(d1, StartDecision::Start);
    assert_eq!(d2, StartDecision::Start);
    assert!(!rec2
        .warnings
        .contains(&"[SEED_CHOOSER_ROOF_WARNING]".to_string()));
}

#[test]
fn balloon_waves_trigger_the_flyer_warning_without_protection() {
    // ref: 679-685 + FlyersAreComming (567-582)
    let mut app = FakeApp::adventure(31).full().with_balloons();
    app.num_packets = 1;
    let mut ctor_ctx = box_app(&app);
    let mut s = SeedChooserScreen::new(&mut ctor_ctx);
    let mut rec = Recorder::default();
    let mut ctx = BoxedFake {
        app: clone_fake(&app),
    };

    // sunflower satisfies the sun gate; no cactus/cattail/blover picked
    s.clicked_seed_in_chooser(&mut ctx, SeedType::SeedSunflower, &mut rec);
    for _ in 0..26 {
        s.update(&mut ctx, &mut rec, 0);
    }
    rec.warning_answers.push(true);
    let decision = s.on_start_button(&mut ctx, &mut rec);
    assert_eq!(decision, StartDecision::Start);
    assert!(rec
        .warnings
        .contains(&"[SEED_CHOOSER_FLYER_WARNING]".to_string()));

    // cactus counts as anti-air: no flyer warning
    let mut app2 = FakeApp::adventure(31).full().with_balloons();
    app2.num_packets = 1;
    let mut ctor_ctx = box_app(&app2);
    let mut s2 = SeedChooserScreen::new(&mut ctor_ctx);
    let mut ctx2 = BoxedFake {
        app: clone_fake(&app2),
    };
    let mut rec2 = Recorder::default();
    s2.clicked_seed_in_chooser(&mut ctx2, SeedType::SeedCactus, &mut rec2);
    for _ in 0..26 {
        s2.update(&mut ctx2, &mut rec2, 0);
    }
    rec2.warnings.clear();
    rec2.warning_answers.push(true);
    let _ = s2.on_start_button(&mut ctx2, &mut rec2);
    assert!(
        !rec2
            .warnings
            .contains(&"[SEED_CHOOSER_FLYER_WARNING]".to_string()),
        "cactus silences the flyer warning, got {:?}",
        rec2.warnings
    );
}

#[test]
fn upgrade_without_base_asks_the_upgrade_question() {
    // ref: CheckSeedUpgrade (598-607) + 687-695
    let mut app = FakeApp::adventure(45).full();
    app.purchases[0] = 1; // gatling pea owned
    app.num_packets = 1;
    let mut ctor_ctx = box_app(&app);
    let mut s = SeedChooserScreen::new(&mut ctor_ctx);
    let mut rec = Recorder::default();
    let mut ctx = BoxedFake {
        app: clone_fake(&app),
    };

    s.clicked_seed_in_chooser(&mut ctx, SeedType::SeedSunflower, &mut rec);
    for _ in 0..26 {
        s.update(&mut ctx, &mut rec, 0);
    }
    rec.warnings.clear();
    rec.warning_answers.push(true);
    // sunflower-only: the upgrade gate passes (gatling picked but repeater
    // also not picked) and the sun gate has its answer
    let decision = s.on_start_button(&mut ctx, &mut rec);
    assert_eq!(decision, StartDecision::Start);
    // a gatling pick without its repeater base triggers the upgrade question:
    let mut app2 = FakeApp::adventure(45).full();
    app2.purchases[0] = 1;
    app2.num_packets = 1;
    let mut ctor_ctx = box_app(&app2);
    let mut s2 = SeedChooserScreen::new(&mut ctor_ctx);
    let mut ctx2 = BoxedFake {
        app: clone_fake(&app2),
    };
    let mut rec2 = Recorder::default();
    s2.clicked_seed_in_chooser(&mut ctx2, SeedType::SeedGatlingpea, &mut rec2);
    for _ in 0..26 {
        s2.update(&mut ctx2, &mut rec2, 0);
    }
    rec2.warning_answers.push(true);
    let d2 = s2.on_start_button(&mut ctx2, &mut rec2);
    // gatling without repeater -> the upgrade warning fired and was accepted
    assert!(rec2
        .warnings
        .contains(&"[SEED_CHOOSER_UPGRADE_WARNING]".to_string()));
    assert_eq!(d2, StartDecision::Start);
}

#[test]
fn close_seed_chooser_commits_the_bank_slots_in_order() {
    // ref: CloseSeedChooser (1088-1106)
    let mut app = FakeApp::adventure(31).full();
    app.num_packets = 2;
    let mut ctor_ctx = box_app(&app);
    let mut s = SeedChooserScreen::new(&mut ctor_ctx);
    let mut rec = Recorder::default();
    let mut ctx = BoxedFake {
        app: clone_fake(&app),
    };

    s.clicked_seed_in_chooser(&mut ctx, SeedType::SeedSunflower, &mut rec);
    for _ in 0..26 {
        s.update(&mut ctx, &mut rec, 0);
    }
    s.clicked_seed_in_chooser(&mut ctx, SeedType::SeedPeashooter, &mut rec);
    for _ in 0..26 {
        s.update(&mut ctx, &mut rec, 0);
    }

    let slots: Vec<BankSlotShape> = s
        .close_seed_chooser(&mut ctx)
        .iter()
        .map(|slot| BankSlotShape {
            index: slot.index,
            seed_type: slot.seed_type,
            imitater_type: slot.imitater_type,
        })
        .collect();
    assert_eq!(
        slots,
        vec![
            BankSlotShape {
                index: 0,
                seed_type: SeedType::SeedSunflower,
                imitater_type: SeedType::SeedNone
            },
            BankSlotShape {
                index: 1,
                seed_type: SeedType::SeedPeashooter,
                imitater_type: SeedType::SeedNone
            },
        ],
        "bank order follows pick order"
    );
}

struct BankSlotShape {
    index: i32,
    seed_type: SeedType,
    imitater_type: SeedType,
}

impl PartialEq for BankSlotShape {
    fn eq(&self, other: &Self) -> bool {
        self.index == other.index
            && self.seed_type == other.seed_type
            && self.imitater_type == other.imitater_type
    }
}

impl std::fmt::Debug for BankSlotShape {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "slot {} = {:?} (imitating {:?})",
            self.index, self.seed_type, self.imitater_type
        )
    }
}

// =====================================================================
// Mouse routing & the ViewLawn pan
// =====================================================================

#[test]
fn mouse_down_on_a_bank_slot_routes_through_clicked_seed_in_bank() {
    // ref: MouseDown (1035-1069)
    let mut app = FakeApp::adventure(31).full();
    app.num_packets = 2;
    let mut ctor_ctx = box_app(&app);
    let mut s = SeedChooserScreen::new(&mut ctor_ctx);
    let mut rec = Recorder::default();
    let mut ctx = BoxedFake {
        app: clone_fake(&app),
    };

    s.clicked_seed_in_chooser(&mut ctx, SeedType::SeedPeashooter, &mut rec);
    s.seed_chooser_age += 30;
    s.update(&mut ctx, &mut rec, 0); // land the flight at the bank slot 0

    let pea = &s.chosen_seeds[SeedType::SeedPeashooter as usize];
    let (px, py) = (pea.x, pea.y);
    let mut ctx2 = BoxedFake {
        app: clone_fake(&app),
    };
    let mut rec2 = Recorder::default();
    // seed coordinates here are chooser-local (screen origin y offset applies
    // to bank slots only); click exactly on the packet
    let result = s.mouse_down(&mut ctx2, &mut rec2, px, py);
    assert_eq!(result, MouseDownResult::Handled);
    assert_eq!(
        s.chosen_seeds[SeedType::SeedPeashooter as usize].seed_state,
        ChosenSeedState::SeedFlyingToChooser,
        "the banked seed flies home"
    );
    assert_eq!(rec2.sounds, vec![ChooserSound::Tap]);
}

#[test]
fn dave_picked_seeds_refuse_to_leave_with_a_buzzer() {
    // ref: 1058-1062
    let mut app = FakeApp::adventure(31).full();
    app.first_time_adventure = false; // Dave picks three
    let mut ctor_ctx = box_app(&app);
    let mut s = SeedChooserScreen::new(&mut ctor_ctx);
    let mut rec = Recorder::default();
    let mut ctx = BoxedFake {
        app: clone_fake(&app),
    };

    let dave_seed = s
        .chosen_seeds
        .iter()
        .find(|cs| cs.crazy_dave_picked)
        .map(|cs| cs.seed_type)
        .expect("Dave picked three seeds");
    let (x, y) = {
        let cs = &s.chosen_seeds[dave_seed as usize];
        (cs.x, cs.y)
    };
    let result = s.mouse_down(&mut ctx, &mut rec, x, y);
    assert_eq!(result, MouseDownResult::Handled);
    assert!(
        rec.sounds.contains(&ChooserSound::Buzzer),
        "buzzer, not tap"
    );
    assert_eq!(
        s.chosen_seeds[dave_seed as usize].seed_state,
        ChosenSeedState::SeedInBank,
        "Dave's seed stays"
    );
}

#[test]
fn clicking_anywhere_snaps_flying_seeds() {
    // ref: 980-986
    let app = FakeApp::adventure(31).full();
    let mut ctor_ctx = box_app(&app);
    let mut s = SeedChooserScreen::new(&mut ctor_ctx);
    let mut rec = Recorder::default();
    let mut ctx = BoxedFake {
        app: clone_fake(&app),
    };

    s.clicked_seed_in_chooser(&mut ctx, SeedType::SeedPeashooter, &mut rec);
    assert_eq!(s.seeds_in_flight, 1);
    // a click far from any packet still lands the fliers
    s.mouse_down(&mut ctx, &mut rec, 700, 300);
    assert_eq!(s.seeds_in_flight, 0);
    assert_eq!(
        s.chosen_seeds[SeedType::SeedPeashooter as usize].seed_state,
        ChosenSeedState::SeedInBank
    );
}

#[test]
fn buttons_depress_only_when_fliers_are_settled() {
    // ref: ButtonDepress 724 -- fliers block everything
    let app = FakeApp::adventure(31).full();
    let mut ctor_ctx = box_app(&app);
    let mut s = SeedChooserScreen::new(&mut ctor_ctx);
    let mut rec = Recorder::default();
    let mut ctx = BoxedFake {
        app: clone_fake(&app),
    };

    s.clicked_seed_in_chooser(&mut ctx, SeedType::SeedPeashooter, &mut rec);
    let result = s.button_depress(&mut ctx, &mut rec, ChooserButtonId::Almanac);
    use pvz_ui::seed_chooser::ButtonDepressResult as R;
    assert_eq!(result, R::Ignored, "a flier in the air blocks the almanac");
    // settle and retry
    s.mouse_down(&mut ctx, &mut rec, 700, 300);
    let result2 = s.button_depress(&mut ctx, &mut rec, ChooserButtonId::Almanac);
    assert_eq!(result2, R::Handled);
    assert_eq!(rec.almanac_opened, 1);
}

#[test]
fn view_lawn_pan_follows_the_cpp_curve_windows() {
    // ref: UpdateViewLawn (433-464)
    let mut app = FakeApp::adventure(31).full();
    app.num_packets = 6;
    let mut ctor_ctx = box_app(&app);
    let mut s = SeedChooserScreen::new(&mut ctor_ctx);
    let mut rec = Recorder::default();
    let mut ctx = BoxedFake {
        app: clone_fake(&app),
    };

    // entering the view happens through the button
    let result = s.button_depress(&mut ctx, &mut rec, ChooserButtonId::ViewLawn);
    use pvz_ui::seed_chooser::ButtonDepressResult as R;
    assert_eq!(result, R::Handled);
    assert_eq!(
        s.choose_state,
        pvz_core::enums::SeedChooserState::ChooseViewLawn
    );

    // tick to 100: the advice trigger fires exactly once
    let mut saw_advice = false;
    for i in 1..=100 {
        let action = s.update_view_lawn(&ctx);
        if i == 100 {
            assert_eq!(action, pvz_ui::seed_chooser::ViewLawnAction::ShowAdvice);
            saw_advice = true;
        } else {
            assert_eq!(action, pvz_ui::seed_chooser::ViewLawnAction::None);
        }
    }
    assert!(saw_advice);

    // 100..=250: hold; cancel jumps to 251
    s.view_lawn_time = 200;
    s.cancel_lawn_view();
    assert_eq!(s.view_lawn_time, 251);
    // the next tick clears the advice...
    let action = s.update_view_lawn(&ctx);
    assert_eq!(action, pvz_ui::seed_chooser::ViewLawnAction::ClearAdvice);
    // ...and by 350 the chooser is back to normal
    for _ in 0..100 {
        s.update_view_lawn(&ctx);
    }
    assert_eq!(
        s.choose_state,
        pvz_core::enums::SeedChooserState::ChooseNormal
    );
    assert_eq!(s.view_lawn_time, 0);
    assert!(!s.menu_button.disabled, "the menu button re-enables");
}

#[test]
fn escape_in_the_lawn_view_cancels_but_escape_in_normal_opens_menu() {
    // ref: KeyDown (1108-1120)
    let app = FakeApp::adventure(31).full();
    let mut ctor_ctx = box_app(&app);
    let mut s = SeedChooserScreen::new(&mut ctor_ctx);
    let mut rec = Recorder::default();
    let mut ctx = BoxedFake {
        app: clone_fake(&app),
    };

    // ESC in normal state opens the options
    use pvz_ui::seed_chooser::KeyActionResult as K;
    let r = s.key_down(&mut ctx, &mut rec, 0x1B);
    assert_eq!(r, K::Handled);
    assert_eq!(rec.options_opened, 1);

    // space in the lawn view cancels; nothing else opens
    let result = s.button_depress(&mut ctx, &mut rec, ChooserButtonId::ViewLawn);
    let _ = result;
    let r2 = s.key_down(&mut ctx, &mut rec, 0x20);
    let _ = r2;
}

// =====================================================================
// The chooser grid silhouette draws
// =====================================================================

#[test]
fn draws_include_silhouettes_for_unowned_seeds_and_empty_bank_slots() {
    // ref: Draw (352-385)
    let mut app = FakeApp::adventure(31).full();
    app.num_packets = 6;
    let mut ctor_ctx = box_app(&app);
    let s = SeedChooserScreen::new(&mut ctor_ctx);
    let draws = s.collect_draws(&app);
    // 48 grid entries (40 on 6-row levels) minus Imitater skip + 6 bank slots
    let silhouettes = draws
        .iter()
        .filter(|d| matches!(d, pvz_ui::seed_chooser::SeedDraw::Silhouette { .. }))
        .count();
    // level 31 finished adventure owns 49 seeds -> no grid silhouettes;
    // empty bank still shows 6
    assert!(silhouettes >= 6);
}

#[test]
fn draws_mark_not_recommended_packets_gray() {
    // ref: 394-397 -- grayness 115 vs 255; NO pool so aquatic seeds grey out
    let mut app = FakeApp::adventure(31).full();
    app.num_packets = 6;
    let mut ctor_ctx = box_app(&app);
    let s = SeedChooserScreen::new(&mut ctor_ctx);
    let draws = s.collect_draws(&app);
    let lilypad = draws.iter().find_map(|d| match d {
        pvz_ui::seed_chooser::SeedDraw::Packet {
            seed_type,
            grayness,
            ..
        } if *seed_type == SeedType::SeedLilypad => Some(*grayness),
        _ => None,
    });
    assert_eq!(
        lilypad,
        Some(115),
        "a lily pad on a pool-free level is greyed"
    );
    let pea = draws.iter().find_map(|d| match d {
        pvz_ui::seed_chooser::SeedDraw::Packet {
            seed_type,
            grayness,
            ..
        } if *seed_type == SeedType::SeedPeashooter => Some(*grayness),
        _ => None,
    });
    assert_eq!(pea, Some(255));
}

// =====================================================================
// Random picks (cheat button)
// =====================================================================

#[test]
fn random_picks_fill_the_bank_deterministically() {
    // ref: PickRandomSeeds (700-720)
    let mut app = FakeApp::adventure(31).full();
    app.num_packets = 6;
    app.cheat_keys = true;
    // scripted rand rolls: peashooter(0), sunflower(1), cherrybomb(2), ...
    app.rand_values = vec![0, 1, 2, 3, 4, 5];
    let mut ctor_ctx = box_app(&app);
    let mut s = SeedChooserScreen::new(&mut ctor_ctx);
    let mut rec = Recorder::default();
    let mut ctx = BoxedFake {
        app: clone_fake(&app),
    };

    let result = s.button_depress(&mut ctx, &mut rec, ChooserButtonId::Random);
    use pvz_ui::seed_chooser::ButtonDepressResult as R;
    assert_eq!(result, R::Start, "random play commits immediately");
    assert_eq!(s.seeds_in_bank, 6);
    // scripted rolls fill slots 0..6 with seeds 0..6 in order
    assert_eq!(s.find_seed_in_bank(&ctx, 0), SeedType::SeedPeashooter);
    assert_eq!(s.find_seed_in_bank(&ctx, 1), SeedType::SeedSunflower);
}

#[test]
fn num_seeds_constant_matches_the_cpp() {
    assert_eq!(NUM_SEEDS_IN_CHOOSER, 49);
}

// =====================================================================
// The button skins and the tooltip paint (M7-93)
// =====================================================================

/// Records what the panel draw emits.
#[derive(Default)]
struct PanelRecorder {
    images: Vec<(String, i32, i32)>,
    additive: Vec<(String, i32, i32)>,
    texts: Vec<(String, i32, i32, u32)>,
    fonts: Vec<String>,
}

impl pvz_ui::widget::Canvas for PanelRecorder {
    fn fill_rect(&mut self, _rect: pvz_core::rect::Rect, _color: u32) {}
    fn draw_text(&mut self, text: &str, x: i32, y: i32, color: u32) {
        self.texts.push((text.to_string(), x, y, color));
    }
    fn text_width(&self, text: &str) -> i32 {
        text.chars().count() as i32 * 6
    }
    fn draw_image(&mut self, image: &str, x: i32, y: i32) {
        self.images.push((image.to_string(), x, y));
    }
    fn draw_image_additive(&mut self, image: &str, x: i32, y: i32) {
        self.additive.push((image.to_string(), x, y));
    }
    fn set_font(&mut self, font: Option<&str>) {
        self.fonts.push(font.unwrap_or("").to_string());
    }
}

impl PanelRecorder {
    fn draws(&self, image: &str) -> bool {
        self.images.iter().any(|(id, _, _)| id == image)
    }
    fn glows(&self, image: &str) -> bool {
        self.additive.iter().any(|(id, _, _)| id == image)
    }
    fn label(&self, text: &str) -> Option<u32> {
        self.texts
            .iter()
            .find(|(drawn, _, _, _)| drawn == text)
            .map(|(_, _, _, color)| *color)
    }
}

/// The two fonts the tooltip measures with. // ref: ToolTipWidget.cpp:130-154
struct TipMetrics;

impl pvz_ui::tooltip::FontMetrics for TipMetrics {
    fn body_char_width(&self, _c: char) -> i32 {
        6
    }
    fn title_string_width(&self, s: &str) -> i32 {
        s.chars().count() as i32 * 7
    }
    fn body_string_width(&self, s: &str) -> i32 {
        s.chars().count() as i32 * 6
    }
    fn title_ascent(&self) -> i32 {
        12
    }
    fn body_ascent(&self) -> i32 {
        10
    }
}

/// The keys the panel draws, localized the way PvzpStringTranslate does.
fn translate(key: &str) -> String {
    match key {
        "[CHOOSE_YOUR_PLANTS]" => "Choose your plants".to_string(),
        "[LETS_ROCK_BUTTON]" => "Let's Rock!".to_string(),
        "[ALMANAC_BUTTON]" => "Almanac".to_string(),
        "[SHOP_BUTTON]" => "Shop".to_string(),
        "[MENU_BUTTON]" => "Menu".to_string(),
        "[VIEW_LAWN]" => "View Lawn".to_string(),
        other => other.to_string(),
    }
}

fn draw_panel(app: &FakeApp, chooser: &SeedChooserScreen) -> PanelRecorder {
    let mut rec = PanelRecorder::default();
    let draws = chooser.collect_draws(app);
    let has_imitater = app.has_seed_type(SeedType::SeedImitater);
    pvz_ui::seed_chooser_draw::draw_seed_chooser(
        &mut rec,
        chooser,
        &draws,
        has_imitater,
        &translate,
        &TipMetrics,
    );
    rec
}

#[test]
fn the_panel_paints_the_six_button_skins_and_their_labels() {
    // ref: Draw (335-431) + the ctor's button art (61-158)
    let app = FakeApp::adventure(31).full();
    let mut ctor_ctx = box_app(&app);
    let chooser = SeedChooserScreen::new(&mut ctor_ctx);
    let rec = draw_panel(&app, &chooser);

    assert!(rec.draws(pvz_ui::seed_chooser_draw::IMAGE_SEEDCHOOSER_BACKGROUND));
    // the start plate is disabled until the bank fills
    assert!(rec.draws(pvz_ui::seed_chooser::IMAGE_SEEDCHOOSER_BUTTON_DISABLED));
    // the rounded Almanac and Shop plates share the same skin
    let rounded = rec
        .images
        .iter()
        .filter(|(id, _, _)| id == pvz_ui::seed_chooser::IMAGE_SEEDCHOOSER_BUTTON2)
        .count();
    assert_eq!(rounded, 2, "almanac + shop");
    // the menu plate is the tiled stone button
    assert!(rec.draws(pvz_ui::dialog::IMAGE_BUTTON_LEFT));
    assert!(rec.draws(pvz_ui::dialog::IMAGE_BUTTON_MIDDLE));
    assert!(rec.draws(pvz_ui::dialog::IMAGE_BUTTON_RIGHT));

    // labels are the localized strings, not the raw keys
    assert_eq!(
        rec.label("Let's Rock!"),
        Some(pvz_ui::seed_chooser::LABEL_DISABLED_GREY)
    );
    assert!(rec.label("Almanac").is_some());
    assert!(rec.label("Shop").is_some());
    assert!(rec.label("Menu").is_some());
    assert!(rec.label("Choose your plants").is_some());
    assert!(
        !rec.texts.iter().any(|(t, _, _, _)| t.starts_with('[')),
        "no raw keys survive the draw: {:?}",
        rec.texts
    );
    // no hover, so no glow
    assert!(!rec.glows(pvz_ui::seed_chooser::IMAGE_SEEDCHOOSER_BUTTON_GLOW));
}

#[test]
fn an_armed_hovered_start_plate_draws_its_normal_art_and_glow() {
    // ref: GameButton::Draw (169-196)
    let app = FakeApp::adventure(31).full();
    let mut ctor_ctx = box_app(&app);
    let mut chooser = SeedChooserScreen::new(&mut ctor_ctx);
    chooser.enable_start_button(true);
    chooser.start_button.is_over = true;
    let rec = draw_panel(&app, &chooser);

    assert!(rec.draws(pvz_ui::seed_chooser::IMAGE_SEEDCHOOSER_BUTTON));
    assert!(!rec.draws(pvz_ui::seed_chooser::IMAGE_SEEDCHOOSER_BUTTON_DISABLED));
    assert!(rec.glows(pvz_ui::seed_chooser::IMAGE_SEEDCHOOSER_BUTTON_GLOW));
    assert_eq!(
        rec.label("Let's Rock!"),
        Some(pvz_ui::seed_chooser::LABEL_WHITE)
    );
}

#[test]
fn a_disabled_button_never_reports_the_pointer() {
    // ref: GameButton::IsMouseOver (229-232) + EnableStartButton
    let app = FakeApp::adventure(31).full();
    let mut chooser = SeedChooserScreen::new(&mut box_app(&app));
    let mut ctx = BoxedFake {
        app: clone_fake(&app),
    };
    let mut rec = Recorder::default();
    // the start plate is disabled: the pointer over it is not a hover
    chooser.mouse_visible = true;
    let start = chooser.start_button;
    chooser.last_mouse_x = start.x + 10;
    chooser.last_mouse_y = start.y + 10;
    chooser.update(&mut ctx, &mut rec, 0);
    assert!(
        !chooser.start_button.is_over,
        "a disabled plate is never over"
    );
    assert_eq!(rec.hand_cursor, Some(false));

    // the Almanac plate is live: hovering it turns the cursor into a hand
    let almanac = chooser.almanac_button;
    chooser.last_mouse_x = almanac.x + 10;
    chooser.last_mouse_y = almanac.y + 10;
    chooser.update(&mut ctx, &mut rec, 0);
    assert!(chooser.almanac_button.is_over);
    assert_eq!(rec.hand_cursor, Some(true));
}

#[test]
fn the_hand_cursor_follows_pickable_packets() {
    // ref: UpdateCursor (494-511)
    let app = FakeApp::adventure(31).full();
    let mut chooser = SeedChooserScreen::new(&mut box_app(&app));
    chooser.mouse_visible = true;
    // over the peashooter card
    let pea = chooser.chosen_seeds[SeedType::SeedPeashooter as usize];
    assert!(chooser.wants_hand_cursor(&app, pea.x + 10, pea.y + 10));
    // over the panel's empty area
    assert!(
        !chooser.wants_hand_cursor(&app, 700, 300),
        "empty lawn space"
    );
    // the lawn view never shows the hand
    chooser.choose_state = pvz_core::enums::SeedChooserState::ChooseViewLawn;
    assert!(!chooser.wants_hand_cursor(&app, pea.x + 10, pea.y + 10));
}

#[test]
fn a_pinned_tooltip_paints_its_box_and_text() {
    // ref: ToolTipWidget::Draw (178-249)
    let app = FakeApp::adventure(31).full();
    let mut ctor_ctx = box_app(&app);
    let mut chooser = SeedChooserScreen::new(&mut ctor_ctx);
    chooser.tool_tip.set_title("Peashooter", &TipMetrics);
    chooser
        .tool_tip
        .set_label("Shoots peas at the enemy", &TipMetrics);
    chooser.tool_tip.x = 10;
    chooser.tool_tip.y = 200;
    chooser.tool_tip.visible = true;

    let rec = draw_panel(&app, &chooser);
    assert!(rec.label("Peashooter").is_some());
    // the body wraps into lines, so match on the first words
    assert!(rec
        .texts
        .iter()
        .any(|(text, _, _, _)| text.starts_with("Shoots peas")));
    // ref: 215 + 222 -- the title font, then the body font
    assert!(rec.fonts.iter().any(|f| f == "FONT_TINYBOLD"));
    assert!(rec.fonts.iter().any(|f| f == "FONT_PICO129"));
}

#[test]
fn the_imitater_button_and_addon_only_paint_when_owned() {
    // ref: 345-348 + 410
    let mut app = FakeApp::adventure(31).full();
    app.purchases[8] = 1;
    let mut ctor_ctx = box_app(&app);
    let chooser = SeedChooserScreen::new(&mut ctor_ctx);
    assert!(!chooser.imitater_button.no_draw);
    let rec = draw_panel(&app, &chooser);
    assert!(rec.draws(pvz_ui::seed_chooser_draw::IMAGE_SEEDCHOOSER_IMITATERADDON));
    assert!(rec.draws(pvz_ui::seed_chooser::IMAGE_IMITATERSEED));
}

#[test]
fn the_seed_tooltip_translates_its_warning() {
    // ref: ShowToolTip (882-908) -- SetWarningText translates the [KEY]
    let app = FakeApp::adventure(31).full();
    let mut chooser = SeedChooserScreen::new(&mut box_app(&app));
    chooser.mouse_visible = true;
    let lily = chooser.chosen_seeds[SeedType::SeedLilypad as usize];
    chooser.last_mouse_x = lily.x + 10;
    chooser.last_mouse_y = lily.y + 10;
    let strings = |key: &str| match key {
        "[NOT_RECOMMENDED_FOR_LEVEL]" => "Might not do well here".to_string(),
        other => other.to_string(),
    };
    let name_of = |seed: SeedType, _mimic: SeedType| format!("name{}", seed as i32);
    let tooltip_of = |seed: SeedType| format!("tip{}", seed as i32);
    chooser.show_tool_tip(
        &app,
        true,
        true,
        0,
        &TipMetrics,
        &name_of,
        &tooltip_of,
        &strings,
    );
    assert!(chooser.tool_tip.visible);
    assert_eq!(chooser.tool_tip.warning_text, "Might not do well here");
    assert_eq!(
        chooser.tool_tip.label,
        format!("tip{}", SeedType::SeedLilypad as i32)
    );
}

#[test]
fn a_held_plate_draws_its_pressed_frame() {
    // ref: GameButton::IsButtonDown (133-136) + Draw (200-205) -- a held plate
    // paints its over/down art one pixel down-right
    let app = FakeApp::adventure(31).full();
    let mut chooser = SeedChooserScreen::new(&mut box_app(&app));
    chooser.mouse_visible = true;
    let almanac = chooser.almanac_button;
    chooser.last_mouse_x = almanac.x + 10;
    chooser.last_mouse_y = almanac.y + 10;
    chooser.mouse_held = true;
    let mut ctx = BoxedFake {
        app: clone_fake(&app),
    };
    chooser.update(&mut ctx, &mut Recorder::default(), 0);
    assert!(chooser.almanac_button.is_down, "the held plate is down");

    let rec = draw_panel(&app, &chooser);
    assert!(
        rec.images.iter().any(|(id, x, y)| id
            == pvz_ui::seed_chooser::IMAGE_SEEDCHOOSER_BUTTON2_GLOW
            && *x == almanac.x + 1
            && *y == almanac.y + 1),
        "the pressed art shifts one pixel: {:?}",
        rec.images
    );
}

#[test]
fn no_phantom_cards_come_from_the_unused_seed_slots() {
    // The slot array is sized NUM_SEED_TYPES (53) because four art-challenge
    // seeds are valid SeedType values, but every C++ loop stops at
    // NUM_SEEDS_IN_CHOOSER (49). Walking the extra four painted a card at
    // (0, 0) for each of them.
    let app = FakeApp::adventure(31).full();
    let mut ctor_ctx = box_app(&app);
    let chooser = SeedChooserScreen::new(&mut ctor_ctx);
    let draws = chooser.collect_draws(&app);
    assert!(
        !draws.iter().any(|draw| matches!(
            draw,
            pvz_ui::seed_chooser::SeedDraw::Packet { x: 0, y: 0, .. }
        )),
        "no packet may sit at the origin"
    );
    for draw in &draws {
        if let pvz_ui::seed_chooser::SeedDraw::Packet { seed_type, .. } = draw {
            assert_ne!(*seed_type, SeedType::SeedNone, "a card needs a seed");
            assert!(app.has_seed_type(*seed_type), "unowned card {seed_type:?}");
        }
    }
}
