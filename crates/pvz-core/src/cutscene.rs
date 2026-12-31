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
use crate::challenge::{weighted_pick_index, NUM_ZOMBIE_TYPES};
use crate::constants::{BOARD_IMAGE_WIDTH_OFFSET, SEED_BANK_OFFSET_X, SEED_BANK_OFFSET_X_END};
use crate::curve::animate_curve;
use crate::enums::{BackgroundType, GameMode, ZombieType};
use crate::rng::MTRand;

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

// =====================================================================
// The opening cinematic (CutScene.cpp:88-95, 2232-2310)
// =====================================================================
//
// GAMEMODE_INTRO is not a level. `CutScene::Update` hands the whole of it to
// `UpdateIntro` (1422-1427), which runs a fixed film over the intro's own pool
// board and then starts the real adventure at `TimeIntro_End` (2259-2262).
// The three pieces below are that film: the timeline (where each cue fires),
// the vet, and the screen-space draw values.

/// ref: TimeIntro_PresentsFadeIn (88)
pub const TIME_INTRO_PRESENTS_FADE_IN: i32 = 1000;
/// ref: TimeIntro_LogoStart (89)
pub const TIME_INTRO_LOGO_START: i32 = 5500;
/// ref: TimeIntro_LogoEnd (90)
pub const TIME_INTRO_LOGO_END: i32 = 5900;
/// ref: TimeIntro_PanRightStart (91)
pub const TIME_INTRO_PAN_RIGHT_START: i32 = 5890;
/// ref: TimeIntro_PanRightEnd (92)
pub const TIME_INTRO_PAN_RIGHT_END: i32 = 11890;
/// ref: TimeIntro_FadeOut (93)
pub const TIME_INTRO_FADE_OUT: i32 = 10890;
/// ref: TimeIntro_FadeOutEnd (94)
pub const TIME_INTRO_FADE_OUT_END: i32 = 11890;
/// ref: TimeIntro_End (95)
pub const TIME_INTRO_END_LAST: i32 = 13890;

/// One cue of the intro film.
///
/// // ref: the `if (mCutsceneTime == ...)` chain of UpdateIntro (2236-2262).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IntroEvent {
    /// ref: 2236-2239 -- `LoadIntroBoard`: the lawn fills with plants and
    /// zombies over the first tick.
    LoadBoard,
    /// ref: 2253-2258 -- `PlaySample(SOUND_SIREN)` behind the mute flag
    PlaySiren,
    /// ref: 2240-2243 -- `mMusic->FadeOut(250)`
    FadeOutMusic,
    /// ref: 2244-2252 -- the screen flash particle and `SOUND_HUGE_WAVE`
    LogoEndFlash,
    /// ref: 2259-2262 -- `PreNewGame(GAMEMODE_ADVENTURE, false)`
    StartAdventure,
}

/// ref: `CutScene::UpdateIntro` (2232-2263) -- advance the film by one tick
/// and collect the cues that fire exactly now.
///
/// The events are found in C++ statement order, not by time, so a caller that
/// publishes them in list order reproduces the original's audio order.
pub fn update_intro(cutscene_time: &mut i32, events: &mut Vec<IntroEvent>) {
    // ref: 2234 -- the board slides: mX = -AnimateCurve(5890, 11890, t, -100, 100)
    // The port's own `Board::offset_x` is applied by the caller through
    // `intro_board_x`.
    *cutscene_time += 10;
    let t = *cutscene_time;

    // ref: 2236-2239
    if t == 10 {
        events.push(IntroEvent::LoadBoard);
    }
    // ref: 2240-2243
    if t == TIME_INTRO_FADE_OUT {
        events.push(IntroEvent::FadeOutMusic);
    }
    // ref: 2244-2252
    if t == TIME_INTRO_LOGO_END {
        events.push(IntroEvent::LogoEndFlash);
    }
    // ref: 2253-2258
    if t == TIME_INTRO_FADE_OUT - 200 {
        events.push(IntroEvent::PlaySiren);
    }
    // ref: 2259-2262
    if t == TIME_INTRO_END_LAST {
        events.push(IntroEvent::StartAdventure);
    }
}

/// ref: 2234 -- the board's own x while the intro pans.
///
/// The C++ runs `mBoard->Move(-PvzpAnimateCurve(5890, 11890, t, -100, 100))`
/// on *every* intro tick, not only inside the pan window. Outside the window
/// the curve clamps to its endpoints, so the board already sits at +100 from
/// the first film tick and stays at -100 after the pan: the old guard that
/// returned 0 before `TimeIntro_PanRightStart` left the board 100 px off and
/// made the first pan frame jump.
pub fn intro_board_x(cutscene_time: i32) -> i32 {
    let pan = animate_curve(
        TIME_INTRO_PAN_RIGHT_START,
        TIME_INTRO_PAN_RIGHT_END,
        cutscene_time,
        -100,
        100,
        crate::enums::PvzpCurves::CurveLinear,
    );
    -pan
}

/// What `DrawIntro` paints this tick.
///
/// // ref: `CutScene::DrawIntro` (2265-2310). The board half (the pool lawn
/// with the plants and zombies) is the board's own draw; this struct only
/// carries the full-screen pieces painted over it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct IntroDraw {
    /// ref: 2267-2271 -- the black screen before the pan starts and once it
    /// has faded out
    pub black_screen: bool,
    /// ref: 2274-2290 -- the `[INTRO_PRESENTS]` line's alpha
    pub presents_alpha: i32,
    /// ref: 2292-2303 -- the PVZ logo's scale (a 5x freeze-frame zooming to 1)
    pub logo_scale: [f32; 2],
    /// whether the logo is on screen at all (2278: `t > LogoStart && t <= PanRightEnd`)
    pub show_logo: bool,
    /// ref: 2305-2309 -- the fade-to-black alpha over everything
    pub fade_alpha: i32,
}

