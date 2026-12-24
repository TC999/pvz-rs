//! The award screen: the level-complete trophy, the Zombie Note pages, and the
//! help note the selector's help button opens.
//!
//! Clean-room rewrite of `AwardScreen` (Widget/AwardScreen.cpp) for the paths
//! this port reaches:
//!
//! * `AWARD_HELP_ZOMBIENOTE` — what the selector's help button shows
//!   (GameSelector.cpp:1217-1220). It is a paper note over the day lawn.
//! * `AWARD_FORLEVEL` — the level-end award: a trophy, a shovel, the almanac,
//!   the car keys, the taco, the watering can, the Zombie Note pages, and the
//!   plain "new plant" card every other level shows.
//! * the achievements reel (`mShowingAchievements`) is `AwardScreen::DrawAchievements`
//!   (599-624); it reuses the achievement table from `achievements`.
//!
//! The credit roll (`AWARD_CREDITS_ZOMBIENOTE`) needs `CreditScreen`, which is a
//! separate 79k-line-batch screen and stays out of this module; the type is
//! carried so the state machine can tell it apart.

use crate::widget::Canvas;
use pvz_core::enums::{AwardType, BackgroundType, SeedType};
use pvz_core::rect::Rect;

use crate::achievements::{draw_reel, update_reel, ReelItem};

/// ref: the note backdrop. // ref: AwardScreen.cpp:311-312
pub const IMAGE_ZOMBIE_NOTE: &str = "IMAGE_ZOMBIE_NOTE";
/// ref: 312 — the help note's text page
pub const IMAGE_ZOMBIE_NOTE_HELP: &str = "IMAGE_ZOMBIE_NOTE_HELP";
/// ref: 354 / 366 / 378 / 390 / 402 — the five story-note pages
pub const IMAGE_ZOMBIE_NOTE1: &str = "IMAGE_ZOMBIE_NOTE1";
pub const IMAGE_ZOMBIE_NOTE2: &str = "IMAGE_ZOMBIE_NOTE2";
pub const IMAGE_ZOMBIE_NOTE3: &str = "IMAGE_ZOMBIE_NOTE3";
pub const IMAGE_ZOMBIE_NOTE4: &str = "IMAGE_ZOMBIE_NOTE4";
pub const IMAGE_ZOMBIE_FINAL_NOTE: &str = "IMAGE_ZOMBIE_FINAL_NOTE";
/// ref: DrawBottom (268) — the trophy-background panel
pub const IMAGE_AWARDSCREEN_BACK: &str = "IMAGE_AWARDSCREEN_BACK";
/// ref: 342 / 348 / 360 / 372 / 384 / 396 — the award props
pub const IMAGE_TROPHY_HI_RES: &str = "IMAGE_TROPHY_HI_RES";
pub const IMAGE_SHOVEL_HI_RES: &str = "IMAGE_SHOVEL_HI_RES";
pub const IMAGE_ALMANAC: &str = "IMAGE_ALMANAC";
pub const IMAGE_CARKEYS: &str = "IMAGE_CARKEYS";
pub const IMAGE_TACO: &str = "IMAGE_TACO";
pub const IMAGE_WATERINGCAN: &str = "IMAGE_WATERINGCAN";
pub const IMAGE_SUNFLOWER_TROPHY: &str = "IMAGE_SUNFLOWER_TROPHY";
/// ref: 301 / 310 / 352 / 364 / 376 / 388 / 400 — the note backdrops
pub const IMAGE_BACKGROUND1: &str = "IMAGE_BACKGROUND1";
pub const IMAGE_BACKGROUND2: &str = "IMAGE_BACKGROUND2";
pub const IMAGE_BACKGROUND6BOSS: &str = "IMAGE_BACKGROUND6BOSS";
/// ref: DrawAwardSeed (285-287) — the big seed packet
pub const IMAGE_SEEDS: &str = "IMAGE_SEEDS";
pub const IMAGE_PACKET_PLANTS: &str = "IMAGE_PACKET_PLANTS";
/// ref: the two fonts the screen uses
pub const FONT_DWARVENTODCRAFT24: &str = "FONT_DWARVENTODCRAFT24";
pub const FONT_DWARVENTODCRAFT18YELLOW: &str = "FONT_DWARVENTODCRAFT18YELLOW";
pub const FONT_BRIANNETOD16: &str = "FONT_BRIANNETOD16";
pub const FONT_HOUSEOFTERROR28: &str = "FONT_HOUSEOFTERROR28";
pub const FONT_DWARVENTODCRAFT15: &str = "FONT_DWARVENTODCRAFT15";
pub const FONT_BRIANNETOD12: &str = "FONT_BRIANNETOD12";
pub const FONT_HOUSEOFTERROR20: &str = "FONT_HOUSEOFTERROR20";
pub const FONT_DWARVENTODCRAFT12: &str = "FONT_DWARVENTODCRAFT12";

/// ref: BOARD_WIDTH (ConstEnums.h) — the canvas the screen draws in
pub const BOARD_WIDTH: i32 = 800;
pub const BOARD_HEIGHT: i32 = 600;

/// ref: the fade-in length (AwardScreen.cpp:44)
pub const FADE_IN_TICKS: i32 = 180;

/// ref: the main-menu button art (AwardScreen.cpp:137-147)
pub const IMAGE_SEEDCHOOSER_BUTTON: &str = "IMAGE_SEEDCHOOSER_BUTTON";
pub const IMAGE_SEEDCHOOSER_BUTTON_DISABLED: &str = "IMAGE_SEEDCHOOSER_BUTTON_DISABLED";
pub const IMAGE_SEEDCHOOSER_BUTTON_GLOW: &str = "IMAGE_SEEDCHOOSER_BUTTON_GLOW";

