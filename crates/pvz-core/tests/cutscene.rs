//! Cutscene timing: the duration table, the chooser windows and Dave's
//! pre-level dialog ladder.
//!
//! Each test pins a line range of Cutscene.cpp against a headless Board.

use pvz_core::board::Board;
use pvz_core::cutscene::{
    advance_crazy_dave_dialog, compute_durations, house_name, intro_music,
    is_non_scrolling_cutscene, packet_upgrade_cost, Cutscene, CutsceneDave, CutsceneEvent,
    HouseName, IntroFacts, IntroMusic, TIME_PAN_LEFT_END, TIME_PAN_LEFT_START, TIME_PAN_RIGHT_END,
    TIME_ROLL_SOD_END, TIME_ROLL_SOD_START, TIME_SEED_CHOOSER_SLIDE_OFF_END,
    TIME_SEED_CHOOSER_SLIDE_OFF_START, TIME_SEED_CHOOSER_SLIDE_ON_END,
};
use pvz_core::enums::{BackgroundType, GameMode};

fn board(mode: GameMode, background: BackgroundType) -> Board {
    let mut b = Board::new(background, mode);
    b.base.level = 26;
    b
}

fn board_at(mode: GameMode, background: BackgroundType, level: i32) -> Board {
    let mut b = Board::new(background, mode);
    b.base.level = level;
    b
}

fn facts<'a>(board: &'a Board, level: i32) -> IntroFacts<'a> {
    IntroFacts {
        board,
        finished_adventure: false,
        level,
        survival_stage: 0,
        is_restart: false,
        packet_upgrade_ready: false,
        second_packet_upgrade_ready: false,
        tree_food_owned: true,
    }
}

/// The Dave shell: records the talk indices and purchases.
struct FakeDave {
    message: i32,
    advance_next: bool,
    coins: i32,
    upgrades: u32,
    didnt_purchase: i32,
    tree_food: bool,
    bank_width_updates: usize,
    writes: usize,
    talks: Vec<i32>,
    left: bool,
    bowling_line: bool,
    wallnuts_added: usize,
    graves_enabled: bool,
    shovel_tutorial: bool,
    music: Vec<String>,
    slot_prompt_answer: bool,
    final_boss: bool,
    tree_mode: bool,
    choose_seeds: bool,
    non_scrolling: bool,
}

impl CutsceneDave for FakeDave {
    fn crazy_dave_message_index(&self) -> i32 {
        self.message
    }
    fn set_crazy_dave_message_index(&mut self, index: i32) {
        self.message = index;
    }
    fn advance_crazy_dave_text(&mut self) -> bool {
        self.advance_next
    }
    fn crazy_dave_leave(&mut self) {
        self.left = true;
    }
    fn crazy_dave_talk(&mut self, index: i32) {
        self.talks.push(index);
    }
    fn coins(&self) -> i32 {
        self.coins
    }
    fn add_coins(&mut self, amount: i32) {
        self.coins += amount;
    }
    fn packet_upgrades(&self) -> u32 {
        self.upgrades
    }
    fn set_packet_upgrades(&mut self, value: u32) {
        self.upgrades = value;
    }
    fn didnt_purchase_packet_upgrade(&self) -> i32 {
        self.didnt_purchase
    }
    fn set_didnt_purchase_packet_upgrade(&mut self, value: i32) {
        self.didnt_purchase = value;
    }
    fn tree_food_owned(&self) -> bool {
        self.tree_food
    }
    fn set_tree_food_owned(&mut self) {
        self.tree_food = true;
    }
    fn seed_bank_update_width(&mut self) {
        self.bank_width_updates += 1;
    }
    fn write_user_config(&mut self) {
        self.writes += 1;
    }
    fn purchase_slot_prompt(&mut self, _slots: i32, _cost: i32) -> bool {
        self.slot_prompt_answer
    }
    fn shovel_add_wallnuts(&mut self) {
        self.wallnuts_added += 1;
    }
    fn set_show_bowling_line(&mut self, value: bool) {
        self.bowling_line = value;
    }
    fn enable_grave_stones(&mut self) {
        self.graves_enabled = true;
    }
    fn start_shovel_tutorial(&mut self) {
        self.shovel_tutorial = true;
    }
    fn music_choose_seeds(&mut self) {
        self.music.push("CHOOSE_SEEDS".into());
    }
    fn music_zen_garden(&mut self) {
        self.music.push("ZEN".into());
    }
    fn music_fade_out(&mut self) {
        self.music.push("FADE".into());
    }
    fn play_bungee_scream(&mut self) {}
    fn is_final_boss_adventure(&self) -> bool {
        self.final_boss
    }
    fn is_tree_of_wisdom(&self) -> bool {
        self.tree_mode
    }
    fn choose_seeds_on_current_level(&self) -> bool {
        self.choose_seeds
    }
    fn non_scrolling(&self) -> bool {
        self.non_scrolling
    }
}

// =====================================================================
// The duration table
// =====================================================================

#[test]
fn adventure_25_uses_the_standard_durations() {
    // ref: StartLevelIntro 682-952
    let b = board(GameMode::GamemodeAdventure, BackgroundType::Background1Day);
    let d = compute_durations(&facts(&b, 26));
    assert_eq!(d.sod_time, 0, "no sod past the tutorial levels");
    assert_eq!(d.sod_position, 1000);
    assert_eq!(d.ready_set_plant_time, 7830 - 6000);
    assert_eq!(d.lawn_mower_time, 550);
    assert_eq!(d.crazy_dave_time, 0, "no Dave dialog on this ladder run");
    assert_eq!(d.crazy_dave_dialog_start, -1);
    assert!(d.scrolled_left_at_start);
    assert!(!d.cancel_intro);
}

#[test]
fn tutorial_levels_roll_sod_and_skip_ready_set_plant() {
    // ref: 698-707 + 723-725
    let b = board(GameMode::GamemodeAdventure, BackgroundType::Background1Day);
    let mut f = facts(&b, 26);
    f.level = 1;
    let d = compute_durations(&f);
    assert_eq!(d.sod_time, 8000 - 6000);
    assert_eq!(d.sod_position, 0);
    assert_eq!(d.ready_set_plant_time, 0, "levels 1-2 skip the banner");
}

