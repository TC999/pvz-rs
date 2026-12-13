//! The seed chooser: the "Choose your seeds" overlay that slides in before a
//! level with a pick-your-own seed bank.
//!
//! Clean-room translation of src/Lawn/Widget/SeedChooserScreen.{h,cpp}
//! (1145 lines) plus the ChosenSeed record from SeedChooserScreen.h:37-56.
//! The C++ class reaches straight into LawnApp/Board/CutScene; this port
//! funnels those reads through the ChooserContext trait and the dialogs,
//! sounds and cursor through ChooserResponses, so the state machine runs
//! headless and deterministic.
//!
//! Every method cites its C++ line range; behaviour notes mark the places
//! where the original is surprising (wrong localization keys, the deliberately
//! re-read SEED_NONE tooltip id, the menu button living in board space).

use crate::tooltip::ToolTipWidget;
use pvz_core::constants::{
    BOARD_IMAGE_WIDTH_OFFSET, BOARD_WIDTH, SEED_CHOOSER_OFFSET_Y, SEED_PACKET_HEIGHT,
    SEED_PACKET_WIDTH,
};
use pvz_core::curve::animate_curve;
pub use pvz_core::enums::ChosenSeedState;
use pvz_core::enums::{GameMode, SeedChooserState, SeedType, ZombieType};
use pvz_core::plant_table::is_upgrade;
use pvz_core::rng::MTRand;

/// ref: NUM_SEEDS_IN_CHOOSER (ConstEnums.h:1112)
pub const NUM_SEEDS_IN_CHOOSER: i32 = 49;
/// ref: IMAGE_SEEDCHOOSER_BACKGROUND dimensions (800x516) -- the ViewLawn
/// animation slides the chooser up from behind the board by exactly this.
pub const SEED_CHOOSER_BACKGROUND_HEIGHT: i32 = 516;

// =====================================================================
// ChosenSeed
// =====================================================================

/// One seed packet slot's full motion/state record.
/// // ref: class ChosenSeed (SeedChooserScreen.h:37-56)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChosenSeed {
    pub x: i32,
    pub y: i32,
    /// motion window start/end, in seed_chooser_age ticks
    pub time_start_motion: i32,
    pub time_end_motion: i32,
    pub start_x: i32,
    pub start_y: i32,
    pub end_x: i32,
    pub end_y: i32,
    pub seed_type: SeedType,
    pub seed_state: ChosenSeedState,
    pub seed_index_in_bank: i32,
    pub refreshing: bool,
    pub refresh_counter: i32,
    pub imitater_type: SeedType,
    pub crazy_dave_picked: bool,
}

impl Default for ChosenSeed {
    fn default() -> Self {
        Self {
            x: 0,
            y: 0,
            time_start_motion: 0,
            time_end_motion: 0,
            start_x: 0,
            start_y: 0,
            end_x: 0,
            end_y: 0,
            seed_type: SeedType::SeedNone,
            seed_state: ChosenSeedState::SeedInChooser,
            seed_index_in_bank: 0,
            refreshing: false,
            refresh_counter: 0,
            imitater_type: SeedType::SeedNone,
            crazy_dave_picked: false,
        }
    }
}

// =====================================================================
// Buttons (the data half of GameButton)
// =====================================================================

/// The art every chooser button paints. // ref: the Sexy::IMAGE_* globals
pub const IMAGE_SEEDCHOOSER_BUTTON: &str = "IMAGE_SEEDCHOOSER_BUTTON";
pub const IMAGE_SEEDCHOOSER_BUTTON_DISABLED: &str = "IMAGE_SEEDCHOOSER_BUTTON_DISABLED";
pub const IMAGE_SEEDCHOOSER_BUTTON_GLOW: &str = "IMAGE_SEEDCHOOSER_BUTTON_GLOW";
pub const IMAGE_SEEDCHOOSER_BUTTON2: &str = "IMAGE_SEEDCHOOSER_BUTTON2";
pub const IMAGE_SEEDCHOOSER_BUTTON2_GLOW: &str = "IMAGE_SEEDCHOOSER_BUTTON2_GLOW";
pub const IMAGE_IMITATERSEED: &str = "IMAGE_IMITATERSEED";
pub const IMAGE_IMITATERSEEDDISABLED: &str = "IMAGE_IMITATERSEEDDISABLED";
/// ref: the blank plate the debug "(Debug Play)" button draws over
pub const IMAGE_BLANK: &str = "IMAGE_BLANK";

/// ref: SetFont -- the label fonts (SeedChooserScreen.cpp:68, 84, 105)
pub const FONT_DWARVENTODCRAFT18YELLOW: &str = "FONT_DWARVENTODCRAFT18YELLOW";
pub const FONT_BRIANNETOD12: &str = "FONT_BRIANNETOD12";

/// ref: the labels the ctor sets (61-141). The bracketed ones are localization
/// keys; "(Debug Play)" is literal text and is never translated.
pub const LABEL_LETS_ROCK: &str = "[LETS_ROCK_BUTTON]";
pub const LABEL_MENU: &str = "[MENU_BUTTON]";
pub const LABEL_RANDOM: &str = "(Debug Play)";
pub const LABEL_VIEW_LAWN: &str = "[VIEW_LAWN]";
pub const LABEL_ALMANAC: &str = "[ALMANAC_BUTTON]";
pub const LABEL_SHOP: &str = "[SHOP_BUTTON]";

/// ref: Color::White / Color(64,64,64) -- EnableStartButton (793-798)
pub const LABEL_WHITE: u32 = 0xFF_FF_FF_FF;
pub const LABEL_DISABLED_GREY: u32 = 0xFF_40_40_40;
/// ref: Color(42,42,90) -- the two rounded square buttons (94, 106-107)
pub const LABEL_SQUARE_BUTTON: u32 = 0xFF_2A_2A_5A;
/// ref: Color(255,240,0) / Color(200,200,255) -- the debug button (85-86)
pub const LABEL_DEBUG: u32 = 0xFF_FF_F0_00;
pub const LABEL_DEBUG_HILITE: u32 = 0xFF_C8_C8_FF;

/// One chooser button: the geometry the state machine hit-tests *and* the art
/// that GameButton::Draw paints. The C++ keeps six GameButton widgets; the
/// port flattens them into this record so the click routing and the renderer
/// read the same source of truth.
/// // ref: GameButton.h:44-77 + the ctor block (SeedChooserScreen.cpp:61-158)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChooserButton {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    /// ref: mBtnNoDraw
    pub no_draw: bool,
    /// ref: mDisabled
    pub disabled: bool,
    /// ref: mIsOver -- refreshed each frame from the last mouse position
    pub is_over: bool,
    /// ref: mIsDown
    pub is_down: bool,
    /// the localization key (or literal text, for the debug button)
    pub label: &'static str,
    /// ref: mFont
    pub font: &'static str,
    /// ref: mButtonImage / mOverImage / mDownImage / mDisabledImage
    pub normal: Option<&'static str>,
    pub over: Option<&'static str>,
    pub down: Option<&'static str>,
    pub disabled_art: Option<&'static str>,
    /// ref: mOverOverlayImage -- painted additively while the pointer is over
    pub over_overlay: Option<&'static str>,
    /// ref: mColors.mLabel / mColors.mLabelHilite
    pub label_color: u32,
    pub label_hilite_color: u32,
    /// ref: mTextOffsetX / mTextOffsetY
    pub text_offset: (i32, i32),
    /// ref: mDrawStoneButton -- the plate is the tiled IMAGE_BUTTON_* slices
    pub draw_stone_button: bool,
}

impl ChooserButton {
    fn new(x: i32, y: i32, width: i32, height: i32, label: &'static str) -> Self {
        Self {
            x,
            y,
            width,
            height,
            no_draw: false,
            disabled: false,
            is_over: false,
            is_down: false,
            label,
            font: "",
            normal: None,
            over: None,
            down: None,
            disabled_art: None,
            over_overlay: None,
            label_color: LABEL_WHITE,
            label_hilite_color: LABEL_WHITE,
            text_offset: (0, 0),
            draw_stone_button: false,
        }
    }

    /// ref: 61-72 -- the "Let's Rock" plate, disabled until the bank fills
    fn start() -> Self {
        Self {
            normal: Some(IMAGE_SEEDCHOOSER_BUTTON),
            disabled_art: Some(IMAGE_SEEDCHOOSER_BUTTON_DISABLED),
            over_overlay: Some(IMAGE_SEEDCHOOSER_BUTTON_GLOW),
            font: FONT_DWARVENTODCRAFT18YELLOW,
            label_color: LABEL_DISABLED_GREY,
            text_offset: (0, -1),
            disabled: true,
            ..Self::new(154, 545, 156, 42, LABEL_LETS_ROCK)
        }
    }

    /// ref: 74-77 -- the stone plate in the board's top-right corner
    fn menu() -> Self {
        Self {
            draw_stone_button: true,
            ..Self::new(681, -10, 117, 46, LABEL_MENU)
        }
    }

    /// ref: 79-92 -- the cheat-only "(Debug Play)" button; it paints IMAGE_BLANK
    /// so only the yellow label shows
    fn random() -> Self {
        Self {
            normal: Some(IMAGE_BLANK),
            over: Some(IMAGE_BLANK),
            down: Some(IMAGE_BLANK),
            font: FONT_BRIANNETOD12,
            label_color: LABEL_DEBUG,
            label_hilite_color: LABEL_DEBUG_HILITE,
            ..Self::new(332, 546, 100, 30, LABEL_RANDOM)
        }
    }

    /// ref: 100-139 -- one of the rounded IMAGE_SEEDCHOOSER_BUTTON2 plates
    fn square(x: i32, y: i32, label: &'static str) -> Self {
        Self {
            normal: Some(IMAGE_SEEDCHOOSER_BUTTON2),
            over: Some(IMAGE_SEEDCHOOSER_BUTTON2_GLOW),
            font: FONT_BRIANNETOD12,
            label_color: LABEL_SQUARE_BUTTON,
            label_hilite_color: LABEL_SQUARE_BUTTON,
            text_offset: (0, 1),
            ..Self::new(
                x,
                y,
                CHOOSER_SQUARE_BUTTON_W,
                CHOOSER_SQUARE_BUTTON_H,
                label,
            )
        }
    }