impl IntroDraw {
    /// ref: `CutScene::DrawIntro` (2265-2310)
    pub fn at(cutscene_time: i32) -> Self {
        let t = cutscene_time;
        // ref: 2267-2271
        let black_screen = t <= TIME_INTRO_PAN_RIGHT_START || t > TIME_INTRO_FADE_OUT_END;

        // ref: 2274-2290 -- the alpha is
        //   `t < aTimePanRightStart - 600 ? AnimateCurve(PresentsFadeIn,
        //   PresentsFadeIn + 300, t, 0, 255) : AnimateCurve(panStart - 600,
        //   panStart - 300, t, 255, 0)`
        // with `aTimePanRightStart = TimeIntro_PanRightStart - PresentsFadeIn`.
        // The fade therefore ends 300 ticks *before* the line disappears, not
        // at the same tick: the old window (panEnd - 300, panEnd) stretched
        // the fade to the very end and left the text half-lit for 300 ticks.
        let presents_start = TIME_INTRO_PRESENTS_FADE_IN;
        let presents_fade_out_end = TIME_INTRO_PAN_RIGHT_START - TIME_INTRO_PRESENTS_FADE_IN;
        let presents_alpha = if t > presents_start && t <= presents_fade_out_end {
            if t < presents_fade_out_end - 600 {
                animate_curve(
                    presents_start,
                    presents_start + 300,
                    t,
                    0,
                    255,
                    crate::enums::PvzpCurves::CurveLinear,
                )
            } else {
                animate_curve(
                    presents_fade_out_end - 600,
                    presents_fade_out_end - 300,
                    t,
                    255,
                    0,
                    crate::enums::PvzpCurves::CurveLinear,
                )
            }
        } else {
            0
        };

        // ref: 2292-2303 -- the logo zooms from 5x to 1x and holds to the pan
        // right end
        let show_logo = t > TIME_INTRO_LOGO_START && t <= TIME_INTRO_PAN_RIGHT_END;
        let scale = crate::curve::animate_curve_f32(
            TIME_INTRO_LOGO_START,
            TIME_INTRO_LOGO_END,
            t.min(TIME_INTRO_LOGO_END),
            5.0,
            1.0,
            crate::enums::PvzpCurves::CurveEaseOut,
        );

        // ref: 2305-2309
        let fade_alpha = if t > TIME_INTRO_FADE_OUT && t <= TIME_INTRO_FADE_OUT_END {
            animate_curve(
                TIME_INTRO_FADE_OUT,
                TIME_INTRO_FADE_OUT_END,
                t,
                0,
                255,
                crate::enums::PvzpCurves::CurveLinear,
            )
        } else {
            0
        };

        IntroDraw {
            black_screen,
            presents_alpha,
            logo_scale: [scale, scale],
            show_logo,
            fade_alpha,
        }
    }
}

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

/// ref: TimeLawnMowerDuration (CutScene.cpp:96) -- how long one mower takes to
/// roll onto the lawn.
pub const TIME_LAWN_MOWER_DURATION: i32 = 250;
/// ref: TimeLawnMowerStart[6] (CutScene.cpp:97) -- the per-row start times.
pub const TIME_LAWN_MOWER_START: [i32; 6] = [6300, 6250, 6200, 6150, 6100, 6050];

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
pub fn can_get_packet_upgrade_at(
    purchases: u32,
    coins: i32,
    didnt_purchase: i32,
    upgrade_index: i32,
) -> bool {
    purchases as i32 == upgrade_index
        && coins >= packet_upgrade_cost(purchases)
        && didnt_purchase < 2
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
    } else if first_time
        && (13..=24).contains(&level)
        && level != 15
        && level != 20
        && level != 21
        && facts.packet_upgrade_ready
    {
        crazy_dave_dialog_start = 1501;
    } else if first_time
        && (16..=24).contains(&level)
        && level != 20
        && level != 21
        && facts.second_packet_upgrade_ready
    {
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

/// What `Cutscene::dave_cue` asks the shell to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DaveCue {
    None,
    /// ref: 1106-1108 -- `mApp->CrazyDaveEnter()`
    Enter,
    /// ref: 1117-1122 -- `mApp->CrazyDaveTalkIndex(index)`
    Talk(i32),
    /// ref: 1124-1127 -- the clock jumped to the pan-left end
    SkipToPanLeftEnd,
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
    /// ref: LawnApp::mMuteSoundsForCutscene -- the app-level flag the cut
    /// scene raises in LoadIntroBoard (1793) and clears in its destructor
    /// (125). The port keeps it on the cut scene, so replacing or dropping
    /// the cut scene clears it like the destructor does; the shell consults
    /// it before playing the board's PlaySample / PlayFoley requests.
    pub mute_sounds_for_cutscene: bool,
    /// ref: mCrazyDaveMessageIndex mirror -- the shell keeps the real one
    pub crazy_dave_message_index: i32,
    /// ref: mCrazyDaveDialogStart -- the numbered line Dave is due to start.
    /// It is seeded from the duration table at StartLevelIntro (756-846) and
    /// re-armed when a tutorial completes (Board::SetTutorialState 5621).
    pub pending_dave_dialog_start: i32,
    /// ref: mBoard->mPaused
    pub paused: bool,
}

impl Cutscene {
    /// ref: StartLevelIntro (684) + the init flags (692-694)
    pub fn new(durations: CutsceneDurations) -> Self {
        let pending_dave_dialog_start = durations.crazy_dave_dialog_start;
        Self {
            cutscene_time: 0,
            durations,
            seed_choosing: false,
            preloaded: false,
            placed_zombies: false,
            placed_lawn_items: false,
            pre_updating_board: false,
            mute_sounds_for_cutscene: false,
            crazy_dave_message_index: -1,
            pending_dave_dialog_start,
            paused: false,
        }
    }

    /// ref: CalcPosition (1091-1095) -- the board pan helper
    pub fn calc_position(
        &self,
        time_start: i32,
        time_end: i32,
        pos_start: i32,
        pos_end: i32,
    ) -> i32 {
        animate_curve(
            time_start,
            time_end,
            self.cutscene_time,
            pos_start,
            pos_end,
            crate::enums::PvzpCurves::CurveEaseInOut,
        )
    }

    /// ref: IsShowingCrazyDave (1367-1371)
    pub fn is_showing_crazy_dave(&self) -> bool {
        self.durations.crazy_dave_time > 0
            && self.cutscene_time < TIME_PAN_RIGHT_END + self.durations.crazy_dave_time
    }

    /// The Dave cues `AnimateBoard` fires during the intro.
    /// // ref: CutScene.cpp:1103-1128
    ///
    /// The C++ does all three inline; the port returns them so the shell can
    /// apply the ones that live on the app (Dave enters, talks) and take the
    /// clock jump itself.
    pub fn dave_cue(&mut self, non_scrolling: bool) -> DaveCue {
        let dave_time = self.durations.crazy_dave_time;
        if dave_time <= 0 {
            return DaveCue::None;
        }
        // ref: 1106 -- Dave walks in while the board pans right
        if self.cutscene_time == TIME_EARLY_DAVE_ENTER_START {
            return DaveCue::Enter;
        }
        // ref: 1117-1122 -- the numbered pitch starts once he has landed
        if self.cutscene_time == TIME_EARLY_DAVE_ENTER_END && self.pending_dave_dialog_start != -1 {
            let index = self.pending_dave_dialog_start;
            self.pending_dave_dialog_start = -1;
            return DaveCue::Talk(index);
        }
        // ref: 1124-1127 -- a non-scrolling cut scene (the bowling level, the
        // whack-a-zombie levels, ...) has no pan left to watch, so the clock
        // jumps straight to where that pan would have ended
        if self.cutscene_time == TIME_EARLY_DAVE_LEAVE_END && non_scrolling {
            self.cutscene_time = TIME_PAN_LEFT_END + dave_time;
            return DaveCue::SkipToPanLeftEnd;
        }
        DaveCue::None
    }

    /// ref: IsBeforePreloading (954-957)
    pub fn is_before_preloading(&self) -> bool {
        !self.preloaded
    }

