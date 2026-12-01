//! The level-intro cutscene: timing skeleton, the seed-chooser window and
//! Crazy Dave's pre-level dialog.
//!
//! Clean-room translation of the logic half of src/Lawn/Cutscene.{h,cpp}
//! (2326 lines) in three clusters (AGENTS.md 6):
//!
//! 1. timing -- StartLevelIntro's per-mode duration table
//!    (CutsceneDurations) and CalcPosition,
//! 2. chooser window -- AnimateBoard's slide-on/slide-off windows,
//!    StartSeedChooser/EndSeedChooser and IsAfterSeedChooser,
//! 3. Dave dialog -- the mCrazyDaveDialogStart selection ladder (756-846)
//!    and AdvanceCrazyDaveDialog's side effects.
//!
//! The board pan/lawn-item/zombie-placement halves belong to the board
//! assembly (M3); the reanimation and music calls surface as events.
//!
//! Every method cites its C++ line range.

use crate::board::Board;
use crate::curve::animate_curve;
use crate::enums::{BackgroundType, GameMode};

// =====================================================================
// Timing constants (Cutscene.cpp:49-87)
// =====================================================================

pub const TIME_PAN_RIGHT_START: i32 = 1500;
pub const TIME_PAN_RIGHT_END: i32 = 3500;
pub const TIME_EARLY_DAVE_ENTER_START: i32 = 2000;
pub const TIME_EARLY_DAVE_ENTER_END: i32 = 2750;
pub const TIME_EARLY_DAVE_LEAVE_END: i32 = 4000;
/// ref: TimeSeedChoserSlideOnStart/End (59-60)
pub const TIME_SEED_CHOOSER_SLIDE_ON_START: i32 = 4000;
pub const TIME_SEED_CHOOSER_SLIDE_ON_END: i32 = 4250;
/// ref: TimeSeedChoserSlideOffStart/End (61-62)
pub const TIME_SEED_CHOOSER_SLIDE_OFF_START: i32 = 4500;
pub const TIME_SEED_CHOOSER_SLIDE_OFF_END: i32 = 4750;
pub const TIME_SEED_BANK_ON_START: i32 = 4000;
pub const TIME_SEED_BANK_ON_END: i32 = 4250;
pub const TIME_PAN_LEFT_START: i32 = 4500;
pub const TIME_PAN_LEFT_END: i32 = 6000;
pub const TIME_SEED_BANK_RIGHT_START: i32 = 4750;
pub const TIME_SEED_BANK_RIGHT_END: i32 = 6000;
pub const TIME_ROLL_SOD_START: i32 = 6000;
pub const TIME_ROLL_SOD_END: i32 = 8000;
pub const TIME_GRAVE_STONE_START: i32 = 6000;
pub const TIME_GRAVE_STONE_END: i32 = 7000;
pub const TIME_READY_SET_PLANT_START: i32 = 6000;
pub const TIME_READY_SET_PLANT_END: i32 = 7830;
pub const TIME_FOG_ROLL_IN: i32 = 5950;
/// ref: TimeIntroEnd (80)
pub const TIME_INTRO_END: i32 = 6000;

/// The board offset the pan right runs to. // ref: BOARD_OFFSET (GameConstants.h)
pub const BOARD_OFFSET: i32 = 220;

// =====================================================================
// Durations -- StartLevelIntro's initialization (682-952)
// =====================================================================

/// The per-phase durations StartLevelIntro computes; Update and AnimateBoard
/// read them every tick. The C++ keeps these as members; a struct keeps the
/// init math pure and testable.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CutsceneDurations {
    /// ref: mSodTime (698-707)
    pub sod_time: i32,
    /// ref: mGraveStoneTime (709-721)
    pub grave_stone_time: i32,
    /// ref: mReadySetPlantTime (723-742)
    pub ready_set_plant_time: i32,
    /// ref: mLawnMowerTime (744-748)
    pub lawn_mower_time: i32,
    /// ref: mCrazyDaveTime (847-854)
    pub crazy_dave_time: i32,
    /// ref: mFogTime (856-863)
    pub fog_time: i32,
    /// ref: mBossTime (865-872)
    pub boss_time: i32,
    /// ref: mCrazyDaveDialogStart (756-846) -- -1 when no dialog
    pub crazy_dave_dialog_start: i32,
    /// ref: 701/706 -- mBoard->mSodPosition
    pub sod_position: i32,
    /// ref: 874-877 -- mBoard->Move(220, 0) when scrolled left at start
    pub scrolled_left_at_start: bool,
    /// ref: 878-882 -- IsNonScrollingCutscene() and mCrazyDaveTime == 0
    pub cancel_intro: bool,
    /// ref: 828 -- the upsell mode hides the board
    pub upsell_hide_board: bool,
}