/// Which images the screen draws with.
/// // ref: the `mLoadedResourceNames` table (49-135)
pub fn scene_images(award: AwardType, level: i32, paper_note: bool) -> Vec<&'static str> {
    let mut ids = vec![IMAGE_AWARDSCREEN_BACK, IMAGE_SEEDS, IMAGE_PACKET_PLANTS];
    match award {
        AwardType::AwardCreditsZombienote => {
            ids.extend([IMAGE_BACKGROUND6BOSS, IMAGE_ZOMBIE_NOTE]);
        }
        AwardType::AwardHelpZombienote => {
            ids.extend([IMAGE_BACKGROUND1, IMAGE_ZOMBIE_NOTE, IMAGE_ZOMBIE_NOTE_HELP]);
        }
        _ => {
            // ref: 100-132 -- the adventure milestones pick their backdrop + page
            match level {
                10 => ids.extend([IMAGE_BACKGROUND1, IMAGE_ZOMBIE_NOTE, IMAGE_ZOMBIE_NOTE1]),
                20 => ids.extend([IMAGE_BACKGROUND2, IMAGE_ZOMBIE_NOTE, IMAGE_ZOMBIE_NOTE2]),
                30 => ids.extend([IMAGE_BACKGROUND1, IMAGE_ZOMBIE_NOTE, IMAGE_ZOMBIE_NOTE3]),
                40 => ids.extend([IMAGE_BACKGROUND2, IMAGE_ZOMBIE_NOTE, IMAGE_ZOMBIE_NOTE4]),
                50 => ids.extend([
                    IMAGE_BACKGROUND1,
                    IMAGE_ZOMBIE_NOTE,
                    IMAGE_ZOMBIE_FINAL_NOTE,
                ]),
                5 => ids.push(IMAGE_SHOVEL_HI_RES),
                15 => ids.push(IMAGE_ALMANAC),
                25 => ids.push(IMAGE_CARKEYS),
                35 => ids.push(IMAGE_TACO),
                45 => ids.push(IMAGE_WATERINGCAN),
                _ => {}
            }
        }
    }
    if paper_note {
        ids.push(IMAGE_ZOMBIE_NOTE);
    }
    // ref: 137-174 -- the three buttons' art rides every award screen
    ids.extend([
        IMAGE_SEEDCHOOSER_BUTTON,
        IMAGE_SEEDCHOOSER_BUTTON_DISABLED,
        IMAGE_SEEDCHOOSER_BUTTON_GLOW,
        IMAGE_SEEDCHOOSER_BUTTON2,
        IMAGE_SEEDCHOOSER_BUTTON2_GLOW,
    ]);
    ids
}

/// ref: `AwardScreen::IsPaperNote` (257-264) — the notes fade in over black and
/// stop the music, the other awards fade in over white.
pub fn is_paper_note(award: AwardType, level: i32) -> bool {
    if matches!(
        award,
        AwardType::AwardCreditsZombienote | AwardType::AwardHelpZombienote
    ) {
        return true;
    }
    matches!(level, 10 | 20 | 30 | 40 | 50)
}

/// ref: `PvzpAnimateCurve(180, 0, mFadeInCounter, 255, 0, CURVE_LINEAR)`
/// (420) — the black/white veil the screen opens with.
pub fn fade_alpha(fade_in_counter: i32) -> i32 {
    // the curve runs from 255 at counter 180 down to 0 at counter 0
    if fade_in_counter >= FADE_IN_TICKS {
        return 255;
    }
    if fade_in_counter <= 0 {
        return 0;
    }
    fade_in_counter * 255 / FADE_IN_TICKS
}

/// ref: `PvzpDrawStringWrapped`'s word wrap, used by the note and Dave's bubble.
/// Returns the lines the text breaks into at `width` pixels.
///
/// The C++ helper skips `{...}` format/control words, wraps Latin text at
/// spaces, wraps CJK text per character (auto-break chars), and never leaves
/// closing punctuation at the start of a line.
pub fn wrap_text(canvas: &dyn Canvas, text: &str, width: i32) -> Vec<String> {
    enum Token {
        Word(String),
        Char(char),
        Space,
        Newline,
    }

    let mut tokens = Vec::new();
    let mut word = String::new();
    let mut chars = text.chars();
    while let Some(ch) = chars.next() {
        if ch == '{' {
            // ref: PvzpDrawStringWrappedHelper (PvzpStringFile.cpp:338-355) --
            // a complete {control} word is consumed without drawing.
            let mut closed = false;
            for next in chars.by_ref() {
                if next == '}' {
                    closed = true;
                    break;
                }
            }
            if closed {
                if !word.is_empty() {
                    tokens.push(Token::Word(std::mem::take(&mut word)));
                }
                continue;
            }
            word.push('{');
        } else if ch == '\n' {
            if !word.is_empty() {
                tokens.push(Token::Word(std::mem::take(&mut word)));
            }
            tokens.push(Token::Newline);
        } else if ch.is_whitespace() {
            if !word.is_empty() {
                tokens.push(Token::Word(std::mem::take(&mut word)));
            }
            tokens.push(Token::Space);
        } else if ch.is_ascii() {
            word.push(ch);
        } else {
            if !word.is_empty() {
                tokens.push(Token::Word(std::mem::take(&mut word)));
            }
            tokens.push(Token::Char(ch));
        }
    }
    if !word.is_empty() {
        tokens.push(Token::Word(word));
    }

    let is_closing = |ch: char| {
        matches!(
            ch,
            ',' | '.' | ';' | ':' | '!' | '?' | ')' | ']' | '}' | '，' | '。' | '；' | '：'
                | '！' | '？' | '、' | '）' | '』' | '」' | '】' | '》' | '…'
        )
    };
    let is_opening = |ch: char| matches!(ch, '(' | '[' | '（' | '《' | '『' | '「' | '【' | '“');

    let mut lines = Vec::new();
    let mut line = String::new();
    let place = |piece: &str, lines: &mut Vec<String>, line: &mut String| {
        let candidate = format!("{line}{piece}");
        let keep_together = piece.chars().all(is_closing)
            || line.chars().last().is_some_and(is_opening);
        if canvas.text_width(&candidate) <= width || line.is_empty() || keep_together {
            *line = candidate;
        } else {
            lines.push(line.trim_end().to_string());
            line.clear();
            line.push_str(piece);
        }
    };
    for token in tokens {
        match token {
            Token::Newline => {
                lines.push(line.trim_end().to_string());
                line.clear();
            }
            Token::Space => {
                if !line.is_empty() {
                    line.push(' ');
                }
            }
            Token::Word(piece) => place(&piece, &mut lines, &mut line),
            Token::Char(ch) => {
                let piece = ch.to_string();
                place(&piece, &mut lines, &mut line);
            }
        }
    }
    if !line.is_empty() {
        lines.push(line.trim_end().to_string());
    }
    lines
}

/// Draw one wrapped, centred block of text.
/// // ref: PvzpDrawStringWrapped + DS_ALIGN_CENTER_VERTICAL_MIDDLE
fn draw_wrapped_centered(
    canvas: &mut dyn Canvas,
    text: &str,
    rect: (i32, i32, i32, i32),
    font: &str,
    color: u32,
) {
    canvas.set_font(Some(font));
    let lines = wrap_text(canvas, text, rect.2);
    // ref: Graphics.cpp:1206 -- the box top plus `ascent - ascentPadding` is
    // the first baseline; `GetLineSpacing` is the gap to the next one
    let offset = canvas.wrapped_text_offset();
    let line_height = canvas.font_line_height();
    let total = lines.len() as i32 * line_height;
    let mut y = rect.1 + (rect.3 - total) / 2 + offset;
    for line in &lines {
        let width = canvas.text_width(line);
        canvas.draw_text(line, rect.0 + (rect.2 - width) / 2, y, color);
        y += line_height;
    }
    canvas.set_font(None);
}