#[test]
fn dave_ladder_matches_the_cpp_levels() {
    // ref: 756-846 -- the board level and the ladder level must agree (the
    // board predicates hard-code the adventure levels)
    // level 11 first-time: puffshroom pitch (201)
    let b11 = board_at(
        GameMode::GamemodeAdventure,
        BackgroundType::Background1Day,
        11,
    );
    let f11 = facts(&b11, 11);
    assert_eq!(compute_durations(&f11).crazy_dave_dialog_start, 201);
    // level 12: 1401
    let b12 = board_at(
        GameMode::GamemodeAdventure,
        BackgroundType::Background1Day,
        12,
    );
    assert_eq!(
        compute_durations(&facts(&b12, 12)).crazy_dave_dialog_start,
        1401
    );
    // level 21 first-time: 501
    let b21 = board_at(
        GameMode::GamemodeAdventure,
        BackgroundType::Background1Day,
        21,
    );
    assert_eq!(
        compute_durations(&facts(&b21, 21)).crazy_dave_dialog_start,
        501
    );
    // level 31 first-time: 801
    let b31 = board_at(
        GameMode::GamemodeAdventure,
        BackgroundType::Background1Day,
        31,
    );
    let d31 = compute_durations(&facts(&b31, 31));
    assert_eq!(d31.crazy_dave_dialog_start, 801);
    // level 41 first-time: 1201
    let b41 = board_at(
        GameMode::GamemodeAdventure,
        BackgroundType::Background1Day,
        41,
    );
    assert_eq!(
        compute_durations(&facts(&b41, 41)).crazy_dave_dialog_start,
        1201
    );
    // Dave's screen time: 4000-1500 = 2500
    assert_eq!(d31.crazy_dave_time, 2500);

    // the packet-upgrade pitch needs coins and the ready flag
    // level 26 (past the 13..=24 gate): no pitch even with the flag
    let b26 = board_at(
        GameMode::GamemodeAdventure,
        BackgroundType::Background1Day,
        26,
    );
    let mut f26 = facts(&b26, 26);
    f26.packet_upgrade_ready = true;
    assert_eq!(
        compute_durations(&f26).crazy_dave_dialog_start,
        -1,
        "past the gate"
    );
    let b13 = board_at(
        GameMode::GamemodeAdventure,
        BackgroundType::Background1Day,
        13,
    );
    let mut f13 = facts(&b13, 13);
    f13.packet_upgrade_ready = true;
    assert_eq!(compute_durations(&f13).crazy_dave_dialog_start, 1501);
}

#[test]
fn seed_slot_pitches_skip_the_excluded_levels() {
    // ref: 764/768 -- level 15/20/21 excluded from 1501; 20/21 from 1551
    let b = board(GameMode::GamemodeAdventure, BackgroundType::Background1Day);
    let mut f = facts(&b, 26);
    f.level = 15;
    f.packet_upgrade_ready = true;
    assert_eq!(compute_durations(&f).crazy_dave_dialog_start, -1);
    f.level = 20;
    assert_eq!(compute_durations(&f).crazy_dave_dialog_start, -1);
    f.level = 21;
    // 21 hits the 501 arm first (723-742 order: 21 arm is before the ladder)
    assert_eq!(compute_durations(&f).crazy_dave_dialog_start, 501);
}

#[test]
fn challenge_modes_cancel_the_intro() {
    // ref: 878-882 -- IsNonScrollingCutscene with no Dave
    let b = board(
        GameMode::GamemodeChallengeZenGarden,
        BackgroundType::BackgroundGreenhouse,
    );
    let d = compute_durations(&facts(&b, 26));
    assert!(d.cancel_intro, "the zen garden cancels the intro");
    assert!(!d.scrolled_left_at_start, "non-scrolling starts centered");
}

#[test]
fn fog_and_boss_stretch_the_timeline() {
    // ref: 856-872
    let b = board(GameMode::GamemodeAdventure, BackgroundType::Background4Fog);
    let d = compute_durations(&facts(&b, 26));
    assert!(d.fog_time > 0, "fog levels roll the fog in");

    let b2 = board_at(
        GameMode::GamemodeAdventure,
        BackgroundType::Background6Boss,
        50,
    );
    let f2 = facts(&b2, 50);
    let d2 = compute_durations(&f2);
    assert_eq!(d2.boss_time, 4000);
    assert_eq!(d2.crazy_dave_dialog_start, 2300, "the boss intro pitch");
    assert_eq!(d2.crazy_dave_time, 2500 + 4000, "the boss stretch");
}

#[test]
fn tree_of_wisdom_asks_for_food_when_unowned() {
    // ref: 839-846
    let b = board(
        GameMode::GamemodeTreeOfWisdom,
        BackgroundType::BackgroundGreenhouse,
    );
    let mut f = facts(&b, 26);
    f.tree_food_owned = false;
    let d = compute_durations(&f);
    assert_eq!(d.crazy_dave_dialog_start, 3200);
    f.tree_food_owned = true;
    assert_eq!(compute_durations(&f).crazy_dave_dialog_start, -1);
}

// =====================================================================
// The chooser window
// =====================================================================

#[test]
fn chooser_slides_on_then_off_around_daves_time() {
    // ref: AnimateBoard 1142-1163
    let mut b = board(GameMode::GamemodeAdventure, BackgroundType::Background1Day);
    let d = compute_durations(&facts(&b, 26));
    let mut scene = Cutscene::new(d);
    scene.cutscene_time = TIME_SEED_CHOOSER_SLIDE_ON_END; // 4250, no Dave

    // slide-on window: (4000, 4250]
    let slide = scene.chooser_slide(true).expect("in the slide-on window");
    assert!(!slide.sliding_off);
    assert_eq!(slide.chooser_y, 0, "fully on at the window end");
    assert!(slide.menu_visible);

    // mid-window: halfway between 516 and 0
    scene.cutscene_time = 4125;
    let mid = scene.chooser_slide(true).unwrap();
    assert!(
        mid.chooser_y > 0 && mid.chooser_y < 516,
        "mid-slide y = {}",
        mid.chooser_y
    );

    // slide-off window: (4500, 4750]
    scene.cutscene_time = TIME_SEED_CHOOSER_SLIDE_OFF_END;
    let off = scene.chooser_slide(true).unwrap();
    assert!(off.sliding_off);
    assert_eq!(off.chooser_y, 516, "back down at the window end");
    assert!(off.menu_disabled);

    // outside both windows: None
    scene.cutscene_time = 4400;
    assert!(scene.chooser_slide(true).is_none());

    // no-chooser levels never slide
    scene.cutscene_time = 4125;
    assert!(scene.chooser_slide(false).is_none());
}

#[test]
fn end_seed_chooser_jumps_the_clock_past_the_slide_off() {
    // ref: EndSeedChooser 1359-1365
    let mut b = board(GameMode::GamemodeAdventure, BackgroundType::Background1Day);
    let d = compute_durations(&facts(&b, 26));
    let mut scene = Cutscene::new(d);
    scene.start_seed_chooser();
    assert!(scene.seed_choosing);
    scene.end_seed_chooser();
    assert!(!scene.seed_choosing);
    assert_eq!(scene.cutscene_time, TIME_SEED_CHOOSER_SLIDE_ON_END + 10);
    // ref: 2317 -- IsAfterSeedChooser is only true past the SlideOffStart
    assert!(
        !scene.is_after_seed_chooser(),
        "4260 is still before the slide-off (4500)"
    );
    scene.cutscene_time = TIME_SEED_CHOOSER_SLIDE_OFF_START + 10;
    assert!(scene.is_after_seed_chooser());
}

#[test]
fn the_pre_updating_flag_freezes_the_cut_scene() {
    // ref: CutScene.cpp:1374-1375 -- while LoadIntroBoard pre-updates the board
    // the nested CutScene::Update must return immediately (mPreUpdatingBoard);
    // 1793 raises mMuteSoundsForCutscene, which a fresh cut scene does not set
    let mut b = board(GameMode::GamemodeAdventure, BackgroundType::Background1Day);
    b.board_update_counter = 2;
    let d = compute_durations(&facts(&b, 1));
    let mut scene = Cutscene::new(d);
    scene.preloaded = true;
    scene.placed_zombies = true;
    scene.placed_lawn_items = true;
    assert!(!scene.mute_sounds_for_cutscene, "fresh cut scene is not muted");
    scene.pre_updating_board = true;
    let mut events = Vec::new();
    let before = scene.cutscene_time;
    scene.update(&b, false, false, false, &mut events);
    assert_eq!(scene.cutscene_time, before, "frozen while pre-updating");
    assert!(events.is_empty());
    scene.pre_updating_board = false;
    scene.update(&b, false, false, false, &mut events);
    assert_eq!(scene.cutscene_time, before + 10);
}

