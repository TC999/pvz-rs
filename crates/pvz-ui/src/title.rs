//! The title screen: logo fades, the loading bar, and the start button.
//!
//! Rewrite of `src/Lawn/Widget/TitleScreen.{h,cpp}`. The C++ class mixes four
//! concerns; this port keeps them separable so they can be tested headlessly:
//!
//! - `TitleState` / timing (the logo sequence),
//! - `LoadingBar` (the springy progress physics at TitleScreen.cpp:340-384),
//! - `TitleLayout` (where the button and bar sit, at each animation step),
//! - `TitleAction` (what pressing start means, returned to the caller instead
//!   of reaching into `LawnApp`).
//!
//! Loading progress is **passed in** rather than read from a loading thread, so
//! the whole state machine is deterministic. The C++ reads
//! `mApp->GetLoadingThreadProgress()`; the caller does that and forwards it.
//!
//! Three pieces of `TitleScreen::Update` reach outside the screen and are
//! therefore reported rather than performed:
//!
//! - the five bar triggers add one reanimation each and play a sample
//!   (`TitleAction::Sprout`, placement from [`sprout_layout`]),
//! - the loading thread's completion is noticed *inside* `Update` and either
//!   shows the start button or routes a remembered cheat key
//!   (`TitleAction::QuickLoad`),
//! - `MusicTitleScreenInit` on the first-draw transition, which the shell
//!   starts once.

use crate::event::{MouseButton, Outcome, UiEvent};
use crate::widget::{Canvas, Widget};
use pvz_core::curve::animate_curve_f32_time;
use pvz_core::enums::PvzpCurves;
use pvz_core::rect::Rect;

/// ref: enum TitleState (TitleScreen.h:33-39)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TitleState {
    WaitingForFirstDraw,
    PopcapLogo,
    PartnerLogo,
    Screen,
}

/// ref: the constants in the TitleScreen constructor (TitleScreen.cpp:41-45)
pub const TOTAL_BAR_WIDTH: f32 = 314.0;
pub const INITIAL_BAR_VELOCITY: f32 = 0.2;
/// ref: the bar tracks at y=650 at first, then settles at 529/534
pub const BAR_REST_Y: i32 = 529;
pub const BAR_APPROACH_Y: i32 = 534;
pub const BAR_START_Y: i32 = 650;
/// ref: the sprout trigger fractions (TitleScreen.cpp:445-451)
pub const BAR_TRIGGER_POINTS: [f32; 5] = [0.11, 0.32, 0.54, 0.72, 0.91];

/// The x the C++ adds to every sprout trigger.
///
/// // ref: TitleScreen.cpp:462 -- `float aPosX = aTriggerPoint[i] + 225.0f`.
/// This is a plain absolute screen offset, **not** an offset from the button
/// rect: the C++ derives the trigger from `mTotalBarWidth` alone and never
/// adds `mStartButton->mX`. On the shipped 800 px layout the dirt strip spans
/// 239..560, so the five triggers land at 259.5 / 325.5 / 394.6 / 451.1 /
/// 510.7 -- all on the grass, which is what the player sees.
pub const SPROUT_BASE_X: f32 = 225.0;

/// The y every sprout trigger sits at. // ref: TitleScreen.cpp:463
pub const SPROUT_BASE_Y: f32 = 511.0;

/// The dirt strip's offset from the button rect, and its shipped size.
///
/// // ref: TitleScreen.cpp:176-180 -- `aGrassY = mStartButton->mY - 17`, then
/// `DrawImage(IMAGE_LOADBAR_DIRT, aGrassX, aGrassY + 18)`. The strip therefore
/// starts one pixel *below* the button rect and is 7 px wider than the 314 px
/// bar, which is why the label is centred on the strip and not on the button.
pub const BAR_GRASS_OFFSET_Y: i32 = -17;
pub const BAR_DIRT_OFFSET_Y: i32 = 1;
/// ref: IMAGE_LOADBAR_DIRT is 321x53 in `main.pak`
pub const LOADBAR_DIRT_SHIPPED: (i32, i32) = (321, 53);

/// The resource ids the title screen draws.
/// // ref: the Sexy::IMAGE_* globals TitleScreen.cpp names
pub const IMAGE_TITLESCREEN: &str = "IMAGE_TITLESCREEN";
pub const IMAGE_PVZ_LOGO: &str = "IMAGE_PVZ_LOGO";
pub const IMAGE_POPCAP_LOGO: &str = "IMAGE_POPCAP_LOGO";
pub const IMAGE_PARTNER_LOGO: &str = "IMAGE_PARTNER_LOGO";
pub const IMAGE_LOADBAR_DIRT: &str = "IMAGE_LOADBAR_DIRT";
pub const IMAGE_LOADBAR_GRASS: &str = "IMAGE_LOADBAR_GRASS";
pub const IMAGE_REANIM_SODROLLCAP: &str = "IMAGE_REANIM_SODROLLCAP";
/// ref: DrawToPreload (TitleScreen.cpp:80-83) -- the off-screen shadow paint
pub const IMAGE_PLANTSHADOW: &str = "IMAGE_PLANTSHADOW";