    /// ref: IsInShovelTutorial (1344-1350) -- the shell reports the board
    /// tutorial state; this mirrors the three shovel ids.
    pub fn is_in_shovel_tutorial(tutorial_state: crate::enums::TutorialState) -> bool {
        // ref: ConstEnums.h:1204-1207 -- TUTORIAL_SHOVEL_PICKUP = 15, then DIG
        // and KEEP_DIGGING. The port compared raw ids against 4/5/6, which are
        // the level-1 and level-2 tutorial completions, so the check never
        // matched anything.
        matches!(
            tutorial_state,
            crate::enums::TutorialState::TutorialShovelPickup
                | crate::enums::TutorialState::TutorialShovelDig
                | crate::enums::TutorialState::TutorialShovelKeepDigging
        )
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
            let y =
                self.calc_position(on_start, on_end, crate::constants::SEED_CHOOSER_OFFSET_Y, 0);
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
            let y = self.calc_position(
                off_start,
                off_end,
                0,
                crate::constants::SEED_CHOOSER_OFFSET_Y,
            );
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
        // ref: 1392 -- defer the first board tick deterministically. The C++
        // reads mBoard->mBoardUpdateCounter *after* this tick's increment and
        // skips while it is <= 1; the port ticks the cut scene before the
        // board's own update, so the value read here is one lower and the
        // equivalent gate is "== 0".
        if board.board_update_counter == 0 {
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
        if is_non_scrolling_cutscene(board)
            || !board.choose_seeds_on_current_level(finished_adventure)
        {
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
            // (the equality, not `>=`: once the time has passed the chooser
            // must not reopen after the player already confirmed it)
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

    /// ref: the lawn-mower roll-in of `AnimateBoard` (1249-1265).
    ///
    /// Each row's mower becomes visible and slides from -80 to -21 once the
    /// cut scene reaches its start time. The port must run this: a mower left
    /// parked at its initial -160 never overlaps a zombie, because the zombie
    /// reaches the house edge (BOARD_EDGE = -100) first and loses the level.
    /// Returns `(row, pos_x)` for every mower that has started rolling.
    pub fn lawn_mower_roll_in(&self) -> Vec<(i32, f32)> {
        let mut rows = Vec::new();
        for (row, start) in TIME_LAWN_MOWER_START.iter().enumerate() {
            let start = *start
                + self.durations.sod_time
                + self.durations.grave_stone_time
                + self.durations.crazy_dave_time;
            if self.cutscene_time > start {
                let pos_x = self.calc_position(start, start + TIME_LAWN_MOWER_DURATION, -80, -21);
                rows.push((row as i32, pos_x as f32));
            }
        }
        rows
    }

    /// ref: 874-877 -- the initial board pan when scrolled left at start
    pub fn initial_board_offset(&self) -> i32 {
        if self.durations.scrolled_left_at_start {
            BOARD_OFFSET
        } else {
            0
        }
    }

    /// ref: AnimateBoard (1096-1324) -- one tick of the intro's staging.
    ///
    /// This is what the port was missing entirely: entering Adventure built a
    /// board and a `Cutscene` but only ever drew the backdrop, so the player saw
    /// a still picture of the day lawn for the whole intro instead of the
    /// original's pan, seed-bank slide, sod roll, mower roll and Ready-Set-Plant
    /// banner.
    ///
    /// `choose_seeds` is `Board::ChooseSeedsOnCurrentLevel()`; `seed_bank_height`
    /// is `IMAGE_SEEDBANK->GetHeight()` (the bank starts one bank-height above
    /// the screen and slides down). `screen_width` is `mApp->mWidth`.
    ///
    /// Returns the staging values the shell applies to the board/seed bank.
    pub fn animate_board(
        &self,
        choose_seeds: bool,
        seed_bank_height: i32,
        screen_width: i32,
        is_challenge_without_seed_bank: bool,
        current_board_x: i32,
    ) -> BoardStaging {
        let dave = self.durations.crazy_dave_time;
        let pan_right_start = TIME_PAN_RIGHT_START + dave;
        let pan_right_end = TIME_PAN_RIGHT_END + dave;
        let pan_left_start = TIME_PAN_LEFT_START + dave;
        let pan_left_end = TIME_PAN_LEFT_END + dave;
        let t = self.cutscene_time;

        // ref: 1131-1140 -- the board pans right off the house.
        //
        // The C++ calls `mBoard->Move` *only* inside the two pan windows, so the
        // board holds whatever position the last window left it at. Starting
        // from the live value (instead of the initial offset) is what keeps the
        // board parked off-screen between the pan right and the pan left --
        // resetting it there snapped the lawn back under the house mid-intro.
        let board_offset = if self.durations.scrolled_left_at_start {
            BOARD_OFFSET
        } else {
            0
        };
        let mut board_x = current_board_x;
        if t <= pan_right_start {
            board_x = board_offset;
        }
        if t > pan_right_start && t <= pan_right_end {
            let pan = self.calc_position(
                pan_right_start,
                pan_right_end,
                -board_offset,
                BOARD_IMAGE_WIDTH_OFFSET - screen_width,
            );
            board_x = -pan;
        }

        // ref: 1166-1170 -- then back left once the chooser closes
        if t > pan_left_start {
            let pan = self.calc_position(
                pan_left_start,
                pan_left_end,
                BOARD_IMAGE_WIDTH_OFFSET - screen_width,
                0,
            );
            board_x = -pan;
        }

        // ref: 1143-1163 -- the chooser's slide window
        let chooser_slide = self.chooser_slide(choose_seeds);

        // ref: 1173-1193 -- the seed bank slides down, then right + darkens
        let mut seed_bank_y = -seed_bank_height;
        let mut seed_bank_x = SEED_BANK_OFFSET_X;
        let mut seed_bank_darken = 255;
        let mut a_time_prepare_end = 0;
        if !choose_seeds {
            // ref: 1174-1177 -- without a chooser the bank waits for the
            // mower/sod/grave/fog/boss chain
            a_time_prepare_end = self.durations.boss_time
                + self.durations.fog_time
                + self.durations.grave_stone_time
                + self.durations.sod_time
                - TIME_SEED_CHOOSER_SLIDE_ON_START
                + TIME_PAN_LEFT_END;
        }
        let bank_on_start = TIME_SEED_BANK_ON_START + a_time_prepare_end + dave;
        let bank_on_end = TIME_SEED_BANK_ON_END + a_time_prepare_end + dave;
        // ref: 1180-1184 -- the C++ only calls Move inside the window, so after
        // it the bank simply stays where the slide left it (y = 0). The port
        // has to spell that out because it recomputes the whole staging every
        // tick instead of holding widget state.
        if !is_challenge_without_seed_bank && t > bank_on_end {
            seed_bank_y = 0;
        } else if !is_challenge_without_seed_bank && t > bank_on_start {
            seed_bank_y = self.calc_position(bank_on_start, bank_on_end, -seed_bank_height, 0);
        }
        // ref: 1185-1193 -- the "right" slide + darkening once it has landed
        let bank_right_start = TIME_SEED_BANK_RIGHT_START + dave;
        let bank_right_end = TIME_SEED_BANK_RIGHT_END + dave;
        if t > bank_right_start {
            seed_bank_x = self.calc_position(
                bank_right_start,
                bank_right_end,
                SEED_BANK_OFFSET_X,
                SEED_BANK_OFFSET_X_END,
            );
            seed_bank_darken = animate_curve(
                bank_right_start,
                bank_right_end,
                t,
                255,
                128,
                crate::enums::PvzpCurves::CurveEaseOut,
            );
        }
        // ref: 1195-1230 -- the sod roll
        let mut sod_position = self.durations.sod_position;
        let mut sod_roll_started = false;
        let mut sod_roll_ended = false;
        if self.durations.sod_time > 0 {
            let roll_start = TIME_ROLL_SOD_START + dave;
            let roll_end = TIME_ROLL_SOD_END + dave;
            sod_position = animate_curve(
                roll_start,
                roll_end,
                t,
                0,
                1000,
                crate::enums::PvzpCurves::CurveLinear,
            );
            sod_roll_started = t == roll_start;
            sod_roll_ended = t == roll_end;
        }

        // ref: 1232-1241 -- the gravestones start rising on the night levels:
        // the flag flips at exactly sod + TimeGraveStoneStart + Dave time and
        // every live stone puffs its dirt.
        let gravestones_started = self.durations.grave_stone_time > 0
            && t == self.durations.sod_time + TIME_GRAVE_STONE_START + dave;

        // ref: 1244-1247 -- the lawn items land when the board starts panning left
        let place_lawn_items = t == pan_left_start;

        // ref: 1267-1279 -- the fog rolls in once the intro reaches
        // TimeFogRollIn + sod + grave + Dave time: the blow-back countdown is
        // clamped to 200 and ticks down each tick after that point.
        let fog_roll_in = t
            > TIME_FOG_ROLL_IN + self.durations.sod_time + self.durations.grave_stone_time + dave;

        // ref: 1304-1321 -- the Ready Set Plant banner
        let ready_set_at = TIME_READY_SET_PLANT_START
            + self.durations.lawn_mower_time
            + self.durations.sod_time
            + self.durations.grave_stone_time
            + dave
            + self.durations.fog_time
            + self.durations.boss_time;
        let ready_set_plant = self.durations.ready_set_plant_time > 0 && t == ready_set_at;
        // ref: 1315-1321 -- without the banner the music fades early instead
        let music_fade_early = self.durations.ready_set_plant_time == 0 && t == ready_set_at - 2000;
        // ref: 1281-1286 -- the storm flashes at pan-right end minus 1 s and
        // at the pan-left end. The C++ gates the state write on
        // IsStormyNightLevel(); the shell applies that gate.
        let storm_flash = t == pan_right_end - 1000 || t == pan_left_end;

        BoardStaging {
            board_x,
            gravestones_started,
            chooser_slide,
            seed_bank_x,
            seed_bank_y,
            seed_bank_darken,
            sod_position,
            sod_roll_started,
            sod_roll_ended,
            place_lawn_items,
            ready_set_plant,
            music_fade_early,
            fog_roll_in,
            storm_flash,
        }
    }
}

/// What `CutScene::AnimateBoard` moves this tick.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BoardStaging {
    /// ref: `mBoard->Move(x, 0)` -- the board's horizontal scroll
    pub board_x: i32,
    /// ref: 1233-1241 -- the moment the stones start rising out of the ground:
    /// set `mEnableGraveStones` and puff every stone's dirt
    pub gravestones_started: bool,
    /// the chooser's slide (None outside the two windows)
    pub chooser_slide: Option<ChooserSlide>,
    /// ref: `mSeedBank->Move(x, y)`
    pub seed_bank_x: i32,
    pub seed_bank_y: i32,
    /// ref: `mSeedBank->mCutSceneDarken`
    pub seed_bank_darken: i32,
    /// ref: `mBoard->mSodPosition`
    pub sod_position: i32,
    /// ref: 1202-1224 -- the sod roll's start foley/reanimations
    pub sod_roll_started: bool,
    /// ref: 1226-1229 -- the digger foley stops
    pub sod_roll_ended: bool,
    /// ref: 1244-1247 -- PlaceLawnItems fires at the pan-left start
    pub place_lawn_items: bool,
    /// ref: 1306-1314 -- the Ready-Set-Plant banner + sound
    pub ready_set_plant: bool,
    /// ref: 1315-1321 -- the banner-less levels fade the music early
    pub music_fade_early: bool,
    /// ref: 1267-1279 -- the fog roll-in point was passed this tick: the board
    /// clamps its blow-back countdown to 200 and ticks it down one
    /// (`Board::roll_in_fog_for_intro`).
    pub fog_roll_in: bool,
    /// ref: 1281-1286 -- the intro's lightning cue: set the storm to
    /// `STATECHALLENGE_STORM_FLASH_2` with counter 310 (only on a stormy
    /// night level; the shell checks that).
    pub storm_flash: bool,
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
    /// ref: 1202-1224 -- the sod roll begins (FOLEY_DIGGER + REANIM_SODROLL)
    SodRollStarted,
    /// ref: 1226-1229 -- the digger foley stops
    SodRollEnded,
    /// ref: 1306-1314 -- the Ready-Set-Plant banner + SOUND_READYSETPLANT
    ReadySetPlant,
    /// ref: 1315-1321 -- no banner: the music fades 2 s early instead
    MusicFadeOutEarly,
}

// =====================================================================
// The lost-game cutscene timings (CutScene.cpp:81-87)
// =====================================================================

pub const LOST_TIME_PAN_RIGHT_START: i32 = 1500;
pub const LOST_TIME_PAN_RIGHT_END: i32 = 3500;
pub const LOST_TIME_BRAIN_GRAPHIC_START: i32 = 6000;
pub const LOST_TIME_BRAIN_GRAPHIC_SHAKE: i32 = 7000;
pub const LOST_TIME_BRAIN_GRAPHIC_CANCEL_SHAKE: i32 = 8000;
pub const LOST_TIME_BRAIN_GRAPHIC_END: i32 = 11000;
pub const LOST_TIME_END: i32 = 11000;

// =====================================================================
// Street-zombie placement (CutScene.cpp:130-601)
// =====================================================================

/// ref: Is2x2Zombie (330-333)
pub fn is_2x2_zombie(zombie_type: ZombieType) -> bool {
    matches!(
        zombie_type,
        ZombieType::ZombieGargantuar | ZombieType::ZombieRedeyeGargantuar
    )
}

/// The board/stage facts the street placement reads.
#[derive(Debug, Clone, Copy)]
pub struct StreetFacts {
    pub stage_has_pool: bool,
    pub stage_has_roof: bool,
    pub stage_has_fog: bool,
    pub is_little_trouble: bool,
    /// ref: mApp->CanShowAlmanac() || mApp->CanShowStore()
    pub can_show_almanac_or_store: bool,
    /// ref: mGameMode == GAMEMODE_CHALLENGE_WAR_AND_PEAS_2
    pub war_and_peas_2: bool,
    /// ref: mApp->IsBungeeBlitzLevel()
    pub is_bungee_blitz: bool,
}

/// ref: CanZombieGoInGridSpot (199-264)
///
/// The 5x5 preview grid is indexed [grid_x][grid_y]; the C++ reads it with
/// the grid spot as the first index everywhere.
pub fn can_zombie_go_in_grid_spot(
    zombie_type: ZombieType,
    grid_x: i32,
    grid_y: i32,
    zombie_grid: &[[bool; 5]; 5],
    facts: &StreetFacts,
) -> bool {
    if zombie_grid[grid_x as usize][grid_y as usize] {
        return false;
    }

    if is_2x2_zombie(zombie_type) {
        if grid_x == 0 || grid_y == 0 {
            return false;
        }
        if zombie_grid[(grid_x - 1) as usize][grid_y as usize]
            || zombie_grid[grid_x as usize][(grid_y - 1) as usize]
            || zombie_grid[(grid_x - 1) as usize][(grid_y - 1) as usize]
        {
            return false;
        }
    }

    if grid_x == 4 {
        if grid_y == 0 {
            return false;
        }
    } else {
        if zombie_type == ZombieType::ZombieZamboni {
            return false;
        }
        if grid_x == 0 && facts.stage_has_pool {
            return false;
        }
    }

    if facts.stage_has_roof && grid_x == 0 && grid_y == 0 {
        return false;
    }
    if grid_x == 4 && facts.stage_has_fog && zombie_type == ZombieType::ZombieBalloon {
        return false;
    }

    if is_2x2_zombie(zombie_type)
        || zombie_type == ZombieType::ZombieZamboni
        || zombie_type == ZombieType::ZombieBobsled
        || zombie_type == ZombieType::ZombiePolevaulter
    {
        if grid_x == 0 {
            return false;
        }
        if grid_x == 1 && (facts.stage_has_pool || grid_y == 0) {
            return false;
        }
    }

    true
}

/// ref: FindPlaceForStreetZombies (266-303) — the bungee always lands at
/// (0,0); everything else picks a free spot, falling back to (2,2) when the
/// grid is full (with the C++ log line).
pub fn find_place_for_street_zombies(
    zombie_type: ZombieType,
    zombie_grid: &[[bool; 5]; 5],
    facts: &StreetFacts,
    rng: &mut MTRand,
) -> (i32, i32) {
    if zombie_type == ZombieType::ZombieBungee {
        return (0, 0);
    }

    let mut picks: Vec<(i32, i32, i32)> = Vec::new();
    for grid_x in 0..5 {
        for grid_y in 0..5 {
            if can_zombie_go_in_grid_spot(zombie_type, grid_x, grid_y, zombie_grid, facts) {
                picks.push((grid_x, grid_y, 1));
            }
        }
    }

    if picks.is_empty() {
        return (2, 2);
    }
    match weighted_pick_index(&picks, rng) {
        Some(index) => (picks[index].0, picks[index].1),
        None => (2, 2),
    }
}

/// One zombie the intro preview wants created.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StreetZombie {
    pub zombie_type: ZombieType,
    /// ref: the type actually spawned (ducky tube becomes pea head)
    pub spawn_type: ZombieType,
    pub grid_x: i32,
    pub grid_y: i32,
    pub pos_x: f32,
    pub pos_y: f32,
    pub render_order: i32,
    /// ref: the row forced for bungee/bobsled previews
    pub row: i32,
}
/// ref: PlaceAZombie (130-197) — the preview zombie's screen position and
/// render order. The reanimation calls become fields the shell applies.
pub fn place_a_zombie(
    zombie_type: ZombieType,
    grid_x: i32,
    grid_y: i32,
    facts: &StreetFacts,
    rng: &mut MTRand,
) -> StreetZombie {
    let mut spawn_type = zombie_type;
    let mut put_on_ducky_tube = false;
    // ref: 132-137
    if zombie_type == ZombieType::ZombieDuckyTube && facts.war_and_peas_2 {
        spawn_type = ZombieType::ZombiePeaHead;
        put_on_ducky_tube = true;
    }
    let _ = put_on_ducky_tube;

    // ref: 141-146
    let mut pos_x = (grid_x * 56 + 830) as f32;
    let mut pos_y = (grid_y * 90 + 70) as f32;
    if grid_x % 2 == 1 {
        pos_y += 30.0;
    }

    // ref: 153-157
    if facts.stage_has_roof {
        pos_y -= (grid_y * 2 - grid_x * 7 + 30) as f32;
        pos_x -= 5.0;
    }

    // ref: 158-180 -- the jitter ladder; the RNG order matters
    if spawn_type == ZombieType::ZombieZamboni {
        pos_y -= 10.0;
        pos_x -= 30.0;
    } else if facts.is_little_trouble {
        pos_y += rng.next_bounded(50) as f32 - 25.0;
        pos_x += rng.next_bounded(50) as f32 - 25.0;
    } else if is_2x2_zombie(spawn_type) {
        pos_x += rng.next_bounded(15) as f32 - 20.0;
    } else if grid_y == 4 && facts.can_show_almanac_or_store {
        pos_x += rng.next_bounded(15) as f32;
    } else {
        pos_y += rng.next_bounded(15) as f32;
        pos_x += rng.next_bounded(15) as f32;
    }

    // ref: 181 -- RENDER_LAYER_LAWN with the per-column/row offset
    let mut render_order = Board::make_render_order(
        crate::enums::RenderLayer::RenderLayerLawn,
        0,
        (grid_x % 2) * 2 + grid_y * 4,
    );
    let mut row = grid_y;

    // ref: 183-196 -- the two overrides
    if spawn_type == ZombieType::ZombieBungee {
        render_order = Board::make_render_order(crate::enums::RenderLayer::RenderLayerGround, 0, 0);
        row = 0;
        pos_x = grid_x as f32 * 50.0 + 950.0;
        pos_y = 50.0;
    } else if spawn_type == ZombieType::ZombieBobsled {
        render_order =
            Board::make_render_order(crate::enums::RenderLayer::RenderLayerLawn, 0, 1000);
        row = 0;
        pos_x = 1105.0;
        pos_y = 480.0;
    }

    StreetZombie {
        zombie_type,
        spawn_type,
        grid_x,
        grid_y,
        pos_x,
        pos_y,
        render_order,
        row,
    }
}

/// ref: FindAndPlaceZombie (305-328) — mark the grid (plus the 2x2 footprint)
/// and place the preview. Bungee blitz places two extra bungees at columns
/// 1 and 2 of the same row.
pub fn find_and_place_zombie(
    zombie_type: ZombieType,
    zombie_grid: &mut [[bool; 5]; 5],
    facts: &StreetFacts,
    rng: &mut MTRand,
    placed: &mut Vec<StreetZombie>,
) {
    let (grid_x, grid_y) = find_place_for_street_zombies(zombie_type, zombie_grid, facts, rng);

    if zombie_type != ZombieType::ZombieBungee {
        zombie_grid[grid_x as usize][grid_y as usize] = true;
    }
    if is_2x2_zombie(zombie_type) {
        zombie_grid[(grid_x - 1) as usize][grid_y as usize] = true;
        zombie_grid[grid_x as usize][(grid_y - 1) as usize] = true;
        zombie_grid[(grid_x - 1) as usize][(grid_y - 1) as usize] = true;
    }

    placed.push(place_a_zombie(zombie_type, grid_x, grid_y, facts, rng));
    if zombie_type == ZombieType::ZombieBungee && facts.is_bungee_blitz {
        placed.push(place_a_zombie(
            ZombieType::ZombieBungee,
            1,
            grid_y,
            facts,
            rng,
        ));
        placed.push(place_a_zombie(
            ZombieType::ZombieBungee,
            2,
            grid_y,
            facts,
            rng,
        ));
    }
}

/// The wave facts PlaceStreetZombies reads.
#[derive(Debug, Clone, Copy)]
pub struct StreetZombieFacts {
    pub is_final_boss: bool,
    pub is_stormy_night: bool,
    pub is_little_trouble: bool,
    pub is_mini_boss: bool,
    pub adventure_mode: bool,
    pub bobsled_bonanza: bool,
    pub last_stand: bool,
    pub stage_has_pool: bool,
}

/// ref: PlaceStreetZombies (501-601) — the intro's zombie preview.
///
/// `waves` is mBoard->mZombiesInWave flattened per wave; each wave is
/// terminated by ZOMBIE_INVALID. `zombie_allowed` is mBoard->mZombieAllowed
/// for the Last Stand minimum-one rule.
pub fn place_street_zombies(
    waves: &[Vec<ZombieType>],
    zombie_allowed: &[bool],
    facts: &StreetZombieFacts,
    street: &StreetFacts,
    rng: &mut MTRand,
) -> Vec<StreetZombie> {
    if facts.is_final_boss {
        return Vec::new();
    }

    let mut type_count = [0i32; 40];
    let mut total_zombie_count = 0i32;

    for wave in waves {
        for &zombie_type in wave {
            if zombie_type == ZombieType::ZombieInvalid {
                break;
            }
            if zombie_type == ZombieType::ZombieFlag {
                continue;
            }
            if zombie_type == ZombieType::ZombieYeti && !facts.is_stormy_night {
                continue;
            }
            if zombie_type == ZombieType::ZombieBobsled && !facts.bobsled_bonanza {
                continue;
            }

            type_count[zombie_type as usize] += 1;
            total_zombie_count += 1;
            if matches!(
                zombie_type,
                ZombieType::ZombieBungee | ZombieType::ZombieBobsled
            ) {
                // ref: 546-549 -- at most one preview each
                type_count[zombie_type as usize] = 1;
            }
        }
    }

    // ref: 553-563
    if facts.last_stand {
        for index in 0..type_count.len().min(zombie_allowed.len()) {
            if index != ZombieType::ZombieYeti as usize && zombie_allowed[index] {
                type_count[index] = type_count[index].max(1);
            }
        }
    }
    // ref: 564-567
    if facts.stage_has_pool {
        type_count[ZombieType::ZombieDuckyTube as usize] = 1;
    }

    let mut preview_capacity = 10;
    if facts.is_little_trouble {
        preview_capacity = 15;
    } else if (facts.is_stormy_night && facts.adventure_mode) || facts.is_mini_boss {
        preview_capacity = 18;
    }

    let mut zombie_grid = [[false; 5]; 5];
    let mut placed: Vec<StreetZombie> = Vec::new();

    // ref: 581-587 -- the 2x2s and the zamboni go first
    for roll in 0..NUM_ZOMBIE_TYPES {
        let Ok(zombie_type) = ZombieType::try_from(roll as i32) else {
            continue;
        };
        if type_count[zombie_type as usize] != 0
            && (is_2x2_zombie(zombie_type) || zombie_type == ZombieType::ZombieZamboni)
        {
            find_and_place_zombie(zombie_type, &mut zombie_grid, street, rng, &mut placed);
        }
    }
    // ref: 588-600 -- then the rest, scaled to the preview capacity
    for roll in 0..NUM_ZOMBIE_TYPES {
        let Ok(zombie_type) = ZombieType::try_from(roll as i32) else {
            continue;
        };
        if type_count[zombie_type as usize] == 0
            || is_2x2_zombie(zombie_type)
            || zombie_type == ZombieType::ZombieZamboni
        {
            continue;
        }
        let num_in_wave = type_count[zombie_type as usize];
        // ref: 593 -- the C++ divides by the total; an empty roster would
        // divide by zero, so the guard keeps total >= 1.
        let preview_num = num_in_wave * preview_capacity / total_zombie_count.max(1);
        let preview_num = preview_num.clamp(1, num_in_wave);
        for _ in 0..preview_num {
            find_and_place_zombie(zombie_type, &mut zombie_grid, street, rng, &mut placed);
        }
    }

    placed
}
// =====================================================================
// Lawn items: flower pots and the rake (603-621, 1055-1089)
// =====================================================================

/// ref: IsSurvivalRepick (623-626) -- a survival stage past the first
/// replays the intro with the board already furnished.
pub fn is_survival_repick(survival_mode: bool, survival_stage: i32, level_intro: bool) -> bool {
    survival_mode && survival_stage > 0 && level_intro
}

/// ref: AddFlowerPots (1055-1089) -- how many columns get flower pots.
/// The C++ then calls CanPlantAt for every cell in those columns.
pub fn flower_pot_columns(level: i32, mode: GameMode, stage_has_roof: bool) -> i32 {
    if level == 41 {
        5
    } else if level == 42 {
        4
    } else if (43..=50).contains(&level) {
        3
    } else if mode == GameMode::GamemodeChallengeColumn {
        8
    } else if stage_has_roof {
        3
    } else {
        0
    }
}

/// ref: CutScene::AddFlowerPots (CutScene.cpp:1055-1089) -- the free flower
/// pots a roof level starts with: every plantable cell of the first
/// `flower_pot_columns` columns gets a fresh pot (`NewPlant`, so no planting
/// effects or AddPlant counters).
pub fn add_flower_pots(board: &mut Board) {
    use crate::enums::{PlantingReason, SeedType};
    use crate::plant::{Plant, PlantState};
    let columns = flower_pot_columns(board.base.level, board.game_mode, board.stage.has_roof());
    for x in 0..columns {
        for y in 0..crate::board::MAX_GRID_SIZE_Y as i32 {
            if board.can_plant_at(x, y, SeedType::SeedFlowerpot) != PlantingReason::PlantingOk {
                continue;
            }
            let pixel_x = board.grid_to_pixel_x(x);
            let pixel_y = board.grid_to_pixel_y(x, y);
            let mut pot = Plant::new(SeedType::SeedFlowerpot, y, x, pixel_x, pixel_y);
            pot.render_order = board.plant_render_order(&pot);
            // ref: PlantInitialize (Plant.cpp:466-472) -- a pot on the lawn
            // starts in the 100-tick invulnerable state (IsInPlay() is true
            // outside the zen garden / tree of wisdom)
            if !matches!(
                board.game_mode,
                GameMode::GamemodeChallengeZenGarden | GameMode::GamemodeTreeOfWisdom
            ) {
                pot.state = PlantState::FlowerpotInvulnerable;
                pot.state_countdown = 100;
            }
            pot.plant_max_health = pot.plant_health;
            let _ = board.add_plant(pot);
        }
    }
}


/// ref: Board::PlaceRake (Board.cpp:1536-1570) -- the store-bought rake: a
/// ground item on the rightmost plantable row that damages the first zombie
/// to reach it. `purchase` is `mPlayerInfo->mPurchases[STORE_ITEM_RAKE]`; one
/// is consumed only when the rake is really placed.
pub fn place_rake(board: &mut Board, purchase: &mut u32) -> bool {
    use crate::enums::{GridItemState, GridItemType, RenderLayer};
    if *purchase == 0 {
        return false;
    }
    let mut grid_x = 7;
    if board.is_scary_potter_level() {
        for (_, item) in board.grid_items.iter() {
            if item.dead || item.grid_item_type != GridItemType::GriditemScaryPot {
                continue;
            }
            if item.grid_x <= grid_x && item.grid_x > 0 {
                grid_x = item.grid_x - 1;
            }
        }
    } else if !board.stage_has_zombie_walk_in_from_right()
        || matches!(
            board.game_mode,
            GameMode::GamemodeChallengeBeghouled
                | GameMode::GamemodeChallengeBeghouledTwist
                | GameMode::GamemodeChallengeBobsledBonanza
        )
    {
        return false;
    }
    let mut picks: Vec<(i32, i32, i32)> = Vec::new();
    for row in 0..crate::board::MAX_GRID_SIZE_Y as i32 {
        if row != 5 && board.plant_row(row) == crate::enums::PlantRowType::PlantrowNormal {
            picks.push((row, 0, 1));
        }
    }
    if picks.is_empty() {
        return false;
    }
    let Some(index) = weighted_pick_index(&picks, &mut board.rand) else {
        return false;
    };
    let grid_y = picks[index].0;
    *purchase -= 1;
    let item = crate::grid_item::GridItem {
        grid_item_type: GridItemType::GriditemRake,
        grid_item_state: GridItemState::GriditemStateRakeAttracting,
        grid_x,
        grid_y,
        pos_x: board.grid_to_pixel_x(grid_x) as f32,
        pos_y: board.grid_to_pixel_y(grid_x, grid_y) as f32,
        render_order: Board::make_render_order(RenderLayer::RenderLayerGraveStone, grid_y, 9),
        ..Default::default()
    };
    let _ = board.add_grid_item(item);
    true
}

/// ref: ShowShovel (1326-1342) — the modes that never show the shovel.
pub fn should_show_shovel(
    mode: GameMode,
    whack_a_zombie: bool,
    wallnut_bowling: bool,
    izombie: bool,
    first_time_adventure: bool,
    level: i32,
) -> bool {
    if whack_a_zombie
        || wallnut_bowling
        || mode == GameMode::GamemodeChallengeBeghouled
        || mode == GameMode::GamemodeChallengeBeghouledTwist
        || mode == GameMode::GamemodeChallengeZenGarden
        || mode == GameMode::GamemodeChallengeZombiquarium
        || mode == GameMode::GamemodeTreeOfWisdom
        || izombie
    {
        return false;
    }
    !first_time_adventure || level > 4
}

// =====================================================================
// Crazy Dave's text timing tags (1716-1740)
// =====================================================================

/// ref: ParseDelayTimeFromMessage (1716-1727) — the ~~{DELAY_n}~~ tag.
/// The C++ slices from index+7 up to the first '}' and runs atoi; a missing
/// tag yields 100.
pub fn parse_delay_time_from_message(text: &str) -> i32 {
    match text.find("{DELAY_") {
        Some(index) => {
            let rest = &text[index + 7..];
            let end = rest.find('}').unwrap_or(rest.len());
            atoi(&rest[..end])
        }
        None => 100,
    }
}

/// ref: ParseTalkTimeFromMessage (1729-1740) — the ~~{TIME_n}~~ tag.
pub fn parse_talk_time_from_message(text: &str) -> i32 {
    match text.find("{TIME_") {
        Some(index) => {
            let rest = &text[index + 6..];
            let end = rest.find('}').unwrap_or(rest.len());
            atoi(&rest[..end])
        }
        None => 100,
    }
}

/// ref: the C `atoi` semantics the tags rely on — optional whitespace, an
/// optional sign, digits until the first non-digit; anything else is 0.
fn atoi(text: &str) -> i32 {
    let trimmed = text.trim_start();
    let bytes = trimmed.as_bytes();
    let mut index = 0usize;
    let mut negative = false;
    if index < bytes.len() && (bytes[index] == b'+' || bytes[index] == b'-') {
        negative = bytes[index] == b'-';
        index += 1;
    }
    let mut value: i32 = 0;
    while index < bytes.len() && bytes[index].is_ascii_digit() {
        value = value
            .saturating_mul(10)
            .saturating_add((bytes[index] - b'0') as i32);
        index += 1;
    }
    if negative {
        -value
    } else {
        value
    }
}

// =====================================================================
// CancelIntro (959-1040)
// =====================================================================

/// What CancelIntro asks the shell to apply.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CancelIntroEffect {
    /// ref: 961-962 -- both run before the time check
    PreloadAndPlaceZombies,
    /// ref: 968 -- the board snaps to the scrolled-right position
    BoardScrollRight,
    /// ref: 970-973 -- the house-name advice is cleared
    ClearHouseNameAdvice,
    /// ref: 975-986 -- Dave enters and his dialog is skipped to the end
    SkipDaveDialog,
    /// ref: 988-997 -- the level-5 tutorial plants die and the bowling line
    /// turns on
    KillLevel5TutorialPlants,
    /// ref: 999
    CrazyDaveDie,
    /// ref: 1006
    PlaceLawnItems,
    /// ref: 1007-1010 -- the stormy-night counter resets
    ResetStormCounter,
    /// ref: 1011-1014
    PlayBossEnter,
    /// ref: 1015-1018
    SeedBankToEndPosition,
    /// ref: 1020
    EnableGraveStones,
    /// ref: 1021
    ShowShovel,
    /// ref: 1023-1026
    StartGameMusic,
    /// ref: 1028-1032
    ClearFog,
    /// ref: 1034-1037
    ShowMenuButton,
    /// ref: 1038
    StopDiggerFoley,
}