/// The level facts StartLevelIntro consults.
///
/// The C++ reads mApp/mBoard everywhere; this struct names each read so the
/// duration math is a pure function.
#[derive(Clone, Copy)]
pub struct IntroFacts<'a> {
    pub board: &'a Board,
    pub finished_adventure: bool,
    pub level: i32,
    /// ref: mBoard->mChallenge->mSurvivalStage (646, 717, 745)
    pub survival_stage: i32,
    /// ref: mBoard->mPrevBoardResult == LOST or RESTART (750-754)
    pub is_restart: bool,
    /// ref: mApp->CanGetPacketUpgrade() (764)
    pub packet_upgrade_ready: bool,
    /// ref: mApp->CanGetSecondPacketUpgrade() (768)
    pub second_packet_upgrade_ready: bool,
    /// ref: mPlayerInfo->mPurchases[STORE_ITEM_TREE_FOOD] < OFFSET (841)
    pub tree_food_owned: bool,
}

/// ref: IsNonScrollingCutscene (628-642)
pub fn is_non_scrolling_cutscene(board: &Board) -> bool {
    matches!(
        board.game_mode,
        GameMode::GamemodeChallengeIce
            | GameMode::GamemodeUpsell
            | GameMode::GamemodeChallengeZenGarden
            | GameMode::GamemodeTreeOfWisdom
            | GameMode::GamemodeChallengeZombiquarium
    ) || board.is_scary_potter_level()
        || board.is_izombie_level()
        || board.is_whack_a_zombie_level()
        || board.is_shovel_level()
        || board.is_squirrel_level()
        || board.is_wallnut_bowling_level()
}

/// ref: IsScrolledLeftAtStart (644-650)
pub fn is_scrolled_left_at_start(board: &Board, survival_stage: i32) -> bool {
    if board.is_survival_mode() && survival_stage > 0 {
        return false; // later survival rounds start at screen center
    }
    !is_non_scrolling_cutscene(board)
}

/// ref: the packet-upgrade price ladder (StoreScreen.cpp:907-911)
pub fn packet_upgrade_cost(purchases: u32) -> i32 {
    match purchases {
        0 => 75,
        1 => 500,
        2 => 2000,
        _ => 8000,
    }
}

/// ref: CanGetPacketUpgrade(int) (672-680)
pub fn can_get_packet_upgrade_at(purchases: u32, coins: i32, didnt_purchase: i32, upgrade_index: i32) -> bool {
    purchases as i32 == upgrade_index && coins >= packet_upgrade_cost(purchases) && didnt_purchase < 2
}