/// Draw one centred string. // ref: PvzpDrawString(..., DS_ALIGN_CENTER)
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

/// ref: the title colour on the award panel (269)
pub const TITLE_COLOR: u32 = 0xFF_D5_9F_2B;
/// ref: the award-name colour (270)
pub const AWARD_COLOR: u32 = 0xFFFF_FFFF;
/// ref: the message colour (271)
pub const MESSAGE_COLOR: u32 = 0xFF_28_32_5A;
/// ref: the "found note" caption colour (355)
pub const FOUND_NOTE_COLOR: u32 = 0xFF_FF_C8_00;

/// ref: `AwardScreen::DrawBottom` (266-272)
pub fn draw_bottom(canvas: &mut dyn Canvas, title: &str, award: &str, message: &str) {
    canvas.draw_image(IMAGE_AWARDSCREEN_BACK, 0, 0);
    draw_centered(
        canvas,
        title,
        BOARD_WIDTH / 2,
        58,
        FONT_DWARVENTODCRAFT24,
        TITLE_COLOR,
    );
    draw_centered(
        canvas,
        award,
        BOARD_WIDTH / 2,
        326,
        FONT_DWARVENTODCRAFT18YELLOW,
        AWARD_COLOR,
    );
    draw_wrapped_centered(
        canvas,
        message,
        (285, 360, 230, 90),
        FONT_BRIANNETOD16,
        MESSAGE_COLOR,
    );
}

/// Draw one note page over its backdrop.
/// // ref: 350-356 / 362-368 / 374-380 / 386-392 / 398-404
fn draw_note_page(
    canvas: &mut dyn Canvas,
    background: &str,
    page: &str,
    page_x: i32,
    page_y: i32,
    caption: Option<&str>,
) {
    // ref: DrawImage(IMAGE_BACKGROUND1, -700, -300, 2800, 1200) — the backdrop
    // is stretched well past the canvas
    // ref: Graphics::DrawImage(image, x, y, w, h) -- the backdrop is *stretched*
    // over the whole screen, not clipped to a source rectangle
    canvas.draw_image_scaled(background, -700, -300, 2800, 1200);
    canvas.draw_image(IMAGE_ZOMBIE_NOTE, 80, 80);
    canvas.draw_image(page, page_x, page_y);
    if let Some(text) = caption {
        draw_centered(
            canvas,
            text,
            BOARD_WIDTH / 2,
            70,
            FONT_DWARVENTODCRAFT24,
            FOUND_NOTE_COLOR,
        );
    }
}

/// The award a level hands out. // ref: DrawAwardSeed (274-288)
///
/// `level` is the profile level *before* the increment, matching
/// `GetAwardSeedForLevel(mPlayerInfo->GetLevel() - 1)`.
pub fn award_seed_for(level: i32) -> i32 {
    pvz_core::board::Board::award_seed_for_level(level - 1)
}

/// One `GameButton` of the award screen. // ref: GameButton.h:44-77
///
/// The C++ keeps three of them (`mStartButton`, `mMenuButton`,
/// `mContinueButton`) and draws each one over the note. The port keeps the same
/// three, with the members that decide what the player sees.
#[derive(Debug, Clone, PartialEq)]
pub struct AwardButton {
    /// the button's label *before* `PvzpStringTranslate`; drawn through the
    /// caller's `strings` closure
    pub label: &'static str,
    /// ref: mX/mY/mWidth/mHeight after `Resize`
    pub rect: Rect,
    /// ref: mButtonImage / mOverImage / mDownImage / mDisabledImage
    pub normal: Option<&'static str>,
    pub over: Option<&'static str>,
    pub down: Option<&'static str>,
    pub disabled_art: Option<&'static str>,
    /// ref: mOverOverlayImage + `DRAWMODE_ADDITIVE` while hovered
    pub over_overlay: Option<&'static str>,
    pub font: &'static str,
    pub label_color: u32,
    pub label_hilite_color: u32,
    /// ref: mButtonOffsetX / mButtonOffsetY -- the art's static offset
    pub button_offset: (i32, i32),
    /// ref: mTextOffsetX / mTextOffsetY
    pub text_offset: (i32, i32),
    /// ref: mTranslateX / mTranslateY -- the pressed-shift the factory sets to 1
    pub translate: (i32, i32),
    /// ref: mBtnNoDraw
    pub no_draw: bool,
    /// ref: mDisabled
    pub disabled: bool,
    /// ref: mIsOver / mIsDown, refreshed by [`AwardScreen::update`]
    pub is_over: bool,
    pub is_down: bool,
}

impl AwardButton {
    /// ref: `GameButton::IsMouseOver` (229-247) -- a disabled or hidden button
    /// never reports the pointer, and neither does one behind a message box.
    pub fn is_mouse_over(&self, x: i32, y: i32, dialog_open: bool) -> bool {
        if self.disabled || self.no_draw || dialog_open {
            return false;
        }
        self.rect.contains(x, y)
    }

    /// ref: `GameButton::IsButtonDown` (133-136)
    pub fn is_button_down(&self) -> bool {
        self.is_down && self.is_over && !self.disabled && !self.no_draw
    }

    /// The image the button paints right now, plus the pressed shift.
    /// // ref: `GameButton::Draw` (169-216)
    pub fn paint(&self) -> Option<(&'static str, (i32, i32))> {
        if self.no_draw {
            return None;
        }
        if self.is_button_down() {
            let image = self
                .down
                .or(self.over)
                .or(self.normal)
                .or(self.disabled_art)?;
            return Some((image, (1, 1)));
        }
        if self.disabled {
            if let Some(image) = self.disabled_art.or(self.normal) {
                return Some((image, (0, 0)));
            }
        }
        let image = if self.is_over {
            self.over.or(self.normal)?
        } else {
            self.normal?
        };
        Some((image, (0, 0)))
    }
}

/// What a click or key on the award screen does.
/// // ref: AwardScreen::MouseUp (583-597) and KeyDown (452-472)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AwardAction {
    None,
    /// ref: `StartButtonPressed` (474-573): the help note's `[MAIN_MENU_BUTTON]`
    /// closes the screen and returns to the selector (484-488)
    Start,
    /// ref: 591-595 -- the top-right "main menu" plate
    Menu,
    /// ref: 589-590 -- the achievements reel's continue
    Continue,
}

/// The keys the award screen reacts to. // ref: KeyCode
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AwardKey {
    Space,
    Enter,
    Escape,
}