/// The board/app facts CancelIntro branches on.
#[derive(Debug, Clone, Copy)]
pub struct CancelIntroFacts {
    pub non_scrolling: bool,
    pub choose_seeds_on_current_level: bool,
    pub stormy_night: bool,
    pub final_boss: bool,
    pub challenge_without_seed_bank: bool,
    pub level: i32,
    pub fog_blown_countdown: i32,
    /// ref: mTutorialState == TUTORIAL_ZEN_GARDEN_PICKUP_WATER
    pub zen_water_tutorial: bool,
}

/// ref: CancelIntro (959-1040) — the two-branch skip.
///
/// Returns the new cutscene time plus the effects, in C++ order.
pub fn cancel_intro(
    cutscene_time: i32,
    durations: &CutsceneDurations,
    facts: &CancelIntroFacts,
) -> (i32, Vec<CancelIntroEffect>) {
    let mut effects = vec![CancelIntroEffect::PreloadAndPlaceZombies];
    let mut time = cutscene_time;

    // ref: 963-998 -- the early branch only runs before the pan right ends
    if time < durations.crazy_dave_time + TIME_PAN_RIGHT_END {
        time = TIME_SEED_CHOOSER_SLIDE_ON_END + durations.crazy_dave_time - 20;
        if !facts.non_scrolling {
            effects.push(CancelIntroEffect::BoardScrollRight);
        }
        effects.push(CancelIntroEffect::ClearHouseNameAdvice);
        effects.push(CancelIntroEffect::SkipDaveDialog);
        if facts.level == 5 {
            effects.push(CancelIntroEffect::KillLevel5TutorialPlants);
        }
    }
    effects.push(CancelIntroEffect::CrazyDaveDie);

    // ref: 1001-1039
    if time > durations.crazy_dave_time + TIME_PAN_LEFT_START
        || !facts.choose_seeds_on_current_level
    {
        time = TIME_INTRO_END
            + durations.lawn_mower_time
            + durations.sod_time
            + durations.grave_stone_time
            + durations.crazy_dave_time
            + durations.fog_time
            + durations.boss_time
            + durations.ready_set_plant_time
            - 20;

        effects.push(CancelIntroEffect::PlaceLawnItems);
        if facts.stormy_night {
            effects.push(CancelIntroEffect::ResetStormCounter);
        }
        if facts.final_boss {
            effects.push(CancelIntroEffect::PlayBossEnter);
        }
        if !facts.challenge_without_seed_bank {
            effects.push(CancelIntroEffect::SeedBankToEndPosition);
        }
        effects.push(CancelIntroEffect::EnableGraveStones);
        effects.push(CancelIntroEffect::ShowShovel);
        if facts.final_boss {
            effects.push(CancelIntroEffect::StartGameMusic);
        }
        if facts.fog_blown_countdown > 0 {
            effects.push(CancelIntroEffect::ClearFog);
        }
        if !facts.zen_water_tutorial {
            effects.push(CancelIntroEffect::ShowMenuButton);
        }
        effects.push(CancelIntroEffect::StopDiggerFoley);
    }

    (time, effects)
}
// =====================================================================
// Zombies won (1455-1522)
// =====================================================================