    /// ref: 141-147 -- the Imitater packet itself doubles as the button
    fn imitater() -> Self {
        Self {
            normal: Some(IMAGE_IMITATERSEED),
            over: Some(IMAGE_IMITATERSEED),
            down: Some(IMAGE_IMITATERSEED),
            disabled_art: Some(IMAGE_IMITATERSEEDDISABLED),
            ..Self::new(464, 515, IMITATER_BUTTON_W, IMITATER_BUTTON_H, "")
        }
    }

    fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.x && x < self.x + self.width && y >= self.y && y < self.y + self.height
    }

    /// ref: Widget::IsMouseOver -- a hidden or disabled button is never "over".
    fn is_mouse_over(&self) -> bool {
        self.is_over && !self.no_draw && !self.disabled
    }

    /// ref: GameButton::IsButtonDown (133-136)
    pub fn is_button_down(&self) -> bool {
        self.is_down && self.is_over && !self.disabled && !self.no_draw
    }

    /// The image the button paints right now. // ref: GameButton::Draw (169-206)
    pub fn paint(&self) -> Option<&'static str> {
        if self.no_draw {
            return None;
        }
        if self.is_button_down() {
            return self
                .down
                .or(self.over)
                .or(self.normal)
                .or(self.disabled_art);
        }
        if self.disabled {
            return self.disabled_art.or(self.normal);
        }
        if self.is_over {
            return self.over.or(self.normal);
        }
        self.normal
    }
}

/// ref: IMAGE_SEEDCHOOSER_BUTTON2 dimensions -- the two rounded square buttons.
pub const CHOOSER_SQUARE_BUTTON_W: i32 = 96;
pub const CHOOSER_SQUARE_BUTTON_H: i32 = 25;
/// ref: IMAGE_IMITATERSEED dimensions (one seed packet).
pub const IMITATER_BUTTON_W: i32 = 50;
pub const IMITATER_BUTTON_H: i32 = 70;

// =====================================================================
// App facts the chooser consults
// =====================================================================

/// Reads the chooser needs from LawnApp/Board/CutScene/PlayerInfo.
///
/// The C++ touches about twenty mApp->/mBoard-> members; this trait names
/// each one. Implementors keep the chooser free of the entity hierarchy.
pub trait ChooserContext {
    /// ref: LawnApp::HasSeedType (LawnApp.cpp:2266-2304)
    fn has_seed_type(&self, seed: SeedType) -> bool;
    /// ref: LawnApp::GetSeedsAvailable
    fn seeds_available(&self) -> i32;
    /// ref: mBoard->mSeedBank->mNumPackets -- read live each call
    fn num_packets(&self) -> i32;
    /// ref: Board::GetSeedPacketPositionX (Board.cpp:8705-8714)
    fn packet_position_x(&self, index: i32) -> i32;
    /// ref: mBoard->mSeedBank->mX/mY -- the bank's live top-left
    fn bank_origin(&self) -> (i32, i32);
    /// ref: this widget's mX/mY (the chooser slides vertically in the cutscene)
    fn screen_origin(&self) -> (i32, i32);
    /// ref: mBoard->SeedNotRecommendedForLevel (Board.cpp:8968-9000)
    fn seed_not_recommended_for_level(&self, seed: SeedType) -> u32;
    /// ref: mBoard->mZombieAllowed[...]
    fn zombie_allowed(&self, zombie: ZombieType) -> bool;
    /// ref: mBoard->StageHasFog/Roof/Pool
    fn stage_has_fog(&self) -> bool;
    fn stage_has_roof(&self) -> bool;
    fn stage_has_pool(&self) -> bool;
    /// ref: mBoard->mLevel
    fn level(&self) -> i32;
    /// ref: Board::GetLevelRandSeed (Board.cpp:770-782)
    fn level_rand_seed(&self) -> i32;
    /// ref: mBoard->mNumWaves
    fn num_waves(&self) -> i32;
    /// ref: mBoard->mZombiesInWave[wave][index]; None encodes ZOMBIE_INVALID
    /// (the C++ breaks the inner loop on it).
    fn zombie_in_wave(&self, wave: i32, index: i32) -> Option<ZombieType>;
    /// ref: FlyProtectionCurrentlyPlanted (SeedChooserScreen.cpp:584-596) --
    /// any live Cattail/Cactus on the board.
    fn fly_protection_planted(&self) -> bool;
    /// ref: CutScene::IsSurvivalRepick (Cutscene.cpp:623-625)
    fn is_survival_repick(&self) -> bool;
    /// ref: CutScene::mSeedChoosing
    fn is_seed_choosing(&self) -> bool;
    /// ref: mPlayerInfo->mPurchases[item]
    fn purchase(&self, item: usize) -> u32;
    /// ref: LawnApp::HasFinishedAdventure
    fn has_finished_adventure(&self) -> bool;
    /// ref: LawnApp::IsFirstTimeAdventureMode (LawnApp.cpp:2447-2449)
    fn is_first_time_adventure_mode(&self) -> bool;
    /// ref: LawnApp::CanShowAlmanac (LawnApp.cpp:2381-2390)
    fn can_show_almanac(&self) -> bool;
    /// ref: LawnApp::CanShowStore (LawnApp.cpp:2392-2401)
    fn can_show_store(&self) -> bool;
    /// ref: mApp->mCheatKeys -- shows the "(Debug Play)" button
    fn cheat_keys(&self) -> bool;
    /// ref: mApp->mWidth -- the ViewLawn board pan target
    fn app_width(&self) -> i32;
    /// Survival repick seeds the chooser from the bank's packets.
    /// Returns Some((packet_type, refreshing, refresh_counter)) for an index.
    fn packet_info(&self, index: i32) -> Option<(SeedType, bool, i32)>;
    /// ref: the global Rand(n) in PickRandomSeeds -- the app RNG, so it lands
    /// in the replay stream via the caller.
    fn rand_below(&mut self, bound: i32) -> i32;
    /// ref: mApp->mGameMode
    fn game_mode(&self) -> GameMode;
    /// ref: mApp->IsAdventureMode (LawnApp.cpp:1975-1978)
    fn is_adventure_mode(&self) -> bool;
    /// ref: LawnApp::IsTrialStageLocked
    fn is_trial_stage_locked(&self) -> bool;
    /// ref: LawnApp::IsSurvivalMode
    fn is_survival_mode(&self) -> bool;
    /// ref: Board::ChooseSeedsOnCurrentLevel (Board.cpp:1611-1626)
    fn choose_seeds_on_current_level(&self) -> bool;
    /// ref: CutScene::IsBeforePreloading -- Draw's early-out
    fn is_before_preloading(&self) -> bool;
}

/// Sounds, dialogs and cursor changes the chooser requests. The C++ calls
/// mApp->PlaySample / LawnMessageBox / DoAlmanacDialog / SetCursor inline;
/// here they are responses the shell applies.
pub trait ChooserResponses {
    /// ref: LawnMessageBox(DIALOG_CHOOSER_WARNING, ..., BUTTONS_YES_NO) == ID_YES.
    /// true keeps going (Yes), false bounces back to the chooser (Repick).
    fn repick_warning(&mut self, message: &str) -> bool;
    /// ref: the "[GET_FULL_VERSION_*]" LawnMessageBox (1041-1051). true means
    /// the player chose to go back to the main menu.
    fn full_version_prompt(&mut self) -> bool;
    /// ref: PlaySample(SOUND_TAP / SOUND_GRAVEBUTTON / SOUND_BUZZER)
    fn play_sound(&mut self, sound: ChooserSound);
    /// ref: mApp->SetCursor(CURSOR_HAND / CURSOR_POINTER)
    fn set_cursor(&mut self, hand: bool);
    /// ref: the ImitaterDialog open (1010-1020)
    fn open_imitater_dialog(&mut self);
    /// ref: DoAlmanacDialog()->WaitForResult + music (733-737, 1029-1031)
    fn open_almanac(&mut self);
    /// ref: ShowStoreScreen + WaitForResult (738-749). Returns mGoToTreeNow
    /// (the tree-of-wisdom shortcut from the store).
    fn open_store(&mut self) -> bool;
    /// ref: DoNewOptions(false) (750-756)
    fn open_options(&mut self);
    /// ref: DisplayAdviceAgain("[CLICK_TO_CONTINUE]", ... ADVICE_CLICK_TO_CONTINUE)
    fn show_click_to_continue(&mut self);
    /// ref: mBoard->ClearAdvice(ADVICE_CLICK_TO_CONTINUE)
    fn clear_click_to_continue(&mut self);
}

/// ref: the Sexy::SOUND_* ids the chooser plays
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChooserSound {
    Tap,
    GraveButton,
    Buzzer,
}

/// What SeedChooserScreen::update_view_lawn did this frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ViewLawnAction {
    #[default]
    None,
    /// reached frame 100 -- show the CLICK_TO_CONTINUE advice
    ShowAdvice,
    /// entered the 250..350 window -- clear the advice
    ClearAdvice,
}

/// One bank slot decided by SeedChooserScreen::close_seed_chooser.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BankSlot {
    pub index: i32,
    pub seed_type: SeedType,
    pub imitater_type: SeedType,
    pub refreshing: bool,
    pub refresh_counter: i32,
}

// =====================================================================
// The screen
// =====================================================================

