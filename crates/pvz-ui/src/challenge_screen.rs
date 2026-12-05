// SPDX-License-Identifier: LGPL-3.0-or-later
//! The challenge screen: the page of minigame / puzzle / survival tiles the
//! selector's three mode doors open.
//!
//! Clean-room translation of `src/Lawn/Widget/ChallengeScreen.cpp` (769 lines).
//! The C++ class is a `Widget` holding one button per mode plus the page tabs;
//! this port keeps the same geometry and the same decisions, and leaves the
//! drawing to explicit `draw_*` calls so the screen stays testable headless.
//!
//! The unlock rules themselves live in `pvz_core::challenge_defs` -- this
//! module only asks them and paints the answer.
//!
//! Every method cites its C++ line range.

use pvz_core::challenge_defs::{
    accomplishments_needed, is_endless_izombie, is_endless_scary_potter, is_izombie_level,
    is_scary_potter_level, is_survival_endless, ChallengeFacts, CHALLENGE_DEFS,
    NUM_CHALLENGE_MODES,
};
use pvz_core::enums::{ChallengePage, GameMode, UnlockingState};
use pvz_core::rect::Rect;

use crate::widget::{rect_contains, Canvas};

// =====================================================================
// Art
// =====================================================================

/// ref: `ChallengeScreen::Draw` 569
pub const IMAGE_CHALLENGE_BACKGROUND: &str = "IMAGE_CHALLENGE_BACKGROUND";
/// ref: 441 / 538 -- the tile frame and its highlight
pub const IMAGE_CHALLENGE_WINDOW: &str = "IMAGE_CHALLENGE_WINDOW";
pub const IMAGE_CHALLENGE_WINDOW_HIGHLIGHT: &str = "IMAGE_CHALLENGE_WINDOW_HIGHLIGHT";
/// ref: 561 -- the blank tile a locked-out slot draws
pub const IMAGE_CHALLENGE_BLANK: &str = "IMAGE_CHALLENGE_BLANK";
/// ref: 431 / 435 -- the two icon sheets
pub const IMAGE_SURVIVAL_THUMBNAILS: &str = "IMAGE_SURVIVAL_THUMBNAILS";
pub const IMAGE_CHALLENGE_THUMBNAILS: &str = "IMAGE_CHALLENGE_THUMBNAILS";
/// ref: 524 / 527 / 556 -- the padlock
pub const IMAGE_LOCK: &str = "IMAGE_LOCK";
pub const IMAGE_LOCK_OPEN: &str = "IMAGE_LOCK_OPEN";
/// ref: 538 -- the beaten-tile trophy
pub const IMAGE_MINIGAME_TROPHY: &str = "IMAGE_MINIGAME_TROPHY";
/// ref: 583 -- the page trophy counter
pub const IMAGE_TROPHY: &str = "IMAGE_TROPHY";
/// ref: 133-134 -- the back button
pub const IMAGE_SEEDCHOOSER_BUTTON2: &str = "IMAGE_SEEDCHOOSER_BUTTON2";
pub const IMAGE_SEEDCHOOSER_BUTTON2_GLOW: &str = "IMAGE_SEEDCHOOSER_BUTTON2_GLOW";

/// ref: FONT_HOUSEOFTERROR28 (574)
pub const FONT_TITLE: &str = "FONT_HOUSEOFTERROR28";
/// ref: FONT_DWARVENTODCRAFT15 (581)
pub const FONT_TROPHY_COUNT: &str = "FONT_DWARVENTODCRAFT15";
/// ref: FONT_BRIANNETOD12 (153 / 464)
pub const FONT_TILE: &str = "FONT_BRIANNETOD12";
/// ref: FONT_CONTINUUMBOLD14 / ...OUTLINE (543-551)
pub const FONT_RECORD: &str = "FONT_CONTINUUMBOLD14";
pub const FONT_RECORD_OUTLINE: &str = "FONT_CONTINUUMBOLD14OUTLINE";

/// The images the screen draws with. // ref: `PvzpLoadResources("DelayLoad_ChallengeScreen")`
pub fn scene_images() -> Vec<&'static str> {
    vec![
        IMAGE_CHALLENGE_BACKGROUND,
        IMAGE_CHALLENGE_WINDOW,
        IMAGE_CHALLENGE_WINDOW_HIGHLIGHT,
        IMAGE_CHALLENGE_BLANK,
        IMAGE_SURVIVAL_THUMBNAILS,
        IMAGE_CHALLENGE_THUMBNAILS,
        IMAGE_LOCK,
        IMAGE_LOCK_OPEN,
        IMAGE_MINIGAME_TROPHY,
        IMAGE_TROPHY,
        IMAGE_SEEDCHOOSER_BUTTON2,
        IMAGE_SEEDCHOOSER_BUTTON2_GLOW,
    ]
}

// =====================================================================
// Geometry (ChallengeScreen.cpp:133-175)
// =====================================================================