/// The award screen's state. // ref: `AwardScreen` (Widget/AwardScreen.h)
///
/// The C++ owns its buttons as `unique_ptr<GameButton>` members; the port builds
/// the same three for the requested award type and drives them from
/// [`AwardScreen::update`], so the fade, the hover highlight and the click all
/// follow the original.
#[derive(Debug, Clone)]
pub struct AwardScreen {
    pub award_type: AwardType,
    pub level: i32,
    /// ref: mFadeInCounter -- 180 on entry, decremented once per tick (449)
    pub fade_in_counter: i32,
    /// ref: mStartButton
    pub start_button: AwardButton,
    /// ref: mMenuButton
    pub menu_button: AwardButton,
    /// ref: mContinueButton
    pub continue_button: AwardButton,
    /// ref: `mApp->HasFinishedAdventure()`, which gates the menu plate
    pub has_finished_adventure: bool,
    /// ref: mShowingAchievements -- the earned reel takes over the screen
    pub showing_achievements: bool,
    /// ref: mAchievementAnimTime -- ticks since the reel started
    pub achievement_anim_time: i32,
    /// ref: mAchievementItems
    pub achievement_items: Vec<ReelItem>,
    /// ref: mShowStartButtonAfterAchievements
    pub show_start_after: bool,
    /// ref: mShowMenuButtonAfterAchievements
    pub show_menu_after: bool,
}

impl AwardScreen {
    /// Build the screen for one award type.
    /// // ref: `AwardScreen::AwardScreen` (40-253)
    pub fn new(award_type: AwardType, level: i32, has_finished_adventure: bool) -> Self {
        let mut start = AwardButton {
            label: "[NEXT_LEVEL_BUTTON]",
            // ref: 146 -- Resize(324, 500, 156, 42) over IMAGE_SEEDCHOOSER_BUTTON
            rect: Rect::new(324, 500, 156, 42),
            normal: Some(IMAGE_SEEDCHOOSER_BUTTON),
            over: None,
            down: None,
            disabled_art: Some(IMAGE_SEEDCHOOSER_BUTTON_DISABLED),
            over_overlay: Some(IMAGE_SEEDCHOOSER_BUTTON_GLOW),
            font: FONT_DWARVENTODCRAFT15,
            label_color: BUTTON_LABEL_COLOR,
            label_hilite_color: BUTTON_LABEL_COLOR,
            button_offset: (0, 0),
            // ref: 147 -- mTextOffsetY = -1
            text_offset: (0, -1),
            translate: (1, 1),
            no_draw: false,
            disabled: false,
            is_over: false,
            is_down: false,
        };
        let mut menu = AwardButton {
            // ref: 165 -- the plate's own label, not the start button's
            label: "[AWARD_MAIN_MENU_BUTTON]",
            // ref: 173 -- Resize(677, 16, 111, 26) over IMAGE_SEEDCHOOSER_BUTTON2
            rect: Rect::new(677, 16, 111, 26),
            normal: Some(IMAGE_SEEDCHOOSER_BUTTON2),
            over: Some(IMAGE_SEEDCHOOSER_BUTTON2_GLOW),
            down: None,
            disabled_art: None,
            over_overlay: None,
            font: FONT_BRIANNETOD12,
            label_color: MENU_LABEL_COLOR,
            label_hilite_color: MENU_LABEL_COLOR,
            button_offset: (0, 0),
            // ref: 174 -- mTextOffsetY = 1
            text_offset: (0, 1),
            translate: (1, 1),
            no_draw: false,
            disabled: false,
            is_over: false,
            is_down: false,
        };
        let continue_button = AwardButton {
            label: "[CONTINUE_BUTTON]",
            // ref: 158 -- Resize(324, 515, 156, 42)
            rect: Rect::new(324, 515, 156, 42),
            normal: Some(IMAGE_SEEDCHOOSER_BUTTON),
            over: None,
            down: None,
            disabled_art: Some(IMAGE_SEEDCHOOSER_BUTTON_DISABLED),
            over_overlay: Some(IMAGE_SEEDCHOOSER_BUTTON_GLOW),
            font: FONT_DWARVENTODCRAFT15,
            label_color: BUTTON_LABEL_COLOR,
            label_hilite_color: BUTTON_LABEL_COLOR,
            button_offset: (0, 0),
            text_offset: (0, -1),
            translate: (1, 1),
            // ref: 161-162 -- hidden and disabled until the reel lands
            no_draw: true,
            disabled: true,
            is_over: false,
            is_down: false,
        };

        // ref: 175-179 -- a brand-new save cannot reach the menu yet
        if !has_finished_adventure && level <= 3 {
            menu.no_draw = true;
            menu.disabled = true;
        }

        match award_type {
            // ref: 181-198 -- the credit note swaps in the play-button art
            AwardType::AwardCreditsZombienote => {
                start.label = "[ROLL_CREDITS]";
                start.normal = Some(IMAGE_CREDITS_PLAYBUTTON);
                start.disabled_art = None;
                start.over_overlay = None;
                start.font = FONT_HOUSEOFTERROR20;
                start.label_color = 0xFFFF_FFFF;
                start.label_hilite_color = BUTTON_LABEL_COLOR;
                start.rect = Rect::new(325, 505, 190, 73);
                start.text_offset = (33, -2);
                start.button_offset = (-2, 8);
            }
            // ref: 199-204 -- the help note: one button, the menu plate hidden
            AwardType::AwardHelpZombienote => {
                start.label = "[MAIN_MENU_BUTTON]";
                menu.no_draw = true;
                menu.disabled = true;
            }
            // ref: 205-210 -- every non-adventure award goes back to the menu
            _ if !is_adventure_award(award_type) => {
                start.label = "[MAIN_MENU_BUTTON]";
                menu.no_draw = true;
                menu.disabled = true;
            }
            // ref: 211-217 -- finishing the adventure levels to a "continue"
            _ if level == 1 && has_finished_adventure => {
                start.label = "[CONTINUE_BUTTON]";
                menu.no_draw = true;
                menu.disabled = true;
            }
            // ref: 218-223
            _ if level == 15 => start.label = "[VIEW_ALMANAC_BUTTON]",
            _ if level == 25 || level == 35 || level == 45 => start.label = "[CONTINUE_BUTTON]",
            _ => start.label = "[NEXT_LEVEL_BUTTON]",
        }

        // ref: 245-250 -- a paper note slides its button down 20 px
        if is_paper_note(award_type, level) {
            start.rect.y += 20;
        }

        Self {
            award_type,
            level,
            // ref: 44 -- mFadeInCounter = 180
            fade_in_counter: FADE_IN_TICKS,
            start_button: start,
            menu_button: menu,
            continue_button,
            has_finished_adventure,
            // ref: 47-52 -- the reel only plays for an achievement award
            showing_achievements: false,
            // ref: 45
            achievement_anim_time: 0,
            achievement_items: Vec::new(),
            // ref: 236-237 -- recorded from the buttons' visibility
            show_start_after: true,
            show_menu_after: true,
        }
    }