#[test]
fn update_opens_the_chooser_at_the_slide_on_end_and_stops_for_it() {
    // ref: Update 1408-1434
    let mut b = board(GameMode::GamemodeAdventure, BackgroundType::Background1Day);
    let d = compute_durations(&facts(&b, 26));
    let mut scene = Cutscene::new(d);
    scene.preloaded = true;
    scene.placed_zombies = true;
    scene.placed_lawn_items = true;
    b.board_update_counter = 2;

    let mut events = Vec::new();
    // tick to the chooser-open instant
    while scene.cutscene_time < TIME_SEED_CHOOSER_SLIDE_ON_END {
        scene.update(&b, false, false, false, &mut events);
    }
    assert!(scene.seed_choosing, "chooser opened");
    assert!(events.contains(&CutsceneEvent::SeedChooserOpened));

    // while choosing, the clock freezes
    let frozen = scene.cutscene_time;
    scene.update(&b, false, false, false, &mut events);
    assert_eq!(scene.cutscene_time, frozen, "time stop while choosing");
}

#[test]
fn update_finishes_the_intro_and_fires_start_playing() {
    // ref: 1437-1450
    let mut b = board(GameMode::GamemodeAdventure, BackgroundType::Background1Day);
    let d = compute_durations(&facts(&b, 26));
    let mut scene = Cutscene::new(d);
    scene.preloaded = true;
    scene.placed_zombies = true;
    b.board_update_counter = 2;

    let mut events = Vec::new();
    // the intro end: 6000 + 550 + 1830 = 8380
    let intro_end = 6000 + 550 + 1830;
    while scene.cutscene_time < TIME_SEED_CHOOSER_SLIDE_ON_END {
        scene.update(&b, false, false, false, &mut events);
    }
    // ref: 1431-1434 -- the chooser opened; the player commits the bank
    assert!(scene.seed_choosing);
    scene.end_seed_chooser();
    // the clock jumps to 4260 and the intro runs to its end
    while scene.cutscene_time < intro_end && !events.contains(&CutsceneEvent::StartPlaying) {
        scene.update(&b, false, false, false, &mut events);
    }
    assert!(events.contains(&CutsceneEvent::StartPlaying));
}

// =====================================================================
// AnimateBoard -- the intro's staging (1096-1324)
// =====================================================================

/// The intro pans the board right off the house and leaves it there.
///
/// This is the batch's headline fix: the port used to build the board and the
/// cut scene but never ran AnimateBoard, so the player saw a still picture of
/// the day lawn for the whole opening.
#[test]
fn animate_board_pans_right_and_holds_the_scrolled_position() {
    let b = board_at(
        GameMode::GamemodeAdventure,
        BackgroundType::Background1Day,
        6,
    );
    let d = compute_durations(&facts(&b, 6));
    let mut scene = Cutscene::new(d);

    // ref: 1132-1135 -- before the pan starts the board sits at BOARD_OFFSET
    scene.cutscene_time = 0;
    let staging = scene.animate_board(false, 87, 800, false, 0);
    assert_eq!(staging.board_x, 220, "the board starts offset by the house");

    // ref: 1136-1140 -- the pan right ends off the house
    scene.cutscene_time = TIME_PAN_RIGHT_END;
    let staging = scene.animate_board(false, 87, 800, false, 220);
    assert_eq!(staging.board_x, -(1180 - 800), "panned to the street edge");

    // ref: 1141-1170 -- between the pans the C++ stops calling Move, so the
    // board stays where the right pan left it
    scene.cutscene_time = TIME_PAN_LEFT_START;
    let staging = scene.animate_board(false, 87, 800, false, -380);
    assert_eq!(
        staging.board_x, -380,
        "the board holds its position between the pan windows"
    );

    // ref: 1166-1170 -- the left pan brings the lawn back under the house
    scene.cutscene_time = TIME_PAN_LEFT_END;
    let staging = scene.animate_board(false, 87, 800, false, -380);
    assert_eq!(staging.board_x, 0, "the lawn is back at rest");
}

/// ref: CutScene::AnimateBoard (1281-1286) -- the storm flash cues: the intro
/// fires `FLASH_2 / 310` at the pan-right end minus 1 s and at the pan-left end.
#[test]
fn animate_board_cues_the_storm_flash_at_the_pan_markers() {
    let b = board_at(
        GameMode::GamemodeAdventure,
        BackgroundType::Background4Fog,
        40,
    );
    assert!(b.is_stormy_night_level());
    let d = compute_durations(&facts(&b, 40));
    let dave = d.crazy_dave_time;
    let mut scene = Cutscene::new(d);

    scene.cutscene_time = TIME_PAN_RIGHT_END + dave - 1001;
    assert!(!scene.animate_board(false, 87, 800, false, 0).storm_flash);
    scene.cutscene_time = TIME_PAN_RIGHT_END + dave - 1000;
    assert!(scene.animate_board(false, 87, 800, false, 0).storm_flash);
    scene.cutscene_time = TIME_PAN_LEFT_END + dave;
    assert!(scene.animate_board(false, 87, 800, false, 0).storm_flash);
}

/// The seed bank slides down from one bank height above the screen.
#[test]
fn animate_board_slides_the_seed_bank_in() {
    let b = board_at(
        GameMode::GamemodeAdventure,
        BackgroundType::Background1Day,
        6,
    );
    let d = compute_durations(&facts(&b, 6));
    assert_eq!(d.sod_time, 0, "level 6 has no sod");
    let mut scene = Cutscene::new(d);
    // ref: 1174-1179 -- level 6 has no chooser, so the bank waits for the
    // mower/sod chain: aTimePrepareEnd = 0 + 0 + 0 + 0 - 4000 + 6000 = 2000,
    // which puts the slide at 6000..6250
    let bank_on_start = 4000 + 2000;
    let bank_on_end = 4250 + 2000;

    scene.cutscene_time = bank_on_start;
    let staging = scene.animate_board(false, 87, 800, false, 0);
    assert_eq!(
        staging.seed_bank_y, -87,
        "the bank is still above the screen"
    );

    scene.cutscene_time = bank_on_end;
    let staging = scene.animate_board(false, 87, 800, false, 0);
    assert_eq!(staging.seed_bank_y, 0, "the bank has landed");
    // ref: 1185-1193 -- it then slides right and darkens
    assert_eq!(staging.seed_bank_x, 10);
    assert_eq!(staging.seed_bank_darken, 128);
}