/// ref: 139 -- `mBackButton->Resize(18, 568, 111, 26)`
pub const BACK_RECT: Rect = Rect::new(18, 568, 111, 26);
/// ref: 156 -- `Resize(200 + 100 * aPageIdx, 540, 100, 75)`
pub const PAGE_BUTTON_X0: i32 = 200;
pub const PAGE_BUTTON_PITCH: i32 = 100;
pub const PAGE_BUTTON_Y: i32 = 540;
pub const PAGE_BUTTON_SIZE: (i32, i32) = (100, 75);
/// ref: 167 -- the challenge / limbo / puzzle pages lay out from y=93
pub const TILE_X0: i32 = 38;
pub const TILE_PITCH_X: i32 = 155;
pub const TILE_Y_CHALLENGE: i32 = 93;
pub const TILE_Y_SURVIVAL: i32 = 125;
pub const TILE_PITCH_Y: i32 = 119;
pub const TILE_PITCH_Y_SURVIVAL: i32 = 145;
pub const TILE_SIZE: (i32, i32) = (104, 115);

/// ref: the button ids (ChallengeScreen.h:40-44)
pub const ID_BACK: i32 = 100;
pub const ID_MODE: i32 = 200;
pub const ID_PAGE: i32 = 300;

/// ref: 577 -- the trophy target per page
pub fn trophies_total(page: ChallengePage) -> i32 {
    match page {
        ChallengePage::ChallengePageSurvival => 10,
        ChallengePage::ChallengePageChallenge => 20,
        ChallengePage::ChallengePagePuzzle => 18,
        _ => 0,
    }
}

/// ref: 571-573 -- the heading over the tiles
pub fn page_title(page: ChallengePage) -> &'static str {
    match page {
        ChallengePage::ChallengePageSurvival => "[PICK_AREA]",
        ChallengePage::ChallengePagePuzzle => "[SCARY_POTTER]",
        _ => "[PICK_CHALLENGE]",
    }
}

/// ref: 147-149 -- the tab label; the limbo tab has its own string
pub fn page_button_label(page: ChallengePage) -> String {
    if page == ChallengePage::ChallengePageLimbo {
        "Limbo Page".to_string()
    } else {
        format!("PAGE {}", page as i32 + 1)
    }
}

/// The tile rect for one table index. // ref: 166-169
pub fn tile_rect(index: usize) -> Rect {
    let def = &CHALLENGE_DEFS[index];
    let x = TILE_X0 + def.col * TILE_PITCH_X;
    let (y, pitch) = if def.page == ChallengePage::ChallengePageChallenge
        || def.page == ChallengePage::ChallengePageLimbo
        || def.page == ChallengePage::ChallengePagePuzzle
    {
        (TILE_Y_CHALLENGE, TILE_PITCH_Y)
    } else {
        (TILE_Y_SURVIVAL, TILE_PITCH_Y_SURVIVAL)
    };
    Rect::new(x, y + def.row * pitch, TILE_SIZE.0, TILE_SIZE.1)
}

/// ref: 156 -- the page tab rect
pub fn page_button_rect(page: ChallengePage) -> Rect {
    Rect::new(
        PAGE_BUTTON_X0 + PAGE_BUTTON_PITCH * page as i32,
        PAGE_BUTTON_Y,
        PAGE_BUTTON_SIZE.0,
        PAGE_BUTTON_SIZE.1,
    )
}

// =====================================================================
// The screen
// =====================================================================

/// What a click on the screen asked the app to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChallengeAction {
    None,
    /// ref: 648-650 -- the back button returns to the menu
    BackToMenu,
    /// ref: 652-657 -- a tile starts its mode (`PreNewGame(mode, true)`)
    Play(GameMode),
}

/// The screen state. // ref: `class ChallengeScreen` (ChallengeScreen.h:36-88)
#[derive(Debug, Clone)]
pub struct ChallengeScreen {
    /// ref: `mPageIndex`
    pub page: ChallengePage,
    /// ref: `mCheatEnableChallenges`
    pub cheat_enable_challenges: bool,
    /// ref: `mUnlockState`
    pub unlock_state: UnlockingState,
    /// ref: `mUnlockStateCounter`
    pub unlock_state_counter: i32,
    /// ref: `mUnlockChallengeIndex`
    pub unlock_challenge_index: i32,
    /// ref: `mLockShakeX` / `mLockShakeY`
    pub lock_shake: (f32, f32),
    /// ref: `mLimboPageUnlocked`
    pub limbo_page_unlocked: bool,
    /// ref: `mClickCount` / `mLastClickUpdateCnt` -- the five-click limbo unlock
    pub click_count: i32,
    pub last_click_update_cnt: u32,
    /// ref: the per-button `mIsOver` the draw path reads
    pub hover_tile: i32,
    pub hover_back: bool,
    pub hover_page: i32,
    /// the app clock the limbo double-click window measures against
    pub update_count: u32,
}