/// The seed chooser state machine.
/// // ref: class SeedChooserScreen (SeedChooserScreen.h:58-108)
pub struct SeedChooserScreen {
    /// ref: mChosenSeeds[NUM_SEED_TYPES], indexed by SeedType discriminant
    pub chosen_seeds: Vec<ChosenSeed>,
    /// ref: mSeedChooserAge -- uninitialised in the C++ ctor; zero here, the
    /// first update makes it 1 exactly like the first C++ tick.
    pub seed_chooser_age: i32,
    pub seeds_in_flight: i32,
    pub seeds_in_bank: i32,
    /// ref: mLastMouseX/mLastMouseY -- (-1, -1) until the first update
    pub last_mouse_x: i32,
    pub last_mouse_y: i32,
    pub mouse_visible: bool,
    /// ref: the widget manager's `mDownButtons & 5` -- a held mouse button.
    /// The shell sets it on a press/release so the plates depress like the
    /// C++ GameButtons do.
    pub mouse_held: bool,
    pub choose_state: SeedChooserState,
    pub view_lawn_time: i32,
    /// ref: mToolTipSeed -- SEED_NONE(-1) when no tooltip is pinned
    pub tool_tip_seed: i32,
    pub tool_tip: ToolTipWidget,
    /// ref: the widget mX/mY -- ViewLawn animates y; the board pan rides on
    /// board_offset_x (the shell applies it to its board view each frame).
    pub board_offset_x: i32,
    /// ref: the widget mY (mX is always 0)
    pub y: i32,
    pub start_button: ChooserButton,
    pub menu_button: ChooserButton,
    pub random_button: ChooserButton,
    pub view_lawn_button: ChooserButton,
    pub almanac_button: ChooserButton,
    pub store_button: ChooserButton,
    pub imitater_button: ChooserButton,
}

impl SeedChooserScreen {
    /// The slots the C++ loops actually walk. The array is sized
    /// `NUM_SEED_TYPES` (53) because a few art-challenge seeds are valid
    /// `SeedType` values, but every loop in SeedChooserScreen.cpp stops at
    /// `NUM_SEEDS_IN_CHOOSER` (49); the four extra slots are never placed, so
    /// walking them drew phantom cards at (0, 0).
    fn chooser_seeds(&self) -> &[ChosenSeed] {
        &self.chosen_seeds[..NUM_SEEDS_IN_CHOOSER as usize]
    }

    fn chooser_seeds_mut(&mut self) -> &mut [ChosenSeed] {
        &mut self.chosen_seeds[..NUM_SEEDS_IN_CHOOSER as usize]
    }

    /// ref: SeedChooserScreen::SeedChooserScreen (45-205)
    ///
    /// `survival_repick` mirrors mBoard->mCutScene->IsSurvivalRepick(): the
    /// ctor then pre-loads refresh state from the existing packets and empties
    /// the bank (182-190).
    pub fn new(ctx: &mut dyn ChooserContext) -> Self {
        // ref: 160 DBG_ASSERT(GetSeedsAvailable() < NUM_SEED_TYPES)
        debug_assert!(ctx.seeds_available() < pvz_core::enums::SeedType::NUM_SEED_TYPES);

        let mut screen = Self {
            chosen_seeds: vec![
                ChosenSeed::default();
                pvz_core::enums::SeedType::NUM_SEED_TYPES as usize
            ],
            seed_chooser_age: 0,
            seeds_in_flight: 0,
            seeds_in_bank: 0,
            last_mouse_x: -1,
            last_mouse_y: -1,
            mouse_visible: true,
            mouse_held: false,
            choose_state: SeedChooserState::ChooseNormal,
            view_lawn_time: 0,
            tool_tip_seed: -1,
            tool_tip: ToolTipWidget::new(),
            board_offset_x: 0,
            y: 0,
            start_button: ChooserButton::start(),
            menu_button: ChooserButton::menu(),
            random_button: ChooserButton::random(),
            view_lawn_button: ChooserButton::square(22, 561, LABEL_VIEW_LAWN),
            almanac_button: ChooserButton::square(560, 572, LABEL_ALMANAC),
            store_button: ChooserButton::square(680, 572, LABEL_SHOP),
            imitater_button: ChooserButton::imitater(),
        };
        screen.tool_tip.max_lines_width = 0;
        // ref: 72 -- the plate starts disabled *and* recoloured
        screen.enable_start_button(false);

        // ref: 88-92 -- the "(Debug Play)" button is cheat-only
        if !ctx.cheat_keys() {
            screen.random_button.no_draw = true;
            screen.random_button.disabled = true;
        }
        // ref: 111-115 -- ViewLawn only exists for the survival repick
        if !ctx.is_survival_repick() {
            screen.view_lawn_button.no_draw = true;
            screen.view_lawn_button.disabled = true;
        }
        // ref: 149-158
        if !ctx.can_show_almanac() {
            screen.almanac_button.no_draw = true;
            screen.almanac_button.disabled = true;
        }
        if !ctx.can_show_store() {
            screen.store_button.no_draw = true;
            screen.store_button.disabled = true;
        }

        // ref: 161-179 -- the chooser grid initial state
        for seed_index in 0..NUM_SEEDS_IN_CHOOSER {
            let seed_type = seed_type_from_index(seed_index);
            let (x, y) = screen.seed_position_in_chooser(ctx, seed_index);
            let cs = &mut screen.chosen_seeds[seed_index as usize];
            cs.seed_type = seed_type;
            cs.x = x;
            cs.y = y;
            cs.start_x = x;
            cs.start_y = y;
            cs.end_x = x;
            cs.end_y = y;
            cs.seed_state = if seed_type == SeedType::SeedImitater {
                ChosenSeedState::SeedPacketHidden
            } else {
                ChosenSeedState::SeedInChooser
            };
        }

        // ref: 180-190 -- survival repick inherits packet refresh state
        if ctx.is_survival_repick() {
            let mut index = 0;
            while let Some((packet_type, refreshing, counter)) = ctx.packet_info(index) {
                screen.chosen_seeds[packet_type as usize].refreshing = refreshing;
                screen.chosen_seeds[packet_type as usize].refresh_counter = counter;
                index += 1;
            }
            screen.seeds_in_bank = 0;
        }

        // ref: 191-201 -- Seeing Stars starts with a star fruit pre-placed
        if ctx.game_mode() == GameMode::GamemodeChallengeSeeingStars {
            let a_x = ctx.packet_position_x(0);
            let star = &mut screen.chosen_seeds[SeedType::SeedStarfruit as usize];
            star.x = a_x;
            star.y = 8;
            star.start_x = a_x;
            star.start_y = 8;
            star.end_x = a_x;
            star.end_y = 8;
            star.seed_state = ChosenSeedState::SeedInBank;
            star.seed_index_in_bank = 0;
            screen.seeds_in_bank += 1;
        }

        // ref: 202-203 -- Dave's second visit picks three seeds for you
        if ctx.is_adventure_mode() && !ctx.is_first_time_adventure_mode() {
            screen.crazy_dave_pick_seeds(ctx);
        }
        screen.update_imitater_button(ctx);
        screen
    }

    /// ref: Has7Rows (275-282)
    pub fn has7rows(&self, ctx: &dyn ChooserContext) -> bool {
        if ctx.has_finished_adventure() || ctx.purchase(store_index_gatling()) > 0 {
            return true;
        }
        let mut seed_index = SeedType::SeedTwinsunflower as i32;
        while seed_index < SeedType::SeedCobcannon as i32 {
            let seed = seed_type_from_index(seed_index);
            if seed != SeedType::SeedSpikerock && ctx.has_seed_type(seed) {
                return true;
            }
            seed_index += 1;
        }
        false
    }

    /// ref: GetSeedPositionInChooser (284-306). theIndex is the raw SeedType
    /// discriminant; the Imitater maps to its button's position.
    pub fn seed_position_in_chooser(&self, ctx: &dyn ChooserContext, index: i32) -> (i32, i32) {
        if index == SeedType::SeedImitater as i32 {
            (self.imitater_button.x, self.imitater_button.y)
        } else {
            let row = index.div_euclid(8);
            let col = index.rem_euclid(8);
            let x = col * 53 + 22;
            let y = if self.has7rows(ctx) {
                row * 70 + 123
            } else {
                row * 73 + 128
            };
            (x, y)
        }
    }

    /// ref: GetSeedPositionInBank (308-312) -- bank coordinates minus the
    /// chooser widget's own origin.
    pub fn seed_position_in_bank(&self, ctx: &dyn ChooserContext, index: i32) -> (i32, i32) {
        let (bank_x, bank_y) = ctx.bank_origin();
        let (sx, sy) = ctx.screen_origin();
        (bank_x - sx + ctx.packet_position_x(index), bank_y - sy + 8)
    }
}

/// ref: mPlayerInfo->mPurchases[STORE_ITEM_PLANT_GATLINGPEA] -- index 0
fn store_index_gatling() -> usize {
    0
}

/// SeedType from a raw discriminant, tolerant of gaps.
pub fn seed_type_from_index(index: i32) -> SeedType {
    SeedType::try_from(index).unwrap_or(SeedType::SeedNone)
}

/// ref: PickFromWeightedArrayUsingSpecialRandSeed (207-223)
fn pick_from_weighted_array(weights: &[i32], rng: &mut MTRand) -> usize {
    let total: i32 = weights.iter().sum();
    debug_assert!(total > 0);
    let roll = rng.next_bounded(total as u32) as i32;
    let mut acc = 0;
    for (j, w) in weights.iter().enumerate() {
        acc += *w;
        if acc > roll {
            return j;
        }
    }
    unreachable!("weighted pick with positive total always lands");
}

impl SeedChooserScreen {
    /// ref: SeedNotRecommendedToPick (316-322) -- the nocturnal flag is
    /// cancelled once Instant Coffee is already in the bank.
    pub fn seed_not_recommended_to_pick(&self, ctx: &dyn ChooserContext, seed: SeedType) -> u32 {
        let mut flags = ctx.seed_not_recommended_for_level(seed);
        if flags & (1 << not_recommended_nocturnal()) != 0
            && self.picked_plant_type(SeedType::SeedInstantCoffee)
        {
            flags &= !(1 << not_recommended_nocturnal());
        }
        flags
    }