/// A level that picks seeds slides the bank in far earlier: its window is not
/// pushed back by the mower/sod chain, and it is already down when the chooser
/// slides on.
#[test]
fn animate_board_lands_the_bank_before_the_chooser_opens() {
    let b = board_at(
        GameMode::GamemodeAdventure,
        BackgroundType::Background1Day,
        12,
    );
    let d = compute_durations(&facts(&b, 12));
    let mut scene = Cutscene::new(d);
    // ref: 1174-1179 -- ChooseSeedsOnCurrentLevel leaves aTimePrepareEnd at 0,
    // so the bank's window is the plain 4000..4250 (+ Dave's screen time)
    let dave = d.crazy_dave_time;
    scene.cutscene_time = 4250 + dave;
    let staging = scene.animate_board(true, 87, 800, false, 0);
    assert_eq!(staging.seed_bank_y, 0, "the bank is down for the chooser");
}

/// The night level's gravestones start growing at sod + TimeGraveStoneStart +
/// Dave's screen time (1232-1241).
#[test]
fn animate_board_flags_the_gravestones_at_their_start_time() {
    let b = board_at(
        GameMode::GamemodeAdventure,
        BackgroundType::Background2Night,
        11,
    );
    let d = compute_durations(&facts(&b, 11));
    assert_eq!(
        d.grave_stone_time, 1000,
        "night levels spend 1s growing graves"
    );
    let start = d.sod_time + pvz_core::cutscene::TIME_GRAVE_STONE_START + d.crazy_dave_time;
    let mut scene = Cutscene::new(d);

    scene.cutscene_time = start - 10;
    assert!(
        !scene
            .animate_board(false, 87, 800, false, 0)
            .gravestones_started
    );
    scene.cutscene_time = start;
    assert!(
        scene
            .animate_board(false, 87, 800, false, 0)
            .gravestones_started
    );
    scene.cutscene_time = start + 10;
    assert!(
        !scene
            .animate_board(false, 87, 800, false, 0)
            .gravestones_started,
        "the flag flips only on the exact tick"
    );

    // a day level never flags it
    let day = board_at(
        GameMode::GamemodeAdventure,
        BackgroundType::Background1Day,
        11,
    );
    let dd = compute_durations(&facts(&day, 11));
    let mut day_scene = Cutscene::new(dd);
    day_scene.cutscene_time = TIME_ROLL_SOD_START;
    assert!(
        !day_scene
            .animate_board(false, 87, 800, false, 0)
            .gravestones_started
    );
}

/// The sod roll only runs on the first-playthrough tutorial levels.
#[test]
fn animate_board_rolls_the_sod_on_level_one() {
    let b = board_at(
        GameMode::GamemodeAdventure,
        BackgroundType::Background1Day,
        1,
    );
    let d = compute_durations(&facts(&b, 1));
    assert!(d.sod_time > 0, "level 1 rolls the sod");
    let mut scene = Cutscene::new(d);

    // ref: 1200 -- the roll starts at TimeRollSodStart and ends at its end
    scene.cutscene_time = TIME_ROLL_SOD_START;
    let staging = scene.animate_board(false, 87, 800, false, 0);
    assert_eq!(staging.sod_position, 0, "no sod yet");
    assert!(staging.sod_roll_started, "the digger foley fires here");

    scene.cutscene_time = (TIME_ROLL_SOD_START + TIME_ROLL_SOD_END) / 2;
    let staging = scene.animate_board(false, 87, 800, false, 0);
    assert!(
        (400..=600).contains(&staging.sod_position),
        "half way across: {}",
        staging.sod_position
    );

    scene.cutscene_time = TIME_ROLL_SOD_END;
    let staging = scene.animate_board(false, 87, 800, false, 0);
    assert_eq!(staging.sod_position, 1000, "the lawn is fully sodded");
    assert!(staging.sod_roll_ended, "the digger foley stops here");
}

/// The Ready-Set-Plant banner fires at its exact instant, and only when the
/// level has one.
#[test]
fn animate_board_fires_the_ready_set_plant_banner() {
    // level 6 has the banner (the tutorial levels 1-2 do not)
    let b = board_at(
        GameMode::GamemodeAdventure,
        BackgroundType::Background1Day,
        6,
    );
    let d = compute_durations(&facts(&b, 6));
    assert!(d.ready_set_plant_time > 0, "level 6 shows the banner");
    let mut scene = Cutscene::new(d);
    let at = 6000
        + d.lawn_mower_time
        + d.sod_time
        + d.grave_stone_time
        + d.crazy_dave_time
        + d.fog_time
        + d.boss_time;

    scene.cutscene_time = at - 10;
    assert!(
        !scene
            .animate_board(false, 87, 800, false, 0)
            .ready_set_plant
    );
    scene.cutscene_time = at;
    assert!(
        scene
            .animate_board(false, 87, 800, false, 0)
            .ready_set_plant
    );

    // level 1 has no banner: the music fades 2 s early instead
    let b1 = board_at(
        GameMode::GamemodeAdventure,
        BackgroundType::Background1Day,
        1,
    );
    let d1 = compute_durations(&facts(&b1, 1));
    assert_eq!(d1.ready_set_plant_time, 0);
    let mut scene1 = Cutscene::new(d1);
    let at1 = 6000
        + d1.lawn_mower_time
        + d1.sod_time
        + d1.grave_stone_time
        + d1.crazy_dave_time
        + d1.fog_time
        + d1.boss_time;
    scene1.cutscene_time = at1 - 2000;
    let staging = scene1.animate_board(false, 87, 800, false, 0);
    assert!(!staging.ready_set_plant);
    assert!(staging.music_fade_early);
}

// =====================================================================
// Dave's dialog
// =====================================================================

#[test]
fn dave_advance_walks_the_ladder_and_leaves_at_the_end() {
    // ref: AdvanceCrazyDaveDialog 1558-1589
    let mut dave = FakeDave {
        message: 201,
        advance_next: false,
        coins: 1000,
        upgrades: 0,
        didnt_purchase: 0,
        tree_food: false,
        bank_width_updates: 0,
        writes: 0,
        talks: Vec::new(),
        left: false,
        bowling_line: false,
        wallnuts_added: 0,
        graves_enabled: false,
        shovel_tutorial: false,
        music: Vec::new(),
        slot_prompt_answer: false,
        final_boss: false,
        tree_mode: false,
        choose_seeds: true,
        non_scrolling: false,
    };
    let mut events = Vec::new();
    advance_crazy_dave_dialog(&mut dave, false, &mut events);
    assert!(dave.left, "no next line -> Dave leaves");
    assert!(
        dave.music.contains(&"CHOOSE_SEEDS".to_string()),
        "chooser levels resume the seeds tune"
    );
}

#[test]
fn dave_2406_starts_the_shovel_tutorial_and_leaves() {
    // ref: 1543-1549
    let mut dave = fake_dave();
    dave.message = 2406;
    let mut events = Vec::new();
    advance_crazy_dave_dialog(&mut dave, false, &mut events);
    assert!(dave.shovel_tutorial);
    assert!(dave.left);
    assert!(events.contains(&CutsceneEvent::ShovelTutorialStart));
}

#[test]
fn dave_3200_grants_tree_food() {
    // ref: 1550-1556
    let mut dave = fake_dave();
    dave.message = 3200;
    dave.tree_mode = true;
    let mut events = Vec::new();
    advance_crazy_dave_dialog(&mut dave, false, &mut events);
    assert!(dave.tree_food, "the fertilizer gift stamped");
    assert!(dave.music.contains(&"ZEN".to_string()));
}

