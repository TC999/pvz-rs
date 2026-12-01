//! Cutscene timing: the duration table, the chooser windows and Dave's
//! pre-level dialog ladder.
//!
//! Each test pins a line range of Cutscene.cpp against a headless Board.

use pvz_core::board::Board;
use pvz_core::cutscene::{
    advance_crazy_dave_dialog, compute_durations, house_name, intro_music, is_non_scrolling_cutscene,
    packet_upgrade_cost, Cutscene, CutsceneDave, CutsceneEvent, HouseName, IntroFacts, IntroMusic,
    TIME_SEED_CHOOSER_SLIDE_OFF_END, TIME_SEED_CHOOSER_SLIDE_OFF_START, TIME_SEED_CHOOSER_SLIDE_ON_END,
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
    fn crazy_dave_message_index(&self) -> i32 { self.message }
    fn set_crazy_dave_message_index(&mut self, index: i32) { self.message = index; }
    fn advance_crazy_dave_text(&mut self) -> bool { self.advance_next }
    fn crazy_dave_leave(&mut self) { self.left = true; }
    fn crazy_dave_talk(&mut self, index: i32) { self.talks.push(index); }
    fn coins(&self) -> i32 { self.coins }
    fn add_coins(&mut self, amount: i32) { self.coins += amount; }
    fn packet_upgrades(&self) -> u32 { self.upgrades }
    fn set_packet_upgrades(&mut self, value: u32) { self.upgrades = value; }
    fn didnt_purchase_packet_upgrade(&self) -> i32 { self.didnt_purchase }
    fn set_didnt_purchase_packet_upgrade(&mut self, value: i32) { self.didnt_purchase = value; }
    fn tree_food_owned(&self) -> bool { self.tree_food }
    fn set_tree_food_owned(&mut self) { self.tree_food = true; }
    fn seed_bank_update_width(&mut self) { self.bank_width_updates += 1; }
    fn write_user_config(&mut self) { self.writes += 1; }
    fn purchase_slot_prompt(&mut self, _slots: i32, _cost: i32) -> bool { self.slot_prompt_answer }
    fn shovel_add_wallnuts(&mut self) { self.wallnuts_added += 1; }
    fn set_show_bowling_line(&mut self, value: bool) { self.bowling_line = value; }
    fn enable_grave_stones(&mut self) { self.graves_enabled = true; }
    fn start_shovel_tutorial(&mut self) { self.shovel_tutorial = true; }
    fn music_choose_seeds(&mut self) { self.music.push("CHOOSE_SEEDS".into()); }
    fn music_zen_garden(&mut self) { self.music.push("ZEN".into()); }
    fn music_fade_out(&mut self) { self.music.push("FADE".into()); }
    fn play_bungee_scream(&mut self) {}
    fn is_final_boss_adventure(&self) -> bool { self.final_boss }
    fn is_tree_of_wisdom(&self) -> bool { self.tree_mode }
    fn choose_seeds_on_current_level(&self) -> bool { self.choose_seeds }
    fn non_scrolling(&self) -> bool { self.non_scrolling }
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
    let b11 = board_at(GameMode::GamemodeAdventure, BackgroundType::Background1Day, 11);
    let f11 = facts(&b11, 11);
    assert_eq!(compute_durations(&f11).crazy_dave_dialog_start, 201);
    // level 12: 1401
    let b12 = board_at(GameMode::GamemodeAdventure, BackgroundType::Background1Day, 12);
    assert_eq!(compute_durations(&facts(&b12, 12)).crazy_dave_dialog_start, 1401);
    // level 21 first-time: 501
    let b21 = board_at(GameMode::GamemodeAdventure, BackgroundType::Background1Day, 21);
    assert_eq!(compute_durations(&facts(&b21, 21)).crazy_dave_dialog_start, 501);
    // level 31 first-time: 801
    let b31 = board_at(GameMode::GamemodeAdventure, BackgroundType::Background1Day, 31);
    let d31 = compute_durations(&facts(&b31, 31));
    assert_eq!(d31.crazy_dave_dialog_start, 801);
    // level 41 first-time: 1201
    let b41 = board_at(GameMode::GamemodeAdventure, BackgroundType::Background1Day, 41);
    assert_eq!(compute_durations(&facts(&b41, 41)).crazy_dave_dialog_start, 1201);
    // Dave's screen time: 4000-1500 = 2500
    assert_eq!(d31.crazy_dave_time, 2500);

    // the packet-upgrade pitch needs coins and the ready flag
    // level 26 (past the 13..=24 gate): no pitch even with the flag
    let b26 = board_at(GameMode::GamemodeAdventure, BackgroundType::Background1Day, 26);
    let mut f26 = facts(&b26, 26);
    f26.packet_upgrade_ready = true;
    assert_eq!(compute_durations(&f26).crazy_dave_dialog_start, -1, "past the gate");
    let b13 = board_at(GameMode::GamemodeAdventure, BackgroundType::Background1Day, 13);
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
    let b = board(GameMode::GamemodeChallengeZenGarden, BackgroundType::BackgroundGreenhouse);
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

    let b2 = board_at(GameMode::GamemodeAdventure, BackgroundType::Background6Boss, 50);
    let f2 = facts(&b2, 50);
    let d2 = compute_durations(&f2);
    assert_eq!(d2.boss_time, 4000);
    assert_eq!(d2.crazy_dave_dialog_start, 2300, "the boss intro pitch");
    assert_eq!(d2.crazy_dave_time, 2500 + 4000, "the boss stretch");
}