/// What UpdateZombiesWon asks the shell to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ZombiesWonEvent {
    /// ref: 1469 -- the board pans right by this offset
    PanBoard(i32),
    /// ref: 1474 -- FOLEY_CHOMP
    FoleyChomp,
    /// ref: 1478-1489 -- spawn the REANIM_ZOMBIES_WON reanimation
    SpawnBrainGraphic,
    /// ref: 1491-1494 -- SetShakeOverride(..., 1.0)
    ShakeOn,
    /// ref: 1495-1498 -- SetShakeOverride(..., 0.0)
    ShakeOff,
    /// ref: 1499-1502 -- SetFramesForLayer(~~anim_screen~~)
    SwitchToScreenFrames,
    /// ref: 1504-1521 -- the game-over dialog; ~~flags~~ is the survival
    /// flag count for the survival message (None = plain game over)
    GameOver(Option<i32>),
}

/// ref: UpdateZombiesWon (1465-1522) — one tick of the lost-game cutscene.
pub fn update_zombies_won(
    cutscene_time: &mut i32,
    survival_mode: bool,
    flags_completed: i32,
    events: &mut Vec<ZombiesWonEvent>,
) {
    // ref: 1385-1389 -- Update advances the clock by 10 *before* calling
    // UpdateZombiesWon, so every marker below compares the advanced time.
    *cutscene_time += 10;

    // ref: 1467-1470
    if *cutscene_time > LOST_TIME_PAN_RIGHT_START && *cutscene_time <= LOST_TIME_PAN_RIGHT_END {
        // ref: 1469 -- CalcPosition with CURVE_EASE_IN_OUT
        let offset = crate::curve::animate_curve(
            LOST_TIME_PAN_RIGHT_START,
            LOST_TIME_PAN_RIGHT_END,
            *cutscene_time,
            0,
            BOARD_OFFSET,
            crate::enums::PvzpCurves::CurveEaseInOut,
        );
        events.push(ZombiesWonEvent::PanBoard(offset));
    }

    // ref: 1472-1475
    if *cutscene_time == LOST_TIME_BRAIN_GRAPHIC_START - 400
        || *cutscene_time == LOST_TIME_BRAIN_GRAPHIC_START - 900
    {
        events.push(ZombiesWonEvent::FoleyChomp);
    }
    // ref: 1478-1489
    if *cutscene_time == LOST_TIME_BRAIN_GRAPHIC_START {
        events.push(ZombiesWonEvent::SpawnBrainGraphic);
    }
    // ref: 1491-1494
    if *cutscene_time == LOST_TIME_BRAIN_GRAPHIC_SHAKE {
        events.push(ZombiesWonEvent::ShakeOn);
    }
    // ref: 1495-1498
    if *cutscene_time == LOST_TIME_BRAIN_GRAPHIC_CANCEL_SHAKE {
        events.push(ZombiesWonEvent::ShakeOff);
    }
    // ref: 1499-1502
    if *cutscene_time == LOST_TIME_BRAIN_GRAPHIC_END {
        events.push(ZombiesWonEvent::SwitchToScreenFrames);
    }
    // ref: 1504-1521
    if *cutscene_time == LOST_TIME_END {
        events.push(ZombiesWonEvent::GameOver(if survival_mode {
            Some(flags_completed)
        } else {
            None
        }));
    }
}