/// ref: StartLevelIntro (682-952) -- the duration table.
pub fn compute_durations(facts: &IntroFacts) -> CutsceneDurations {
    let board = facts.board;
    let level = facts.level;
    let first_time = board.is_first_time_adventure_mode(facts.finished_adventure);
    let survival_repick = board.is_survival_mode() && facts.survival_stage > 0;

    // ref: 697-707 -- sod rolls only on the first-playthrough tutorial levels
    let (sod_time, sod_position) = if first_time && (level == 1 || level == 2 || level == 4) {
        (TIME_ROLL_SOD_END - TIME_ROLL_SOD_START, 0)
    } else {
        (0, 1000)
    };

    // ref: 709-721 -- gravestones roll in on adventure levels that show them
    let grave_stone_time = if board.stage_has_grave_stones() {
        if board.is_adventure_mode() && board.is_whack_a_zombie_level() {
            0
        } else if !survival_repick {
            TIME_GRAVE_STONE_END - TIME_GRAVE_STONE_START
        } else {
            0
        }
    } else {
        0
    };

    // ref: 723-742 -- the ReadySetPlant banner duration
    let ready_set_plant_time = if first_time && level <= 2 {
        0
    } else if board.is_shovel_level()
        || board.is_squirrel_level()
        || board.is_wallnut_bowling_level()
        || board.game_mode == GameMode::GamemodeChallengeZombiquarium
        || board.game_mode == GameMode::GamemodeChallengeLastStand
        || board.game_mode == GameMode::GamemodeTreeOfWisdom
        || board.is_izombie_level()
        || board.is_whack_a_zombie_level()
        || board.is_scary_potter_level()
    {
        0
    } else {
        TIME_READY_SET_PLANT_END - TIME_READY_SET_PLANT_START
    };

    // ref: 744-748
    let lawn_mower_time = if survival_repick { 0 } else { 550 };

    // ref: 756-846 -- the Crazy Dave dialog selection ladder
    let mut crazy_dave_dialog_start: i32 = -1;
    let mut upsell_hide_board = false;
    if first_time && level == 11 {
        crazy_dave_dialog_start = 201;
    } else if first_time && level == 12 {
        crazy_dave_dialog_start = 1401;
    } else if first_time && (13..=24).contains(&level) && level != 15 && level != 20 && level != 21 && facts.packet_upgrade_ready {
        crazy_dave_dialog_start = 1501;
    } else if first_time && (16..=24).contains(&level) && level != 20 && level != 21 && facts.second_packet_upgrade_ready {
        crazy_dave_dialog_start = 1551;
    } else if board.is_wallnut_bowling_level() && board.is_adventure_mode() {
        crazy_dave_dialog_start = if first_time { 2400 } else { 2411 };
    } else if first_time && level == 21 {
        crazy_dave_dialog_start = 501;
    } else if board.is_whack_a_zombie_level() && board.is_adventure_mode() {
        crazy_dave_dialog_start = 401;
    } else if board.is_little_trouble_level() && board.is_adventure_mode() {
        crazy_dave_dialog_start = 701;
    } else if first_time && level == 31 {
        crazy_dave_dialog_start = 801;
    } else if board.is_scary_potter_level() && board.is_adventure_mode() {
        crazy_dave_dialog_start = 2500;
    } else if board.is_stormy_night_level() && board.is_adventure_mode() {
        crazy_dave_dialog_start = 1101;
    } else if first_time && level == 41 {
        crazy_dave_dialog_start = 1201;
    } else if board.is_bungee_blitz_level() && board.is_adventure_mode() {
        crazy_dave_dialog_start = if first_time { 1301 } else { 1304 };
    } else if !first_time && level == 1 {
        crazy_dave_dialog_start = 1601;
    } else if board.game_mode == GameMode::GamemodePuzzleIZombie1 {
        crazy_dave_dialog_start = 2200;
    } else if board.game_mode == GameMode::GamemodeUpsell {
        crazy_dave_dialog_start = 3300;
        upsell_hide_board = true;
    } else if board.game_mode == GameMode::GamemodeScaryPotter1 {
        crazy_dave_dialog_start = 3000;
    } else if board.is_final_boss_level() && board.is_adventure_mode() && !facts.is_restart {
        crazy_dave_dialog_start = 2300;
    } else if board.game_mode == GameMode::GamemodeTreeOfWisdom && !facts.tree_food_owned {
        crazy_dave_dialog_start = 3200;
    }

    // ref: 847-854 -- Dave's screen time stretches while he talks
    let crazy_dave_time = if crazy_dave_dialog_start != -1 {
        let mut t = TIME_EARLY_DAVE_LEAVE_END - TIME_PAN_RIGHT_START;
        if board.is_final_boss_level() && board.is_adventure_mode() {
            t += 4000;
        }
        t
    } else {
        0
    };

    // ref: 856-863 -- fog rolls in after the mower slide
    let fog_time = if board.stage_has_fog() {
        TIME_FOG_ROLL_IN - sod_time - lawn_mower_time - TIME_READY_SET_PLANT_START + 2000
    } else {
        0
    };

    // ref: 865-872
    let boss_time = if board.is_final_boss_level() { 4000 } else { 0 };

    CutsceneDurations {
        sod_time,
        grave_stone_time,
        ready_set_plant_time,
        lawn_mower_time,
        crazy_dave_time,
        fog_time,
        boss_time,
        crazy_dave_dialog_start,
        sod_position,
        scrolled_left_at_start: is_scrolled_left_at_start(board, facts.survival_stage),
        cancel_intro: is_non_scrolling_cutscene(board) && crazy_dave_time == 0,
        upsell_hide_board,
    }
}

// =====================================================================
// The running cutscene state machine
// =====================================================================