impl ChallengeScreen {
    /// ref: `ChallengeScreen::ChallengeScreen` (114-209)
    pub fn new(page: ChallengePage) -> Self {
        Self {
            page,
            cheat_enable_challenges: false,
            unlock_state: UnlockingState::UnlockOff,
            unlock_state_counter: 0,
            unlock_challenge_index: -1,
            lock_shake: (0.0, 0.0),
            limbo_page_unlocked: false,
            click_count: 0,
            last_click_update_cnt: 0,
            hover_tile: -1,
            hover_back: false,
            hover_page: -1,
            update_count: 0,
        }
    }

    /// ref: 233-252 -- arm the unlock animation for a page.
    pub fn set_unlock_challenge_index(&mut self, facts: &ChallengeFacts<'_>, is_izombie: bool) {
        self.unlock_state = UnlockingState::UnlockShaking;
        self.unlock_state_counter = 100;
        self.unlock_challenge_index = 0;
        for (index, def) in CHALLENGE_DEFS.iter().enumerate() {
            if def.page != self.page {
                continue;
            }
            let page_matches = self.page != ChallengePage::ChallengePagePuzzle
                || (!is_izombie && is_scary_potter_level(def.mode))
                || (is_izombie && is_izombie_level(def.mode));
            if page_matches && accomplishments_needed(facts, def.page, def.mode) <= 0 {
                self.unlock_challenge_index = index as i32;
            }
        }
    }

    /// Whether a tile is enabled right now.
    pub fn tile_enabled(&self, facts: &ChallengeFacts<'_>, index: usize) -> bool {
        let def = &CHALLENGE_DEFS[index];
        accomplishments_needed(facts, def.page, def.mode) <= 0
    }

    /// ref: 355-382 -- which tiles and tabs are up on this page.
    pub fn tile_visible(&self, index: usize) -> bool {
        CHALLENGE_DEFS[index].page == self.page
    }

    /// ref: 363-381 -- the tab visibility and its disabled (current) state.
    pub fn page_tab_visible(&self, page: ChallengePage) -> bool {
        let cheat_paging = self.cheat_enable_challenges
            && (self.page == ChallengePage::ChallengePageChallenge
                || self.page == ChallengePage::ChallengePageLimbo);
        match page {
            ChallengePage::ChallengePageChallenge => cheat_paging,
            ChallengePage::ChallengePageLimbo => cheat_paging || self.limbo_page_unlocked,
            _ => false,
        }
    }

    /// ref: 378 -- the current tab is greyed
    pub fn page_tab_disabled(&self, page: ChallengePage) -> bool {
        page == self.page
    }

    /// ref: 591-621 -- the unlock animation. Returns the foley the shell plays.
    pub fn update(&mut self, rand: &mut dyn FnMut(f32, f32) -> f32) -> Option<UnlockFoley> {
        self.update_count = self.update_count.wrapping_add(1);
        if self.unlock_state_counter > 0 {
            self.unlock_state_counter -= 1;
        }
        if self.unlock_state == UnlockingState::UnlockShaking {
            if self.unlock_state_counter == 0 {
                self.unlock_state = UnlockingState::UnlockFading;
                self.unlock_state_counter = 50;
                self.lock_shake = (0.0, 0.0);
                return Some(UnlockFoley::Paper);
            }
            self.lock_shake = (rand(-2.0, 2.0), rand(-2.0, 2.0));
        } else if self.unlock_state == UnlockingState::UnlockFading
            && self.unlock_state_counter == 0
        {
            self.unlock_state = UnlockingState::UnlockOff;
            self.unlock_state_counter = 0;
            self.unlock_challenge_index = -1;
        }
        None
    }

    /// ref: 749-769 -- five clicks inside 20 ticks open the limbo tab.
    pub fn mouse_down(&mut self, x: i32, y: i32) -> ChallengeAction {
        const MAX_GAP_TICKS: u32 = 20;
        const CLICKS_NEEDED: i32 = 5;

        let action = self.hit_test(x, y);
        if !matches!(action, ChallengeAction::Play(_)) {
            // ref: 751 -- the base widget still routes the press, then the
            // limbo counter runs for any click on the screen
        }
        if self.limbo_page_unlocked {
            return action;
        }
        let now = self.update_count;
        if now.wrapping_sub(self.last_click_update_cnt) > MAX_GAP_TICKS {
            self.click_count = 0;
        }
        self.last_click_update_cnt = now;
        self.click_count += 1;
        if self.click_count >= CLICKS_NEEDED {
            self.limbo_page_unlocked = true;
        }
        action
    }