/// ref: the start button's font (TitleScreen.cpp:300)
pub const FONT_START_BUTTON: &str = "FONT_BRIANNETOD16";

/// The hyperlink label's rest colour. // ref: mColor (TitleScreen.cpp:62)
pub const BUTTON_COLOR: u32 = 0xFF_DA_B8_21;
/// The hyperlink label's hover colour. // ref: mOverColor (TitleScreen.cpp:63)
pub const BUTTON_OVER_COLOR: u32 = 0xFF_FA_5A_0F;

/// The quick-load keys and where each one routes.
///
/// // ref: TitleScreen::Update's `mQuickLoadKey` ladder (TitleScreen.cpp:391-438)
/// -- keys are scanned while `mCheatKeys && mPlayerInfo` hold (KeyDown,
/// TitleScreen.cpp:548-551), remembered, and consumed the frame the loading
/// thread completes. Z = 0x5A is KEYCODE_ASCIIEND; the rest are the ASCII
/// codes the ladder compares against.
pub const QUICK_LOAD_ZEN: u32 = 0x5A;
pub const QUICK_LOAD_MENU: u32 = 0x4D; // 'M'
pub const QUICK_LOAD_SURVIVAL: u32 = 0x53; // 'S'
pub const QUICK_LOAD_CHALLENGE: u32 = 0x43; // 'C'
pub const QUICK_LOAD_UPSELL: u32 = 0x55; // 'U'
pub const QUICK_LOAD_INTRO: u32 = 0x49; // 'I'
pub const QUICK_LOAD_PUZZLE: u32 = 0x50; // 'P'
pub const QUICK_LOAD_CREDITS: u32 = 0x52; // 'R'
pub const QUICK_LOAD_ADVENTURE: u32 = 0x54; // 'T', gated on mCheatKeys

/// What the screen wants the application to do after an input.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TitleAction {
    /// nothing this frame
    None,
    /// ref: ButtonDepress(TitleScreen_Start) -> mApp->LoadingCompleted()
    Start,
    /// a load-bar sprout reached its trigger and should spawn
    Sprout { index: usize },
    /// a remembered quick-load key fired the moment the loading thread
    /// finished. The caller routes the destination the way the C++ ladder does.
    /// // ref: TitleScreen.cpp:386-438
    QuickLoad(QuickLoadDestination),
}

/// Where the quick-load ladder routes. // ref: TitleScreen.cpp:391-438
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuickLoadDestination {
    /// ref: 0x5A -- FastLoad(GAMEMODE_CHALLENGE_ZEN_GARDEN)
    ZenGarden,
    /// ref: 0x4D -- LoadingCompleted (the selector)
    Menu,
    /// ref: 0x53 -- LoadingCompleted + the survival page
    Survival,
    /// ref: 0x43 -- LoadingCompleted + the mini-game page
    Challenge,
    /// ref: 0x55 -- PreNewGame(GAMEMODE_UPSELL)
    Upsell,
    /// ref: 0x49 -- PreNewGame(GAMEMODE_INTRO)
    Intro,
    /// ref: 0x50 -- LoadingCompleted + the puzzle page
    Puzzle,
    /// ref: 0x52 -- ShowCreditScreen
    Credits,
    /// ref: 0x54 (mCheatKeys only) -- FastLoad(GAMEMODE_ADVENTURE)
    Adventure,
}

/// One sprout trigger's placement along the loading bar.
///
/// // ref: TitleScreen.cpp:457-491 -- the trigger index picks the reanimation
/// and the position is `aTriggerPoint[i] + 225`, y fixed at 511. Those are
/// **absolute screen** coordinates: `aTriggerPoint` is derived from
/// `mTotalBarWidth` alone, never from `mStartButton->mX`, so the sprout lands
/// on the grass strip (which starts at x=243 on an 800 px screen) rather than
/// sliding with the button. The middle sprouts are flipped/rescaled while the
/// fifth becomes the zombie head.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SproutLayout {
    /// screen x of the reanimation (offset and pull-left already applied)
    pub x: f32,
    /// screen y of the reanimation (the stretch rides 5 px higher)
    pub y: f32,
    /// REANIM_LOADBAR_SPROUT, except index 4 = REANIM_LOADBAR_ZOMBIEHEAD
    pub zombiehead: bool,
    /// the mirrored pair (indexes 1 and 3) flips horizontally
    pub flip_x: bool,
    /// the middle sprout (index 2) stretches 1.1 x 1.3
    pub stretch: bool,
    /// a flower sound always plays; the zombie head adds the groan
    pub zombie_sound: bool,
}