/// The live cutscene: mCutsceneTime plus the flags Update touches.
#[derive(Debug, Clone)]
pub struct Cutscene {
    /// ref: mCutsceneTime
    pub cutscene_time: i32,
    /// ref: the duration table (kept alongside so Update reads match C++)
    pub durations: CutsceneDurations,
    /// ref: mSeedChoosing
    pub seed_choosing: bool,
    /// ref: mPreloaded / mPlacedZombies / mPlacedLawnItems
    pub preloaded: bool,
    pub placed_zombies: bool,
    pub placed_lawn_items: bool,
    /// ref: mPreUpdatingBoard (1374)
    pub pre_updating_board: bool,
    /// ref: mCrazyDaveMessageIndex mirror -- the shell keeps the real one
    pub crazy_dave_message_index: i32,
    /// ref: mBoard->mPaused
    pub paused: bool,
    /// ref: mBoard->mBoardUpdateCounter (1392)
    pub board_update_counter: i32,
}

impl Cutscene {
    /// ref: StartLevelIntro (684) + the init flags (692-694)
    pub fn new(durations: CutsceneDurations) -> Self {
        Self {
            cutscene_time: 0,
            durations,
            seed_choosing: false,
            preloaded: false,
            placed_zombies: false,
            placed_lawn_items: false,
            pre_updating_board: false,
            crazy_dave_message_index: -1,
            paused: false,
            board_update_counter: 0,
        }
    }

    /// ref: CalcPosition (1091-1095) -- the board pan helper
    pub fn calc_position(&self, time_start: i32, time_end: i32, pos_start: i32, pos_end: i32) -> i32 {
        animate_curve(time_start, time_end, self.cutscene_time, pos_start, pos_end, crate::enums::PvzpCurves::CurveEaseInOut)
    }

    /// ref: IsShowingCrazyDave (1367-1371)
    pub fn is_showing_crazy_dave(&self) -> bool {
        self.durations.crazy_dave_time > 0
            && self.cutscene_time < TIME_PAN_RIGHT_END + self.durations.crazy_dave_time
    }

    /// ref: IsBeforePreloading (954-957)
    pub fn is_before_preloading(&self) -> bool {
        !self.preloaded
    }

    /// ref: IsInShovelTutorial (1344-1350) -- the shell reports the board
    /// tutorial state; this mirrors the three shovel ids.
    pub fn is_in_shovel_tutorial(tutorial_state: u32) -> bool {
        const TUTORIAL_SHOVEL_PICKUP: u32 = 4;
        const TUTORIAL_SHOVEL_DIG: u32 = 5;
        const TUTORIAL_SHOVEL_KEEP_DIGGING: u32 = 6;
        matches!(tutorial_state, TUTORIAL_SHOVEL_PICKUP | TUTORIAL_SHOVEL_DIG | TUTORIAL_SHOVEL_KEEP_DIGGING)
    }

    /// ref: StartSeedChooser (1352-1357)
    pub fn start_seed_chooser(&mut self) {
        // ref: 1354-1356 -- mouse visible + focus; the shell applies those
        self.seed_choosing = true;
    }

    /// ref: EndSeedChooser (1359-1365) -- jump the clock to the slide-off end.
    pub fn end_seed_chooser(&mut self) {
        self.seed_choosing = false;
        self.cutscene_time = self.durations.crazy_dave_time + TIME_SEED_CHOOSER_SLIDE_ON_END + 10;
    }

    /// ref: IsAfterSeedChooser (2317-2319)
    pub fn is_after_seed_chooser(&self) -> bool {
        self.cutscene_time > TIME_SEED_CHOOSER_SLIDE_OFF_START + self.durations.crazy_dave_time
    }