    /// ref: SeedNotAllowedToPick (324-328)
    pub fn seed_not_allowed_to_pick(&self, ctx: &dyn ChooserContext, seed: SeedType) -> bool {
        ctx.game_mode() == GameMode::GamemodeChallengeLastStand
            && matches!(
                seed,
                SeedType::SeedSunflower
                    | SeedType::SeedSunshroom
                    | SeedType::SeedTwinsunflower
                    | SeedType::SeedSeashroom
                    | SeedType::SeedPuffshroom
            )
    }

    /// ref: SeedNotAllowedDuringTrial (330-333)
    pub fn seed_not_allowed_during_trial(&self, ctx: &dyn ChooserContext, seed: SeedType) -> bool {
        ctx.is_trial_stage_locked()
            && (seed == SeedType::SeedSquash || seed == SeedType::SeedThreepeater)
    }

    /// ref: CrazyDavePickSeeds (225-273)
    pub fn crazy_dave_pick_seeds(&mut self, ctx: &mut dyn ChooserContext) {
        let mut weights = vec![0i32; NUM_SEEDS_IN_CHOOSER as usize];
        for (i, w) in weights.iter_mut().enumerate() {
            let seed = seed_type_from_index(i as i32);
            *w = if !ctx.has_seed_type(seed)
                || self.seed_not_recommended_to_pick(ctx, seed) != 0
                || self.seed_not_allowed_to_pick(ctx, seed)
                || is_upgrade(seed)
                || seed == SeedType::SeedImitater
                || seed == SeedType::SeedUmbrella
                || seed == SeedType::SeedBlover
            {
                0
            } else {
                1
            };
        }
        // ref: 241-248 -- bungees/catapults recommend the umbrella, balloons or
        // fog recommend the blover
        if ctx.zombie_allowed(ZombieType::ZombieBungee)
            || ctx.zombie_allowed(ZombieType::ZombieCatapult)
        {
            weights[SeedType::SeedUmbrella as usize] = 1;
        }
        if ctx.zombie_allowed(ZombieType::ZombieBalloon) || ctx.stage_has_fog() {
            weights[SeedType::SeedBlover as usize] = 1;
        }
        // ref: 249-252 -- torchwood is useless on a roof
        if ctx.stage_has_roof() {
            weights[SeedType::SeedTorchwood as usize] = 0;
        }

        let mut level_rng = MTRand::with_seed(ctx.level_rand_seed() as u32);
        for i in 0..3 {
            let picked = pick_from_weighted_array(&weights, &mut level_rng);
            weights[picked] = 0;
            let pos_x = ctx.packet_position_x(i);
            let cs = &mut self.chosen_seeds[picked];
            cs.x = pos_x;
            cs.y = 8;
            cs.start_x = pos_x;
            cs.start_y = 8;
            cs.end_x = pos_x;
            cs.end_y = 8;
            cs.seed_state = ChosenSeedState::SeedInBank;
            cs.seed_index_in_bank = i;
            cs.crazy_dave_picked = true;
            self.seeds_in_bank += 1;
        }
    }

    /// ref: PickedPlantType (1072-1086) -- counts banked seeds, including the
    /// Imitater through its mimic.
    pub fn picked_plant_type(&self, seed: SeedType) -> bool {
        self.chosen_seeds.iter().any(|cs| {
            cs.seed_state == ChosenSeedState::SeedInBank
                && (cs.seed_type == seed
                    || (cs.seed_type == SeedType::SeedImitater && cs.imitater_type == seed))
        })
    }

    /// ref: FindSeedInBank (780-791) -- which seed occupies bank slot n.
    pub fn find_seed_in_bank(&self, ctx: &dyn ChooserContext, index_in_bank: i32) -> SeedType {
        for cs in &self.chosen_seeds {
            if ctx.has_seed_type(cs.seed_type)
                && cs.seed_state == ChosenSeedState::SeedInBank
                && cs.seed_index_in_bank == index_in_bank
            {
                return cs.seed_type;
            }
        }
        SeedType::SeedNone
    }

    /// ref: SeedHitTest (766-778) -- topmost packet under the point.
    pub fn seed_hit_test(&self, ctx: &dyn ChooserContext, x: i32, y: i32) -> SeedType {
        if self.mouse_visible {
            for cs in &self.chosen_seeds {
                if !ctx.has_seed_type(cs.seed_type)
                    || cs.seed_state == ChosenSeedState::SeedPacketHidden
                {
                    continue;
                }
                if x >= cs.x
                    && x < cs.x + SEED_PACKET_WIDTH
                    && y >= cs.y
                    && y < cs.y + SEED_PACKET_HEIGHT
                {
                    return cs.seed_type;
                }
            }
        }
        SeedType::SeedNone
    }

    /// ref: EnableStartButton (793-798) -- the disabled plate also greys its
    /// label (white when armed, Color(64,64,64) when not).
    pub fn enable_start_button(&mut self, enabled: bool) {
        self.start_button.disabled = !enabled;
        self.start_button.label_color = if enabled {
            LABEL_WHITE
        } else {
            LABEL_DISABLED_GREY
        };
    }

    /// ref: UpdateImitaterButton (962-974)
    pub fn update_imitater_button(&mut self, ctx: &dyn ChooserContext) {
        if !ctx.has_seed_type(SeedType::SeedImitater) {
            self.imitater_button.no_draw = true;
            self.imitater_button.disabled = true;
        } else {
            self.imitater_button.no_draw = false;
            self.imitater_button.disabled = self.chosen_seeds[SeedType::SeedImitater as usize]
                .seed_state
                != ChosenSeedState::SeedPacketHidden;
        }
    }

    /// ref: ClickedSeedInBank (800-830) -- a banked seed flies back to its
    /// chooser slot and the seeds behind it shuffle forward.
    pub fn clicked_seed_in_bank(
        &mut self,
        ctx: &mut dyn ChooserContext,
        seed: SeedType,
        responses: &mut dyn ChooserResponses,
    ) {
        let index_in_bank = self.chosen_seeds[seed as usize].seed_index_in_bank;
        let num_packets = ctx.num_packets();
        let mut index = index_in_bank + 1;
        while index < num_packets {
            let occupant = self.find_seed_in_bank(ctx, index);
            if occupant != SeedType::SeedNone {
                let (end_x, end_y) = self.seed_position_in_bank(ctx, index - 1);
                let cs = &mut self.chosen_seeds[occupant as usize];
                cs.time_start_motion = self.seed_chooser_age;
                cs.time_end_motion = self.seed_chooser_age + 15;
                cs.start_x = cs.x;
                cs.start_y = cs.y;
                cs.end_x = end_x;
                cs.end_y = end_y;
                cs.seed_state = ChosenSeedState::SeedFlyingToBank;
                cs.seed_index_in_bank = index - 1;
                self.seeds_in_flight += 1;
            }
            index += 1;
        }
        let (end_x, end_y) = self.seed_position_in_chooser(ctx, seed as i32);
        let cs = &mut self.chosen_seeds[seed as usize];
        cs.time_start_motion = self.seed_chooser_age;
        cs.time_end_motion = self.seed_chooser_age + 25;
        cs.start_x = cs.x;
        cs.start_y = cs.y;
        cs.end_x = end_x;
        cs.end_y = end_y;
        cs.seed_state = ChosenSeedState::SeedFlyingToChooser;
        cs.seed_index_in_bank = 0;
        self.seeds_in_bank -= 1;
        self.seeds_in_flight += 1;
        self.remove_tool_tip();
        self.enable_start_button(false);
        responses.play_sound(ChooserSound::Tap);
    }

    /// ref: ClickedSeedInChooser (832-851) -- a chooser seed flies to the
    /// first free bank slot.
    pub fn clicked_seed_in_chooser(
        &mut self,
        ctx: &mut dyn ChooserContext,
        seed: SeedType,
        responses: &mut dyn ChooserResponses,
    ) {
        if self.seeds_in_bank == ctx.num_packets() {
            return;
        }
        let (end_x, end_y) = self.seed_position_in_bank(ctx, self.seeds_in_bank);
        let cs = &mut self.chosen_seeds[seed as usize];
        cs.time_start_motion = self.seed_chooser_age;
        cs.time_end_motion = self.seed_chooser_age + 25;
        cs.start_x = cs.x;
        cs.start_y = cs.y;
        cs.end_x = end_x;
        cs.end_y = end_y;
        cs.seed_state = ChosenSeedState::SeedFlyingToBank;
        cs.seed_index_in_bank = self.seeds_in_bank;
        self.seeds_in_flight += 1;
        self.seeds_in_bank += 1;

        self.remove_tool_tip();
        responses.play_sound(ChooserSound::Tap);
        if self.seeds_in_bank == ctx.num_packets() {
            self.enable_start_button(true);
        }
    }

    /// ref: LandFlyingSeed (466-492)
    pub fn land_flying_seed(&mut self, ctx: &mut dyn ChooserContext, seed: SeedType) {
        let cs = &mut self.chosen_seeds[seed as usize];
        if cs.seed_state == ChosenSeedState::SeedFlyingToBank {
            cs.x = cs.end_x;
            cs.y = cs.end_y;
            cs.time_start_motion = 0;
            cs.time_end_motion = 0;
            cs.seed_state = ChosenSeedState::SeedInBank;
            self.seeds_in_flight -= 1;
        } else if cs.seed_state == ChosenSeedState::SeedFlyingToChooser {
            let was_imitater = cs.seed_type == SeedType::SeedImitater;
            cs.x = cs.end_x;
            cs.y = cs.end_y;
            cs.time_start_motion = 0;
            cs.time_end_motion = 0;
            cs.seed_state = ChosenSeedState::SeedInChooser;
            self.seeds_in_flight -= 1;
            if was_imitater {
                // ref: 485-490 -- a returned Imitater forgets its mimic
                cs.seed_state = ChosenSeedState::SeedPacketHidden;
                cs.imitater_type = SeedType::SeedNone;
                self.update_imitater_button(ctx);
            }
        }
    }
}