#[test]
fn tree_of_wisdom_asks_for_food_when_unowned() {
    // ref: 839-846
    let b = board(GameMode::GamemodeTreeOfWisdom, BackgroundType::BackgroundGreenhouse);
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
    let b = board(GameMode::GamemodeAdventure, BackgroundType::Background1Day);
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
    assert!(mid.chooser_y > 0 && mid.chooser_y < 516, "mid-slide y = {}", mid.chooser_y);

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
    let b = board(GameMode::GamemodeAdventure, BackgroundType::Background1Day);
    let d = compute_durations(&facts(&b, 26));
    let mut scene = Cutscene::new(d);
    scene.start_seed_chooser();
    assert!(scene.seed_choosing);
    scene.end_seed_chooser();
    assert!(!scene.seed_choosing);
    assert_eq!(scene.cutscene_time, TIME_SEED_CHOOSER_SLIDE_ON_END + 10);
    // ref: 2317 -- IsAfterSeedChooser is only true past the SlideOffStart
    assert!(!scene.is_after_seed_chooser(), "4260 is still before the slide-off (4500)");
    scene.cutscene_time = TIME_SEED_CHOOSER_SLIDE_OFF_START + 10;
    assert!(scene.is_after_seed_chooser());
}

#[test]
fn update_opens_the_chooser_at_the_slide_on_end_and_stops_for_it() {
    // ref: Update 1408-1434
    let b = board(GameMode::GamemodeAdventure, BackgroundType::Background1Day);
    let d = compute_durations(&facts(&b, 26));
    let mut scene = Cutscene::new(d);
    scene.preloaded = true;
    scene.placed_zombies = true;
    scene.placed_lawn_items = true;
    scene.board_update_counter = 2;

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
    let b = board(GameMode::GamemodeAdventure, BackgroundType::Background1Day);
    let d = compute_durations(&facts(&b, 26));
    let mut scene = Cutscene::new(d);
    scene.preloaded = true;
    scene.placed_zombies = true;
    scene.board_update_counter = 2;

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
    assert!(dave.music.contains(&"CHOOSE_SEEDS".to_string()), "chooser levels resume the seeds tune");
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
    let b = board(GameMode::GamemodeTreeOfWisdom, BackgroundType::BackgroundGreenhouse);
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
    let b = board(GameMode::GamemodeChallengeZenGarden, BackgroundType::BackgroundGreenhouse);
    assert!(is_non_scrolling_cutscene(&b));
    let b2 = board(GameMode::GamemodeAdventure, BackgroundType::Background1Day);
    assert!(!is_non_scrolling_cutscene(&b2));
    let b3 = board(GameMode::GamemodeChallengeWallnutBowling, BackgroundType::Background5Roof);
    assert!(is_non_scrolling_cutscene(&b3));
}


#[test]
fn chooser_opens_with_dave_offset() {
    // level 13 first-time with the slot pitch: dave 1501 -> dave_time 2500 ->
    // the chooser opens at 4250 + 2500 = 6750. (Level 25 is Little Trouble,
    // which has no chooser at all -- Board.cpp:1613's conveyor list.)
    let mut b = pvz_core::board::Board::new(BackgroundType::Background1Day, GameMode::GamemodeAdventure);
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
    scene.board_update_counter = 10;
    let mut events = Vec::new();
    for _ in 0..2000 {
        scene.update(&b, false, false, false, &mut events);
        if scene.seed_choosing {
            return;
        }
    }
    panic!("chooser never opened; time={}", scene.cutscene_time);
}