    /// ref: the seed-chooser slide windows (1142-1163)
    ///
    /// Returns the chooser widget's Y offset (C++ aSeedChoser->Move) and the
    /// menu button's Y, plus whether the menu shows.
    pub fn chooser_slide(&self, choose_seeds_on_level: bool) -> Option<ChooserSlide> {
        if !choose_seeds_on_level {
            return None;
        }
        let on_start = TIME_SEED_CHOOSER_SLIDE_ON_START + self.durations.crazy_dave_time;
        let on_end = TIME_SEED_CHOOSER_SLIDE_ON_END + self.durations.crazy_dave_time;
        let off_start = TIME_SEED_CHOOSER_SLIDE_OFF_START + self.durations.crazy_dave_time;
        let off_end = TIME_SEED_CHOOSER_SLIDE_OFF_END + self.durations.crazy_dave_time;

        // ref: 1149-1154 -- slide on: SEED_CHOOSER_OFFSET_Y -> 0
        if self.cutscene_time > on_start && self.cutscene_time <= on_end {
            let y = self.calc_position(on_start, on_end, crate::constants::SEED_CHOOSER_OFFSET_Y, 0);
            return Some(ChooserSlide {
                chooser_y: y,
                menu_button_y: self.calc_position(on_start, on_end, -50, -10),
                menu_visible: true,
                menu_disabled: false,
                sliding_off: false,
            });
        }
        // ref: 1158-1162 -- slide off: 0 -> SEED_CHOOSER_OFFSET_Y
        if self.cutscene_time > off_start && self.cutscene_time <= off_end {
            let y = self.calc_position(off_start, off_end, 0, crate::constants::SEED_CHOOSER_OFFSET_Y);
            return Some(ChooserSlide {
                chooser_y: y,
                menu_button_y: -10,
                menu_visible: true,
                menu_disabled: true,
                sliding_off: true,
            });
        }
        None
    }

    /// ref: Update (1372-1453) -- the clock advance and the phase transitions.
    ///
    /// `facts` re-derives ChooseSeedsOnCurrentLevel; `in_shovel_tutorial`
    /// is IsInShovelTutorial; `upsell` gates the upsell mode (which this
    /// port defers to the shell). The event list carries the shell actions.
    pub fn update(
        &mut self,
        board: &Board,
        finished_adventure: bool,
        in_shovel_tutorial: bool,
        upsell_dave_talking: bool,
        events: &mut Vec<CutsceneEvent>,
    ) {
        // ref: 1374-1375
        if self.pre_updating_board {
            return;
        }
        // ref: 1382-1383
        if self.paused {
            return;
        }
        // ref: 1392 -- defer one board tick deterministically
        if self.board_update_counter <= 1 {
            return;
        }
        // ref: 1395-1406 -- the preload/placement gates fire once
        if !self.preloaded {
            self.preloaded = true;
            events.push(CutsceneEvent::PreloadResources);
        }
        if !self.placed_zombies {
            self.placed_zombies = true;
            events.push(CutsceneEvent::PlaceStreetZombies);
        }
        if is_non_scrolling_cutscene(board) || !board.choose_seeds_on_current_level(finished_adventure) {
            if !self.placed_lawn_items {
                self.placed_lawn_items = true;
                events.push(CutsceneEvent::PlaceLawnItems);
            }
        }

        // ref: 1408-1413 -- the clock stops while the player is busy
        let time_stop = self.seed_choosing
            || self.crazy_dave_message_index != -1
            || in_shovel_tutorial
            || upsell_dave_talking;

        if !time_stop {
            self.cutscene_time += 10;
            // ref: 1431-1434 -- the chooser opens exactly at the slide-on end
            if self.cutscene_time == TIME_SEED_CHOOSER_SLIDE_ON_END + self.durations.crazy_dave_time
                && board.choose_seeds_on_current_level(finished_adventure)
            {
                self.start_seed_chooser();
                events.push(CutsceneEvent::SeedChooserOpened);
            }
        }

        // ref: 1437-1450 -- the intro is over
        let time_start = TIME_INTRO_END
            + self.durations.lawn_mower_time
            + self.durations.sod_time
            + self.durations.grave_stone_time
            + self.durations.crazy_dave_time
            + self.durations.fog_time
            + self.durations.boss_time
            + self.durations.ready_set_plant_time;
        if self.cutscene_time >= time_start {
            events.push(CutsceneEvent::StartPlaying);
        }
    }

    /// ref: 874-877 -- the initial board pan when scrolled left at start
    pub fn initial_board_offset(&self) -> i32 {
        if self.durations.scrolled_left_at_start { BOARD_OFFSET } else { 0 }
    }
}

/// The chooser's per-tick placement (AnimateBoard 1149-1162).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChooserSlide {
    /// the chooser widget's Y (C++ Move(0, y))
    pub chooser_y: i32,
    /// the menu button's Y (C++ mMenuButton->mY)
    pub menu_button_y: i32,
    /// ref: 1153/1161
    pub menu_visible: bool,
    pub menu_disabled: bool,
    /// true in the slide-off window
    pub sliding_off: bool,
}