/// ref: NotRecommend::NOT_RECOMMENDED_NOCTURNAL = 0
pub const NOT_RECOMMENDED_NOCTURNAL: u32 = 0;

/// The bit index as the flags are spelled in the C++.
fn not_recommended_nocturnal() -> u32 {
    NOT_RECOMMENDED_NOCTURNAL
}

/// Boxes forward their context, so callers can pass `&mut Box<dyn ChooserContext>`.
impl<T: ChooserContext + ?Sized> ChooserContext for Box<T> {
    fn has_seed_type(&self, seed: SeedType) -> bool {
        (**self).has_seed_type(seed)
    }
    fn seeds_available(&self) -> i32 {
        (**self).seeds_available()
    }
    fn num_packets(&self) -> i32 {
        (**self).num_packets()
    }
    fn packet_position_x(&self, index: i32) -> i32 {
        (**self).packet_position_x(index)
    }
    fn bank_origin(&self) -> (i32, i32) {
        (**self).bank_origin()
    }
    fn screen_origin(&self) -> (i32, i32) {
        (**self).screen_origin()
    }
    fn seed_not_recommended_for_level(&self, seed: SeedType) -> u32 {
        (**self).seed_not_recommended_for_level(seed)
    }
    fn zombie_allowed(&self, zombie: ZombieType) -> bool {
        (**self).zombie_allowed(zombie)
    }
    fn stage_has_fog(&self) -> bool {
        (**self).stage_has_fog()
    }
    fn stage_has_roof(&self) -> bool {
        (**self).stage_has_roof()
    }
    fn stage_has_pool(&self) -> bool {
        (**self).stage_has_pool()
    }
    fn level(&self) -> i32 {
        (**self).level()
    }
    fn level_rand_seed(&self) -> i32 {
        (**self).level_rand_seed()
    }
    fn num_waves(&self) -> i32 {
        (**self).num_waves()
    }
    fn zombie_in_wave(&self, wave: i32, index: i32) -> Option<ZombieType> {
        (**self).zombie_in_wave(wave, index)
    }
    fn fly_protection_planted(&self) -> bool {
        (**self).fly_protection_planted()
    }
    fn is_survival_repick(&self) -> bool {
        (**self).is_survival_repick()
    }
    fn is_seed_choosing(&self) -> bool {
        (**self).is_seed_choosing()
    }
    fn purchase(&self, item: usize) -> u32 {
        (**self).purchase(item)
    }
    fn has_finished_adventure(&self) -> bool {
        (**self).has_finished_adventure()
    }
    fn is_first_time_adventure_mode(&self) -> bool {
        (**self).is_first_time_adventure_mode()
    }
    fn can_show_almanac(&self) -> bool {
        (**self).can_show_almanac()
    }
    fn can_show_store(&self) -> bool {
        (**self).can_show_store()
    }
    fn cheat_keys(&self) -> bool {
        (**self).cheat_keys()
    }
    fn app_width(&self) -> i32 {
        (**self).app_width()
    }
    fn packet_info(&self, index: i32) -> Option<(SeedType, bool, i32)> {
        (**self).packet_info(index)
    }
    fn rand_below(&mut self, bound: i32) -> i32 {
        (**self).rand_below(bound)
    }
    fn game_mode(&self) -> GameMode {
        (**self).game_mode()
    }
    fn is_adventure_mode(&self) -> bool {
        (**self).is_adventure_mode()
    }
    fn is_trial_stage_locked(&self) -> bool {
        (**self).is_trial_stage_locked()
    }
    fn is_survival_mode(&self) -> bool {
        (**self).is_survival_mode()
    }
    fn choose_seeds_on_current_level(&self) -> bool {
        (**self).choose_seeds_on_current_level()
    }
    fn is_before_preloading(&self) -> bool {
        (**self).is_before_preloading()
    }
}

impl SeedChooserScreen {
    /// ref: FlyersAreComming (567-582) -- any balloon in any wave (sic).
    pub fn flyers_are_coming(&self, ctx: &dyn ChooserContext) -> bool {
        for wave in 0..ctx.num_waves() {
            let mut index = 0;
            loop {
                match ctx.zombie_in_wave(wave, index) {
                    None => break, // ZOMBIE_INVALID terminates the row
                    Some(z) => {
                        if z == ZombieType::ZombieBalloon {
                            return true;
                        }
                    }
                }
                index += 1;
                if index >= 50 {
                    break;
                }
            }
        }
        false
    }

    /// ref: CheckSeedUpgrade (598-607) -- warn when an upgrade is picked
    /// without its base plant (survival skips the check).
    pub fn check_seed_upgrade(
        &self,
        ctx: &dyn ChooserContext,
        to: SeedType,
        from: SeedType,
        responses: &mut dyn ChooserResponses,
    ) -> bool {
        if ctx.is_survival_mode() || self.picked_plant_type(to) || self.picked_plant_type(from) {
            return true;
        }
        let warning = "[SEED_CHOOSER_UPGRADE_WARNING]";
        responses.repick_warning(warning)
    }

    /// ref: OnStartButton (609-698) -- the eight confirmation gates, then
    /// close. Each gate returns Ok(()) to proceed or Err(false) when the
    /// player chose to repick.
    pub fn on_start_button(
        &mut self,
        ctx: &mut dyn ChooserContext,
        responses: &mut dyn ChooserResponses,
    ) -> StartDecision {
        // ref: 611-617 -- Seeing Stars requires a star fruit
        if ctx.game_mode() == GameMode::GamemodeChallengeSeeingStars
            && !self.picked_plant_type(SeedType::SeedStarfruit)
            && !responses.repick_warning("[SEED_CHOOSER_SEEING_STARS_WARNING]")
        {
            return StartDecision::Stay;
        }
        // ref: 619-625 -- level 1-5 night tutorial steers to the puffshroom
        if ctx.is_first_time_adventure_mode()
            && ctx.level() == 11
            && !self.picked_plant_type(SeedType::SeedPuffshroom)
            && !responses.repick_warning("[SEED_CHOOSER_PUFFSHROOM_WARNING]")
        {
            return StartDecision::Stay;
        }
        // ref: 626-640 -- some sun source is required
        if !self.picked_plant_type(SeedType::SeedSunflower)
            && !self.picked_plant_type(SeedType::SeedTwinsunflower)
            && !self.picked_plant_type(SeedType::SeedSunshroom)
            && !ctx.is_survival_repick()
            && ctx.game_mode() != GameMode::GamemodeChallengeLastStand
        {
            let key = if ctx.is_first_time_adventure_mode() && ctx.level() == 11 {
                "[SEED_CHOOSER_NIGHT_SUN_WARNING]"
            } else {
                "[SEED_CHOOSER_SUN_WARNING]"
            };
            if !responses.repick_warning(key) {
                return StartDecision::Stay;
            }
        }
        // ref: 641-654 -- pool levels need water cover
        if ctx.stage_has_pool()
            && !self.picked_plant_type(SeedType::SeedLilypad)
            && !self.picked_plant_type(SeedType::SeedSeashroom)
            && !self.picked_plant_type(SeedType::SeedTanglekelp)
            && !ctx.is_survival_repick()
        {
            let key = if ctx.is_first_time_adventure_mode() && ctx.level() == 21 {
                "[SEED_CHOOSER_LILY_WARNING]"
            } else {
                "[SEED_CHOOSER_POOL_WARNING]"
            };
            if !responses.repick_warning(key) {
                return StartDecision::Stay;
            }
        }
        // ref: 655-661 -- roof needs a flower pot (only when owned)
        if ctx.stage_has_roof()
            && !self.picked_plant_type(SeedType::SeedFlowerpot)
            && ctx.has_seed_type(SeedType::SeedFlowerpot)
            && !responses.repick_warning("[SEED_CHOOSER_ROOF_WARNING]")
        {
            return StartDecision::Stay;
        }
        // ref: 663-677 -- the two art challenges pin their lineups
        if ctx.game_mode() == GameMode::GamemodeChallengeArtChallengeWallnut
            && !self.picked_plant_type(SeedType::SeedWallnut)
            && !responses.repick_warning("[SEED_CHOOSER_ART_WALLNUT_WARNING]")
        {
            return StartDecision::Stay;
        }
        if ctx.game_mode() == GameMode::GamemodeChallengeArtChallengeSunflower
            && (!self.picked_plant_type(SeedType::SeedStarfruit)
                || !self.picked_plant_type(SeedType::SeedUmbrella)
                || !self.picked_plant_type(SeedType::SeedWallnut))
            && !responses.repick_warning("[SEED_CHOOSER_ART_2_WARNING]")
        {
            return StartDecision::Stay;
        }
        // ref: 679-685 -- balloon warnings unless cactus/cattail/blover picked
        if self.flyers_are_coming(ctx)
            && !ctx.fly_protection_planted()
            && !self.picked_plant_type(SeedType::SeedCattail)
            && !self.picked_plant_type(SeedType::SeedCactus)
            && !self.picked_plant_type(SeedType::SeedBlover)
            && !responses.repick_warning("[SEED_CHOOSER_FLYER_WARNING]")
        {
            return StartDecision::Stay;
        }
        // ref: 687-695 -- the eight upgrade pairs
        for (to, from) in UPGRADE_PAIRS {
            if !self.check_seed_upgrade(ctx, to, from, responses) {
                return StartDecision::Stay;
            }
        }
        self.close_seed_chooser(ctx);
        StartDecision::Start
    }