#[test]
fn dave_1503_offers_the_slot_upgrade_with_both_answers() {
    // ref: 1602-1643
    // accepted: pay 75, upgrades 0->1, bank re-measures, follow-up 1510
    let mut dave = fake_dave();
    dave.message = 1503;
    dave.advance_next = true;
    dave.coins = 1000;
    dave.slot_prompt_answer = true;
    let mut events = Vec::new();
    advance_crazy_dave_dialog(&mut dave, false, &mut events);
    assert_eq!(dave.coins, 1000 - packet_upgrade_cost(0));
    assert_eq!(dave.upgrades, 1);
    assert_eq!(dave.bank_width_updates, 1);
    assert_eq!(dave.writes, 1);
    assert_eq!(dave.talks, vec![1510]);

    // declined: the counter ticks and the follow-up is 1520
    let mut dave2 = fake_dave();
    dave2.message = 1503;
    dave2.advance_next = true;
    dave2.slot_prompt_answer = false;
    let mut events2 = Vec::new();
    advance_crazy_dave_dialog(&mut dave2, false, &mut events2);
    assert_eq!(dave2.coins, 1000);
    assert_eq!(dave2.didnt_purchase, 1);
    assert_eq!(dave2.talks, vec![1520]);
}

#[test]
fn dave_side_effect_messages_match_the_cpp() {
    // ref: 1593-1601 + 1644-1649
    let mut dave = fake_dave();
    dave.message = 107;
    dave.advance_next = true; // the side-effect arms run only with a next line
    advance_crazy_dave_dialog(&mut dave, false, &mut Vec::new());
    assert_eq!(dave.wallnuts_added, 1, "107 adds the bowling wallnuts");

    let mut dave2 = fake_dave();
    dave2.message = 2411;
    dave2.advance_next = true;
    advance_crazy_dave_dialog(&mut dave2, false, &mut Vec::new());
    assert!(dave2.bowling_line, "2411 shows the bowling line");

    let mut dave3 = fake_dave();
    dave3.message = 406;
    dave3.advance_next = true;
    advance_crazy_dave_dialog(&mut dave3, false, &mut Vec::new());
    assert!(dave3.graves_enabled, "406 raises the gravestones");
}

fn fake_dave() -> FakeDave {
    FakeDave {
        message: -1,
        advance_next: false,
        coins: 1000,
        upgrades: 0,
        didnt_purchase: 0,
        tree_food: false,
        bank_width_updates: 0,
        writes: 0,
        talks: Vec::new(),
        left: false,
        bowling_line: false,
        wallnuts_added: 0,
        graves_enabled: false,
        shovel_tutorial: false,
        music: Vec::new(),
        slot_prompt_answer: false,
        final_boss: false,
        tree_mode: false,
        choose_seeds: false,
        non_scrolling: false,
    }
}

// =====================================================================
// Music + house name
// =====================================================================

#[test]
fn intro_music_selection_matches_the_cpp() {
    // ref: 928-951
    let b = board(
        GameMode::GamemodeTreeOfWisdom,
        BackgroundType::BackgroundGreenhouse,
    );
    assert_eq!(intro_music(&b, 0), IntroMusic::ZenGarden);
    let b2 = board(GameMode::GamemodeUpsell, BackgroundType::Background1Day);
    assert_eq!(intro_music(&b2, 0), IntroMusic::StopAll);
    let b3 = board(GameMode::GamemodeAdventure, BackgroundType::Background1Day);
    assert_eq!(intro_music(&b3, 2500), IntroMusic::CrazyDaveTheme);
    assert_eq!(intro_music(&b3, 0), IntroMusic::ChooseYourSeeds);
}

#[test]
fn house_name_follows_the_background() {
    // ref: 890-926
    let b = board(GameMode::GamemodeAdventure, BackgroundType::Background1Day);
    assert_eq!(house_name(&b, 0), HouseName::PlayersHouse);
    let b2 = board(GameMode::GamemodeAdventure, BackgroundType::Background3Pool);
    assert_eq!(house_name(&b2, 0), HouseName::PlayersBackyard);
    let b3 = board(GameMode::GamemodeAdventure, BackgroundType::Background5Roof);
    assert_eq!(house_name(&b3, 0), HouseName::PlayersRoof);
    // Dave talking: no house name
    assert_eq!(house_name(&b, 2500), HouseName::None);
}

#[test]
fn non_scrolling_set_matches_the_cpp() {
    // ref: 628-642
    let b = board(
        GameMode::GamemodeChallengeZenGarden,
        BackgroundType::BackgroundGreenhouse,
    );
    assert!(is_non_scrolling_cutscene(&b));
    let b2 = board(GameMode::GamemodeAdventure, BackgroundType::Background1Day);
    assert!(!is_non_scrolling_cutscene(&b2));
    let b3 = board(
        GameMode::GamemodeChallengeWallnutBowling,
        BackgroundType::Background5Roof,
    );
    assert!(is_non_scrolling_cutscene(&b3));
}

#[test]
fn chooser_opens_with_dave_offset() {
    // level 13 first-time with the slot pitch: dave 1501 -> dave_time 2500 ->
    // the chooser opens at 4250 + 2500 = 6750. (Level 25 is Little Trouble,
    // which has no chooser at all -- Board.cpp:1613's conveyor list.)
    let mut b =
        pvz_core::board::Board::new(BackgroundType::Background1Day, GameMode::GamemodeAdventure);
    b.base.level = 13;
    let f = IntroFacts {
        board: &b,
        finished_adventure: false,
        level: 13,
        survival_stage: 0,
        is_restart: false,
        // ref: 764 -- the slot pitch needs CanGetPacketUpgrade
        packet_upgrade_ready: true,
        second_packet_upgrade_ready: false,
        tree_food_owned: true,
    };
    let d = compute_durations(&f);
    assert_eq!(d.crazy_dave_dialog_start, 1501);
    assert_eq!(d.crazy_dave_time, 2500);
    let mut scene = Cutscene::new(d);
    b.board_update_counter = 10;
    let mut events = Vec::new();
    for _ in 0..2000 {
        scene.update(&b, false, false, false, &mut events);
        if scene.seed_choosing {
            return;
        }
    }
    panic!("chooser never opened; time={}", scene.cutscene_time);
}

// =====================================================================
// M6: street zombies, lawn items, CancelIntro, zombies won
// =====================================================================

use pvz_core::cutscene::{
    can_zombie_go_in_grid_spot, cancel_intro, find_place_for_street_zombies, flower_pot_columns,
    is_2x2_zombie, is_cutscene_over, is_survival_repick, parse_delay_time_from_message,
    parse_talk_time_from_message, place_a_zombie, place_street_zombies, should_show_shovel,
    start_zombies_won, update_zombies_won, zombie_won_click, CancelIntroEffect, CancelIntroFacts,
    StartZombiesWonEffect, StreetFacts, StreetZombieFacts, ZombiesWonEvent,
    LOST_TIME_BRAIN_GRAPHIC_START, LOST_TIME_END,
};
use pvz_core::enums::ZombieType;
use pvz_core::rng::MTRand;