    /// Release: the tile click commits. // ref: `ButtonDepress` (644-665)
    pub fn mouse_up(&mut self, facts: &ChallengeFacts<'_>, x: i32, y: i32) -> ChallengeAction {
        self.refresh_hover(x, y);
        if rect_contains(BACK_RECT, x, y) {
            return ChallengeAction::BackToMenu;
        }
        for page in [
            ChallengePage::ChallengePageSurvival,
            ChallengePage::ChallengePageChallenge,
            ChallengePage::ChallengePageLimbo,
            ChallengePage::ChallengePagePuzzle,
        ] {
            if self.page_tab_visible(page)
                && !self.page_tab_disabled(page)
                && rect_contains(page_button_rect(page), x, y)
            {
                self.page = page;
                return ChallengeAction::None;
            }
        }
        for (index, def) in CHALLENGE_DEFS.iter().enumerate() {
            if !self.tile_visible(index) || !rect_contains(tile_rect(index), x, y) {
                continue;
            }
            if !self.tile_enabled(facts, index) {
                return ChallengeAction::None;
            }
            return ChallengeAction::Play(def.mode);
        }
        ChallengeAction::None
    }

    /// The press routing without the limbo counter.
    fn hit_test(&self, x: i32, y: i32) -> ChallengeAction {
        if rect_contains(BACK_RECT, x, y) {
            return ChallengeAction::BackToMenu;
        }
        ChallengeAction::None
    }

    /// ESC leaves. // ref: `KeyDown` (667-673)
    pub fn key_down(&mut self, key: u32) -> ChallengeAction {
        const KEYCODE_ESCAPE: u32 = 0x1B;
        if key == KEYCODE_ESCAPE {
            return ChallengeAction::BackToMenu;
        }
        ChallengeAction::None
    }

    fn refresh_hover(&mut self, x: i32, y: i32) {
        self.hover_back = rect_contains(BACK_RECT, x, y);
        self.hover_page = -1;
        for page in [
            ChallengePage::ChallengePageSurvival,
            ChallengePage::ChallengePageChallenge,
            ChallengePage::ChallengePageLimbo,
            ChallengePage::ChallengePagePuzzle,
        ] {
            if self.page_tab_visible(page) && rect_contains(page_button_rect(page), x, y) {
                self.hover_page = page as i32;
            }
        }
        self.hover_tile = -1;
        for index in 0..NUM_CHALLENGE_MODES {
            if self.tile_visible(index) && rect_contains(tile_rect(index), x, y) {
                self.hover_tile = index as i32;
            }
        }
    }

    /// The tooltip a locked tile shows. // ref: `UpdateToolTip` (675-747)
    ///
    /// Returns the localization key of the label, or `None` when the tile
    /// under the mouse is not a locked one.
    pub fn locked_tooltip(
        &self,
        facts: &ChallengeFacts<'_>,
        x: i32,
        y: i32,
    ) -> Option<&'static str> {
        for (index, def) in CHALLENGE_DEFS.iter().enumerate() {
            if !self.tile_visible(index) || !rect_contains(tile_rect(index), x, y) {
                continue;
            }
            if self.tile_enabled(facts, index) {
                return None;
            }
            if crate::challenge_screen::more_trophies_for(facts, def.page, def.mode) <= 0 {
                return None;
            }
            return Some(self.tooltip_label(facts, def.mode));
        }
        None
    }

    fn tooltip_label(&self, facts: &ChallengeFacts<'_>, mode: GameMode) -> &'static str {
        if self.page == ChallengePage::ChallengePagePuzzle {
            if is_scary_potter_level(mode) {
                if !facts.has_finished_adventure && mode == GameMode::GamemodeScaryPotter4 {
                    return "[FINISH_ADVENTURE_TOOLTIP]";
                }
                return "[ONE_MORE_SCARY_POTTER_TOOLTIP]";
            }
            if is_izombie_level(mode) {
                if !facts.has_finished_adventure && mode == GameMode::GamemodePuzzleIZombie4 {
                    return "[FINISH_ADVENTURE_TOOLTIP]";
                }
                return "[ONE_MORE_IZOMBIE_TOOLTIP]";
            }
            return "[FINISH_ADVENTURE_TOOLTIP]";
        }
        if !facts.has_finished_adventure || facts.is_trial_stage_locked {
            return "[FINISH_ADVENTURE_TOOLTIP]";
        }
        if is_survival_endless(mode) {
            return "[10_SURVIVAL_TOOLTIP]";
        }
        match self.page {
            ChallengePage::ChallengePageSurvival => "[ONE_MORE_SURVIVAL_TOOLTIP]",
            ChallengePage::ChallengePageChallenge => "[ONE_MORE_CHALLENGE_TOOLTIP]",
            _ => "[FINISH_ADVENTURE_TOOLTIP]",
        }
    }
}

/// ref: the raw requirement, exposed for the tooltip gate (254-353)
pub fn more_trophies_for(facts: &ChallengeFacts<'_>, page: ChallengePage, mode: GameMode) -> i32 {
    pvz_core::challenge_defs::more_trophies_needed(facts, page, mode)
}

/// The foley the unlock animation asks for. // ref: 601
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnlockFoley {
    Paper,
}

// =====================================================================
// Drawing
// =====================================================================

/// The strings the screen needs, already localized.
pub struct ChallengeStrings<'a> {
    /// resolves a localization key; the key comes back when it is missing
    pub lookup: &'a dyn Fn(&str) -> String,
}

impl ChallengeStrings<'_> {
    fn get(&self, key: &str) -> String {
        (self.lookup)(key)
    }
}