    /// ref: CloseSeedChooser (1088-1106) -- commit the bank to the packets and
    /// hand control back to the cutscene. The caller applies the returned
    /// slots to its SeedBank (SetPacketType + refresh carry-over) and runs
    /// CutScene::EndSeedChooser.
    pub fn close_seed_chooser(&mut self, ctx: &mut dyn ChooserContext) -> Vec<BankSlot> {
        let mut slots = Vec::new();
        for index in 0..ctx.num_packets() {
            let seed_type = self.find_seed_in_bank(ctx, index);
            if seed_type == SeedType::SeedNone {
                // The C++ indexes mChosenSeeds[SEED_NONE] here, which is the
                // last slot of the array; that state is impossible on a full
                // bank, so we record it as SEED_NONE instead of panicking.
                slots.push(BankSlot {
                    index,
                    seed_type: SeedType::SeedNone,
                    imitater_type: SeedType::SeedNone,
                    refreshing: false,
                    refresh_counter: 0,
                });
                continue;
            }
            let cs = &self.chosen_seeds[seed_type as usize];
            slots.push(BankSlot {
                index,
                seed_type,
                imitater_type: cs.imitater_type,
                refreshing: cs.refreshing,
                refresh_counter: cs.refresh_counter,
            });
        }
        slots
    }

    /// ref: PickRandomSeeds (700-720) -- the cheat "(Debug Play)" path.
    pub fn pick_random_seeds(&mut self, ctx: &mut dyn ChooserContext) {
        let available = ctx.seeds_available();
        let mut index = self.seeds_in_bank;
        while index < ctx.num_packets() {
            // ref: 704-706 -- rejection sampling; the loop can spin forever in
            // the C++ when no candidate remains, same as here.
            let mut seed;
            loop {
                seed = seed_type_from_index(ctx.rand_below(available));
                if ctx.has_seed_type(seed)
                    && seed != SeedType::SeedImitater
                    && self.chosen_seeds[seed as usize].seed_state == ChosenSeedState::SeedInChooser
                {
                    break;
                }
            }
            let (end_x, end_y) = self.seed_position_in_bank(ctx, index);
            let cs = &mut self.chosen_seeds[seed as usize];
            cs.time_start_motion = 0;
            cs.time_end_motion = 0;
            cs.start_x = cs.x;
            cs.start_y = cs.y;
            cs.end_x = end_x;
            cs.end_y = end_y;
            cs.seed_state = ChosenSeedState::SeedInBank;
            cs.seed_index_in_bank = index;
            self.seeds_in_bank += 1;
            index += 1;
        }
        // ref: 717-718 -- snap every flier
        let all: Vec<SeedType> = self
            .chosen_seeds
            .iter()
            .filter(|cs| {
                cs.seed_state == ChosenSeedState::SeedFlyingToBank
                    || cs.seed_state == ChosenSeedState::SeedFlyingToChooser
            })
            .map(|cs| cs.seed_type)
            .collect();
        for seed in all {
            self.land_flying_seed(ctx, seed);
        }
        self.close_seed_chooser(ctx);
    }
}

/// ref: the eight CheckSeedUpgrade pairs (687-694)
const UPGRADE_PAIRS: [(SeedType, SeedType); 8] = [
    (SeedType::SeedGatlingpea, SeedType::SeedRepeater),
    (SeedType::SeedWintermelon, SeedType::SeedMelonpult),
    (SeedType::SeedTwinsunflower, SeedType::SeedSunflower),
    (SeedType::SeedSpikerock, SeedType::SeedSpikeweed),
    (SeedType::SeedCobcannon, SeedType::SeedKernelpult),
    (SeedType::SeedGoldMagnet, SeedType::SeedMagnetshroom),
    (SeedType::SeedGloomshroom, SeedType::SeedFumeshroom),
    (SeedType::SeedCattail, SeedType::SeedLilypad),
];

/// What on_start_button decided.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StartDecision {
    /// the bank is committed; slide the chooser away
    Start,
    /// a warning was declined; stay in the chooser
    Stay,
}

impl SeedChooserScreen {
    /// ref: Update (513-553) -- one frame of the chooser.
    ///
    /// The tooltip (`show_tool_tip`) is a separate call in this port, so the
    /// C++ Update's mouse-in/active reads travel with it instead.
    pub fn update(
        &mut self,
        ctx: &mut dyn ChooserContext,
        responses: &mut dyn ChooserResponses,
        dialog_count: i32,
    ) -> ViewLawnAction {
        self.seed_chooser_age += 1;
        self.tool_tip.update();

        // ref: 523-540 -- advance the flying seeds along their curves
        let age = self.seed_chooser_age;
        for cs in self.chooser_seeds_mut() {
            if !ctx.has_seed_type(cs.seed_type) {
                continue;
            }
            if cs.seed_state == ChosenSeedState::SeedFlyingToBank
                || cs.seed_state == ChosenSeedState::SeedFlyingToChooser
            {
                let (t0, t1) = (cs.time_start_motion, cs.time_end_motion);
                let (sx, sy) = (cs.start_x, cs.start_y);
                let (ex, ey) = (cs.end_x, cs.end_y);
                cs.x = animate_curve(
                    t0,
                    t1,
                    age,
                    sx,
                    ex,
                    pvz_core::enums::PvzpCurves::CurveEaseInOut,
                );
                cs.y = animate_curve(
                    t0,
                    t1,
                    age,
                    sy,
                    ey,
                    pvz_core::enums::PvzpCurves::CurveEaseInOut,
                );
            }
        }
        // ref: 534-537 -- land after the integrator tick, seed types resolved
        // separately to appease the borrow checker (same order as the C++)
        let mut landed = Vec::new();
        for cs in self.chooser_seeds() {
            if (cs.seed_state == ChosenSeedState::SeedFlyingToBank
                || cs.seed_state == ChosenSeedState::SeedFlyingToChooser)
                && ctx.has_seed_type(cs.seed_type)
                && self.seed_chooser_age >= cs.time_end_motion
            {
                landed.push(cs.seed_type);
            }
        }
        for seed in landed {
            self.land_flying_seed(ctx, seed);
        }

        // ref: 505-511 -- cursor refresh (the C++ checks dialogs first)
        if dialog_count == 0 {
            let hand = self.wants_hand_cursor(ctx, self.last_mouse_x, self.last_mouse_y);
            responses.set_cursor(hand);
        }

        // button hover state from the last mouse position
        self.refresh_button_hover(ctx);

        // ref: 550 -- the ViewLawn pan; the advice show/clear rides on the
        // returned action instead of direct board calls
        self.update_view_lawn(ctx)
    }

    /// ref: UpdateCursor (494-511) -- the hand shows over a pickable packet or
    /// any live button, and never during the lawn view. A banked packet Dave
    /// picked himself is not pickable, so it keeps the arrow.
    pub fn wants_hand_cursor(&self, ctx: &dyn ChooserContext, x: i32, y: i32) -> bool {
        if !self.mouse_visible || self.choose_state == SeedChooserState::ChooseViewLawn {
            return false;
        }
        let mut seed = self.seed_hit_test(ctx, x, y);
        if seed != SeedType::SeedNone {
            let cs = &self.chosen_seeds[seed as usize];
            if cs.seed_state == ChosenSeedState::SeedInBank && cs.crazy_dave_picked {
                seed = SeedType::SeedNone;
            }
        }
        (seed != SeedType::SeedNone && !self.seed_not_allowed_to_pick(ctx, seed))
            || self.is_over_any_button(x, y)
    }

    fn is_over_any_button(&self, x: i32, y: i32) -> bool {
        self.random_button.is_mouse_over_at(x, y)
            || self.view_lawn_button.is_mouse_over_at(x, y)
            || self.almanac_button.is_mouse_over_at(x, y)
            || self.imitater_button.is_mouse_over_at(x, y)
            || self.store_button.is_mouse_over_at(x, y)
            || self.menu_button.is_mouse_over_at(x, y)
            || self.start_button.is_mouse_over_at(x, y)
    }

    /// Recompute mIsOver for every button from the stored mouse position.
    /// Chooser-local coordinates (the buttons live in the chooser frame).
    /// // ref: GameButton::Update (249-262) -> IsMouseOver (229-247) -- a
    /// disabled or hidden button never reports the pointer, so its hover art
    /// and glow stay off, and mIsDown only latches on the held button.
    fn refresh_button_hover(&mut self, _ctx: &dyn ChooserContext) {
        let (x, y) = (self.last_mouse_x, self.last_mouse_y);
        let held = self.mouse_held;
        for b in [
            &mut self.start_button,
            &mut self.menu_button,
            &mut self.random_button,
            &mut self.view_lawn_button,
            &mut self.almanac_button,
            &mut self.store_button,
            &mut self.imitater_button,
        ] {
            b.is_over = b.contains(x, y) && !b.no_draw && !b.disabled;
            b.is_down = held && b.is_over;
        }
    }

    /// ref: UpdateViewLawn (433-464) -- the board peek animation.
    pub fn update_view_lawn(&mut self, ctx: &dyn ChooserContext) -> ViewLawnAction {
        if self.choose_state != SeedChooserState::ChooseViewLawn {
            return ViewLawnAction::None;
        }
        self.view_lawn_time += 1;
        let mut action = ViewLawnAction::None;
        if self.view_lawn_time == 100 {
            action = ViewLawnAction::ShowAdvice;
        } else if self.view_lawn_time == 251 {
            // ref: 438 -- clamp so the hold phase never ends by itself
            self.view_lawn_time = 250;
        }

        let board_x = BOARD_IMAGE_WIDTH_OFFSET - ctx.app_width();
        let chooser_y = SEED_CHOOSER_OFFSET_Y - SEED_CHOOSER_BACKGROUND_HEIGHT;
        if self.view_lawn_time <= 100 {
            self.board_offset_x = -animate_curve(
                0,
                100,
                self.view_lawn_time,
                board_x,
                0,
                pvz_core::enums::PvzpCurves::CurveEaseInOut,
            );
            self.y = animate_curve(
                0,
                40,
                self.view_lawn_time,
                chooser_y,
                SEED_CHOOSER_OFFSET_Y,
                pvz_core::enums::PvzpCurves::CurveEaseInOut,
            );
        } else if self.view_lawn_time <= 250 {
            self.board_offset_x = 0;
            self.y = SEED_CHOOSER_OFFSET_Y;
        } else if self.view_lawn_time <= 350 {
            // ref: 454 -- ClearAdvice runs every frame of the slide-back
            action = ViewLawnAction::ClearAdvice;
            self.board_offset_x = -animate_curve(
                250,
                350,
                self.view_lawn_time,
                0,
                board_x,
                pvz_core::enums::PvzpCurves::CurveEaseInOut,
            );
            self.y = animate_curve(
                310,
                350,
                self.view_lawn_time,
                SEED_CHOOSER_OFFSET_Y,
                chooser_y,
                pvz_core::enums::PvzpCurves::CurveEaseInOut,
            );
        } else {
            self.choose_state = SeedChooserState::ChooseNormal;
            self.view_lawn_time = 0;
            self.menu_button.disabled = false;
        }
        action
    }