/// What Update wants the shell to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CutsceneEvent {
    PreloadResources,
    PlaceStreetZombies,
    PlaceLawnItems,
    SeedChooserOpened,
    StartPlaying,
    /// ref: 1565-1571 -- the final boss grab + fade
    FinalBossGrab,
    /// ref: 1581 -- CHOOSE_YOUR_SEEDS music resumes
    MusicChooseSeeds,
    /// ref: 1575 -- the tree music resumes
    MusicZenGarden,
    /// ref: 1585 -- non-scrolling music fades
    MusicFadeOut,
    /// ref: 1546 -- the shovel tutorial starts
    ShovelTutorialStart,
}

// =====================================================================
// Crazy Dave's pre-level dialog
// =====================================================================

/// What AdvanceCrazyDaveDialog needs from the shell.
pub trait CutsceneDave {
    /// ref: mApp->mCrazyDaveMessageIndex
    fn crazy_dave_message_index(&self) -> i32;
    fn set_crazy_dave_message_index(&mut self, index: i32);
    /// ref: mApp->AdvanceCrazyDaveText() (1559) -- CRAZY_DAVE_{index+1} exists
    fn advance_crazy_dave_text(&mut self) -> bool;
    /// ref: mApp->CrazyDaveLeave()
    fn crazy_dave_leave(&mut self);
    /// ref: mApp->CrazyDaveTalkIndex(index) (1624 etc.)
    fn crazy_dave_talk(&mut self, index: i32);
    /// ref: mPlayerInfo reads/writes
    fn coins(&self) -> i32;
    fn add_coins(&mut self, amount: i32);
    fn packet_upgrades(&self) -> u32;
    fn set_packet_upgrades(&mut self, value: u32);
    fn didnt_purchase_packet_upgrade(&self) -> i32;
    fn set_didnt_purchase_packet_upgrade(&mut self, value: i32);
    fn tree_food_owned(&self) -> bool;
    fn set_tree_food_owned(&mut self);
    /// ref: mBoard->mSeedBank->UpdateWidth() (1620)
    fn seed_bank_update_width(&mut self);
    /// ref: mApp->WriteCurrentUserConfig() (1619)
    fn write_user_config(&mut self);
    /// ref: the dialog answer (1614) -- true = Yes
    fn purchase_slot_prompt(&mut self, slots: i32, cost: i32) -> bool;
    /// ref: mBoard->mChallenge->ShovelAddWallnuts (1595) / mShowBowlingLine (1600)
    fn shovel_add_wallnuts(&mut self);
    fn set_show_bowling_line(&mut self, value: bool);
    /// ref: mBoard->mEnableGraveStones + particles (1647-1648)
    fn enable_grave_stones(&mut self);
    /// ref: mBoard->SetTutorialState(TUTORIAL_SHOVEL_PICKUP) (1546)
    fn start_shovel_tutorial(&mut self);
    /// ref: the music side effects
    fn music_choose_seeds(&mut self);
    fn music_zen_garden(&mut self);
    fn music_fade_out(&mut self);
    fn play_bungee_scream(&mut self);
    /// ref: 1562 -- IsFinalBossLevel && IsAdventureMode
    fn is_final_boss_adventure(&self) -> bool;
    /// ref: 1573 -- GAMEMODE_TREE_OF_WISDOM
    fn is_tree_of_wisdom(&self) -> bool;
    /// ref: 1579 -- ChooseSeedsOnCurrentLevel
    fn choose_seeds_on_current_level(&self) -> bool;
    /// ref: 1583 -- IsNonScrollingCutscene
    fn non_scrolling(&self) -> bool;
}