/// The C++ placement for one trigger index.
///
/// // ref: TitleScreen.cpp:462-480 (position) + 468-480 (the per-index tweaks)
///
/// The x is absolute: the C++ computes `aTriggerPoint[i] + 225.0f` where the
/// trigger is `mTotalBarWidth * fraction`, and 225 is the fixed distance from
/// the screen origin to the grass strip's left edge on the shipped 800 px
/// layout (the bar is drawn at `mStartButton->mX`, which the C++ centres on the
/// dirt image, landing at 243 - 18 = 225 in that space). Adding the button's x
/// on top of that double-counts the centring and pushes every sprout off the
/// right end of the grass.
pub fn sprout_layout(index: usize) -> SproutLayout {
    let fraction = BAR_TRIGGER_POINTS.get(index).copied().unwrap_or(0.0);
    let pos_x = TOTAL_BAR_WIDTH * fraction + SPROUT_BASE_X;
    let pos_y = SPROUT_BASE_Y;
    SproutLayout {
        x: if index == 4 { pos_x - 20.0 } else { pos_x },
        y: if index == 2 { pos_y - 5.0 } else { pos_y },
        zombiehead: index == 4,
        flip_x: index == 1 || index == 3,
        stretch: index == 2,
        zombie_sound: index == 4,
    }
}

/// The springy progress bar. // ref: TitleScreen.cpp:340-384
#[derive(Debug, Clone)]
pub struct LoadingBar {
    pub width: f32,
    pub total_width: f32,
    pub velocity: f32,
    pub start_progress: f32,
    pub prev_loading_percent: f32,
}

impl Default for LoadingBar {
    fn default() -> Self {
        Self {
            width: 0.0,
            total_width: TOTAL_BAR_WIDTH,
            velocity: INITIAL_BAR_VELOCITY,
            start_progress: 0.0,
            prev_loading_percent: 0.0,
        }
    }
}

impl LoadingBar {
    /// Refine the velocity target once, from the first real progress sample.
    /// // ref: the `mNeedToInit` block (TitleScreen.cpp:295-318)
    pub fn calibrate(&mut self, progress: f32, title_age: i32) {
        let estimated_total = if progress > 0.000_001 {
            title_age as f32 / progress
        } else {
            3000.0
        };
        let load_time = (estimated_total * (1.0 - progress)).clamp(100.0, 3000.0);
        self.velocity = self.total_width / load_time;
        self.start_progress = progress.min(0.9);
    }

    /// Advance one frame. `loading_complete` is the C++ `mLoadingThreadComplete`.
    ///
    /// Returns the sprout triggers crossed this frame.
    pub fn update(&mut self, progress: f32, loading_complete: bool) -> Vec<usize> {
        let prev_width = self.width;
        self.width += self.velocity;
        if !loading_complete {
            if self.width > self.total_width * 0.99 {
                self.width = self.total_width * 0.99;
            }
        } else if self.width > self.total_width {
            self.width = self.total_width;
        }

        let loading_percent = if (1.0 - self.start_progress).abs() < f32::EPSILON {
            1.0
        } else {
            (progress - self.start_progress) / (1.0 - self.start_progress)
        };

        if loading_percent > self.prev_loading_percent + 0.01 || loading_complete {
            let bar_width = animate_curve_f32_time(
                0.0,
                1.0,
                loading_percent,
                0.0,
                self.total_width,
                PvzpCurves::CurveEaseIn,
            );
            let diff = bar_width - self.width;
            let mut acceleration = animate_curve_f32_time(
                0.0,
                1.0,
                loading_percent,
                0.0001,
                0.00001,
                PvzpCurves::CurveLinear,
            );
            if loading_complete {
                acceleration = 0.0001;
            }
            self.velocity += diff * diff.abs() * acceleration;

            let min_velocity = animate_curve_f32_time(
                0.0,
                1.0,
                loading_percent,
                0.2,
                0.01,
                PvzpCurves::CurveLinear,
            );
            let max_velocity = 2.0;
            self.velocity = self.velocity.clamp(min_velocity, max_velocity);
            self.prev_loading_percent = loading_percent;
        }

        // sprout triggers crossed between prev_width and width
        BAR_TRIGGER_POINTS
            .iter()
            .enumerate()
            .filter(|(_, fraction)| {
                let point = self.total_width * **fraction;
                prev_width < point && self.width >= point
            })
            .map(|(index, _)| index)
            .collect()
    }

    /// The bar is full, so the label switches to "click to start".
    pub fn is_full(&self) -> bool {
        self.width >= self.total_width
    }
}

/// Where the start button sits during the drop-in animation.
/// // ref: TitleScreen.cpp:322-331
pub fn start_button_y(state_counter: i32) -> i32 {
    if state_counter > 10 {
        animate_curve_f32_time(
            60.0,
            10.0,
            state_counter as f32,
            BAR_START_Y as f32,
            BAR_APPROACH_Y as f32,
            PvzpCurves::CurveEaseIn,
        ) as i32
    } else {
        animate_curve_f32_time(
            10.0,
            0.0,
            state_counter as f32,
            BAR_APPROACH_Y as f32,
            BAR_REST_Y as f32,
            PvzpCurves::CurveBounce,
        ) as i32
    }
}

/// Where the PvZ logo sits as it drops in. // ref: TitleScreen.cpp:165-173
pub fn logo_y(state_counter: i32) -> i32 {
    if state_counter > 60 {
        animate_curve_f32_time(
            100.0,
            60.0,
            state_counter as f32,
            -150.0,
            10.0,
            PvzpCurves::CurveEaseIn,
        ) as i32
    } else {
        animate_curve_f32_time(
            60.0,
            50.0,
            state_counter as f32,
            10.0,
            15.0,
            PvzpCurves::CurveBounce,
        ) as i32
    }
}