    /// ref: `AwardScreen::IsPaperNote` (257-264)
    pub fn is_paper(&self) -> bool {
        is_paper_note(self.award_type, self.level)
    }

    /// Attach the earned reel and let it take over the note.
    ///
    /// // ref: AwardScreen.cpp:57-85 (the items) + 235-242 (the buttons hide
    /// until the reel lands). The shell builds the items with
    /// `achievements::build_reel`, which also marks them shown.
    pub fn with_achievements(mut self, items: Vec<ReelItem>) -> Self {
        if items.is_empty() {
            return self;
        }
        // ref: 236-237 -- remember what the note would have drawn
        self.show_start_after = !self.start_button.no_draw;
        self.show_menu_after = !self.menu_button.no_draw;
        // ref: 238-241 -- hide the note's buttons while the reel plays
        self.start_button.no_draw = true;
        self.start_button.disabled = true;
        self.menu_button.no_draw = true;
        self.menu_button.disabled = true;
        self.continue_button.label = "[CONTINUE_BUTTON]";
        self.continue_button.no_draw = true;
        self.continue_button.disabled = true;
        self.achievement_items = items;
        self.achievement_anim_time = 0;
        self.showing_achievements = true;
        self
    }

    /// End the reel and bring the note's buttons back.
    ///
    /// // ref: `AwardScreen::AchievementsContinuePressed` (637-651)
    pub fn dismiss_reel(&mut self) {
        // ref: 643-648 -- restore the buttons the reel hid, hide the continue
        self.start_button.no_draw = !self.show_start_after;
        self.start_button.disabled = !self.show_start_after;
        self.menu_button.no_draw = !self.show_menu_after;
        self.menu_button.disabled = !self.show_menu_after;
        self.continue_button.no_draw = true;
        self.continue_button.disabled = true;
        self.showing_achievements = false;
    }

    /// The reel's current animation clock (diagnostic/test accessor).
    pub fn achievement_anim_time(&self) -> i32 {
        self.achievement_anim_time
    }

    /// One logic tick. // ref: `AwardScreen::Update` (425-450)
    pub fn update(&mut self, pointer: (i32, i32), mouse_down: bool, dialog_open: bool) {
        // ref: 427-442 -- the reel slides in one step per tick; the continue
        // button only appears once the last card has landed
        if self.showing_achievements {
            self.achievement_anim_time += 1;
            let landed = update_reel(&mut self.achievement_items, self.achievement_anim_time);
            if landed {
                self.continue_button.no_draw = false;
                self.continue_button.disabled = false;
            }
        }
        self.start_button.is_over =
            self.start_button
                .is_mouse_over(pointer.0, pointer.1, dialog_open);
        self.start_button.is_down = mouse_down && self.start_button.is_over;
        self.menu_button.is_over =
            self.menu_button
                .is_mouse_over(pointer.0, pointer.1, dialog_open);
        self.menu_button.is_down = mouse_down && self.menu_button.is_over;
        self.continue_button.is_over =
            self.continue_button
                .is_mouse_over(pointer.0, pointer.1, dialog_open);
        self.continue_button.is_down = mouse_down && self.continue_button.is_over;

        // ref: 449 -- the fade counts down one per tick
        if self.fade_in_counter > 0 {
            self.fade_in_counter -= 1;
        }
    }

    /// ref: `AwardScreen::MouseUp` (583-597) -- a click counts only when the
    /// release lands on a button the pointer is still inside of.
    pub fn mouse_up(&self, x: i32, y: i32) -> AwardAction {
        if self.start_button.is_mouse_over(x, y, false) {
            return AwardAction::Start;
        }
        if self.continue_button.is_mouse_over(x, y, false) {
            return AwardAction::Continue;
        }
        if self.menu_button.is_mouse_over(x, y, false) {
            return AwardAction::Menu;
        }
        AwardAction::None
    }

    /// ref: `AwardScreen::KeyDown` (452-472) -- SPACE/RETURN press the start
    /// button; ESC takes the menu plate when it is live and otherwise does the
    /// same as start.
    pub fn key_down(&self, key: AwardKey) -> AwardAction {
        match key {
            AwardKey::Space | AwardKey::Enter => AwardAction::Start,
            AwardKey::Escape => {
                if !self.menu_button.disabled && !self.menu_button.no_draw {
                    AwardAction::Menu
                } else {
                    AwardAction::Start
                }
            }
        }
    }

    /// Whether the pointer should show the hand cursor.
    /// // ref: 447 -- `CURSOR_HAND` over any live button, `CURSOR_POINTER` else
    pub fn wants_hand_cursor(&self) -> bool {
        self.start_button.is_over || self.menu_button.is_over || self.continue_button.is_over
    }

    /// The alpha of the opening veil. // ref: 420-421
    pub fn veil_alpha(&self) -> i32 {
        fade_alpha(self.fade_in_counter)
    }
}

/// ref: the label colour of the two rounded buttons (144-145)
pub const BUTTON_LABEL_COLOR: u32 = 0xFF_D5_9F_2B;
/// ref: the menu plate's label colour (170)
pub const MENU_LABEL_COLOR: u32 = 0xFF_2A_2A_5A;
/// ref: the credit note's play button (184)
pub const IMAGE_CREDITS_PLAYBUTTON: &str = "IMAGE_CREDITS_PLAYBUTTON";
pub const IMAGE_SEEDCHOOSER_BUTTON2: &str = "IMAGE_SEEDCHOOSER_BUTTON2";
pub const IMAGE_SEEDCHOOSER_BUTTON2_GLOW: &str = "IMAGE_SEEDCHOOSER_BUTTON2_GLOW";

/// ref: 205 -- `mApp->IsAdventureMode()` for the button table. The port only
/// raises the award screen for adventure levels and the two notes, so anything
/// but those two notes counts as adventure.
fn is_adventure_award(award: AwardType) -> bool {
    !matches!(
        award,
        AwardType::AwardCreditsZombienote | AwardType::AwardHelpZombienote
    )
}
/// Draw the whole award screen.
///
/// `strings` resolves the localization keys the C++ passes through
/// `GetString`; the port passes them straight through so an untranslated build
/// shows the bracketed keys exactly like the C++ does.
pub fn draw_award(
    canvas: &mut dyn Canvas,
    award: AwardType,
    level: i32,
    fade_in_counter: i32,
    strings: &dyn Fn(&str, &str) -> String,
) {
    let mut screen = AwardScreen::new(award, level, level > 1);
    screen.fade_in_counter = fade_in_counter;
    draw_screen(canvas, &screen, strings);
}