fn street_facts() -> StreetFacts {
    StreetFacts {
        stage_has_pool: false,
        stage_has_roof: false,
        stage_has_fog: false,
        is_little_trouble: false,
        can_show_almanac_or_store: true,
        war_and_peas_2: false,
        is_bungee_blitz: false,
    }
}

#[test]
fn only_the_gargantuars_are_2x2() {
    assert!(is_2x2_zombie(ZombieType::ZombieGargantuar));
    assert!(is_2x2_zombie(ZombieType::ZombieRedeyeGargantuar));
    assert!(!is_2x2_zombie(ZombieType::ZombieNormal));
    assert!(!is_2x2_zombie(ZombieType::ZombieZamboni));
}

#[test]
fn a_2x2_zombie_needs_the_upper_left_corner_free() {
    let facts = street_facts();
    let grid = [[false; 5]; 5];
    // column 0 and row 0 cannot anchor a 2x2
    assert!(!can_zombie_go_in_grid_spot(
        ZombieType::ZombieGargantuar,
        0,
        2,
        &grid,
        &facts
    ));
    assert!(!can_zombie_go_in_grid_spot(
        ZombieType::ZombieGargantuar,
        2,
        0,
        &grid,
        &facts
    ));
    assert!(can_zombie_go_in_grid_spot(
        ZombieType::ZombieGargantuar,
        2,
        2,
        &grid,
        &facts
    ));

    // and any of its three neighbours blocks it
    let mut blocked = grid;
    blocked[1][2] = true;
    assert!(!can_zombie_go_in_grid_spot(
        ZombieType::ZombieGargantuar,
        2,
        2,
        &blocked,
        &facts
    ));
}

#[test]
fn the_last_column_only_takes_the_bottom_row() {
    let facts = street_facts();
    let grid = [[false; 5]; 5];
    assert!(!can_zombie_go_in_grid_spot(
        ZombieType::ZombieNormal,
        4,
        0,
        &grid,
        &facts
    ));
    assert!(can_zombie_go_in_grid_spot(
        ZombieType::ZombieNormal,
        4,
        1,
        &grid,
        &facts
    ));
}

#[test]
fn the_zamboni_needs_a_full_column() {
    let facts = street_facts();
    let grid = [[false; 5]; 5];
    // outside column 4 the zamboni is always rejected
    assert!(!can_zombie_go_in_grid_spot(
        ZombieType::ZombieZamboni,
        2,
        2,
        &grid,
        &facts
    ));
    assert!(can_zombie_go_in_grid_spot(
        ZombieType::ZombieZamboni,
        4,
        2,
        &grid,
        &facts
    ));
}

#[test]
fn pool_stages_reject_column_zero() {
    let mut facts = street_facts();
    facts.stage_has_pool = true;
    let grid = [[false; 5]; 5];
    assert!(!can_zombie_go_in_grid_spot(
        ZombieType::ZombieNormal,
        0,
        2,
        &grid,
        &facts
    ));
    assert!(can_zombie_go_in_grid_spot(
        ZombieType::ZombieNormal,
        1,
        2,
        &grid,
        &facts
    ));
}

#[test]
fn roof_stages_reject_the_top_left_corner_and_fog_rejects_balloons() {
    let mut facts = street_facts();
    facts.stage_has_roof = true;
    facts.stage_has_fog = true;
    let grid = [[false; 5]; 5];
    assert!(!can_zombie_go_in_grid_spot(
        ZombieType::ZombieNormal,
        0,
        0,
        &grid,
        &facts
    ));
    assert!(!can_zombie_go_in_grid_spot(
        ZombieType::ZombieBalloon,
        4,
        2,
        &grid,
        &facts
    ));
}

#[test]
fn bungee_previews_always_land_at_the_origin() {
    let facts = street_facts();
    let grid = [[true; 5]; 5];
    let mut rng = MTRand::with_seed(1);
    assert_eq!(
        find_place_for_street_zombies(ZombieType::ZombieBungee, &grid, &facts, &mut rng),
        (0, 0)
    );
}

#[test]
fn a_full_grid_falls_back_to_the_centre() {
    let facts = street_facts();
    let grid = [[true; 5]; 5];
    let mut rng = MTRand::with_seed(1);
    assert_eq!(
        find_place_for_street_zombies(ZombieType::ZombieNormal, &grid, &facts, &mut rng),
        (2, 2)
    );
}

#[test]
fn a_street_zombie_position_follows_the_column_formula() {
    let facts = street_facts();
    let mut rng = MTRand::with_seed(5);
    let placed = place_a_zombie(ZombieType::ZombieNormal, 0, 0, &facts, &mut rng);
    // ref: 141-146 -- x = gridX*56 + 830, y = gridY*90 + 70 (+30 on odd columns)
    // ref: 176-180 -- the final else branch draws posY first, then posX
    assert_eq!(placed.pos_y, 70.0 + rng_probe(5, 1) as f32);
    assert_eq!(placed.pos_x, 830.0 + rng_probe(5, 2) as f32);
    assert_eq!(placed.row, 0);
}

/// Reproduce the Nth draw of a seeded MTRand so the position test can assert
/// the exact jitter without duplicating the ladder.
fn rng_probe(seed: u32, draws: usize) -> u32 {
    let mut rng = MTRand::with_seed(seed);
    let mut last = 0;
    for _ in 0..draws {
        last = rng.next_bounded(15);
    }
    last
}

#[test]
fn bungee_previews_sit_at_the_top_right() {
    let facts = street_facts();
    let mut rng = MTRand::with_seed(1);
    let placed = place_a_zombie(ZombieType::ZombieBungee, 3, 2, &facts, &mut rng);
    assert_eq!(placed.row, 0);
    assert_eq!(placed.pos_x, 3.0 * 50.0 + 950.0);
    assert_eq!(placed.pos_y, 50.0);
}

#[test]
fn bobsled_previews_sit_at_the_bottom_right() {
    let facts = street_facts();
    let mut rng = MTRand::with_seed(1);
    let placed = place_a_zombie(ZombieType::ZombieBobsled, 1, 1, &facts, &mut rng);
    assert_eq!(placed.row, 0);
    assert_eq!(placed.pos_x, 1105.0);
    assert_eq!(placed.pos_y, 480.0);
}

#[test]
fn ducky_tubes_become_pea_heads_in_war_and_peas_2() {
    let mut facts = street_facts();
    facts.war_and_peas_2 = true;
    let mut rng = MTRand::with_seed(1);
    let placed = place_a_zombie(ZombieType::ZombieDuckyTube, 1, 1, &facts, &mut rng);
    assert_eq!(placed.zombie_type, ZombieType::ZombieDuckyTube);
    assert_eq!(placed.spawn_type, ZombieType::ZombiePeaHead);
}

#[test]
fn the_boss_level_has_no_street_zombies() {
    let facts = StreetZombieFacts {
        is_final_boss: true,
        is_stormy_night: false,
        is_little_trouble: false,
        is_mini_boss: false,
        adventure_mode: false,
        bobsled_bonanza: false,
        last_stand: false,
        stage_has_pool: false,
    };
    let mut rng = MTRand::with_seed(1);
    let placed = place_street_zombies(&[], &[], &facts, &street_facts(), &mut rng);
    assert!(placed.is_empty());
}