/// The whole title screen state machine.
#[derive(Debug, Clone)]
pub struct TitleScreen {
    pub bounds: Rect,
    pub title_state: TitleState,
    pub state_counter: i32,
    pub state_duration: i32,
    pub title_age: i32,
    pub bar: LoadingBar,
    /// ref: mDisplayPartnerLogo — from settings, default false
    pub display_partner_logo: bool,
    /// ref: mDrawnYet — the timers do not start before the first paint
    pub drawn_yet: bool,
    /// ref: mNeedToInit — the one-shot calibration flag
    pub need_to_init: bool,
    /// ref: mLoaderScreenIsLoaded
    pub loader_screen_loaded: bool,
    /// ref: mLoadingThreadComplete
    pub loading_complete: bool,
    /// ref: mStartButton, as a rect plus its label
    pub button: Rect,
    pub button_label: String,
    pub button_visible: bool,
    pub button_enabled: bool,
    /// ref: `mStartButton->mIsOver` -- the pointer rests on the button, so the
    /// label paints `mOverColor` instead of `mColor`
    pub button_over: bool,
    /// ref: mQuickLoadKey -- the cheat key remembered from KeyDown, 0 = none
    /// (the C++ uses KEYCODE_UNKNOWN, KeyCodes.h:36)
    pub quick_load_key: u32,
    /// ref: `mApp->mCheatKeys && mApp->mPlayerInfo` -- KeyDown only remembers a
    /// quick-load key while both hold; the adventure quick-load additionally
    /// checks it in the ladder (TitleScreen.cpp:435).
    pub cheat_keys_enabled: bool,
    /// Measured image sizes, so the port can centre the logos and size the bar
    /// the way the C++ reads `IMAGE_*->mWidth/mHeight`. The app fills these in
    /// once the catalog is loaded; the defaults keep the headless tests honest.
    pub popcap_logo_size: (i32, i32),
    pub partner_logo_size: (i32, i32),
    pub pvz_logo_size: (i32, i32),
    /// The dirt strip the start label is centred on (see `label_position`).
    pub loadbar_dirt_size: (i32, i32),
    pub loadbar_grass_size: (i32, i32),
    pub sodroll_size: (i32, i32),
}

impl TitleScreen {
    /// ref: TitleScreen::TitleScreen (TitleScreen.cpp:39-67)
    pub fn new(bounds: Rect, display_partner_logo: bool) -> Self {
        Self {
            bounds,
            title_state: TitleState::WaitingForFirstDraw,
            state_counter: 0,
            state_duration: 0,
            title_age: 0,
            bar: LoadingBar::default(),
            display_partner_logo,
            drawn_yet: false,
            need_to_init: true,
            loader_screen_loaded: false,
            loading_complete: false,
            button: Rect::new((bounds.width - 314) / 2, BAR_START_Y, 314, 50),
            button_label: "[LOADING]".to_string(),
            button_visible: false,
            button_enabled: false,
            button_over: false,
            // ref: KeyCodes.h:36 -- KEYCODE_UNKNOWN
            quick_load_key: 0,
            cheat_keys_enabled: false,
            // ref: the sizes the C++ reads off the loaded images; the real
            // numbers arrive from the image catalog at startup
            popcap_logo_size: (0, 0),
            partner_logo_size: (0, 0),
            pvz_logo_size: (0, 0),
            loadbar_dirt_size: LOADBAR_DIRT_SHIPPED,
            loadbar_grass_size: (0, 0),
            sodroll_size: (0, 0),
        }
    }

    /// Record the measured image sizes the draw path centres and clips with.
    pub fn set_image_sizes(
        &mut self,
        popcap: (i32, i32),
        partner: (i32, i32),
        pvz_logo: (i32, i32),
        loadbar_dirt: (i32, i32),
        loadbar_grass: (i32, i32),
        sodroll: (i32, i32),
    ) {
        self.popcap_logo_size = popcap;
        self.partner_logo_size = partner;
        self.pvz_logo_size = pvz_logo;
        if loadbar_dirt.0 > 0 && loadbar_dirt.1 > 0 {
            self.loadbar_dirt_size = loadbar_dirt;
        }
        self.loadbar_grass_size = loadbar_grass;
        self.sodroll_size = sodroll;
    }

    /// The dirt strip's size, falling back to the shipped art before the loader
    /// has measured the real image.
    pub fn dirt_size(&self) -> (i32, i32) {
        if self.loadbar_dirt_size.0 > 0 && self.loadbar_dirt_size.1 > 0 {
            self.loadbar_dirt_size
        } else {
            LOADBAR_DIRT_SHIPPED
        }
    }