    /// ref: CancelLawnView (946-949) -- clicking/space during the hold phase
    /// jumps to the slide-back.
    pub fn cancel_lawn_view(&mut self) {
        if self.choose_state == SeedChooserState::ChooseViewLawn
            && self.view_lawn_time > 100
            && self.view_lawn_time <= 250
        {
            self.view_lawn_time = 251;
        }
    }

    /// ref: RemoveToolTip (940-944) -- note the C++ stores SEED_NONE here,
    /// not -1; both are -1 in the enum so the two spellings agree.
    pub fn remove_tool_tip(&mut self) {
        self.tool_tip.visible = false;
        self.tool_tip_seed = -1;
    }

    /// ref: ShowToolTip (853-938)
    ///
    /// `fonts` supplies text metrics for sizing; `name_of`/`tooltip_of`
    /// resolve the localized plant names and descriptions (the C++ calls
    /// Plant::GetNameString / Plant::GetToolTip directly) and `strings`
    /// translates the `[WARNING]` keys the C++ hands to SetWarningText, which
    /// translates internally.
    #[allow(clippy::too_many_arguments)]
    pub fn show_tool_tip(
        &mut self,
        ctx: &dyn ChooserContext,
        mouse_in: bool,
        app_active: bool,
        dialog_count: i32,
        fonts: &dyn crate::tooltip::FontMetrics,
        name_of: &dyn Fn(SeedType, SeedType) -> String,
        tooltip_of: &dyn Fn(SeedType) -> String,
        strings: &dyn Fn(&str) -> String,
    ) {
        if !mouse_in
            || !app_active
            || dialog_count > 0
            || self.choose_state == SeedChooserState::ChooseViewLawn
        {
            self.remove_tool_tip();
        } else if self.seeds_in_flight <= 0 {
            if self.imitater_button.is_mouse_over() && self.mouse_visible {
                self.tool_tip
                    .set_label(&tooltip_of(SeedType::SeedImitater), fonts);
                self.tool_tip
                    .set_title(&name_of(SeedType::SeedImitater, SeedType::SeedNone), fonts);
                self.tool_tip.set_warning_text("", fonts);
                self.tool_tip.x =
                    (SEED_PACKET_WIDTH - self.tool_tip.width) / 2 + self.imitater_button.x;
                self.tool_tip.y = self.imitater_button.y - self.tool_tip.height;
                self.tool_tip.visible = true;
            } else {
                let seed = self.seed_hit_test(ctx, self.last_mouse_x, self.last_mouse_y);
                if seed == SeedType::SeedNone {
                    self.remove_tool_tip();
                } else if seed as i32 != self.tool_tip_seed {
                    self.remove_tool_tip();
                    let cs = &self.chosen_seeds[seed as usize];
                    let rec_flags = self.seed_not_recommended_to_pick(ctx, seed);
                    // ref: 882-908 -- the warning keys, translated the way
                    // SetWarningText does inside the C++ widget
                    let warning = if self.seed_not_allowed_to_pick(ctx, seed) {
                        "[NOT_ALLOWED_ON_THIS_LEVEL]"
                    } else if self.seed_not_allowed_during_trial(ctx, seed) {
                        "[FULL_VERSION_ONLY]"
                    } else if cs.seed_state == ChosenSeedState::SeedInBank && cs.crazy_dave_picked {
                        "[CRAZY_DAVE_WANTS]"
                    } else if rec_flags != 0 {
                        if rec_flags & (1 << not_recommended_nocturnal()) != 0 {
                            "[NOCTURNAL_WARNING]"
                        } else {
                            "[NOT_RECOMMENDED_FOR_LEVEL]"
                        }
                    } else {
                        ""
                    };
                    self.tool_tip.set_warning_text(&strings(warning), fonts);

                    if seed == SeedType::SeedImitater {
                        let imitater_type = cs.imitater_type;
                        self.tool_tip
                            .set_title(&name_of(seed, imitater_type), fonts);
                        self.tool_tip.set_label(&tooltip_of(imitater_type), fonts);
                    } else {
                        self.tool_tip
                            .set_title(&name_of(seed, SeedType::SeedNone), fonts);
                        self.tool_tip.set_label(&tooltip_of(seed), fonts);
                    }

                    let (seed_x, seed_y) = if cs.seed_state == ChosenSeedState::SeedInBank {
                        self.seed_position_in_bank(ctx, cs.seed_index_in_bank)
                    } else {
                        self.seed_position_in_chooser(ctx, seed as i32)
                    };
                    self.tool_tip.x = ((SEED_PACKET_WIDTH - self.tool_tip.width) / 2 + seed_x)
                        .clamp(0, BOARD_WIDTH - self.tool_tip.width);
                    self.tool_tip.y = seed_y + 70;
                    self.tool_tip.visible = true;
                    self.tool_tip_seed = seed as i32;
                }
            }
        }
    }
}

impl ChooserButton {
    fn is_mouse_over_at(&self, x: i32, y: i32) -> bool {
        self.contains(x, y) && !self.no_draw && !self.disabled
    }
}

impl SeedChooserScreen {
    /// ref: MouseDown (976-1070) -- the whole click routing, minus the
    /// zombie-almanac side quest (the caller handles board zombies before
    /// delegating, or reports it through `zombie_clicked`).
    pub fn mouse_down(
        &mut self,
        ctx: &mut dyn ChooserContext,
        responses: &mut dyn ChooserResponses,
        x: i32,
        y: i32,
    ) -> MouseDownResult {
        // ref: 980-986 -- clicking anywhere snaps the fliers
        if self.seeds_in_flight > 0 {
            let flying: Vec<SeedType> = self
                .chosen_seeds
                .iter()
                .filter(|cs| {
                    cs.seed_state == ChosenSeedState::SeedFlyingToBank
                        || cs.seed_state == ChosenSeedState::SeedFlyingToChooser
                })
                .map(|cs| cs.seed_type)
                .collect();
            for seed in flying {
                self.land_flying_seed(ctx, seed);
            }
        }

        if self.choose_state == SeedChooserState::ChooseViewLawn {
            // ref: 988-991
            self.cancel_lawn_view();
            return MouseDownResult::Handled;
        }
        if self.random_button.is_mouse_over_at(x, y) {
            responses.play_sound(ChooserSound::Tap);
            self.button_depress(ctx, responses, ChooserButtonId::Random);
            return MouseDownResult::Handled;
        }
        if self.view_lawn_button.is_mouse_over_at(x, y) {
            responses.play_sound(ChooserSound::Tap);
            self.button_depress(ctx, responses, ChooserButtonId::ViewLawn);
            return MouseDownResult::Handled;
        }
        if self.menu_button.is_mouse_over_at(x, y) {
            // ref: 1002-1005 -- the sound only; the depression happens on
            // MouseUp like every stone button
            responses.play_sound(ChooserSound::GraveButton);
            return MouseDownResult::Handled;
        }
        if self.start_button.is_mouse_over_at(x, y)
            || self.almanac_button.is_mouse_over_at(x, y)
            || self.store_button.is_mouse_over_at(x, y)
        {
            responses.play_sound(ChooserSound::Tap);
            return MouseDownResult::Handled;
        }
        if self.imitater_button.is_mouse_over_at(x, y) {
            // ref: 1010-1020 -- only while the bank still has room
            if self.seeds_in_bank != ctx.num_packets() {
                responses.play_sound(ChooserSound::Tap);
                responses.open_imitater_dialog();
                return MouseDownResult::Handled;
            }
            return MouseDownResult::Handled;
        }

        // ref: 1035-1069 -- the packet grid itself
        let seed = self.seed_hit_test(ctx, x, y);
        if seed != SeedType::SeedNone && !self.seed_not_allowed_to_pick(ctx, seed) {
            if self.seed_not_allowed_during_trial(ctx, seed) {
                // ref: 1038-1052
                responses.play_sound(ChooserSound::Tap);
                if responses.full_version_prompt() {
                    return MouseDownResult::BackToMain;
                }
            } else {
                let state = self.chosen_seeds[seed as usize].seed_state;
                if state == ChosenSeedState::SeedInBank {
                    if self.chosen_seeds[seed as usize].crazy_dave_picked {
                        // ref: 1058-1062 -- Dave's seeds refuse to leave
                        responses.play_sound(ChooserSound::Buzzer);
                        self.tool_tip.flash_warning();
                    } else {
                        self.clicked_seed_in_bank(ctx, seed, responses);
                    }
                } else if state == ChosenSeedState::SeedInChooser {
                    self.clicked_seed_in_chooser(ctx, seed, responses);
                }
            }
        }
        MouseDownResult::Handled
    }

    /// ref: MouseUp (951-960) -- stone-style buttons depress on release.
    pub fn mouse_up(
        &mut self,
        ctx: &mut dyn ChooserContext,
        responses: &mut dyn ChooserResponses,
        x: i32,
        y: i32,
    ) -> ButtonDepressResult {
        if self.menu_button.is_mouse_over_at(x, y) {
            self.button_depress(ctx, responses, ChooserButtonId::Menu)
        } else if self.start_button.is_mouse_over_at(x, y) {
            self.button_depress(ctx, responses, ChooserButtonId::Start)
        } else if self.almanac_button.is_mouse_over_at(x, y) {
            self.button_depress(ctx, responses, ChooserButtonId::Almanac)
        } else if self.store_button.is_mouse_over_at(x, y) {
            self.button_depress(ctx, responses, ChooserButtonId::Store)
        } else {
            ButtonDepressResult::Ignored
        }
    }