/// Draw one prepared award screen: the note, its three buttons and the veil.
/// // ref: `AwardScreen::Draw` (290-423)
pub fn draw_screen(
    canvas: &mut dyn Canvas,
    screen: &AwardScreen,
    strings: &dyn Fn(&str, &str) -> String,
) {
    let award = screen.award_type;
    let level = screen.level;
    let paper_note = screen.is_paper();

    if screen.showing_achievements {
        // ref: 295-296 -- the earned reel replaces the whole note
        draw_reel(canvas, &screen.achievement_items, strings);
    } else {
        match award {
            // ref: 308-313 -- the help note the selector opens
            AwardType::AwardHelpZombienote => {
                // ref: 310 -- DrawImage(image, x, y, w, h) stretches the backdrop
                canvas.draw_image_scaled(IMAGE_BACKGROUND1, -700, -300, 2800, 1200);
                canvas.draw_image(IMAGE_ZOMBIE_NOTE, 80, 80);
                canvas.draw_image(IMAGE_ZOMBIE_NOTE_HELP, 131, 132);
            }
            // ref: 297-307 -- the credit roll's note (the roll itself is CreditScreen)
            AwardType::AwardCreditsZombienote => {
                // ref: 299-302 -- a blue colourize over the stretched boss backdrop
                canvas.draw_image_scaled_tinted(
                    IMAGE_BACKGROUND6BOSS,
                    -900,
                    -400,
                    2800,
                    1200,
                    [0.49, 0.78, 1.0],
                    1.0,
                );
                canvas.fill_rect(
                    pvz_core::rect::Rect::new(0, 525, BOARD_WIDTH, BOARD_HEIGHT),
                    0x40_00_00_00,
                );
                canvas.draw_image(IMAGE_ZOMBIE_NOTE, 75, 60);
            }
            _ => draw_level_award(canvas, level, strings),
        }
    }

    // ref: 416-418 -- the three buttons paint over the note
    draw_button(canvas, &screen.start_button, strings);
    draw_button(canvas, &screen.menu_button, strings);
    draw_button(canvas, &screen.continue_button, strings);

    // ref: 420-422 -- the opening veil
    let alpha = screen.veil_alpha();
    if alpha > 0 {
        let veil = if paper_note { 0x0000_0000 } else { 0x00FF_FFFF };
        canvas.fill_rect(
            pvz_core::rect::Rect::new(0, 0, BOARD_WIDTH, BOARD_HEIGHT),
            veil | ((alpha as u32) << 24),
        );
    }
}

/// One `GameButton` over the note. // ref: `GameButton::Draw` (138-219)
fn draw_button(
    canvas: &mut dyn Canvas,
    button: &AwardButton,
    strings: &dyn Fn(&str, &str) -> String,
) {
    let Some((image, shift)) = button.paint() else {
        return;
    };
    let art_x = button.rect.x + button.button_offset.0;
    let art_y = button.rect.y + button.button_offset.1;
    if button.is_button_down() {
        // ref: 200-205 -- the pressed frame draws the art one pixel down-right
        canvas.draw_image(image, art_x + shift.0, art_y + shift.1);
    } else {
        canvas.draw_image(image, art_x, art_y);
    }

    // ref: 156-166 -- the label is centred on the button's rect (mLabelJustify
    // is the default BUTTON_LABEL_CENTER) and the baseline rides its height;
    // `mButtonOffsetX/Y` moves the art only, not the text
    let label = strings(button.label, button.label);
    canvas.set_font(Some(button.font));
    let text_width = canvas.text_width(&label);
    let ascent = canvas.font_ascent();
    let x = button.rect.x + button.text_offset.0 + (button.rect.width - text_width) / 2;
    let y =
        button.rect.y + button.text_offset.1 + (button.rect.height - ascent / 6 + ascent - 1) / 2;
    let (text_x, text_y) = if button.is_button_down() {
        // ref: 208 -- the pressed label shifts with the art
        (x + 1, y + 1)
    } else {
        (x, y)
    };
    let color = if button.is_over || button.is_button_down() {
        button.label_hilite_color
    } else {
        button.label_color
    };
    canvas.draw_text(&label, text_x, text_y, color);
    canvas.set_font(None);

    // ref: 191-196 -- the additive glow rides on top while the pointer is over
    if (button.is_over || button.is_button_down()) && button.over_overlay.is_some() {
        if let Some(overlay) = button.over_overlay {
            canvas.draw_image_additive(overlay, art_x, art_y);
        }
    }
}

/// The adventure / trophy half of the screen. // ref: 314-413
fn draw_level_award(canvas: &mut dyn Canvas, level: i32, strings: &dyn Fn(&str, &str) -> String) {
    let s = |key: &str| strings(key, key);
    match level {
        5 => {
            // ref: 345-349
            draw_bottom(
                canvas,
                &s("[GOT_SHOVEL]"),
                &s("[SHOVEL]"),
                &s("[SHOVEL_DESCRIPTION]"),
            );
            canvas.draw_image(IMAGE_SHOVEL_HI_RES, BOARD_WIDTH / 2 - 60, 137);
        }
        10 => draw_note_page(
            canvas,
            IMAGE_BACKGROUND1,
            IMAGE_ZOMBIE_NOTE1,
            131,
            132,
            Some(&s("[FOUND_NOTE]")),
        ),
        15 => {
            // ref: 357-361
            draw_bottom(
                canvas,
                &s("[FOUND_SUBURBAN_ALMANAC]"),
                &s("[SUBURBAN_ALMANAC]"),
                &s("[SUBURBAN_ALMANAC_DESCRIPTION]"),
            );
            canvas.draw_image(IMAGE_ALMANAC, BOARD_WIDTH / 2 - 80, 160);
        }
        20 => draw_note_page(
            canvas,
            IMAGE_BACKGROUND2,
            IMAGE_ZOMBIE_NOTE2,
            133,
            127,
            Some(&s("[FOUND_NOTE]")),
        ),
        25 => {
            // ref: 369-373
            draw_bottom(
                canvas,
                &s("[FOUND_KEYS]"),
                &s("[KEYS]"),
                &s("[KEYS_DESCRIPTION]"),
            );
            canvas.draw_image(IMAGE_CARKEYS, BOARD_WIDTH / 2 - 70, 160);
        }
        30 => draw_note_page(
            canvas,
            IMAGE_BACKGROUND1,
            IMAGE_ZOMBIE_NOTE3,
            120,
            117,
            Some(&s("[FOUND_NOTE]")),
        ),
        35 => {
            // ref: 381-385
            draw_bottom(
                canvas,
                &s("[FOUND_TACO]"),
                &s("[TACO]"),
                &s("[TACO_DESCRIPTION]"),
            );
            canvas.draw_image(IMAGE_TACO, BOARD_WIDTH / 2 - 70, 160);
        }
        40 => draw_note_page(
            canvas,
            IMAGE_BACKGROUND2,
            IMAGE_ZOMBIE_NOTE4,
            102,
            117,
            Some(&s("[FOUND_NOTE]")),
        ),
        45 => {
            // ref: 393-397
            draw_bottom(
                canvas,
                &s("[FOUND_WATERING_CAN]"),
                &s("[WATERING_CAN]"),
                &s("[WATERING_CAN_DESCRIPTION]"),
            );
            canvas.draw_image(IMAGE_WATERINGCAN, BOARD_WIDTH / 2 - 70, 160);
        }
        50 => draw_note_page(
            canvas,
            IMAGE_BACKGROUND1,
            IMAGE_ZOMBIE_FINAL_NOTE,
            114,
            138,
            Some(&s("[FOUND_NOTE]")),
        ),
        1 => {
            // ref: 405-409 -- finishing the adventure
            draw_bottom(
                canvas,
                &s("[WIN_MESSAGE1]"),
                &s("[SILVER_SUNFLOWER_TROPHY]"),
                &s("[WIN_MESSAGE2]"),
            );
            canvas.draw_image_cel_scaled(
                IMAGE_SUNFLOWER_TROPHY,
                325.0,
                65.0,
                0,
                0.7,
                0.7,
                [1.0, 1.0, 1.0],
            );
        }
        _ => draw_award_seed(canvas, level, strings),
    }
}

