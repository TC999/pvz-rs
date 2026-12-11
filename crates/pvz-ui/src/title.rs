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

/// ref: the start button's font (TitleScreen.cpp:300)
pub const FONT_START_BUTTON: &str = "FONT_BRIANNETOD16";

/// What the screen wants the application to do after an input.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TitleAction {
    /// nothing this frame
    None,
    /// ref: ButtonDepress(TitleScreen_Start) -> mApp->LoadingCompleted()
    Start,
    /// a load-bar sprout reached its trigger and should spawn
    Sprout { index: usize },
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
        if self.title_state == TitleState::WaitingForFirstDraw {
            self.title_state = TitleState::PopcapLogo;
            self.state_duration = if self.display_partner_logo { 150 } else { 200 };
            self.state_counter = self.state_duration;
        }

        self.title_age += 1;
        if self.state_counter > 0 {
            self.state_counter -= 1;
        }

        if self.title_state == TitleState::PopcapLogo {
            if self.state_counter == 0 {
                self.title_state = if self.display_partner_logo {
                    TitleState::PartnerLogo
                } else {
                    TitleState::Screen
                };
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
            self.button.y = BAR_START_Y;
            self.button_visible = true;
        }

        self.button.y = start_button_y(self.state_counter);

        if self.state_counter > 0 {
            return actions;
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
    /// // ref: TitleScreen::MouseDown (TitleScreen.cpp:531-537)
    pub fn click(&mut self) -> TitleAction {
        if self.loading_complete {
            TitleAction::Start
        } else {
            TitleAction::None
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
            canvas.draw_image_tinted(
                IMAGE_PARTNER_LOGO,
                origin.0 + (self.bounds.width - self.partner_logo_size.0) / 2,
                origin.1 + (self.bounds.height - self.partner_logo_size.1) / 2,
                [1.0, 1.0, 1.0],
                self.partner_logo_alpha(),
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

        if self.button_visible {
            // ref: HyperlinkWidget::Draw (HyperlinkWidget.cpp:51-60) -- centred
            // on the dirt strip, not pinned to its top-left corner
            canvas.set_font(Some(FONT_START_BUTTON));
            let text_width = canvas.text_width(&self.button_label);
            let ascent = canvas.font_ascent();
            let line_height = canvas.font_line_height();
            let (label_x, label_y) = self.label_position(text_width, ascent, line_height);
            canvas.draw_text(
                &self.button_label,
                origin.0 + label_x,
                origin.1 + label_y,
                0xFF_DA_B8_21,
            );
            canvas.set_font(None);
        }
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
            _ => Outcome::Ignored,
        }
    }
}