    /// ref: ButtonDepress (722-764)
    pub fn button_depress(
        &mut self,
        ctx: &mut dyn ChooserContext,
        responses: &mut dyn ChooserResponses,
        id: ChooserButtonId,
    ) -> ButtonDepressResult {
        // ref: 724 -- fliers, the lawn view and a hidden pointer block
        // everything (the C++ also gates on mMouseVisible)
        if self.seeds_in_flight > 0
            || self.choose_state == SeedChooserState::ChooseViewLawn
            || !self.mouse_visible
        {
            return ButtonDepressResult::Ignored;
        }
        match id {
            ChooserButtonId::ViewLawn => {
                self.choose_state = SeedChooserState::ChooseViewLawn;
                self.menu_button.disabled = true;
                self.view_lawn_time = 0;
                ButtonDepressResult::Handled
            }
            ChooserButtonId::Almanac => {
                responses.open_almanac();
                ButtonDepressResult::Handled
            }
            ChooserButtonId::Store => {
                let go_to_tree = responses.open_store();
                ButtonDepressResult::Store {
                    go_to_tree_now: go_to_tree,
                }
            }
            ChooserButtonId::Menu => {
                self.menu_button.is_over = false;
                self.menu_button.is_down = false;
                responses.open_options();
                ButtonDepressResult::Handled
            }
            ChooserButtonId::Start if ctx.seeds_available() >= ctx.num_packets() => {
                self.on_start_button(ctx, responses).into()
            }
            ChooserButtonId::Random if ctx.seeds_available() >= ctx.num_packets() => {
                self.pick_random_seeds(ctx);
                ButtonDepressResult::Start
            }
            _ => ButtonDepressResult::Ignored,
        }
    }

    /// ref: KeyDown (1108-1120) -- keys are the raw scan codes.
    pub fn key_down(
        &mut self,
        ctx: &mut dyn ChooserContext,
        responses: &mut dyn ChooserResponses,
        key: u32,
    ) -> KeyActionResult {
        const KEYCODE_SPACE: u32 = 0x20;
        const KEYCODE_RETURN: u32 = 0x0D;
        const KEYCODE_ESCAPE: u32 = 0x1B;
        if self.choose_state == SeedChooserState::ChooseViewLawn
            && (key == KEYCODE_SPACE || key == KEYCODE_RETURN || key == KEYCODE_ESCAPE)
        {
            self.cancel_lawn_view();
            return KeyActionResult::Handled;
        }
        if key == KEYCODE_ESCAPE {
            self.button_depress(ctx, responses, ChooserButtonId::Menu);
            return KeyActionResult::Handled;
        }
        KeyActionResult::PassThrough
    }

    /// ref: UpdateAfterPurchase (1127-1144) -- re-layout after the store
    /// changed the packet count, then re-derive the start button.
    pub fn update_after_purchase(&mut self, ctx: &mut dyn ChooserContext) {
        let layout: Vec<(SeedType, (i32, i32))> = self
            .chooser_seeds()
            .iter()
            .filter_map(|cs| match cs.seed_state {
                ChosenSeedState::SeedInBank => {
                    let pos = self.seed_position_in_bank(ctx, cs.seed_index_in_bank);
                    Some((cs.seed_type, pos))
                }
                ChosenSeedState::SeedInChooser => {
                    let pos = self.seed_position_in_chooser(ctx, cs.seed_type as i32);
                    Some((cs.seed_type, pos))
                }
                _ => None,
            })
            .collect();
        for cs in &mut self.chosen_seeds {
            let Some((_, (x, y))) = layout.iter().find(|(s, _)| *s == cs.seed_type) else {
                continue;
            };
            cs.x = *x;
            cs.y = *y;
            cs.start_x = cs.x;
            cs.start_y = cs.y;
            cs.end_x = cs.x;
            cs.end_y = cs.y;
        }
        self.enable_start_button(self.seeds_in_bank == ctx.num_packets());
        self.update_imitater_button(ctx);
    }

    /// The Imitater dialog picked a mimic: install it and fly it to the bank.
    /// // ref: ImitaterDialog::MouseDown (ImitaterDialog.cpp:164-186)
    pub fn imitater_dialog_picked(
        &mut self,
        ctx: &mut dyn ChooserContext,
        responses: &mut dyn ChooserResponses,
        mimic: SeedType,
    ) {
        let imitater = &mut self.chosen_seeds[SeedType::SeedImitater as usize];
        imitater.seed_state = ChosenSeedState::SeedInChooser;
        imitater.imitater_type = mimic;
        imitater.x = self.imitater_button.x;
        imitater.y = self.imitater_button.y;
        // ClickedSeedInChooser reads seed_type == Imitater's index
        let seed = SeedType::SeedImitater;
        self.clicked_seed_in_chooser(ctx, seed, responses);
        self.update_imitater_button(ctx);
    }
}

/// ref: the SeedChooserScreen_* button ids (SeedChooserScreen.h:14-22)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChooserButtonId {
    Start,
    Random,
    ViewLawn,
    Almanac,
    Menu,
    Store,
    Imitater,
}

/// What mouse_down wants the shell to know.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MouseDownResult {
    Handled,
    /// the trial prompt said "get the full version"
    BackToMain,
}

/// What button_depress wants the shell to know.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonDepressResult {
    Handled,
    Ignored,
    /// the chooser closed (Start or Random committed the bank)
    Start,
    /// the store ran; its "go to tree" answer rides along
    Store {
        go_to_tree_now: bool,
    },
}

impl From<StartDecision> for ButtonDepressResult {
    fn from(d: StartDecision) -> Self {
        match d {
            StartDecision::Start => ButtonDepressResult::Start,
            StartDecision::Stay => ButtonDepressResult::Handled,
        }
    }
}

/// What key_down wants the shell to know.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyActionResult {
    Handled,
    /// neither the lawn view nor ESC: the board's own typing check runs
    PassThrough,
}

// =====================================================================
// Draw -- layout-level draw ops for the headless renderer
// =====================================================================

/// What a seed packet on the chooser should look like when drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SeedDraw {
    /// the grey placeholder silhouette in the chooser grid or bank
    Silhouette { x: i32, y: i32 },
    /// a real packet; grayness 115 marks not-recommended/trial seeds
    Packet {
        x: i32,
        y: i32,
        seed_type: SeedType,
        imitater_type: SeedType,
        grayness: i32,
    },
}

impl SeedChooserScreen {
    /// ref: Draw (335-431) -- the packet layout the renderer paints.
    ///
    /// `has_background_and_packets` mirrors the two early-outs: no chooser at
    /// all before the cutscene preloads and on levels without a chooser.
    pub fn collect_draws(&self, ctx: &dyn ChooserContext) -> Vec<SeedDraw> {
        let mut draws = Vec::new();
        if !ctx.choose_seeds_on_current_level() || ctx.is_before_preloading() {
            return draws;
        }

        // ref: 352-374 -- the chooser grid
        let num_seeds = if self.has7rows(ctx) { 48 } else { 40 };
        for seed_index in 0..num_seeds {
            let seed = seed_type_from_index(seed_index);
            if seed == SeedType::SeedImitater {
                continue;
            }
            let (x, y) = self.seed_position_in_chooser(ctx, seed_index);
            if ctx.has_seed_type(seed) {
                let cs = &self.chosen_seeds[seed_index as usize];
                if cs.seed_state != ChosenSeedState::SeedInChooser {
                    draws.push(SeedDraw::Packet {
                        x,
                        y,
                        seed_type: seed,
                        imitater_type: SeedType::SeedNone,
                        grayness: 55,
                    });
                }
            } else {
                draws.push(SeedDraw::Silhouette { x, y });
            }
        }

        // ref: 376-385 -- empty bank slots keep their silhouettes
        let num_packets = ctx.num_packets();
        for index in 0..num_packets {
            if self.find_seed_in_bank(ctx, index) == SeedType::SeedNone {
                let (x, y) = self.seed_position_in_bank(ctx, index);
                draws.push(SeedDraw::Silhouette { x, y });
            }
        }

        // ref: 387-408 -- visible packets (chooser, bank, grayed)
        for cs in self.chooser_seeds() {
            let state = cs.seed_state;
            if !ctx.has_seed_type(cs.seed_type)
                || state == ChosenSeedState::SeedFlyingToBank
                || state == ChosenSeedState::SeedFlyingToChooser
                || state == ChosenSeedState::SeedPacketHidden
                || (state != ChosenSeedState::SeedInChooser && !ctx.is_seed_choosing())
            {
                continue;
            }
            let grayed = ((self.seed_not_recommended_to_pick(ctx, cs.seed_type) != 0
                || self.seed_not_allowed_to_pick(ctx, cs.seed_type))
                && state == ChosenSeedState::SeedInChooser)
                || self.seed_not_allowed_during_trial(ctx, cs.seed_type);
            let (mut x, mut y) = (cs.x, cs.y);
            if state == ChosenSeedState::SeedInBank {
                let (sx, sy) = ctx.screen_origin();
                x -= sx;
                y -= sy;
            }
            draws.push(SeedDraw::Packet {
                x,
                y,
                seed_type: cs.seed_type,
                imitater_type: cs.imitater_type,
                grayness: if grayed { 115 } else { 255 },
            });
        }

        // ref: 411-419 -- the flying packets on top
        for cs in self.chooser_seeds() {
            if ctx.has_seed_type(cs.seed_type)
                && (cs.seed_state == ChosenSeedState::SeedFlyingToBank
                    || cs.seed_state == ChosenSeedState::SeedFlyingToChooser)
            {
                draws.push(SeedDraw::Packet {
                    x: cs.x,
                    y: cs.y,
                    seed_type: cs.seed_type,
                    imitater_type: cs.imitater_type,
                    grayness: 255,
                });
            }
        }
        draws
    }
}