    /// Where the start-button label's baseline and left edge sit, relative to
    /// the screen origin.
    ///
    /// // ref: HyperlinkWidget::Draw (HyperlinkWidget.cpp:51-52) -- the C++
    /// centres the label inside the button rect with
    /// `(mWidth - StringWidth) / 2` and `(mHeight + GetAscent()) / 2 - 1`.
    /// The port centres on the **dirt strip** the player actually sees: the
    /// strip is drawn at `button.x`, one pixel below `button.y`, and is 7 px
    /// wider than the 314 px bar, so centring on the button rect would leave
    /// the text a few pixels left of the strip's middle.
    ///
    /// `text_width` comes from `Canvas::text_width`, `ascent` from
    /// `Canvas::font_ascent` and `line_height` from `Canvas::font_line_height`,
    /// so the caller must have set the label's font first.
    ///
    /// The baseline is picked so the whole glyph box -- `ascent` above the
    /// baseline, `line_height - ascent` below it -- straddles the strip's middle.
    /// The C++ formula only budgets for the ascent, which parks the descender
    /// below the strip's centre line; centring the full box is what puts the
    /// text in the *middle* of the dirt rather than a few pixels under it.
    pub fn label_position(&self, text_width: i32, ascent: i32, line_height: i32) -> (i32, i32) {
        let (dirt_w, dirt_h) = self.dirt_size();
        let dirt_x = self.button.x;
        let dirt_y = self.button.y + BAR_DIRT_OFFSET_Y;
        let x = dirt_x + (dirt_w - text_width) / 2;
        // baseline = middle - half the box + the part above the baseline
        let y = dirt_y + dirt_h / 2 - line_height / 2 + ascent;
        (x, y)
    }

    /// Called by the renderer the first time the screen is painted.
    /// // ref: mDrawnYet in Draw (TitleScreen.cpp:94-98)
    pub fn mark_drawn(&mut self) {
        self.drawn_yet = true;
    }

    /// Advance one frame. `progress` is the caller's loading progress in 0..=1.
    /// // ref: TitleScreen::Update (TitleScreen.cpp:212-493)
    pub fn update(&mut self, progress: f32) -> Vec<TitleAction> {
        let mut actions = Vec::new();

        if !self.drawn_yet {
            return actions;
        }

        // ref: the first-draw transition kicks off loading and the logo
        // (TitleScreen.cpp:226-242 -- MusicTitleScreenInit + StartLoadingThread
        // ride the same transition; the caller reads the flag and starts them)
        if self.title_state == TitleState::WaitingForFirstDraw {
            self.title_state = TitleState::PopcapLogo;
            self.state_duration = if self.display_partner_logo { 150 } else { 200 };
            self.state_counter = self.state_duration;
        }

        // ref: TitleScreen.cpp:244-249 -- a quick-load key jumps straight to the
        // screen stage, whatever logo is playing; the counter starts at 100 so
        // the button drop-in still runs.
        if self.quick_load_key != 0 && self.title_state != TitleState::Screen {
            self.title_state = TitleState::Screen;
            self.state_duration = 0;
            self.state_counter = 100;
        }

        self.title_age += 1;
        if self.state_counter > 0 {
            self.state_counter -= 1;
        }

        if self.title_state == TitleState::PopcapLogo {
            if self.state_counter == 0 {
                // ref: TitleScreen.cpp:257-276 -- the C++ goes straight from
                // the PopCap logo to SCREEN. With the partner-logo setting it
                // holds that stage for 200 ticks instead of 100; the
                // PARTNER_LOGO state has Draw/Update branches (128-150,
                // 277-287) but no transition ever enters it.
                self.title_state = TitleState::Screen;
                self.state_duration = if self.display_partner_logo { 200 } else { 100 };
                self.state_counter = self.state_duration;
            }
            return actions;
        }

        if self.title_state == TitleState::PartnerLogo {
            if self.state_counter == 0 {
                self.title_state = TitleState::Screen;
                self.state_duration = 100;
                self.state_counter = 100;
            }
            return actions;
        }

        if !self.loader_screen_loaded {
            return actions;
        }

        if self.need_to_init {
            self.need_to_init = false;
            self.bar.calibrate(progress, self.title_age);
            // ref: TitleScreen.cpp:301 -- `Resize((mWidth - IMAGE_LOADBAR_DIRT->
            // mWidth) / 2, 650, mTotalBarWidth, 50)`: the bar is centred by the
            // *dirt image's* width, not by its own 314 px, so the label's strip
            // sits dead centre.
            let dirt_w = self.dirt_size().0;
            self.button.x = (self.bounds.width - dirt_w) / 2;
            self.button.y = BAR_START_Y;
            self.button_visible = true;
        }

        self.button.y = start_button_y(self.state_counter);

        if self.state_counter > 0 {
            return actions;
        }

        // ref: TitleScreen.cpp:386-443 -- the loading thread's completion is
        // noticed *inside* Update: the flag flips, the button re-enables, and a
        // remembered quick-load key routes the app right away instead of ever
        // showing the start button.
        if !self.loading_complete && progress >= 1.0 {
            self.loading_complete = true;
            self.button_enabled = true;
            let key = self.quick_load_key;
            self.quick_load_key = 0;
            let cheat = self.cheat_keys_enabled;
            let action = match key {
                QUICK_LOAD_ZEN => Some(QuickLoadDestination::ZenGarden),
                QUICK_LOAD_MENU => Some(QuickLoadDestination::Menu),
                QUICK_LOAD_SURVIVAL => Some(QuickLoadDestination::Survival),
                QUICK_LOAD_CHALLENGE => Some(QuickLoadDestination::Challenge),
                QUICK_LOAD_UPSELL => Some(QuickLoadDestination::Upsell),
                QUICK_LOAD_INTRO => Some(QuickLoadDestination::Intro),
                QUICK_LOAD_PUZZLE => Some(QuickLoadDestination::Puzzle),
                QUICK_LOAD_CREDITS => Some(QuickLoadDestination::Credits),
                QUICK_LOAD_ADVENTURE if cheat => Some(QuickLoadDestination::Adventure),
                _ => None,
            };
            match action {
                Some(destination) => actions.push(TitleAction::QuickLoad(destination)),
                // ref: 441 -- no quick-load key: the start button becomes visible
                None => self.button_visible = true,
            }
        }

        for index in self.bar.update(progress, self.loading_complete) {
            actions.push(TitleAction::Sprout { index });
        }

        if self.loading_complete && self.bar.is_full() {
            self.button_label = "[CLICK_TO_START]".to_string();
            self.button_enabled = true;
        }

        actions
    }