#[test]
fn flags_yetis_and_off_mode_bobsleds_are_not_previewed() {
    let facts = StreetZombieFacts {
        is_final_boss: false,
        is_stormy_night: false,
        is_little_trouble: false,
        is_mini_boss: false,
        adventure_mode: false,
        bobsled_bonanza: false,
        last_stand: false,
        stage_has_pool: false,
    };
    let waves = vec![vec![
        ZombieType::ZombieFlag,
        ZombieType::ZombieYeti,
        ZombieType::ZombieBobsled,
        ZombieType::ZombieInvalid,
    ]];
    let mut rng = MTRand::with_seed(1);
    let placed = place_street_zombies(&waves, &[], &facts, &street_facts(), &mut rng);
    assert!(placed.is_empty());
}

#[test]
fn pool_stages_always_preview_a_ducky_tube() {
    let facts = StreetZombieFacts {
        is_final_boss: false,
        is_stormy_night: false,
        is_little_trouble: false,
        is_mini_boss: false,
        adventure_mode: false,
        bobsled_bonanza: false,
        last_stand: false,
        stage_has_pool: true,
    };
    let mut street = street_facts();
    street.stage_has_pool = true;
    let waves = vec![vec![ZombieType::ZombieNormal, ZombieType::ZombieInvalid]];
    let mut rng = MTRand::with_seed(4);
    let placed = place_street_zombies(&waves, &[], &facts, &street, &mut rng);
    assert!(placed
        .iter()
        .any(|z| z.zombie_type == ZombieType::ZombieDuckyTube));
}

#[test]
fn flower_pot_columns_follow_the_level_table() {
    assert_eq!(
        flower_pot_columns(41, GameMode::GamemodeAdventure, false),
        5
    );
    assert_eq!(
        flower_pot_columns(42, GameMode::GamemodeAdventure, false),
        4
    );
    assert_eq!(
        flower_pot_columns(43, GameMode::GamemodeAdventure, false),
        3
    );
    assert_eq!(
        flower_pot_columns(50, GameMode::GamemodeAdventure, false),
        3
    );
    assert_eq!(
        flower_pot_columns(51, GameMode::GamemodeAdventure, false),
        0
    );
    assert_eq!(
        flower_pot_columns(1, GameMode::GamemodeChallengeColumn, false),
        8
    );
    assert_eq!(flower_pot_columns(1, GameMode::GamemodeAdventure, true), 3);
}

#[test]
fn the_shovel_is_hidden_in_the_shovel_free_modes() {
    assert!(!should_show_shovel(
        GameMode::GamemodeAdventure,
        true,
        false,
        false,
        false,
        20
    ));
    assert!(!should_show_shovel(
        GameMode::GamemodeChallengeBeghouled,
        false,
        false,
        false,
        false,
        20
    ));
    assert!(should_show_shovel(
        GameMode::GamemodeAdventure,
        false,
        false,
        false,
        false,
        5
    ));
    // first-time adventure levels 1..4 hide it
    assert!(!should_show_shovel(
        GameMode::GamemodeAdventure,
        false,
        false,
        false,
        true,
        4
    ));
}

#[test]
fn survival_repick_needs_a_later_stage_in_the_intro() {
    assert!(is_survival_repick(true, 1, true));
    assert!(!is_survival_repick(true, 0, true));
    assert!(!is_survival_repick(true, 1, false));
    assert!(!is_survival_repick(false, 1, true));
}

#[test]
fn dave_delay_and_talk_tags_parse_with_atoi() {
    assert_eq!(
        parse_delay_time_from_message("hello {DELAY_250} world"),
        250
    );
    assert_eq!(parse_delay_time_from_message("no tag"), 100);
    assert_eq!(parse_talk_time_from_message("hi {TIME_400} bye"), 400);
    assert_eq!(parse_talk_time_from_message("no tag"), 100);
    // atoi stops at the first non-digit and handles a missing '}'
    assert_eq!(parse_delay_time_from_message("{DELAY_12x} "), 12);
    assert_eq!(parse_delay_time_from_message("{DELAY_300"), 300);
}

fn cancel_facts() -> CancelIntroFacts {
    CancelIntroFacts {
        non_scrolling: false,
        choose_seeds_on_current_level: true,
        stormy_night: false,
        final_boss: false,
        challenge_without_seed_bank: false,
        level: 3,
        fog_blown_countdown: 0,
        zen_water_tutorial: false,
    }
}

#[test]
fn cancelling_before_the_pan_skips_to_the_chooser_window() {
    let b = board(GameMode::GamemodeAdventure, BackgroundType::Background1Day);
    let durations = compute_durations(&facts(&b, 26));
    let (time, effects) = cancel_intro(0, &durations, &cancel_facts());
    assert_eq!(time, 4250 + durations.crazy_dave_time - 20);
    assert!(effects.contains(&CancelIntroEffect::BoardScrollRight));
    assert!(effects.contains(&CancelIntroEffect::ClearHouseNameAdvice));
    assert!(effects.contains(&CancelIntroEffect::SkipDaveDialog));
    // the second branch did not run
    assert!(!effects.contains(&CancelIntroEffect::PlaceLawnItems));
}

#[test]
fn cancelling_late_fast_forwards_to_the_intro_end() {
    let b = board(GameMode::GamemodeAdventure, BackgroundType::Background1Day);
    let durations = compute_durations(&facts(&b, 26));
    let (time, effects) = cancel_intro(999_999, &durations, &cancel_facts());
    let expected = 6000
        + durations.lawn_mower_time
        + durations.sod_time
        + durations.grave_stone_time
        + durations.crazy_dave_time
        + durations.fog_time
        + durations.boss_time
        + durations.ready_set_plant_time
        - 20;
    assert_eq!(time, expected);
    assert!(effects.contains(&CancelIntroEffect::PlaceLawnItems));
    assert!(effects.contains(&CancelIntroEffect::EnableGraveStones));
    assert!(effects.contains(&CancelIntroEffect::ShowShovel));
    assert!(effects.contains(&CancelIntroEffect::StopDiggerFoley));
}

#[test]
fn cancelling_the_boss_level_starts_the_music() {
    let b = board(GameMode::GamemodeAdventure, BackgroundType::Background1Day);
    let durations = compute_durations(&facts(&b, 26));
    let mut f = cancel_facts();
    f.final_boss = true;
    let (_, effects) = cancel_intro(999_999, &durations, &f);
    assert!(effects.contains(&CancelIntroEffect::PlayBossEnter));
    assert!(effects.contains(&CancelIntroEffect::StartGameMusic));
}

#[test]
fn cancelling_a_seed_bank_less_challenge_skips_the_bank_move() {
    let b = board(GameMode::GamemodeAdventure, BackgroundType::Background1Day);
    let durations = compute_durations(&facts(&b, 26));
    let mut f = cancel_facts();
    f.challenge_without_seed_bank = true;
    let (_, effects) = cancel_intro(999_999, &durations, &f);
    assert!(!effects.contains(&CancelIntroEffect::SeedBankToEndPosition));
}

#[test]
fn the_lost_cutscene_fires_its_markers_at_the_cpp_times() {
    let mut time = LOST_TIME_BRAIN_GRAPHIC_START - 10;
    let mut events = Vec::new();
    update_zombies_won(&mut time, false, 0, &mut events);
    assert!(events.contains(&ZombiesWonEvent::SpawnBrainGraphic));
    assert_eq!(time, LOST_TIME_BRAIN_GRAPHIC_START);

    let mut events = Vec::new();
    update_zombies_won(&mut time, false, 0, &mut events);
    assert!(events.is_empty(), "nothing fires at the graphic start + 10");
}