/// Draw the whole screen. // ref: `ChallengeScreen::Draw` (566-589)
pub fn draw_screen(
    canvas: &mut dyn Canvas,
    screen: &ChallengeScreen,
    facts: &ChallengeFacts<'_>,
    strings: &ChallengeStrings<'_>,
) {
    canvas.draw_image(IMAGE_CHALLENGE_BACKGROUND, 0, 0);

    // ref: 571-574 -- the heading
    canvas.set_font(Some(FONT_TITLE));
    let title = strings.get(page_title(screen.page));
    let title_width = canvas.text_width(&title);
    canvas.draw_text(&title, 400 - title_width / 2, 58, 0xFF_DC_DC_DC);

    // ref: 576-583 -- the trophy counter
    let total = trophies_total(screen.page);
    if total > 0 {
        let got = facts.num_trophies(screen.page);
        let label = format!("{got}/{total}");
        canvas.set_font(Some(FONT_TROPHY_COUNT));
        let width = canvas.text_width(&label);
        canvas.draw_text(&label, 739 - width / 2, 73, 0xFF_FF_F0_00);
    }
    canvas.set_font(None);
    // ref: 583 -- the trophy art at half scale
    canvas.draw_image_cel_scaled(IMAGE_TROPHY, 718.0, 26.0, 0, 0.5, 0.5, [1.0, 1.0, 1.0]);

    for index in 0..NUM_CHALLENGE_MODES {
        draw_tile(canvas, screen, facts, strings, index);
    }

    draw_back_button(canvas, screen);
    draw_page_tabs(canvas, screen, strings);
}

/// ref: `DrawButton` (393-564)
fn draw_tile(
    canvas: &mut dyn Canvas,
    screen: &ChallengeScreen,
    facts: &ChallengeFacts<'_>,
    strings: &ChallengeStrings<'_>,
    index: usize,
) {
    if !screen.tile_visible(index) {
        return;
    }
    let def = &CHALLENGE_DEFS[index];
    let rect = tile_rect(index);
    let pos_x = rect.x;
    let pos_y = rect.y;

    if accomplishments_needed(facts, def.page, def.mode) > 1 {
        // ref: 559-562 -- not enough trophies: the blank slot
        canvas.draw_image(IMAGE_CHALLENGE_BLANK, pos_x, pos_y);
        return;
    }

    let disabled = !screen.tile_enabled(facts, index);
    let is_unlock_tile = index as i32 == screen.unlock_challenge_index;

    // ---- the icon (ref: 407-436) ----
    let mut tint = [1.0, 1.0, 1.0];
    if disabled {
        tint = [92.0 / 255.0, 92.0 / 255.0, 92.0 / 255.0];
    }
    if is_unlock_tile {
        match screen.unlock_state {
            UnlockingState::UnlockShaking => {
                tint = [92.0 / 255.0, 92.0 / 255.0, 92.0 / 255.0];
            }
            UnlockingState::UnlockFading => {
                let shade = pvz_core::curve::animate_curve(
                    50,
                    25,
                    screen.unlock_state_counter,
                    92,
                    255,
                    pvz_core::enums::PvzpCurves::CurveLinear,
                ) as f32
                    / 255.0;
                tint = [shade, shade, shade];
            }
            UnlockingState::UnlockOff => {}
        }
    }
    let sheet = if screen.page == ChallengePage::ChallengePageSurvival {
        IMAGE_SURVIVAL_THUMBNAILS
    } else {
        IMAGE_CHALLENGE_THUMBNAILS
    };
    canvas.draw_image_cel_scaled(
        sheet,
        (pos_x + 13) as f32,
        (pos_y + 4) as f32,
        def.icon,
        1.0,
        1.0,
        tint,
    );

    // ---- the frame (ref: 438-441) ----
    let highlighted = screen.hover_tile == index as i32 && !is_unlock_tile;
    let frame = if highlighted {
        IMAGE_CHALLENGE_WINDOW
    } else {
        IMAGE_CHALLENGE_WINDOW_HIGHLIGHT
    };
    canvas.draw_image(frame, pos_x - 6, pos_y - 2);

    // ---- the name (ref: 443-518) ----
    let text_color = if highlighted {
        0xFF_FA_28_28
    } else {
        0xFF_2A_2A_5A
    };
    let mut name = strings.get(def.name);
    if disabled || (is_unlock_tile && screen.unlock_state == UnlockingState::UnlockShaking) {
        name = "?".to_string();
    }
    draw_tile_name(
        canvas,
        &name,
        pos_x,
        pos_y,
        screen.page,
        disabled,
        text_color,
    );

    // ---- the lock / record (ref: 520-557) ----
    let record = facts
        .profile
        .map(|p| p.challenge_records[index])
        .unwrap_or(0);
    if is_unlock_tile {
        let (image, alpha) = if screen.unlock_state == UnlockingState::UnlockFading {
            let fade = pvz_core::curve::animate_curve(
                25,
                0,
                screen.unlock_state_counter,
                255,
                0,
                pvz_core::enums::PvzpCurves::CurveLinear,
            );
            (IMAGE_LOCK_OPEN, fade as f32 / 255.0)
        } else {
            (IMAGE_LOCK, 1.0)
        };
        canvas.draw_image_cel_scaled(
            image,
            pos_x as f32 + 24.0 + screen.lock_shake.0,
            pos_y as f32 + 9.0 + screen.lock_shake.1,
            0,
            0.7,
            0.7,
            [1.0, 1.0, 1.0],
        );
        let _ = alpha;
    } else if record > 0 {
        if facts.has_beaten(def.mode) {
            canvas.draw_image(IMAGE_MINIGAME_TROPHY, pos_x - 6, pos_y - 2);
        } else if is_endless_scary_potter(def.mode) || is_endless_izombie(def.mode) {
            let text = pluralize_flags(record, strings);
            draw_centered(
                canvas,
                &text,
                pos_x + 48,
                pos_y + 48,
                FONT_RECORD_OUTLINE,
                0xFF_FF_FF_FF,
            );
            draw_centered(
                canvas,
                &text,
                pos_x + 48,
                pos_y + 48,
                FONT_RECORD,
                0xFFFF_0000,
            );
        } else if is_survival_endless(def.mode) {
            let text = format!("Longest streak: {record}");
            draw_wrapped(
                canvas,
                &text,
                Rect::new(pos_x, pos_y + 15, 96, 200),
                FONT_RECORD_OUTLINE,
                0xFF_FF_FF_FF,
            );
            draw_wrapped(
                canvas,
                &text,
                Rect::new(pos_x, pos_y + 15, 96, 200),
                FONT_RECORD,
                0xFFFF_0000,
            );
        }
    } else if disabled {
        canvas.draw_image_cel_scaled(
            IMAGE_LOCK,
            pos_x as f32 + 24.0,
            pos_y as f32 + 9.0,
            0,
            0.7,
            0.7,
            [1.0, 1.0, 1.0],
        );
    }
}