    /// The caller reports that the loading thread finished.
    /// // ref: TitleScreen.cpp:386-443
    pub fn finish_loading(&mut self) {
        self.loading_complete = true;
        self.button_enabled = true;
        self.button_visible = true;
    }

    /// Pressing anywhere once loading is done starts the game.
    /// // ref: TitleScreen::MouseDown (TitleScreen.cpp:531-537) -- the click
    /// itself plays SOUND_BUTTONCLICK; the caller does that.
    pub fn click(&mut self) -> TitleAction {
        if self.loading_complete {
            TitleAction::Start
        } else {
            TitleAction::None
        }
    }

    /// Remember a pressed key while the screen is up.
    ///
    /// // ref: TitleScreen::KeyDown (TitleScreen.cpp:540-552) -- a key press
    /// with loading done starts the game (the caller reads the returned action
    /// and plays the click sample); with the cheat keys on it is *also*
    /// remembered for the quick-load ladder.
    pub fn key_down(&mut self, key: u32) -> TitleAction {
        // ref: 548-551 -- the completion check runs *first* and the key is
        // still remembered afterwards; the C++ has no early return here.
        let start = self.loading_complete;
        if self.cheat_keys_enabled {
            self.quick_load_key = key;
        }
        if start {
            TitleAction::Start
        } else {
            TitleAction::None
        }
    }

    /// Track whether the pointer rests on the start button.
    ///
    /// // ref: `mStartButton->mIsOver` -- the widget manager maintains it; the
    /// port takes the point from the shell's mouse-move path.
    pub fn set_hover(&mut self, over: bool) {
        self.button_over = over;
    }

    /// The label colour: the hover variant while the pointer is over the
    /// button. // ref: HyperlinkWidget::Draw (HyperlinkWidget.cpp:54-57)
    pub fn label_color(&self) -> u32 {
        if self.button_over {
            BUTTON_OVER_COLOR
        } else {
            BUTTON_COLOR
        }
    }

    /// Draw the screen. // ref: TitleScreen::Draw (TitleScreen.cpp:85-210)
    ///
    /// The C++ paints five things: a black backdrop during the logo stages, the
    /// title backdrop once the loader screen is in, the dropping PvZ logo, the
    /// loading bar (dirt strip, grass strip, rolling sod cap) and the start
    /// button label. The same order is kept here, and the images are named by
    /// resource id so the app resolves them.
    pub fn draw(&self, canvas: &mut dyn Canvas, origin: (i32, i32)) {
        self.draw_with(canvas, origin, true);
    }

    /// The same, with the localization lookup the C++ gets from
    /// `PvzpStringTranslate`.
    ///
    /// The button label is stored as its `[KEY]` marker (the C++ keeps
    /// `mStartButton->mLabel = PvzpStringTranslate("[LOADING]")` from the moment
    /// it is set, TitleScreen.cpp:299 / 351), so the text on screen is the
    /// translated one and the key never reaches the player.
    pub fn draw_localized(
        &self,
        canvas: &mut dyn Canvas,
        origin: (i32, i32),
        translate: &dyn Fn(&str) -> String,
    ) {
        self.draw_with_localized(canvas, origin, true, translate);
    }

    /// Draw everything except (optionally) the hyperlink label.
    ///
    /// The C++ keeps `mStartButton` as a *child widget*: `TitleScreen::Draw`
    /// paints the backdrop, the logo and the bar, the effect system paints the
    /// sprouts over the bar (206-209), and the widget manager paints the button
    /// last. The app's draw path needs the same order, so it draws the backdrop
    /// here, the sprouts itself, then calls [`Self::draw_label`].
    pub fn draw_with(&self, canvas: &mut dyn Canvas, origin: (i32, i32), draw_label: bool) {
        self.draw_with_localized(canvas, origin, draw_label, &|text| text.to_string());
    }