#[test]
fn the_lost_cutscene_ends_with_a_game_over_dialog() {
    let mut time = LOST_TIME_END - 10;
    let mut events = Vec::new();
    update_zombies_won(&mut time, false, 0, &mut events);
    assert!(events.contains(&ZombiesWonEvent::GameOver(None)));

    let mut time = LOST_TIME_END - 10;
    let mut events = Vec::new();
    update_zombies_won(&mut time, true, 7, &mut events);
    assert!(events.contains(&ZombiesWonEvent::GameOver(Some(7))));
}

#[test]
fn start_zombies_won_resets_the_clock_and_stops_the_music() {
    let mut time = 5000;
    let effects = start_zombies_won(&mut time);
    assert_eq!(time, 0);
    assert!(effects.contains(&StartZombiesWonEffect::StopAllMusic));
    assert!(effects.contains(&StartZombiesWonEffect::PlayLoseMusic));
}

#[test]
fn the_lost_cutscene_is_over_only_at_the_end() {
    assert!(!is_cutscene_over(LOST_TIME_END - 1));
    assert!(is_cutscene_over(LOST_TIME_END));
    assert!(!zombie_won_click(LOST_TIME_END - 1, false));
    assert!(zombie_won_click(LOST_TIME_END - 1, true));
}

// =====================================================================
// The opening cinematic (CutScene.cpp:88-95, 2232-2310)
// =====================================================================

#[test]
fn the_intro_film_fires_its_cues_in_cpp_order_and_ends_at_time_intro_end() {
    use pvz_core::cutscene::{
        update_intro, IntroEvent, TIME_INTRO_END_LAST, TIME_INTRO_FADE_OUT, TIME_INTRO_LOGO_END,
    };
    let mut time = 0;
    let mut seen: Vec<(i32, IntroEvent)> = Vec::new();
    for _ in 0..(TIME_INTRO_END_LAST / 10 + 10) {
        let mut events = Vec::new();
        update_intro(&mut time, &mut events);
        for event in events {
            seen.push((time, event));
        }
    }
    // ref: 2236 / 2253 / 2240 / 2244 / 2259 -- the five cues and their times
    assert_eq!(
        seen,
        vec![
            (10, IntroEvent::LoadBoard),
            (TIME_INTRO_LOGO_END, IntroEvent::LogoEndFlash),
            (TIME_INTRO_FADE_OUT - 200, IntroEvent::PlaySiren),
            (TIME_INTRO_FADE_OUT, IntroEvent::FadeOutMusic),
            (TIME_INTRO_END_LAST, IntroEvent::StartAdventure),
        ]
    );
    // and nothing fires after the hand-over
    let mut later = Vec::new();
    update_intro(&mut time, &mut later);
    assert!(later.is_empty(), "the film is over");
}

#[test]
fn the_intro_draw_pans_the_board_and_fades_it_in_and_out() {
    use pvz_core::cutscene::{
        intro_board_x, IntroDraw, TIME_INTRO_END_LAST, TIME_INTRO_FADE_OUT,
        TIME_INTRO_FADE_OUT_END, TIME_INTRO_LOGO_END, TIME_INTRO_LOGO_START,
        TIME_INTRO_PAN_RIGHT_END, TIME_INTRO_PAN_RIGHT_START, TIME_INTRO_PRESENTS_FADE_IN,
    };

    // ref: 2267-2271 -- a black screen before the pan and after the fade
    assert!(IntroDraw::at(0).black_screen);
    assert!(IntroDraw::at(TIME_INTRO_PAN_RIGHT_START).black_screen);
    assert!(!IntroDraw::at(TIME_INTRO_PAN_RIGHT_START + 10).black_screen);
    assert!(!IntroDraw::at(TIME_INTRO_FADE_OUT_END).black_screen);
    assert!(IntroDraw::at(TIME_INTRO_FADE_OUT_END + 10).black_screen);

    // ref: 2274-2290 -- the presents line fades in, holds, then fades out
    assert_eq!(IntroDraw::at(TIME_INTRO_PRESENTS_FADE_IN).presents_alpha, 0);
    assert_eq!(IntroDraw::at(TIME_INTRO_PRESENTS_FADE_IN + 300).presents_alpha, 255);
    assert_eq!(IntroDraw::at(TIME_INTRO_LOGO_START - 10).presents_alpha, 0);
    // ref: 2277-2279 -- the fade runs (panStart - 600, panStart - 300) =
    // (4290, 4590), i.e. it is fully gone 300 ticks before the line stops
    // being drawn at 4890
    let fade_start = TIME_INTRO_PAN_RIGHT_START - TIME_INTRO_PRESENTS_FADE_IN - 600;
    assert_eq!(IntroDraw::at(fade_start).presents_alpha, 255);
    assert_eq!(
        IntroDraw::at(fade_start + 300).presents_alpha,
        0,
        "the line is dark by panStart - 300"
    );
    assert_eq!(IntroDraw::at(fade_start + 400).presents_alpha, 0);

    // ref: 2292-2303 -- the logo zooms from 5x to 1x and then holds
    assert!(!IntroDraw::at(TIME_INTRO_LOGO_START).show_logo);
    assert!(IntroDraw::at(TIME_INTRO_LOGO_START + 10).show_logo);
    let early = IntroDraw::at(TIME_INTRO_LOGO_START + 10).logo_scale[0];
    assert!((early - 5.0).abs() < 0.3, "the logo starts near 5x, got {early}");
    let settled = IntroDraw::at(TIME_INTRO_LOGO_END).logo_scale[0];
    assert!((settled - 1.0).abs() < 1e-4, "and settles at 1x, got {settled}");

    // ref: 2305-2309 -- the fade to black before the hand-over
    assert_eq!(IntroDraw::at(TIME_INTRO_FADE_OUT).fade_alpha, 0);
    assert_eq!(IntroDraw::at(TIME_INTRO_FADE_OUT_END).fade_alpha, 255);
    assert_eq!(IntroDraw::at(TIME_INTRO_END_LAST).fade_alpha, 0);

    // ref: 2234 -- `Move(-AnimateCurve(5890, 11890, t, -100, 100))` runs every
    // tick, so before the window the clamped curve already holds the board at
    // +100 (the C++ no longer sits at 0/220 once the film starts either)
    assert_eq!(intro_board_x(0), 100);
    assert_eq!(intro_board_x(10), 100);
    assert_eq!(intro_board_x(TIME_INTRO_PAN_RIGHT_START), 100);
    let mid = intro_board_x((TIME_INTRO_PAN_RIGHT_START + TIME_INTRO_PAN_RIGHT_END) / 2);
    assert!(mid.abs() <= 2, "midway the board is back at 0, got {mid}");
    assert!(
        intro_board_x(TIME_INTRO_PAN_RIGHT_END) < -90,
        "the pan ends far to the left"
    );
    assert_eq!(
        intro_board_x(TIME_INTRO_PAN_RIGHT_END + 10),
        -100,
        "and holds past the end of the pan"
    );
}