/// ref: `Plant::GetNameString` (Plant.cpp:5037-5052) — the localized name key.
pub fn plant_name_key(seed: SeedType) -> String {
    match pvz_core::plant_table::plant_def(seed) {
        Some(def) => format!("[{}]", def.name),
        None => "[UNKNOWN]".to_string(),
    }
}

/// ref: `Plant::GetToolTip` (Plant.cpp:5054-5059)
pub fn plant_tooltip_key(seed: SeedType) -> String {
    match pvz_core::plant_table::plant_def(seed) {
        Some(def) => format!("[{}_TOOLTIP]", def.name),
        None => "[UNKNOWN_TOOLTIP]".to_string(),
    }
}

/// ref: `DrawAwardSeed` (274-288) — the "new plant" card every other level shows.
fn draw_award_seed(canvas: &mut dyn Canvas, level: i32, strings: &dyn Fn(&str, &str) -> String) {
    let seed_index = award_seed_for(level);
    let seed = SeedType::try_from(seed_index).unwrap_or(SeedType::SeedNone);
    let name_key = plant_name_key(seed);
    let tooltip_key = plant_tooltip_key(seed);
    let name = strings(&name_key, &name_key);
    let tooltip = strings(&tooltip_key, &tooltip_key);
    let title = strings("[NEW_PLANT]", "[NEW_PLANT]");
    draw_bottom(canvas, &title, &name, &tooltip);
    // ref: 285-287 -- the packet draws at 2x around (350, 129)
    crate::draw_packet::draw_seed_packet(
        canvas,
        350.0,
        129.0,
        seed,
        SeedType::SeedNone,
        0.0,
        255,
        false,
        2.0,
    );
}

/// Which background a note page sits on, for the asset preload.
/// // ref: 100-132
pub fn note_background(level: i32) -> Option<&'static str> {
    match level {
        10 | 30 | 50 => Some(IMAGE_BACKGROUND1),
        20 | 40 => Some(IMAGE_BACKGROUND2),
        _ => None,
    }
}

/// The backdrop a background type names, for the credit note.
/// // ref: 301
pub fn credits_background() -> &'static str {
    IMAGE_BACKGROUND6BOSS
}