    /// [`Self::draw_with`] with a localization lookup for the button label.
    pub fn draw_with_localized(
        &self,
        canvas: &mut dyn Canvas,
        origin: (i32, i32),
        draw_label: bool,
        translate: &dyn Fn(&str) -> String,
    ) {
        let full = Rect::new(origin.0, origin.1, self.bounds.width, self.bounds.height);
        // ref: 89-126 -- the logo stages paint only black plus the fading logo
        if self.title_state == TitleState::WaitingForFirstDraw {
            canvas.fill_rect(full, 0xFF_00_00_00);
            return;
        }
        if self.title_state == TitleState::PopcapLogo {
            canvas.fill_rect(full, 0xFF_00_00_00);
            canvas.draw_image_tinted(
                IMAGE_POPCAP_LOGO,
                origin.0 + (self.bounds.width - self.popcap_logo_size.0) / 2,
                origin.1 + (self.bounds.height - self.popcap_logo_size.1) / 2,
                [1.0, 1.0, 1.0],
                self.popcap_logo_alpha(),
            );
            return;
        }
        if self.title_state == TitleState::PartnerLogo {
            canvas.fill_rect(full, 0xFF_00_00_00);
            // ref: TitleScreen.cpp:133-146 -- the PopCap logo lingers *under*
            // the partner logo: during the last 35 counters the partner fades
            // in while the PopCap logo fades back out on top of the same black.
            let partner_alpha = self.partner_logo_alpha();
            // ref: 135-140 -- the under-layer runs only in the fade-in head
            // (counter >= duration-35), where the C++ paints the PopCap logo at
            // 255-anAlpha under the arriving partner logo; the fade-out tail
            // paints the partner alone.
            if self.state_counter >= self.state_duration - 35 {
                let popcap_under = 1.0 - partner_alpha;
                canvas.draw_image_tinted(
                    IMAGE_POPCAP_LOGO,
                    origin.0 + (self.bounds.width - self.popcap_logo_size.0) / 2,
                    origin.1 + (self.bounds.height - self.popcap_logo_size.1) / 2,
                    [1.0, 1.0, 1.0],
                    popcap_under,
                );
            }
            canvas.draw_image_tinted(
                IMAGE_PARTNER_LOGO,
                origin.0 + (self.bounds.width - self.partner_logo_size.0) / 2,
                origin.1 + (self.bounds.height - self.partner_logo_size.1) / 2,
                [1.0, 1.0, 1.0],
                partner_alpha,
            );
            return;
        }

        // ref: 152-157 -- before the loader screen is in, only black
        if !self.loader_screen_loaded {
            canvas.fill_rect(full, 0xFF_00_00_00);
            return;
        }

        // ref: 159 -- the title backdrop covers the canvas
        canvas.draw_image(IMAGE_TITLESCREEN, origin.0, origin.1);
        if self.need_to_init {
            return;
        }

        // ref: 165-174 -- the logo drops in
        let logo_y = logo_y(self.state_counter);
        let logo_x = self.bounds.width / 2 - self.pvz_logo_size.0 / 2;
        canvas.draw_image(IMAGE_PVZ_LOGO, origin.0 + logo_x, origin.1 + logo_y);

        // ref: 176-204 -- the bar: dirt under the grass, the grass clipped to
        // the current width, then the rolling sod cap at its right edge
        let grass_x = self.button.x;
        let grass_y = self.button.y + BAR_GRASS_OFFSET_Y;
        canvas.draw_image(
            IMAGE_LOADBAR_DIRT,
            origin.0 + grass_x,
            origin.1 + self.button.y + BAR_DIRT_OFFSET_Y,
        );
        if self.bar.width >= self.bar.total_width {
            canvas.draw_image(IMAGE_LOADBAR_GRASS, origin.0 + grass_x, origin.1 + grass_y);
            if self.loading_complete {
                // ref: TitleScreen.cpp:80-83 + 186-189 -- DrawToPreload paints
                // the plant shadow just off-screen (x=1000) so its texture is
                // resident before the first board frame needs it.
                let _ = canvas.image_cel_size(IMAGE_PLANTSHADOW);
                canvas.draw_image(IMAGE_PLANTSHADOW, origin.0 + 1000, origin.1);
            }
        } else if self.bar.width > 0.0 {
            let clip = Rect::new(
                origin.0 + grass_x,
                origin.1 + grass_y,
                self.bar.width as i32,
                self.loadbar_grass_size.1,
            );
            canvas.draw_image_cel_clipped(
                IMAGE_LOADBAR_GRASS,
                origin.0 + grass_x,
                origin.1 + grass_y,
                0,
                clip,
                [1.0, 1.0, 1.0],
            );
            // ref: TitleScreen.cpp:197-203 -- the sod roll rides the bar's right
            // edge, rolling as the bar grows and shrinking from 1.0 to 0.5
            let roll_len = self.bar.width * 0.94;
            let rotation = -roll_len / 180.0 * std::f32::consts::PI * 2.0;
            let scale = animate_curve_f32_time(
                0.0,
                TOTAL_BAR_WIDTH,
                self.bar.width,
                1.0,
                0.5,
                PvzpCurves::CurveLinear,
            );
            // ref: 201 -- aGrassX + 11 + rollLen, aGrassY - 3 - 35*scale + 35
            canvas.draw_image_rotated(
                IMAGE_REANIM_SODROLLCAP,
                origin.0 as f32 + grass_x as f32 + 11.0 + roll_len,
                origin.1 as f32 + grass_y as f32 - 3.0 - 35.0 * scale + 35.0,
                rotation,
                scale,
            );
        }

        if draw_label {
            self.draw_label_localized(canvas, origin, translate);
        }
    }