/// ref: AdvanceCrazyDaveDialog (1538-1650) -- one advance of Dave's pitch.
pub fn advance_crazy_dave_dialog(
    scene: &mut dyn CutsceneDave,
    just_skipping: bool,
    events: &mut Vec<CutsceneEvent>,
) {
    // ref: 1540-1541 -- the upsell and idle guards
    if scene.crazy_dave_message_index() == -1 {
        return;
    }
    // ref: 1543-1549 -- "pick up the shovel" starts the tutorial
    if scene.crazy_dave_message_index() == 2406 && !just_skipping {
        scene.start_shovel_tutorial();
        scene.crazy_dave_leave();
        events.push(CutsceneEvent::ShovelTutorialStart);
        return;
    }
    // ref: 1550-1556 -- the tree gift
    if scene.crazy_dave_message_index() == 3200 {
        scene.set_tree_food_owned();
    }
    // ref: 1558-1589 -- advance or leave
    if !scene.advance_crazy_dave_text() {
        scene.crazy_dave_leave();
        if scene.is_final_boss_adventure() {
            events.push(CutsceneEvent::FinalBossGrab);
            scene.music_fade_out();
            if !just_skipping {
                scene.play_bungee_scream();
            }
        } else if scene.is_tree_of_wisdom() {
            scene.music_zen_garden();
            events.push(CutsceneEvent::MusicZenGarden);
        } else {
            if scene.choose_seeds_on_current_level() {
                scene.music_choose_seeds();
                events.push(CutsceneEvent::MusicChooseSeeds);
            } else if scene.non_scrolling() {
                scene.music_fade_out();
                events.push(CutsceneEvent::MusicFadeOut);
            }
        }
        return;
    }

    let message = scene.crazy_dave_message_index();
    // ref: 1593-1596
    if message == 107 || message == 2407 {
        scene.shovel_add_wallnuts();
    }
    // ref: 1598-1601
    if message == 405 || message == 2411 {
        scene.set_show_bowling_line(true);
    }
    // ref: 1644-1649 -- "Of course it wasn't me, it was you!"
    if message == 406 {
        scene.enable_grave_stones();
    }
    // ref: 1602-1643 -- the seed-slot upsell
    if (message == 1503 || message == 1553) && !just_skipping {
        let upgrades = scene.packet_upgrades();
        let cost = packet_upgrade_cost(upgrades);
        let slots = upgrades as i32 + 7;
        let accepted = scene.purchase_slot_prompt(slots, cost);
        if accepted {
            scene.add_coins(-cost);
            scene.set_packet_upgrades(upgrades + 1);
            scene.write_user_config();
            scene.seed_bank_update_width();
            scene.crazy_dave_talk(if message == 1503 { 1510 } else { 1560 });
        } else {
            let didnt = scene.didnt_purchase_packet_upgrade();
            scene.set_didnt_purchase_packet_upgrade(didnt + 1);
            scene.crazy_dave_talk(if message == 1503 { 1520 } else { 1570 });
        }
    }
}

// =====================================================================
// Music selection (StartLevelIntro 928-951)
// =====================================================================

/// ref: 928-951 -- the intro's music pick.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IntroMusic {
    ZenGarden,
    StopAll,
    PoolWateryGraves,
    CrazyDaveTheme,
    ChooseYourSeeds,
}

pub fn intro_music(board: &Board, crazy_dave_time: i32) -> IntroMusic {
    if board.game_mode == GameMode::GamemodeTreeOfWisdom {
        IntroMusic::ZenGarden
    } else if board.game_mode == GameMode::GamemodeUpsell {
        IntroMusic::StopAll
    } else if board.game_mode == GameMode::GamemodeIntro {
        IntroMusic::PoolWateryGraves
    } else if crazy_dave_time > 0 {
        IntroMusic::CrazyDaveTheme
    } else if board.is_final_boss_level() {
        IntroMusic::StopAll
    } else {
        IntroMusic::ChooseYourSeeds
    }
}

/// ref: 890-926 -- the house-name advice string selection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HouseName {
    PlayersHouse,
    PlayersBackyard,
    PlayersRoof,
    /// the challenge/mode name (survival, puzzle, intro)
    ChallengeName,
    /// the C++ leaves the message empty and skips the display
    None,
}

pub fn house_name(board: &Board, crazy_dave_time: i32) -> HouseName {
    if crazy_dave_time <= 0 && board.game_mode != GameMode::GamemodeIntro {
        if board.is_survival_mode() {
            HouseName::ChallengeName
        } else if board.is_adventure_mode() {
            match board.base.background {
                BackgroundType::Background1Day | BackgroundType::Background2Night => HouseName::PlayersHouse,
                BackgroundType::Background3Pool | BackgroundType::Background4Fog => HouseName::PlayersBackyard,
                BackgroundType::Background5Roof | BackgroundType::Background6Boss => HouseName::PlayersRoof,
                _ => HouseName::None,
            }
        } else {
            HouseName::ChallengeName
        }
    } else {
        HouseName::None
    }
}