/// ref: 461-518 -- one or two centred lines under the icon.
fn draw_tile_name(
    canvas: &mut dyn Canvas,
    name: &str,
    pos_x: i32,
    pos_y: i32,
    page: ChallengePage,
    disabled: bool,
    color: u32,
) {
    const AUTO_WRAP: usize = 13;
    let chars = name.chars().count();
    if chars < AUTO_WRAP {
        draw_centered(canvas, name, pos_x + 52, pos_y + 96, FONT_TILE, color);
        return;
    }
    // ref: 469 -- split at a space in the second half, else at any space
    let half = if page == ChallengePage::ChallengePageSurvival && !disabled {
        7
    } else {
        chars / 2 - 1
    };
    let mut split_at: Option<usize> = None;
    let mut fallback: Option<usize> = None;
    for (index, ch) in name.char_indices() {
        if ch == ' ' {
            let char_index = name[..index].chars().count();
            if char_index >= half {
                split_at = Some(index);
                break;
            }
            if fallback.is_none() {
                fallback = Some(index);
            }
        }
    }
    let split = split_at.or(fallback);
    match split {
        Some(at) => {
            let line1 = name[..at].trim_end();
            let line2 = name[at..].trim_start();
            draw_centered(canvas, line1, pos_x + 52, pos_y + 88, FONT_TILE, color);
            if !line2.is_empty() {
                draw_centered(canvas, line2, pos_x + 52, pos_y + 102, FONT_TILE, color);
            }
        }
        None => draw_centered(canvas, name, pos_x + 52, pos_y + 88, FONT_TILE, color),
    }
}

/// ref: 542 -- `Pluralize(aRecord, "[ONE_FLAG]", "[COUNT_FLAGS]")`
fn pluralize_flags(count: u32, strings: &ChallengeStrings<'_>) -> String {
    let key = if count == 1 {
        "[ONE_FLAG]"
    } else {
        "[COUNT_FLAGS]"
    };
    strings.get(key).replace("{COUNT}", &count.to_string())
}

/// ref: the back button. // ref: 133-139
fn draw_back_button(canvas: &mut dyn Canvas, screen: &ChallengeScreen) {
    let image = if screen.hover_back {
        IMAGE_SEEDCHOOSER_BUTTON2_GLOW
    } else {
        IMAGE_SEEDCHOOSER_BUTTON2
    };
    canvas.draw_image(image, BACK_RECT.x, BACK_RECT.y);
    draw_centered(
        canvas,
        "BACK TO MENU",
        BACK_RECT.x + BACK_RECT.width / 2,
        BACK_RECT.y + 16,
        FONT_TILE,
        0xFF_2A_2A_5A,
    );
}