    /// The start button's label. The C++ draws it from the child widget, after
    /// the effect system has painted the loading-bar sprouts.
    /// // ref: HyperlinkWidget::Draw (HyperlinkWidget.cpp:43-64)
    pub fn draw_label(&self, canvas: &mut dyn Canvas, origin: (i32, i32)) {
        self.draw_label_localized(canvas, origin, &|text| text.to_string());
    }

    /// [`Self::draw_label`] with the localization lookup applied.
    pub fn draw_label_localized(
        &self,
        canvas: &mut dyn Canvas,
        origin: (i32, i32),
        translate: &dyn Fn(&str) -> String,
    ) {
        // ref: TitleScreen.cpp:299 / 351 -- the C++ stores the *translated*
        // string on the button, so `[LOADING]` reaches the screen as its
        // localized text ("读取中…" in the shipped Chinese table) and never as
        // the raw marker.
        let label = translate(&self.button_label);
        self.draw_label_text(canvas, origin, &label);
    }

    /// [`Self::draw_label`] with the text already resolved.
    ///
    /// The app resolves the label before the mutable borrow its reanimation
    /// pass needs, so the two cannot overlap.
    pub fn draw_label_text(&self, canvas: &mut dyn Canvas, origin: (i32, i32), label: &str) {
        if !self.button_visible {
            return;
        }
        // ref: 51-60 -- centred on the dirt strip, not pinned to its top-left
        canvas.set_font(Some(FONT_START_BUTTON));
        let text_width = canvas.text_width(label);
        let ascent = canvas.font_ascent();
        let line_height = canvas.font_line_height();
        let (label_x, label_y) = self.label_position(text_width, ascent, line_height);
        canvas.draw_text(
            label,
            origin.0 + label_x,
            origin.1 + label_y,
            self.label_color(),
        );
        canvas.set_font(None);
    }

    /// The popcap logo fade. // ref: TitleScreen.cpp:108-119
    pub fn popcap_logo_alpha(&self) -> f32 {
        let duration = self.state_duration;
        let counter = self.state_counter;
        let value = if counter < duration - 50 {
            if self.display_partner_logo {
                255.0
            } else {
                animate_curve_f32_time(
                    50.0,
                    0.0,
                    counter as f32,
                    255.0,
                    0.0,
                    PvzpCurves::CurveLinear,
                )
            }
        } else {
            animate_curve_f32_time(
                duration as f32,
                (duration - 50) as f32,
                counter as f32,
                0.0,
                255.0,
                PvzpCurves::CurveLinear,
            )
        };
        (value.clamp(0.0, 255.0)) / 255.0
    }

    /// The partner logo fade. // ref: TitleScreen.cpp:128-150
    pub fn partner_logo_alpha(&self) -> f32 {
        let duration = self.state_duration;
        let counter = self.state_counter;
        let value = if counter >= duration - 35 {
            animate_curve_f32_time(
                duration as f32,
                (duration - 35) as f32,
                counter as f32,
                0.0,
                255.0,
                PvzpCurves::CurveLinear,
            )
        } else {
            animate_curve_f32_time(
                35.0,
                0.0,
                counter as f32,
                255.0,
                0.0,
                PvzpCurves::CurveLinear,
            )
        };
        (value.clamp(0.0, 255.0)) / 255.0
    }
}

impl Widget for TitleScreen {
    fn bounds(&self) -> Rect {
        self.bounds
    }

    fn set_bounds(&mut self, rect: Rect) {
        self.bounds = rect;
    }

    fn draw(&self, canvas: &mut dyn Canvas, origin: (i32, i32)) {
        TitleScreen::draw(self, canvas, origin);
    }

    fn on_event(&mut self, event: &UiEvent) -> Outcome {
        match event {
            UiEvent::MouseDown {
                button: MouseButton::Left,
                ..
            } => {
                if self.click() == TitleAction::Start {
                    Outcome::Consumed
                } else {
                    Outcome::Ignored
                }
            }
            UiEvent::KeyDown { key, .. } => {
                // ref: TitleScreen::KeyDown (TitleScreen.cpp:540-552) -- a key
                // with loading done starts the game; a cheat key is remembered
                // for the quick-load ladder either way.
                if self.key_down(*key) == TitleAction::Start {
                    Outcome::Consumed
                } else {
                    Outcome::Ignored
                }
            }
            _ => Outcome::Ignored,
        }
    }
}