/// The background enum the note path would load, so the app can reuse its own
/// loader.
pub fn note_background_type(level: i32) -> Option<BackgroundType> {
    match level {
        10 | 30 | 50 => Some(BackgroundType::Background1Day),
        20 | 40 => Some(BackgroundType::Background2Night),
        _ => None,
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Recorder {
        pub images: Vec<(String, i32, i32)>,
        pub rects: Vec<(String, i32, i32, i32, i32)>,
        pub texts: Vec<(String, i32, i32)>,
        pub fills: Vec<(i32, i32, i32, i32, u32)>,
    }

    impl Canvas for Recorder {
        fn fill_rect(&mut self, r: pvz_core::rect::Rect, c: u32) {
            self.fills.push((r.x, r.y, r.width, r.height, c));
        }
        fn draw_text(&mut self, t: &str, x: i32, y: i32, _c: u32) {
            self.texts.push((t.to_string(), x, y));
        }
        fn text_width(&self, t: &str) -> i32 {
            t.chars().count() as i32 * 6
        }
        fn draw_image(&mut self, img: &str, x: i32, y: i32) {
            self.images.push((img.to_string(), x, y));
        }
        fn draw_image_rect(&mut self, img: &str, x: i32, y: i32, src: pvz_core::rect::Rect) {
            self.rects
                .push((img.to_string(), x, y, src.width, src.height));
        }
        // ref: Graphics::DrawImage(image, x, y, w, h) -- recorded with the
        // destination size, which is what the note's backdrop uses
        fn draw_image_scaled(&mut self, img: &str, x: i32, y: i32, w: i32, h: i32) {
            self.rects.push((img.to_string(), x, y, w, h));
        }
        fn draw_image_scaled_tinted(
            &mut self,
            img: &str,
            x: i32,
            y: i32,
            w: i32,
            h: i32,
            _tint: [f32; 3],
            _alpha: f32,
        ) {
            self.rects.push((img.to_string(), x, y, w, h));
        }
        fn draw_image_cel_scaled(
            &mut self,
            img: &str,
            x: f32,
            y: f32,
            _cel: i32,
            _sx: f32,
            _sy: f32,
            _tint: [f32; 3],
        ) {
            self.images.push((img.to_string(), x as i32, y as i32));
        }
        fn set_font(&mut self, _f: Option<&str>) {}
    }

    fn pass_through(key: &str, default: &str) -> String {
        if default.is_empty() {
            key.to_string()
        } else {
            default.to_string()
        }
    }

    #[test]
    fn the_help_note_is_a_paper_note() {
        // ref: 257-264
        assert!(is_paper_note(AwardType::AwardHelpZombienote, 1));
        assert!(is_paper_note(AwardType::AwardCreditsZombienote, 1));
        // the story notes are paper too
        for level in [10, 20, 30, 40, 50] {
            assert!(
                is_paper_note(AwardType::AwardForlevel, level),
                "level {level}"
            );
        }
        assert!(!is_paper_note(AwardType::AwardForlevel, 5));
        assert!(!is_paper_note(AwardType::AwardForlevel, 15));
    }

    #[test]
    fn the_help_note_draws_the_lawn_and_both_note_pages() {
        // ref: 308-313
        let mut canvas = Recorder::default();
        draw_award(
            &mut canvas,
            AwardType::AwardHelpZombienote,
            1,
            0,
            &pass_through,
        );
        let images: Vec<&str> = canvas.images.iter().map(|(i, _, _)| i.as_str()).collect();
        assert!(images.contains(&IMAGE_ZOMBIE_NOTE));
        assert!(images.contains(&IMAGE_ZOMBIE_NOTE_HELP));
        // the backdrop is drawn stretched well past the canvas
        assert!(canvas
            .rects
            .iter()
            .any(|(i, _, _, w, h)| i == IMAGE_BACKGROUND1 && *w == 2800 && *h == 1200));
    }

    #[test]
    fn the_fade_veil_covers_the_screen_while_it_runs() {
        // ref: 420-422
        let mut canvas = Recorder::default();
        draw_award(
            &mut canvas,
            AwardType::AwardHelpZombienote,
            1,
            FADE_IN_TICKS,
            &pass_through,
        );
        let veil = canvas.fills.last().expect("the veil");
        assert_eq!(veil.4 >> 24, 255, "fully opaque at the start");
        assert_eq!(veil.4 & 0x00FF_FFFF, 0, "black for a paper note");

        let mut canvas = Recorder::default();
        draw_award(&mut canvas, AwardType::AwardForlevel, 5, 0, &pass_through);
        assert!(canvas.fills.is_empty(), "no veil once the fade is done");
    }

    #[test]
    fn a_trophy_level_draws_the_award_panel_and_the_prop() {
        // ref: 345-349
        let mut canvas = Recorder::default();
        draw_award(&mut canvas, AwardType::AwardForlevel, 5, 0, &pass_through);
        let images: Vec<&str> = canvas.images.iter().map(|(i, _, _)| i.as_str()).collect();
        assert!(images.contains(&IMAGE_AWARDSCREEN_BACK));
        assert!(images.contains(&IMAGE_SHOVEL_HI_RES));
        assert!(canvas.texts.iter().any(|(t, _, _)| t == "[GOT_SHOVEL]"));
    }

    #[test]
    fn the_story_levels_draw_their_note_pages() {
        // ref: 350-404
        for (level, page, bg) in [
            (10, IMAGE_ZOMBIE_NOTE1, IMAGE_BACKGROUND1),
            (20, IMAGE_ZOMBIE_NOTE2, IMAGE_BACKGROUND2),
            (30, IMAGE_ZOMBIE_NOTE3, IMAGE_BACKGROUND1),
            (40, IMAGE_ZOMBIE_NOTE4, IMAGE_BACKGROUND2),
            (50, IMAGE_ZOMBIE_FINAL_NOTE, IMAGE_BACKGROUND1),
        ] {
            let mut canvas = Recorder::default();
            draw_award(
                &mut canvas,
                AwardType::AwardForlevel,
                level,
                0,
                &pass_through,
            );
            let images: Vec<&str> = canvas.images.iter().map(|(i, _, _)| i.as_str()).collect();
            assert!(images.contains(&IMAGE_ZOMBIE_NOTE), "level {level}");
            assert!(images.contains(&page), "level {level} page");
            assert!(
                canvas.rects.iter().any(|(i, _, _, _, _)| i == bg),
                "level {level} backdrop"
            );
            assert!(canvas.texts.iter().any(|(t, _, _)| t == "[FOUND_NOTE]"));
        }
    }

    #[test]
    fn a_plain_level_draws_the_new_plant_card() {
        // ref: 410-413
        let mut canvas = Recorder::default();
        draw_award(&mut canvas, AwardType::AwardForlevel, 2, 0, &pass_through);
        assert!(canvas.texts.iter().any(|(t, _, _)| t == "[NEW_PLANT]"));
        // level 2 awards the second seed: the sunflower
        assert!(canvas.texts.iter().any(|(t, _, _)| t == "[SUNFLOWER]"));
        assert!(canvas
            .texts
            .iter()
            .any(|(t, _, _)| t == "[SUNFLOWER_TOOLTIP]"));
    }

    #[test]
    fn the_award_seed_follows_the_cpp_curve() {
        // ref: GetAwardSeedForLevel
        // level 2 -> area 1, sub 2 -> seed index 2 - 1 = 1 (sunflower)
        assert_eq!(award_seed_for(2), 1);
        // level 5 -> sub 5 -> -1 -> 4 (potato mine)
        assert_eq!(award_seed_for(5), 4);
        // level 10 -> sub 10 -> -2 -> 8
        assert_eq!(award_seed_for(10), 8);
        // past the cap the award pins at 40
        assert_eq!(award_seed_for(60), 40);
    }

    #[test]
    fn the_help_note_preloads_its_two_images() {
        let ids = scene_images(AwardType::AwardHelpZombienote, 1, true);
        assert!(ids.contains(&IMAGE_BACKGROUND1));
        assert!(ids.contains(&IMAGE_ZOMBIE_NOTE));
        assert!(ids.contains(&IMAGE_ZOMBIE_NOTE_HELP));
    }

    #[test]
    fn word_wrap_breaks_on_spaces_within_the_width() {
        let canvas = Recorder::default();
        // 6 px per char: "aaaa bbbb" is 54 px wide, so a 30 px box fits one word
        let lines = wrap_text(&canvas, "aaaa bbbb", 30);
        assert_eq!(lines, vec!["aaaa".to_string(), "bbbb".to_string()]);
        // a wide box keeps it on one line
        let lines = wrap_text(&canvas, "aaaa bbbb", 300);
        assert_eq!(lines, vec!["aaaa bbbb".to_string()]);
    }

    #[test]
    fn the_fade_curve_is_linear_from_180_to_0() {
        assert_eq!(fade_alpha(180), 255);
        assert_eq!(fade_alpha(0), 0);
        assert_eq!(fade_alpha(90), 127);
        assert_eq!(fade_alpha(-5), 0);
        assert_eq!(fade_alpha(500), 255);
    }

    #[test]
    fn the_note_backgrounds_match_the_level_table() {
        assert_eq!(note_background(10), Some(IMAGE_BACKGROUND1));
        assert_eq!(note_background(20), Some(IMAGE_BACKGROUND2));
        assert_eq!(note_background(30), Some(IMAGE_BACKGROUND1));
        assert_eq!(note_background(40), Some(IMAGE_BACKGROUND2));
        assert_eq!(note_background(50), Some(IMAGE_BACKGROUND1));
        assert_eq!(note_background(7), None);
        assert_eq!(credits_background(), IMAGE_BACKGROUND6BOSS);
    }
}