/// ref: 141-157 -- the page tabs
fn draw_page_tabs(
    canvas: &mut dyn Canvas,
    screen: &ChallengeScreen,
    strings: &ChallengeStrings<'_>,
) {
    for page in [
        ChallengePage::ChallengePageSurvival,
        ChallengePage::ChallengePageChallenge,
        ChallengePage::ChallengePageLimbo,
        ChallengePage::ChallengePagePuzzle,
    ] {
        if !screen.page_tab_visible(page) {
            continue;
        }
        let rect = page_button_rect(page);
        let disabled = screen.page_tab_disabled(page);
        let color = if disabled {
            0xFF_40_40_40
        } else {
            0xFF_FF_F0_00
        };
        let label = if page == ChallengePage::ChallengePageLimbo {
            strings.get("Limbo Page")
        } else {
            page_button_label(page)
        };
        draw_centered(
            canvas,
            &label,
            rect.x + rect.width / 2,
            rect.y + rect.height / 2,
            FONT_TILE,
            color,
        );
    }
}

fn draw_centered(
    canvas: &mut dyn Canvas,
    text: &str,
    center_x: i32,
    y: i32,
    font: &str,
    color: u32,
) {
    canvas.set_font(Some(font));
    let width = canvas.text_width(text);
    canvas.draw_text(text, center_x - width / 2, y, color);
    canvas.set_font(None);
}

fn draw_wrapped(canvas: &mut dyn Canvas, text: &str, rect: Rect, font: &str, color: u32) {
    canvas.set_font(Some(font));
    let lines = crate::dialog::wrap_lines(canvas, text, rect.width);
    let offset = canvas.wrapped_text_offset();
    let line_height = canvas.font_line_height();
    let mut y = rect.y + offset;
    for line in lines {
        let width = canvas.text_width(&line);
        canvas.draw_text(&line, rect.x + (rect.width - width) / 2, y, color);
        y += line_height;
    }
    canvas.set_font(None);
}

#[cfg(test)]
mod tests {
    use super::*;
    use pvz_core::save::player::PlayerInfo;

    fn profile() -> PlayerInfo {
        PlayerInfo::new()
    }

    #[test]
    fn every_page_lays_its_tiles_out_on_the_cpp_grid() {
        // ref: 167 -- challenge tiles: (38 + col*155, 93 + row*119)
        let index =
            pvz_core::challenge_defs::challenge_index(GameMode::GamemodeChallengeWarAndPeas)
                .unwrap();
        assert_eq!(tile_rect(index), Rect::new(38, 93, 104, 115));
        let index = pvz_core::challenge_defs::challenge_index(GameMode::GamemodeChallengeFinalBoss)
            .unwrap();
        assert_eq!(
            tile_rect(index),
            Rect::new(38 + 4 * 155, 93 + 3 * 119, 104, 115)
        );
        // ref: 169 -- survival tiles start at y=125 and step by 145
        let index = pvz_core::challenge_defs::challenge_index(GameMode::GamemodeSurvivalHardStage5)
            .unwrap();
        assert_eq!(
            tile_rect(index),
            Rect::new(38 + 4 * 155, 125 + 145, 104, 115)
        );
    }

    #[test]
    fn the_page_tabs_sit_in_a_row_from_200() {
        // ref: 156
        assert_eq!(
            page_button_rect(ChallengePage::ChallengePageSurvival),
            Rect::new(200, 540, 100, 75)
        );
        assert_eq!(
            page_button_rect(ChallengePage::ChallengePagePuzzle),
            Rect::new(500, 540, 100, 75)
        );
    }

    #[test]
    fn only_the_current_page_tiles_are_visible() {
        let screen = ChallengeScreen::new(ChallengePage::ChallengePageChallenge);
        let mut visible = 0;
        for (index, def) in CHALLENGE_DEFS.iter().enumerate() {
            if screen.tile_visible(index) {
                visible += 1;
                assert_eq!(def.page, ChallengePage::ChallengePageChallenge);
            }
        }
        assert_eq!(visible, 20);
    }

    #[test]
    fn the_limbo_tab_needs_five_quick_clicks() {
        // ref: 749-769
        let mut screen = ChallengeScreen::new(ChallengePage::ChallengePageChallenge);
        assert!(!screen.page_tab_visible(ChallengePage::ChallengePageLimbo));
        for _ in 0..4 {
            screen.mouse_down(400, 300);
        }
        assert!(!screen.limbo_page_unlocked, "four is not enough");
        screen.mouse_down(400, 300);
        assert!(screen.limbo_page_unlocked);
        assert!(screen.page_tab_visible(ChallengePage::ChallengePageLimbo));
    }

    #[test]
    fn a_slow_click_series_resets_the_limbo_counter() {
        // ref: 760-762 -- more than 20 ticks between clicks resets
        let mut screen = ChallengeScreen::new(ChallengePage::ChallengePageChallenge);
        for _ in 0..4 {
            screen.mouse_down(400, 300);
        }
        screen.update_count += 21;
        screen.mouse_down(400, 300);
        assert!(!screen.limbo_page_unlocked, "the streak was broken");
        assert_eq!(screen.click_count, 1);
    }