/// ref: StartZombiesWon (1455-1463)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StartZombiesWonEffect {
    HideMenuButton,
    HideShovel,
    StopAllMusic,
    StopAllZombieSounds,
    PlayLoseMusic,
}

pub fn start_zombies_won(cutscene_time: &mut i32) -> Vec<StartZombiesWonEffect> {
    *cutscene_time = 0;
    vec![
        StartZombiesWonEffect::HideMenuButton,
        StartZombiesWonEffect::HideShovel,
        StartZombiesWonEffect::StopAllMusic,
        StartZombiesWonEffect::StopAllZombieSounds,
        StartZombiesWonEffect::PlayLoseMusic,
    ]
}

/// ref: IsCutSceneOver (1524-1528)
pub fn is_cutscene_over(cutscene_time: i32) -> bool {
    cutscene_time >= LOST_TIME_END
}

/// ref: ZombieWonClick (1530-1536)
pub fn zombie_won_click(cutscene_time: i32, cheat_keys: bool) -> bool {
    is_cutscene_over(cutscene_time) || cheat_keys
}

/// ref: AddGraveStoneParticles (1042-1053) — the shell walks its grid items;
/// this returns the live gravestone indices it must add particles to.
pub fn add_grave_stone_particles(slots: &[(usize, bool, bool)]) -> Vec<usize> {
    slots
        .iter()
        .filter(|(_, dead, is_gravestone)| !*dead && *is_gravestone)
        .map(|(index, _, _)| *index)
        .collect()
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
                BackgroundType::Background1Day | BackgroundType::Background2Night => {
                    HouseName::PlayersHouse
                }
                BackgroundType::Background3Pool | BackgroundType::Background4Fog => {
                    HouseName::PlayersBackyard
                }
                BackgroundType::Background5Roof | BackgroundType::Background6Boss => {
                    HouseName::PlayersRoof
                }
                _ => HouseName::None,
            }
        } else {
            HouseName::ChallengeName
        }
    } else {
        HouseName::None
    }
}