    #[test]
    fn clicking_an_open_tile_starts_its_mode() {
        // ref: 652-657
        let profile = profile();
        let facts = ChallengeFacts {
            profile: Some(&profile),
            ..Default::default()
        };
        let mut screen = ChallengeScreen::new(ChallengePage::ChallengePageChallenge);
        let index =
            pvz_core::challenge_defs::challenge_index(GameMode::GamemodeChallengeWarAndPeas)
                .unwrap();
        let rect = tile_rect(index);
        let action = screen.mouse_up(&facts, rect.x + 10, rect.y + 10);
        assert_eq!(
            action,
            ChallengeAction::Play(GameMode::GamemodeChallengeWarAndPeas)
        );
    }

    #[test]
    fn clicking_a_locked_tile_does_nothing() {
        let profile = profile();
        let facts = ChallengeFacts {
            profile: Some(&profile),
            ..Default::default()
        };
        let mut screen = ChallengeScreen::new(ChallengePage::ChallengePageChallenge);
        // ref: 326 -- the fifth tile needs a trophy
        let index = pvz_core::challenge_defs::challenge_index(GameMode::GamemodeChallengeBeghouled)
            .unwrap();
        let rect = tile_rect(index);
        assert_eq!(
            screen.mouse_up(&facts, rect.x + 10, rect.y + 10),
            ChallengeAction::None
        );
    }

    #[test]
    fn the_back_button_leaves_and_escape_matches_it() {
        // ref: 646-650 / 667-673
        let profile = profile();
        let facts = ChallengeFacts {
            profile: Some(&profile),
            ..Default::default()
        };
        let mut screen = ChallengeScreen::new(ChallengePage::ChallengePageSurvival);
        assert_eq!(
            screen.mouse_up(&facts, BACK_RECT.x + 5, BACK_RECT.y + 5),
            ChallengeAction::BackToMenu
        );
        assert_eq!(screen.key_down(0x1B), ChallengeAction::BackToMenu);
    }

    #[test]
    fn the_unlock_animation_runs_shake_then_fade() {
        // ref: 591-621
        let profile = profile();
        let facts = ChallengeFacts {
            profile: Some(&profile),
            ..Default::default()
        };
        let mut screen = ChallengeScreen::new(ChallengePage::ChallengePageChallenge);
        screen.set_unlock_challenge_index(&facts, false);
        assert_eq!(screen.unlock_state, UnlockingState::UnlockShaking);
        assert_eq!(screen.unlock_state_counter, 100);

        let mut rand = |_: f32, _: f32| 1.5;
        // burn the 100 shake ticks
        let mut foley = None;
        for _ in 0..100 {
            foley = screen.update(&mut rand);
        }
        assert_eq!(foley, Some(UnlockFoley::Paper));
        assert_eq!(screen.unlock_state, UnlockingState::UnlockFading);
        assert_eq!(screen.unlock_state_counter, 50);
        for _ in 0..50 {
            screen.update(&mut rand);
        }
        assert_eq!(screen.unlock_state, UnlockingState::UnlockOff);
        assert_eq!(screen.unlock_challenge_index, -1);
    }

    #[test]
    fn a_locked_tile_asks_for_more_trophies_in_its_tooltip() {
        // ref: 693-741
        let profile = profile();
        let facts = ChallengeFacts {
            profile: Some(&profile),
            ..Default::default()
        };
        let screen = ChallengeScreen::new(ChallengePage::ChallengePageChallenge);
        let index = pvz_core::challenge_defs::challenge_index(GameMode::GamemodeChallengeBeghouled)
            .unwrap();
        let rect = tile_rect(index);
        assert_eq!(
            screen.locked_tooltip(&facts, rect.x + 10, rect.y + 10),
            Some("[FINISH_ADVENTURE_TOOLTIP]")
        );
        // an open tile has no tooltip
        let index =
            pvz_core::challenge_defs::challenge_index(GameMode::GamemodeChallengeWarAndPeas)
                .unwrap();
        let rect = tile_rect(index);
        assert_eq!(
            screen.locked_tooltip(&facts, rect.x + 10, rect.y + 10),
            None
        );
    }

    #[test]
    fn the_trophy_targets_match_the_cpp() {
        // ref: 577
        assert_eq!(trophies_total(ChallengePage::ChallengePageSurvival), 10);
        assert_eq!(trophies_total(ChallengePage::ChallengePageChallenge), 20);
        assert_eq!(trophies_total(ChallengePage::ChallengePagePuzzle), 18);
        assert_eq!(trophies_total(ChallengePage::ChallengePageLimbo), 0);
    }

    #[test]
    fn the_page_heading_follows_the_tab() {
        // ref: 571-573
        assert_eq!(
            page_title(ChallengePage::ChallengePageSurvival),
            "[PICK_AREA]"
        );
        assert_eq!(
            page_title(ChallengePage::ChallengePagePuzzle),
            "[SCARY_POTTER]"
        );
        assert_eq!(
            page_title(ChallengePage::ChallengePageChallenge),
            "[PICK_CHALLENGE]"
        );
    }
}
