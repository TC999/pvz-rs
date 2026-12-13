// SPDX-License-Identifier: LGPL-3.0-or-later
//! The modal message box: a clean-room rewrite of `Sexy::Dialog` and
//! `LawnDialog` (SexyAppFramework/widget/Dialog.cpp, Lawn/Widget/LawnDialog.cpp).
//!
//! The selector needs three kinds of modal box, and the C++ builds all of them
//! from the same class:
//!
//! * `LawnMessageBox(DIALOG_MESSAGE, "[MODE_LOCKED]", "[MINIGAME_LOCKED_MESSAGE]", ...)`
//!   -- the "you have not unlocked this mode yet" note (GameSelector.cpp:1181-1195),
//! * `ConfirmQuit` -- `[QUIT_HEADER]` / `[QUIT_MESSAGE]` with an OK/Cancel pair
//!   (LawnApp.cpp:1770-1777),
//! * the user-dialog warnings (name conflict, delete confirmation).
//!
//! Only the pieces those boxes use are modelled: the tiled nine-slice backdrop,
//! the header banner, the word-wrapped body, and one or two buttons. The C++
//! reanimation slot (`ReanimationWidget`) is not needed by any of them and is
//! left to the renderer.
//!
//! Geometry is transcribed from `LawnDialog::CalcSize` (98-154),
//! `LawnDialog::Resize` (241-302) and `LawnDialog::Draw` (304-387); every
//! constant below cites its line.

use pvz_core::rect::Rect;

use crate::widget::{rect_contains, Canvas};

// =====================================================================
// Art
// =====================================================================

/// ref: the nine-slice backdrop images (`LawnDialog::Draw` 309-317).
pub const IMAGE_DIALOG_TOPLEFT: &str = "IMAGE_DIALOG_TOPLEFT";
pub const IMAGE_DIALOG_TOPMIDDLE: &str = "IMAGE_DIALOG_TOPMIDDLE";
pub const IMAGE_DIALOG_TOPRIGHT: &str = "IMAGE_DIALOG_TOPRIGHT";
pub const IMAGE_DIALOG_CENTERLEFT: &str = "IMAGE_DIALOG_CENTERLEFT";
pub const IMAGE_DIALOG_CENTERMIDDLE: &str = "IMAGE_DIALOG_CENTERMIDDLE";
pub const IMAGE_DIALOG_CENTERRIGHT: &str = "IMAGE_DIALOG_CENTERRIGHT";
pub const IMAGE_DIALOG_BOTTOMLEFT: &str = "IMAGE_DIALOG_BOTTOMLEFT";
pub const IMAGE_DIALOG_BOTTOMMIDDLE: &str = "IMAGE_DIALOG_BOTTOMMIDDLE";
pub const IMAGE_DIALOG_BOTTOMRIGHT: &str = "IMAGE_DIALOG_BOTTOMRIGHT";
/// ref: 312-316 -- the tall footer a list-bearing dialog uses
pub const IMAGE_DIALOG_BIGBOTTOMLEFT: &str = "IMAGE_DIALOG_BIGBOTTOMLEFT";
pub const IMAGE_DIALOG_BIGBOTTOMMIDDLE: &str = "IMAGE_DIALOG_BIGBOTTOMMIDDLE";
pub const IMAGE_DIALOG_BIGBOTTOMRIGHT: &str = "IMAGE_DIALOG_BIGBOTTOMRIGHT";
/// ref: 360 -- the banner the header text sits on
pub const IMAGE_DIALOG_HEADER: &str = "IMAGE_DIALOG_HEADER";
/// ref: 246-251 -- the stone button slices
pub const IMAGE_BUTTON_LEFT: &str = "IMAGE_BUTTON_LEFT";
pub const IMAGE_BUTTON_MIDDLE: &str = "IMAGE_BUTTON_MIDDLE";
pub const IMAGE_BUTTON_RIGHT: &str = "IMAGE_BUTTON_RIGHT";
/// ref: DrawStoneButton (GameButton.cpp:52-55) -- the pressed slices. The C++
/// swaps all three while the button is held, so a pressed stone plate is its
/// own art and not a tint of the released one.
pub const IMAGE_BUTTON_DOWN_LEFT: &str = "IMAGE_BUTTON_DOWN_LEFT";
pub const IMAGE_BUTTON_DOWN_MIDDLE: &str = "IMAGE_BUTTON_DOWN_MIDDLE";
pub const IMAGE_BUTTON_DOWN_RIGHT: &str = "IMAGE_BUTTON_DOWN_RIGHT";

/// Every image the box draws with. // ref: `LawnDialog::Draw` (304-387)
pub fn scene_images() -> Vec<&'static str> {
    vec![
        IMAGE_DIALOG_TOPLEFT,
        IMAGE_DIALOG_TOPMIDDLE,
        IMAGE_DIALOG_TOPRIGHT,
        IMAGE_DIALOG_CENTERLEFT,
        IMAGE_DIALOG_CENTERMIDDLE,
        IMAGE_DIALOG_CENTERRIGHT,
        IMAGE_DIALOG_BOTTOMLEFT,
        IMAGE_DIALOG_BOTTOMMIDDLE,
        IMAGE_DIALOG_BOTTOMRIGHT,
        IMAGE_DIALOG_BIGBOTTOMLEFT,
        IMAGE_DIALOG_BIGBOTTOMMIDDLE,
        IMAGE_DIALOG_BIGBOTTOMRIGHT,
        IMAGE_DIALOG_HEADER,
        IMAGE_BUTTON_LEFT,
        IMAGE_BUTTON_MIDDLE,
        IMAGE_BUTTON_RIGHT,
        IMAGE_BUTTON_DOWN_LEFT,
        IMAGE_BUTTON_DOWN_MIDDLE,
        IMAGE_BUTTON_DOWN_RIGHT,
    ]
}

/// ref: FONT_DWARVENTODCRAFT24 (LawnDialog.cpp:51)
pub const FONT_HEADER: &str = "FONT_DWARVENTODCRAFT24";
/// ref: FONT_DWARVENTODCRAFT15 (52)
pub const FONT_LINES: &str = "FONT_DWARVENTODCRAFT15";
/// ref: `DrawStoneButton` (GameButton.cpp:71-72) -- a stone plate labels itself
/// with `FONT_DWARVENTODCRAFT18GREENINSET`, and swaps in the bright-green
/// inset variant while hovered. `LawnDialog` builds its OK/CANCEL pair with
/// `MakeButton` (LawnDialog.cpp:58-68), so every dialog button is a stone
/// button and carries this font rather than the framework default.
pub const FONT_BUTTON: &str = "FONT_DWARVENTODCRAFT18GREENINSET";
pub const FONT_BUTTON_HILITE: &str = "FONT_DWARVENTODCRAFT18BRIGHTGREENINSET";

/// ref: DIALOG_HEADER_OFFSET (LawnDialog.cpp:35)
pub const DIALOG_HEADER_OFFSET: i32 = 45;

/// The image sizes the layout reads off the loaded images.
///
/// The C++ dereferences `IMAGE_*->mWidth/mHeight`; the UI layer cannot read
/// the pak, so the renderer hands the measured sizes in (the same split
/// `title::set_image_sizes` uses). The defaults are the shipped art.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DialogArt {
    pub top_left: (i32, i32),
    pub top_middle: (i32, i32),
    pub top_right: (i32, i32),
    pub center_left: (i32, i32),
    pub center_middle: (i32, i32),
    pub center_right: (i32, i32),
    pub bottom_left: (i32, i32),
    pub bottom_middle: (i32, i32),
    pub bottom_right: (i32, i32),
    pub big_bottom_left: (i32, i32),
    pub big_bottom_middle: (i32, i32),
    pub big_bottom_right: (i32, i32),
    pub header: (i32, i32),
    pub button_left: (i32, i32),
    pub button_middle: (i32, i32),
    pub button_right: (i32, i32),
}

impl DialogArt {
    /// The sizes of the art shipped in `main.pak`.
    pub const SHIPPED: DialogArt = DialogArt {
        top_left: (107, 97),
        top_middle: (93, 97),
        top_right: (120, 97),
        center_left: (107, 54),
        center_middle: (93, 54),
        center_right: (117, 54),
        bottom_left: (107, 112),
        bottom_middle: (93, 114),
        bottom_right: (120, 114),
        big_bottom_left: (107, 148),
        big_bottom_middle: (93, 150),
        big_bottom_right: (120, 150),
        header: (187, 64),
        button_left: (36, 46),
        button_middle: (46, 46),
        button_right: (35, 46),
    };
}

impl Default for DialogArt {
    fn default() -> Self {
        Self::SHIPPED
    }
}

// =====================================================================
// Fonts
// =====================================================================

/// The text metrics `CalcSize` and `Draw` need.
///
/// The C++ reads them off the loaded `_Font` objects; the app backs this with
/// the parsed bitmap fonts, and tests pass a deterministic fake.
pub trait DialogFonts {
    /// ref: `mHeaderFont->StringWidth` (103)
    fn header_width(&self, text: &str) -> i32;
    /// ref: `mHeaderFont->GetAscent` (365)
    fn header_ascent(&self) -> i32;
    /// ref: `mHeaderFont->GetAscentPadding` (126)
    fn header_ascent_padding(&self) -> i32;
    /// ref: `mHeaderFont->GetHeight` (126)
    fn header_height(&self) -> i32;
    /// ref: `mLinesFont->GetLineSpacing` (135)
    fn lines_line_spacing(&self) -> i32;
    /// ref: `GetWordWrappedHeight` (135)
    fn wrapped_height(&self, text: &str, width: i32) -> i32;
}

/// A rough metrics source: 8 px per character, 16 px lines. Used before the
/// fonts are decoded and by headless tests, so a dialog still lays out.
#[derive(Debug, Clone, Copy, Default)]
pub struct RoughFonts;

impl DialogFonts for RoughFonts {
    fn header_width(&self, text: &str) -> i32 {
        text.chars().count() as i32 * 12
    }
    fn header_ascent(&self) -> i32 {
        20
    }
    fn header_ascent_padding(&self) -> i32 {
        4
    }
    fn header_height(&self) -> i32 {
        26
    }
    fn lines_line_spacing(&self) -> i32 {
        16
    }
    fn wrapped_height(&self, text: &str, width: i32) -> i32 {
        let per_line = (width.max(1) / 8).max(1) as usize;
        let chars = text.chars().count();
        let lines = chars.div_ceil(per_line).max(1) as i32;
        lines * 16
    }
}

// =====================================================================
// The dialog
// =====================================================================

/// The labels the C++ puts on the buttons for a given mode.
///
/// // ref: Dialog.cpp:76-85 -- the C++ assigns the four `DIALOG_*_STRING`
/// globals, which are plain English literals and never go through the
/// localization table; only a footer box takes its label from `GetString`.
pub fn default_button_labels(mode: ButtonMode) -> Option<(String, Option<String>)> {
    match mode {
        ButtonMode::None => None,
        ButtonMode::YesNo => Some(("YES".to_string(), Some("NO".to_string()))),
        ButtonMode::OkCancel => Some(("OK".to_string(), Some("CANCEL".to_string()))),
        // ref: 87-91 -- footer mode takes its single label from the footer
        ButtonMode::Footer => None,
    }
}

/// ref: `Dialog::BUTTONS_*` (Dialog.h:59-65)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ButtonMode {
    #[default]
    None,
    YesNo,
    OkCancel,
    /// one full-width button carrying the footer string
    Footer,
}

/// ref: `Dialog::ID_YES` / `ID_NO` (Dialog.h:69-74)
pub const ID_YES: i32 = 1000;
pub const ID_NO: i32 = 1001;

/// The box's answer, mirroring `Dialog::mResult`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DialogResult {
    /// ref: `0x7FFFFFFF` -- still waiting
    #[default]
    Pending,
    Yes,
    No,
}

impl DialogResult {
    pub fn is_yes(self) -> bool {
        self == DialogResult::Yes
    }
    pub fn is_no(self) -> bool {
        self == DialogResult::No
    }
}

/// One button of the box, with the geometry `LawnDialog::Resize` computes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DialogButton {
    pub id: i32,
    pub rect: Rect,
    pub is_over: bool,
    pub is_down: bool,
}

impl DialogButton {
    pub fn contains(&self, x: i32, y: i32) -> bool {
        rect_contains(self.rect, x, y)
    }
}

/// ref: the header/lines colours `LawnDialog` sets (49-50)
pub const HEADER_COLOR: u32 = 0xFF_E0_BB_62;
pub const LINES_COLOR: u32 = 0xFF_E0_BB_62;
/// ref: the button label colour (`gDialogButtonColors`, DialogButton.cpp:32-39)
pub const BUTTON_LABEL_COLOR: u32 = 0xFFFF_FFFF;

/// A modal message box. // ref: class LawnDialog (LawnDialog.h)
#[derive(Debug, Clone)]
pub struct LawnDialog {
    /// ref: `mId` -- the `Dialogs` enum value
    pub id: i32,
    /// ref: `mDialogHeader`
    pub header: String,
    /// ref: `mDialogLines`
    pub lines: String,
    /// ref: `mDialogFooter` -- the single button's label in `BUTTONS_FOOTER`
    pub footer: String,
    /// ref: `mButtonMode`
    pub button_mode: ButtonMode,
    /// The YES/NO (or OK/CANCEL) labels the buttons carry.
    ///
    /// // ref: `mYesButton->mLabel = DIALOG_YES_STRING` (Dialog.cpp:76-85) -- the
    /// C++ keeps the labels on the buttons and only the footer comes from the
    /// `[KEY]` string. The port stores them so `translate_with` can localize
    /// them; `[DIALOG_BUTTON_OK]`-style keys in `footer` are localized the same
    /// way, with the English default kept as the fallback.
    pub button_labels: Option<(String, Option<String>)>,
    /// ref: `mTallBottom`
    pub tall_bottom: bool,
    /// ref: `mVerticalCenterText` (LawnDialog.cpp:46)
    pub vertical_center_text: bool,
    /// ref: `mSpaceAfterHeader` (Dialog.cpp:62)
    pub space_after_header: i32,
    /// ref: `mButtonHeight`
    pub button_height: i32,
    /// ref: the whole box, in screen coordinates
    pub bounds: Rect,
    pub yes_button: Option<DialogButton>,
    pub no_button: Option<DialogButton>,
    /// ref: `mResult`
    pub result: DialogResult,
    /// ref: the art sizes (the C++ reads `IMAGE_*->mWidth`)
    pub art: DialogArt,
    /// the modal freeze frame: while set, the owner stops ticking
    pub modal: bool,
    /// where the box is centred when it lays itself out
    pub center: (i32, i32),
    /// the `CalcSize(theExtraX, theExtraY)` pair the subclass passes
    pub extra: (i32, i32),
}

impl LawnDialog {
    /// ref: `LawnDialog::LawnDialog` (37-79)
    pub fn new(
        id: i32,
        header: impl Into<String>,
        lines: impl Into<String>,
        footer: impl Into<String>,
        button_mode: ButtonMode,
    ) -> Self {
        Self {
            id,
            header: header.into(),
            lines: lines.into(),
            footer: footer.into(),
            button_mode,
            button_labels: default_button_labels(button_mode),
            tall_bottom: false,
            vertical_center_text: true,
            space_after_header: 10,
            // ref: `mButtonHeight = theButtonComponentImage->mHeight` (99); the
            // lawn dialogs all pass the stone button art
            button_height: DialogArt::SHIPPED.button_left.1,
            bounds: Rect::new(0, 0, 0, 0),
            yes_button: None,
            no_button: None,
            result: DialogResult::Pending,
            art: DialogArt::SHIPPED,
            modal: true,
            center: (400, 300),
            extra: (0, 0),
        }
    }

    /// Lay the box out again with the caller's real font metrics.
    ///
    /// The C++ reads the metrics off the loaded fonts, so its `CalcSize` and
    /// its `Draw` always agree. The port opens the box before the fonts are
    /// decoded, so it re-runs the layout once they are -- otherwise the
    /// header baseline and the body's vertical centring drift apart.
    pub fn relayout(&mut self, fonts: &dyn DialogFonts) {
        let extra = self.extra;
        let center = self.center;
        self.layout(fonts, extra, center);
    }

    /// Localize the text and re-run the layout in place.
    ///
    /// The draw path has always localized a clone and re-laid it out with the
    /// decoded fonts, but the click rects stayed on the opening (rough,
    /// untranslated) layout. For the [QUIT_HEADER] box the two disagreed by
    /// ~27 px vertically and for [RESTART_LEVEL_HEADER] by ~47 px
    /// horizontally as well, so most of the painted stone plate was dead: a
    /// press on the visible button never armed a button. The app runs this
    /// before hit-testing, which makes the stored rects the ones the player
    /// sees.
    // ref: LawnDialog::LawnDialog (47-48) + CalcSize (98-154) -- the C++
    // translates the text and measures the real fonts before the first click.
    pub fn localized_relayout(
        &mut self,
        fonts: &dyn DialogFonts,
        translate: &dyn Fn(&str) -> String,
    ) {
        self.translate_with(translate);
        self.relayout(fonts);
    }

    /// ref: 1000/1001 -- the ids the C++ hands its buttons
    ///
    /// // ref: Dialog.cpp:76-91 -- a YES/NO or OK/CANCEL pair carries the
    /// `DIALOG_*_STRING` labels, a footer box its own `mDialogFooter`.
    pub fn button_label(&self) -> (Option<&str>, Option<&str>) {
        match self.button_mode {
            ButtonMode::None => (None, None),
            ButtonMode::Footer => {
                if self.footer.is_empty() {
                    (None, None)
                } else {
                    (Some(self.footer.as_str()), None)
                }
            }
            _ => match self.button_labels.as_ref() {
                Some((yes, no)) => (Some(yes.as_str()), no.as_deref()),
                // the C++ globals are English literals, so an unset pair still
                // answers with the same words
                None => match self.button_mode {
                    ButtonMode::YesNo => (Some("YES"), Some("NO")),
                    _ => (Some("OK"), Some("CANCEL")),
                },
            },
        }
    }

    /// ref: `LawnDialog::CalcSize` (98-154), then `Resize` (241-302).
    ///
    /// `extra` is the `CalcSize(theExtraX, theExtraY)` pair the subclasses
    /// pass (the user dialog adds 210x270 for its list).
    pub fn layout(&mut self, fonts: &dyn DialogFonts, extra: (i32, i32), center: (i32, i32)) {
        let art = self.art;
        // ref: `mContentInsets = Insets(36, 35, 46, 36)` (53)
        let content = (36, 35, 46, 36);
        // ref: `mBackgroundInsets` stays all-zero for LawnDialog
        let background = (0, 0, 0, 0);

        // ---- width (101-119) ----
        let mut width = background.0 + background.2 + content.0 + content.2 + extra.0;
        if !self.header.is_empty() {
            width += fonts.header_width(&self.header);
        }
        let top_mid_width = art.top_middle.0;
        let image_width = art.top_left.0 + art.top_right.0 + top_mid_width;
        if width <= image_width {
            width = image_width;
        } else if top_mid_width > 0 {
            let extra_width = (width - image_width) % top_mid_width;
            if extra_width != 0 {
                width += top_mid_width - extra_width;
            }
        }

        // ---- height (121-151) ----
        let mut height =
            background.1 + background.3 + content.1 + content.3 + extra.1 + DIALOG_HEADER_OFFSET;
        if !self.header.is_empty() {
            height +=
                -fonts.header_ascent_padding() + fonts.header_height() + self.space_after_header;
        }
        if !self.lines.is_empty() {
            // ref: 131 -- a body string widens the box by one more middle tile
            width += top_mid_width;
            let basic_width = width - background.0 - background.2 - content.0 - content.2 - 4;
            height += fonts.wrapped_height(&self.lines, basic_width) + 30;
        }
        height += self.button_height;
        let bottom_height = if self.tall_bottom {
            art.big_bottom_left.1
        } else {
            art.bottom_left.1
        };
        let image_height = art.top_left.1 + bottom_height + DIALOG_HEADER_OFFSET;
        if height < image_height {
            height = image_height;
        } else {
            let center_height = art.center_left.1;
            let extra_height = (height - image_height) % center_height.max(1);
            if extra_height != 0 {
                height += center_height - extra_height;
            }
        }

        // ref: 153 -- `Resize(mX, mY, aWidth, aHeight)`; the app centres it
        let x = center.0 - width / 2;
        let y = center.1 - height / 2;
        self.bounds = Rect::new(x, y, width, height);
        self.resize_buttons();
    }

    /// ref: `LawnDialog::Resize` (241-302) -- the button row.
    fn resize_buttons(&mut self) {
        // A relayout during a press/drag/hover must not disarm the plate: the
        // renderer re-lays out a clone every frame too, and losing `is_over`
        // there would erase the hover highlight the same frame set it.
        let held = [self.yes_button, self.no_button];
        let art = self.art;
        let content = (36, 35, 46, 36);
        let background = (0, 0, 0, 0);
        let width = self.bounds.width;
        let height = self.bounds.height;
        let button_h = art.button_left.1;

        // the C++ resizes the buttons in the dialog's own frame and the widget
        // tree adds the dialog origin; this port keeps absolute rects instead
        let origin = (self.bounds.x, self.bounds.y);
        let mut area_x = origin.0 + content.0 + background.0 - 5;
        let mut area_y = origin.1 + height - content.2 - background.3 - button_h + 2;
        let area_width = width - content.2 - background.2 - background.0 - content.0 + 8;
        let min_width = art.button_left.0 + art.button_right.0;
        let mid_width = art.button_middle.0;

        // ref: 252-265 -- the two-button split
        let mut extra_width = (area_width - 10) / 2 - mid_width - min_width + 1;
        extra_width = round_up_tiles(extra_width, mid_width);
        let two_button_width = min_width + extra_width;

        if self.tall_bottom {
            area_y += 5;
        }

        let (yes_label, no_label) = self.button_label();
        let has_no = no_label.is_some();

        if has_no {
            self.yes_button = Some(DialogButton {
                id: ID_YES,
                rect: Rect::new(area_x, area_y, two_button_width, button_h),
                is_over: false,
                is_down: false,
            });
            self.no_button = Some(DialogButton {
                id: ID_NO,
                rect: Rect::new(
                    area_width - two_button_width + area_x,
                    area_y,
                    two_button_width,
                    button_h,
                ),
                is_over: false,
                is_down: false,
            });
        } else if yes_label.is_some() {
            // ref: 278-296 -- the single centred button
            let mut extra = area_width - mid_width - min_width + 1;
            extra = round_up_tiles(extra, mid_width);
            let button_width = min_width + extra;
            self.yes_button = Some(DialogButton {
                id: ID_YES,
                rect: Rect::new(
                    area_x + (area_width - button_width) / 2,
                    area_y,
                    button_width,
                    button_h,
                ),
                is_over: false,
                is_down: false,
            });
            self.no_button = None;
        } else {
            self.yes_button = None;
            self.no_button = None;
        }
        for state in held.into_iter().flatten() {
            let slot = if state.id == ID_YES {
                self.yes_button.as_mut()
            } else {
                self.no_button.as_mut()
            };
            if let Some(button) = slot {
                button.is_over = state.is_over;
                button.is_down = state.is_down;
            }
        }
        let _ = &mut area_x;
    }

    /// Resolve the box's text through the caller's localization function.
    /// // ref: `LawnDialog::LawnDialog` (47-48) -- the C++ translates the
    /// header and the body once, when the box is built.
    pub fn translate_with(&mut self, translate: &dyn Fn(&str) -> String) {
        self.header = translate(&self.header);
        self.lines = translate(&self.lines);
        self.footer = translate(&self.footer);
        // ref: Dialog.cpp:76-85 -- the pair labels are strings of their own, so
        // they are localized next to the header and the body
        if let Some((yes, no)) = self.button_labels.as_mut() {
            *yes = translate(yes);
            if let Some(no) = no.as_mut() {
                *no = translate(no);
            }
        }
    }

    /// Draw the box at its own position. // ref: `LawnDialog::Draw` (304-387)
    pub fn draw(&self, canvas: &mut dyn Canvas) {
        let art = self.art;
        let width = self.bounds.width;
        let height = self.bounds.height;
        let origin = (self.bounds.x, self.bounds.y);

        let (bottom_left, bottom_middle, bottom_right) = if self.tall_bottom {
            (
                (IMAGE_DIALOG_BIGBOTTOMLEFT, art.big_bottom_left),
                (IMAGE_DIALOG_BIGBOTTOMMIDDLE, art.big_bottom_middle),
                (IMAGE_DIALOG_BIGBOTTOMRIGHT, art.big_bottom_right),
            )
        } else {
            (
                (IMAGE_DIALOG_BOTTOMLEFT, art.bottom_left),
                (IMAGE_DIALOG_BOTTOMMIDDLE, art.bottom_middle),
                (IMAGE_DIALOG_BOTTOMRIGHT, art.bottom_right),
            )
        };

        // ref: 319-320 -- whole tiles only, the remainder stays empty
        let repeat_x = (width - art.top_right.0 - art.top_left.0) / art.top_middle.0.max(1);
        let repeat_y = (height - art.top_left.1 - bottom_left.1 .1 - DIALOG_HEADER_OFFSET)
            / art.center_left.1.max(1);

        let mut pos_x = 0;
        let mut pos_y = DIALOG_HEADER_OFFSET;
        canvas.draw_image(IMAGE_DIALOG_TOPLEFT, origin.0 + pos_x, origin.1 + pos_y);
        pos_x += art.top_left.0;
        for _ in 0..repeat_x {
            canvas.draw_image(IMAGE_DIALOG_TOPMIDDLE, origin.0 + pos_x, origin.1 + pos_y);
            pos_x += art.top_middle.0;
        }
        canvas.draw_image(IMAGE_DIALOG_TOPRIGHT, origin.0 + pos_x, origin.1 + pos_y);

        pos_y += art.top_right.1;
        for _ in 0..repeat_y {
            pos_x = 0;
            canvas.draw_image(IMAGE_DIALOG_CENTERLEFT, origin.0 + pos_x, origin.1 + pos_y);
            pos_x += art.center_left.0;
            for _ in 0..repeat_x {
                canvas.draw_image(
                    IMAGE_DIALOG_CENTERMIDDLE,
                    origin.0 + pos_x,
                    origin.1 + pos_y,
                );
                pos_x += art.center_middle.0;
            }
            canvas.draw_image(IMAGE_DIALOG_CENTERRIGHT, origin.0 + pos_x, origin.1 + pos_y);
            pos_y += art.center_left.1;
        }

        pos_x = 0;
        canvas.draw_image(bottom_left.0, origin.0 + pos_x, origin.1 + pos_y);
        pos_x += bottom_left.1 .0;
        for _ in 0..repeat_x {
            canvas.draw_image(bottom_middle.0, origin.0 + pos_x, origin.1 + pos_y);
            pos_x += bottom_middle.1 .0;
        }
        canvas.draw_image(bottom_right.0, origin.0 + pos_x, origin.1 + pos_y);
        // ref: 360 -- the banner hangs half off the top edge
        canvas.draw_image(
            IMAGE_DIALOG_HEADER,
            origin.0 + (width - art.header.0) / 2 - 5,
            origin.1,
        );

        // ---- the header and the body (362-386) ----
        // ref: 362 -- `mContentInsets.mTop + mBackgroundInsets.mTop + DIALOG_HEADER_OFFSET`
        let mut font_y = 35 + DIALOG_HEADER_OFFSET;
        canvas.set_font(Some(FONT_HEADER));
        if !self.header.is_empty() {
            let offset_y = font_y - canvas.font_ascent_padding() + canvas.font_ascent();
            let text_width = canvas.text_width(&self.header);
            canvas.draw_text(
                &self.header,
                origin.0 + (width - text_width) / 2,
                origin.1 + offset_y,
                HEADER_COLOR,
            );
            font_y = offset_y - canvas.font_ascent()
                + canvas.font_line_height()
                + self.space_after_header;
        }

        canvas.set_font(Some(FONT_LINES));
        let lines_width = width - 36 - 46 - 4;
        let mut rect_y = font_y;
        if self.vertical_center_text {
            let lines_height = canvas_wrapped_height(canvas, &self.lines, lines_width);
            let mut area_height = height - 46 - self.button_height - font_y - 55;
            if self.tall_bottom {
                area_height -= 36;
            }
            rect_y += (area_height - lines_height) / 2;
        }
        draw_word_wrapped(
            canvas,
            &self.lines,
            origin.0 + 38,
            origin.1 + rect_y,
            lines_width,
            LINES_COLOR,
        );
        canvas.set_font(None);

        // ---- the buttons ----
        self.draw_button(canvas, self.yes_button.as_ref(), 0);
        self.draw_button(canvas, self.no_button.as_ref(), 1);
    }

    /// ref: `DrawStoneButton` (GameButton.cpp:41-75) -- the tiled stone plate
    /// with its label.
    fn draw_button(&self, canvas: &mut dyn Canvas, button: Option<&DialogButton>, which: usize) {
        let Some(button) = button else {
            return;
        };
        let Some(label) = self.button_text(which) else {
            return;
        };
        draw_stone_plate(
            canvas,
            button.rect,
            &label,
            button.is_down && button.is_over,
            button.is_over,
            self.art,
        );
    }

    fn button_text(&self, which: usize) -> Option<String> {
        let (yes, no) = self.button_label();
        match which {
            0 => yes.map(str::to_string),
            _ => no.map(str::to_string),
        }
    }

    /// Drop every held button and hover flag without answering.
    ///
    /// // ref: `WidgetManager::SetFocus` -- a box that takes the focus leaves
    /// the one underneath without its `MouseUp`, so the press has to be cleared
    /// by hand or the button stays visually held.
    pub fn release_buttons(&mut self) {
        for button in [self.yes_button.as_mut(), self.no_button.as_mut()]
            .into_iter()
            .flatten()
        {
            button.is_down = false;
            button.is_over = false;
        }
    }

    /// The box's own hit test. // ref: `Widget::Contains`
    pub fn contains(&self, x: i32, y: i32) -> bool {
        rect_contains(self.bounds, x, y)
    }

    /// Hover update. // ref: `ButtonWidget::Update`'s `mIsOver`
    pub fn update_mouse(&mut self, x: i32, y: i32) {
        if let Some(button) = self.yes_button.as_mut() {
            button.is_over = button.contains(x, y);
        }
        if let Some(button) = self.no_button.as_mut() {
            button.is_over = button.contains(x, y);
        }
    }

    /// Press. // ref: `ButtonWidget::MouseDown`
    pub fn mouse_down(&mut self, x: i32, y: i32) -> bool {
        self.update_mouse(x, y);
        let mut hit = false;
        if let Some(button) = self.yes_button.as_mut() {
            if button.contains(x, y) {
                button.is_down = true;
                hit = true;
            }
        }
        if let Some(button) = self.no_button.as_mut() {
            if button.contains(x, y) {
                button.is_down = true;
                hit = true;
            }
        }
        hit
    }

    /// Release. Returns the answer when a button completed its click.
    /// // ref: `ButtonWidget::MouseUp` -> `ButtonDepress` -> `Dialog::ButtonDepress`
    pub fn mouse_up(&mut self, x: i32, y: i32) -> DialogResult {
        self.update_mouse(x, y);
        let mut result = DialogResult::Pending;
        if let Some(button) = self.yes_button.as_mut() {
            let was_down = button.is_down;
            button.is_down = false;
            if was_down && button.contains(x, y) {
                result = DialogResult::Yes;
            }
        }
        if result == DialogResult::Pending {
            if let Some(button) = self.no_button.as_mut() {
                let was_down = button.is_down;
                button.is_down = false;
                if was_down && button.contains(x, y) {
                    result = DialogResult::No;
                }
            }
        }
        if result != DialogResult::Pending {
            self.result = result;
        }
        result
    }

    /// ref: `LawnDialog::KeyDown` (214-239) -- space/return/'y' answer yes,
    /// escape/'n' answer no (escape alone answers the single button).
    pub fn key_down(&mut self, key: u32) -> DialogResult {
        const KEYCODE_ESCAPE: u32 = 0x1B;
        const KEYCODE_SPACE: u32 = 0x20;
        const KEYCODE_RETURN: u32 = 0x0D;
        let mut result = DialogResult::Pending;
        if key == KEYCODE_SPACE || key == KEYCODE_RETURN || key == b'y' as u32 || key == b'Y' as u32
        {
            result = DialogResult::Yes;
        } else if key == KEYCODE_ESCAPE || key == b'n' as u32 || key == b'N' as u32 {
            if self.no_button.is_some() {
                result = DialogResult::No;
            } else if key == KEYCODE_ESCAPE && self.yes_button.is_some() {
                result = DialogResult::Yes;
            }
        }
        if result != DialogResult::Pending {
            self.result = result;
        }
        result
    }
}

/// Draw a stone button plate with its label. // ref: `DrawStoneButton`
/// (GameButton.cpp:41-75)
///
/// The plate is three slices repeated across the width; holding the button
/// swaps in the `IMAGE_BUTTON_DOWN_*` art *and* shifts the art and the label by
/// one pixel, and hovering swaps the label font for the bright-green inset
/// variant. Both are what the original does, and both are visible: the pressed
/// plate is a different picture, not a tint.
pub fn draw_stone_plate(
    canvas: &mut dyn Canvas,
    rect: Rect,
    label: &str,
    is_down: bool,
    is_highlighted: bool,
    art: DialogArt,
) {
    let (x, y, w) = (rect.x, rect.y, rect.width);
    if w <= 0 {
        return;
    }
    // ref: 52-59 -- the pressed slices, and the one-pixel nudge
    let (left, middle, right) = if is_down {
        (
            IMAGE_BUTTON_DOWN_LEFT,
            IMAGE_BUTTON_DOWN_MIDDLE,
            IMAGE_BUTTON_DOWN_RIGHT,
        )
    } else {
        (IMAGE_BUTTON_LEFT, IMAGE_BUTTON_MIDDLE, IMAGE_BUTTON_RIGHT)
    };
    let (dx, dy) = if is_down { (1, 1) } else { (0, 0) };
    let mut image_x = x + dx;
    let repeat = (w - art.button_left.0 - art.button_right.0) / art.button_middle.0.max(1);
    canvas.draw_image(left, image_x, y);
    image_x += art.button_left.0;
    for _ in 0..repeat {
        canvas.draw_image(middle, image_x, y);
        image_x += art.button_middle.0;
    }
    canvas.draw_image(right, image_x, y);

    // ref: 71-78 -- the bright-green inset font while hovered, then the centred
    // label; the measurement always uses the base font, exactly like the C++
    canvas.set_font(Some(FONT_BUTTON));
    let text_width = canvas.text_width(label);
    let ascent = canvas.font_ascent();
    let text_x = x + (w - text_width) / 2 + 1 + dx;
    let text_y = y + (rect.height - ascent / 6 - 1 + ascent) / 2 - 4 + dy;
    if is_highlighted {
        canvas.set_font(Some(FONT_BUTTON_HILITE));
    }
    canvas.draw_text(label, text_x, text_y, BUTTON_LABEL_COLOR);
    canvas.set_font(None);
}

/// ref: 253-265 -- a non-positive extra width clamps to zero, otherwise it
/// rounds up to whole middle tiles.
fn round_up_tiles(extra: i32, tile: i32) -> i32 {
    if extra <= 0 {
        0
    } else if tile > 0 {
        let remainder = extra % tile;
        if remainder != 0 {
            extra + tile - remainder
        } else {
            extra
        }
    } else {
        extra
    }
}

/// The wrapped height of `text` in `width`. // ref: `GetWordWrappedHeight`
fn canvas_wrapped_height(canvas: &mut dyn Canvas, text: &str, width: i32) -> i32 {
    let lines = wrap_lines(canvas, text, width);
    lines.len() as i32 * canvas.font_line_height()
}

/// Draw a left-aligned word-wrapped block. // ref: `WriteWordWrapped`
fn draw_word_wrapped(canvas: &mut dyn Canvas, text: &str, x: i32, y: i32, width: i32, color: u32) {
    let lines = wrap_lines(canvas, text, width);
    let offset = canvas.wrapped_text_offset();
    let line_height = canvas.font_line_height();
    let mut pen_y = y + offset;
    for line in lines {
        canvas.draw_text(&line, x, pen_y, color);
        pen_y += line_height;
    }
}

/// Split `text` into the lines `WriteWordWrapped` would paint.
///
/// The C++ breaks on spaces and honours explicit `\n`; a word wider than the
/// box gets a line of its own, which is what the original does too.
pub fn wrap_lines(canvas: &mut dyn Canvas, text: &str, width: i32) -> Vec<String> {
    let mut out = Vec::new();
    for paragraph in text.split('\n') {
        let mut line = String::new();
        for word in paragraph.split(' ') {
            let candidate = if line.is_empty() {
                word.to_string()
            } else {
                format!("{line} {word}")
            };
            if canvas.text_width(&candidate) <= width || line.is_empty() {
                line = candidate;
            } else {
                out.push(std::mem::take(&mut line));
                line = word.to_string();
            }
        }
        out.push(line);
    }
    if out.is_empty() {
        out.push(String::new());
    }
    out
}

// =====================================================================
// ContinueDialog (Lawn/Widget/ContinueDialog.cpp)
// =====================================================================

/// ref: `ContinueDialog::ContinueDialog` (31-38) -- the base box's labels.
pub const CONTINUE_LABEL: &str = "[CONTINUE_BUTTON]";
pub const CONTINUE_LABEL_DEFAULT: &str = "CONTINUE";

/// What the box asks: an adventure save offers a level restart, every other
/// mode a brand-new game.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContinuePrompt {
    /// ref: 40-46 -- `IsAdventureMode()`
    Adventure,
    /// ref: 47-53 -- any other mode with a save
    Other,
}

impl ContinuePrompt {
    /// ref: `GetString("CONTINUE_GAME_HEADER", "CONTINUE GAME?")` (35)
    pub fn header(self) -> (&'static str, &'static str) {
        ("[CONTINUE_GAME_HEADER]", "CONTINUE GAME?")
    }

    /// ref: 42-43 / 49-50 -- the body question per mode
    pub fn lines(self) -> (&'static str, &'static str) {
        match self {
            ContinuePrompt::Adventure => (
                "[CONTINUE_GAME_OR_RESTART]",
                "Do you want to continue your current game or restart the level?",
            ),
            ContinuePrompt::Other => (
                "[CONTINUE_GAME]",
                "Do you want to continue your current game or start a new game?",
            ),
        }
    }

    /// ref: 45 / 52 -- the second plate's label.
    ///
    /// The C++ passes `[RESTART_LEVEL]` (45), but this pak maps that key to
    /// the confirmation sentence ("Are you sure that you want to restart the
    /// level?"), which is a dialog *body*. The short label lives under
    /// `[RESTART_LEVEL_BUTTON]`, so the plate uses that -- the same
    /// substitution `pvz_ui::options_draw::OptionsButton::label_key` already
    /// makes for NewOptionsDialog's restart plate (NewOptionsDialog.cpp:46).
    pub fn new_game_label(self) -> (&'static str, &'static str) {
        match self {
            ContinuePrompt::Adventure => ("[RESTART_LEVEL_BUTTON]", "Restart Level"),
            ContinuePrompt::Other => ("[NEW_GAME_BUTTON]", "New Game"),
        }
    }
}

/// The "continue your saved game?" box. // ref: class ContinueDialog
/// (ContinueDialog.h:28-44)
///
/// The base `LawnDialog` is in OK/CANCEL mode (31-38) with its yes plate
/// relabelled `[CONTINUE_BUTTON]`; `ContinueDialog` then adds a *second* stone
/// plate of its own above the pair (`mNewGameButton`, 99-103) for restarting the
/// level / starting a new game.
#[derive(Debug, Clone)]
pub struct ContinueDialog {
    /// ref: the `LawnDialog` base (31-38) -- the yes plate is continue
    pub box_dialog: LawnDialog,
    /// ref: `mNewGameButton` (99-103)
    pub new_game: DialogButton,
    /// the resolved label on `new_game`
    pub new_game_label: String,
    pub prompt: ContinuePrompt,
}

impl ContinueDialog {
    /// ref: `ContinueDialog::ContinueDialog` (31-56)
    pub fn new(prompt: ContinuePrompt) -> Self {
        let (_, header_default) = prompt.header();
        let (_, lines_default) = prompt.lines();
        let mut box_dialog = LawnDialog::new(
            DIALOG_CONTINUE_ID,
            header_default,
            lines_default,
            "[DIALOG_BUTTON_CANCEL]",
            ButtonMode::OkCancel,
        );
        // ref: 37 -- the third ctor argument is `theTallBottom`
        box_dialog.tall_bottom = true;
        // ref: 44-52 -- the pair is continue / cancel
        box_dialog.button_labels = Some((
            CONTINUE_LABEL_DEFAULT.to_string(),
            Some("CANCEL".to_string()),
        ));
        let (_, label_default) = prompt.new_game_label();
        let mut dialog = Self {
            box_dialog,
            new_game: DialogButton {
                id: CONTINUE_DIALOG_NEW_GAME_ID,
                rect: Rect::new(0, 0, 0, 0),
                is_over: false,
                is_down: false,
            },
            new_game_label: label_default.to_string(),
            prompt,
        };
        dialog.layout(&RoughFonts);
        dialog
    }

    /// ref: `ContinueDialog::GetPreferredHeight` (90-93) -- the second plate
    /// row needs 40 more pixels of footer (`LawnDialog::GetPreferredHeight` +
    /// 40), which the port carries as extra height in the layout.
    pub const EXTRA_HEIGHT: i32 = 40;

    /// ref: `CalcSize(10, 60)` (56) -- the pair `LawnDialog` is asked to grow by
    pub const EXTRA: (i32, i32) = (10, 60);

    /// Resolve the `GetString` keys against the caller's table, keeping the
    /// English default when the table has no entry.
    /// // ref: `GetString(key, def)` (SexyAppBase)
    pub fn localize(&mut self, lookup: &dyn Fn(&str) -> String) {
        let (header_key, header_default) = self.prompt.header();
        let (lines_key, lines_default) = self.prompt.lines();
        let (label_key, label_default) = self.prompt.new_game_label();
        self.box_dialog.header = crate::user_dialog::localized(lookup, header_key, header_default);
        self.box_dialog.lines = crate::user_dialog::localized(lookup, lines_key, lines_default);
        self.box_dialog.button_labels = Some((
            crate::user_dialog::localized(lookup, CONTINUE_LABEL, CONTINUE_LABEL_DEFAULT),
            Some(crate::user_dialog::localized(
                lookup,
                "[DIALOG_BUTTON_CANCEL]",
                "CANCEL",
            )),
        ));
        self.new_game_label = crate::user_dialog::localized(lookup, label_key, label_default);
    }

    /// ref: `ContinueDialog::Resize` (95-104) -- after the base layout put the
    /// continue/cancel pair in place, the new-game plate goes one button row
    /// above it, 20 px outside the pair on both ends.
    pub fn layout(&mut self, fonts: &dyn DialogFonts) {
        self.box_dialog.layout(fonts, Self::EXTRA, (400, 300));
        self.grow_footer();
        self.place_new_game_button();
    }

    /// Refit the box once fonts were localized. // ref: 31-56 + CalcSize
    pub fn localized_relayout(
        &mut self,
        fonts: &dyn DialogFonts,
        translate: &dyn Fn(&str) -> String,
    ) {
        self.localize(translate);
        self.layout(fonts);
    }

    /// ref: 90-93 -- the box is 40 px taller than the base one, which keeps the
    /// second plate row inside the footer instead of hanging off the frame.
    fn grow_footer(&mut self) {
        let bounds = self.box_dialog.bounds;
        self.box_dialog.bounds = Rect::new(
            bounds.x,
            bounds.y - Self::EXTRA_HEIGHT / 2,
            bounds.width,
            bounds.height + Self::EXTRA_HEIGHT,
        );
        self.box_dialog.resize_buttons();
    }

    /// ref: `ContinueDialog::Resize` (99-103)
    fn place_new_game_button(&mut self) {
        let Some(base) = self.box_dialog.yes_button else {
            return;
        };
        let art = self.box_dialog.art;
        let width = art.button_left.0 + art.button_middle.0 * 3 + art.button_right.0;
        self.new_game.rect = Rect::new(
            base.rect.x - 20,
            base.rect.y - base.rect.height,
            width,
            base.rect.height,
        );
        // the held/hover state survives a relayout, like the base box's plates
        let (over, down) = (self.new_game.is_over, self.new_game.is_down);
        self.new_game.is_over = over;
        self.new_game.is_down = down;
    }

    /// ref: `ContinueDialog::AddedToManager` (106-111) -- the widget list order
    /// puts the new-game plate after the pair, so hover and presses test it
    /// first.
    pub fn bounds(&self) -> Rect {
        self.box_dialog.bounds
    }

    /// Hover. // ref: `ButtonWidget::Update`'s `mIsOver`
    pub fn update_mouse(&mut self, x: i32, y: i32) {
        self.box_dialog.update_mouse(x, y);
        self.new_game.is_over = self.new_game.contains(x, y);
    }

    /// Press. // ref: `ButtonWidget::MouseDown`
    pub fn mouse_down(&mut self, x: i32, y: i32) -> bool {
        self.update_mouse(x, y);
        if self.new_game.contains(x, y) {
            self.new_game.is_down = true;
            // the pair behind the plate must not stay armed
            self.box_dialog.release_buttons();
            self.new_game.is_over = true;
            return true;
        }
        self.box_dialog.mouse_down(x, y)
    }

    /// Release. // ref: `ContinueDialog::ButtonDepress` (155-202)
    pub fn mouse_up(&mut self, x: i32, y: i32) -> ContinueAnswer {
        self.update_mouse(x, y);
        let was_down = self.new_game.is_down;
        self.new_game.is_down = false;
        if was_down && self.new_game.contains(x, y) {
            return ContinueAnswer::NewGame;
        }
        match self.box_dialog.mouse_up(x, y) {
            DialogResult::Yes => ContinueAnswer::Continue,
            // ref: 191-202 -- cancel leaves the level for the mode screen
            DialogResult::No => ContinueAnswer::Quit,
            DialogResult::Pending => ContinueAnswer::Pending,
        }
    }

    /// ref: `ContinueDialog::KeyDown` (120-135) -- escape cancels; return and
    /// space continue.
    pub fn key_down(&mut self, key: u32) -> ContinueAnswer {
        const KEYCODE_ESCAPE: u32 = 0x1B;
        const KEYCODE_SPACE: u32 = 0x20;
        const KEYCODE_RETURN: u32 = 0x0D;
        if key == KEYCODE_ESCAPE {
            return ContinueAnswer::Quit;
        }
        if key == KEYCODE_RETURN || key == KEYCODE_SPACE {
            return ContinueAnswer::Continue;
        }
        ContinueAnswer::Pending
    }

    /// Draw the base box, then its own second plate.
    /// // ref: `LawnDialog::Draw` (304-387) + `ContinueDialog::Resize` (99-103)
    pub fn draw(&self, canvas: &mut dyn Canvas) {
        self.box_dialog.draw(canvas);
        draw_stone_plate(
            canvas,
            self.new_game.rect,
            &self.new_game_label,
            self.new_game.is_down && self.new_game.is_over,
            self.new_game.is_over,
            self.box_dialog.art,
        );
    }

    /// Drop every held plate. // ref: `WidgetManager::SetFocus`
    pub fn release_buttons(&mut self) {
        self.box_dialog.release_buttons();
        self.new_game.is_down = false;
        self.new_game.is_over = false;
    }
}

/// ref: `Dialogs::DIALOG_CONTINUE` (ConstEnums.h:307, value 37)
pub const DIALOG_CONTINUE_ID: i32 = 37;
/// ref: `ContinueDialog::ContinueDialog_NewGame` (ContinueDialog.h:34) -- the
/// port's own id for the second plate (the C++ ids start past the dialogs)
pub const CONTINUE_DIALOG_NEW_GAME_ID: i32 = 2001;

/// The box's answer. // ref: `ContinueDialog::ButtonDepress` (155-202)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ContinueAnswer {
    #[default]
    Pending,
    /// ref: 157-161 -- `RestartLoopingSounds()` then `KillDialog`
    Continue,
    /// ref: 162-190 -- `DIALOG_RESTARTCONFIRM`
    NewGame,
    /// ref: 191-202 -- `BOARDRESULT_QUIT` + the mode screen
    Quit,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn laid_out(header: &str, lines: &str, mode: ButtonMode) -> LawnDialog {
        let mut dialog = LawnDialog::new(0, header, lines, "", mode);
        dialog.layout(&RoughFonts, (0, 0), (400, 300));
        dialog
    }

    #[test]
    fn a_message_box_has_one_centred_button() {
        // ref: `LawnMessageBox(..., "[DIALOG_BUTTON_OK]", "", BUTTONS_FOOTER)`
        let mut dialog = LawnDialog::new(
            48,
            "[MODE_LOCKED]",
            "[MINIGAME_LOCKED_MESSAGE]",
            "[DIALOG_BUTTON_OK]",
            ButtonMode::Footer,
        );
        dialog.layout(&RoughFonts, (0, 0), (400, 300));
        let yes = dialog.yes_button.expect("one button");
        assert!(
            dialog.no_button.is_none(),
            "footer mode has a single button"
        );
        assert_eq!(yes.id, ID_YES);
        // it is centred in the button area: x = mContentInsets.mLeft - 5
        // (the button rects are absolute, so the dialog origin comes along)
        let area_x = dialog.bounds.x + 36 - 5;
        let area_width = dialog.bounds.width - 46 - 36 + 8;
        let centre_of_button = yes.rect.x + yes.rect.width / 2;
        let centre_of_area = area_x + area_width / 2;
        assert!((centre_of_button - centre_of_area).abs() <= 2);
    }

    #[test]
    fn a_yes_no_box_splits_the_button_row() {
        let dialog = laid_out("[QUIT_HEADER]", "[QUIT_MESSAGE]", ButtonMode::YesNo);
        let yes = dialog.yes_button.unwrap();
        let no = dialog.no_button.unwrap();
        assert_eq!(yes.id, ID_YES);
        assert_eq!(no.id, ID_NO);
        assert!(yes.rect.x < no.rect.x, "yes sits left of no");
        assert_eq!(yes.rect.y, no.rect.y);
        assert!(!yes.contains(no.rect.x + 1, no.rect.y + 1));
    }

    #[test]
    fn a_relayout_keeps_the_held_and_hover_flags() {
        // The shell syncs the box before the release and the renderer re-lays
        // out a clone every frame; either one rebuilding the buttons must not
        // disarm the press or erase the hover highlight.
        let mut dialog = laid_out("[QUIT_HEADER]", "[QUIT_MESSAGE]", ButtonMode::YesNo);
        let yes = dialog.yes_button.expect("a yes button").rect;
        dialog.mouse_down(yes.x + 2, yes.y + 2);
        assert!(dialog.yes_button.unwrap().is_down, "the press armed");
        assert!(dialog.yes_button.unwrap().is_over, "the hover is lit");

        dialog.relayout(&RoughFonts);
        assert!(dialog.yes_button.unwrap().is_down, "the press survives");
        assert!(dialog.yes_button.unwrap().is_over, "the hover survives");

        // and the hold still answers on the release
        assert_eq!(dialog.mouse_up(yes.x + 2, yes.y + 2), DialogResult::Yes);
    }

    #[test]
    fn the_box_width_rounds_up_to_whole_tiles() {
        // ref: 112-119 -- the width never leaves a partial middle tile
        let dialog = laid_out(
            "[MODE_LOCKED]",
            "[MINIGAME_LOCKED_MESSAGE]",
            ButtonMode::Footer,
        );
        let leftover = (dialog.bounds.width - (107 + 120 + 93)) % 93;
        assert_eq!(
            leftover, 0,
            "width {} is a whole number of tiles",
            dialog.bounds.width
        );
    }

    #[test]
    fn the_box_never_shrinks_below_its_art() {
        let dialog = laid_out("", "", ButtonMode::None);
        assert!(dialog.bounds.width >= 107 + 120 + 93);
        assert!(dialog.bounds.height >= 97 + 112 + DIALOG_HEADER_OFFSET);
    }

    #[test]
    fn clicking_yes_answers_yes_and_clicking_no_answers_no() {
        let mut dialog = laid_out("[QUIT_HEADER]", "[QUIT_MESSAGE]", ButtonMode::YesNo);
        let yes = dialog.yes_button.unwrap().rect;
        let no = dialog.no_button.unwrap().rect;
        assert!(dialog.mouse_down(yes.x + 5, yes.y + 5));
        assert_eq!(dialog.mouse_up(yes.x + 5, yes.y + 5), DialogResult::Yes);
        assert!(dialog.result.is_yes());

        let mut dialog = laid_out("[QUIT_HEADER]", "[QUIT_MESSAGE]", ButtonMode::YesNo);
        assert!(dialog.mouse_down(no.x + 5, no.y + 5));
        assert_eq!(dialog.mouse_up(no.x + 5, no.y + 5), DialogResult::No);
        assert!(dialog.result.is_no());
    }

    #[test]
    fn releasing_outside_the_button_answers_nothing() {
        let mut dialog = laid_out("h", "b", ButtonMode::YesNo);
        let yes = dialog.yes_button.unwrap().rect;
        assert!(dialog.mouse_down(yes.x + 5, yes.y + 5));
        assert_eq!(
            dialog.mouse_up(yes.x + 5, yes.y + 200),
            DialogResult::Pending
        );
    }

    #[test]
    fn escape_answers_the_only_button_but_not_a_yes_no_box() {
        // ref: 227-236
        let mut single = LawnDialog::new(0, "h", "b", "[DIALOG_BUTTON_OK]", ButtonMode::Footer);
        single.layout(&RoughFonts, (0, 0), (400, 300));
        assert!(single.yes_button.is_some(), "footer mode builds one button");
        assert_eq!(single.key_down(0x1B), DialogResult::Yes);

        let mut pair = laid_out("h", "b", ButtonMode::YesNo);
        assert_eq!(pair.key_down(0x1B), DialogResult::No);
    }

    #[test]
    fn space_and_return_answer_yes() {
        let mut dialog = laid_out("h", "b", ButtonMode::YesNo);
        assert_eq!(dialog.key_down(0x20), DialogResult::Yes);
        let mut dialog = laid_out("h", "b", ButtonMode::YesNo);
        assert_eq!(dialog.key_down(0x0D), DialogResult::Yes);
    }

    #[test]
    fn a_tall_bottom_lifts_the_button_row() {
        let mut plain = laid_out("h", "b", ButtonMode::YesNo);
        let mut tall = laid_out("h", "b", ButtonMode::YesNo);
        tall.tall_bottom = true;
        tall.resize_buttons();
        let plain_y = plain.yes_button.unwrap().rect.y;
        let tall_y = tall.yes_button.unwrap().rect.y;
        assert_eq!(tall_y, plain_y + 5);
        let _ = &mut plain;
    }

    #[test]
    fn wrapping_breaks_on_spaces_and_honours_newlines() {
        struct Fixed;
        impl Canvas for Fixed {
            fn fill_rect(&mut self, _: Rect, _: u32) {}
            fn draw_text(&mut self, _: &str, _: i32, _: i32, _: u32) {}
            fn text_width(&self, text: &str) -> i32 {
                text.chars().count() as i32 * 10
            }
        }
        let mut canvas = Fixed;
        let lines = wrap_lines(&mut canvas, "one two three four", 80);
        assert_eq!(lines, vec!["one two", "three", "four"]);
        let lines = wrap_lines(
            &mut canvas,
            "a
b",
            200,
        );
        assert_eq!(lines, vec!["a", "b"]);
    }

    #[test]
    fn the_continue_box_puts_its_second_plate_above_the_pair() {
        // ref: ContinueDialog.cpp:99-103 -- the new-game plate is one button
        // row above the continue/cancel pair, 20 px outside it on both ends.
        let dialog = ContinueDialog::new(ContinuePrompt::Adventure);
        let continue_rect = dialog.box_dialog.yes_button.expect("the pair").rect;
        let new_game = dialog.new_game.rect;
        let art = dialog.box_dialog.art;
        assert_eq!(new_game.y + new_game.height, continue_rect.y);
        assert_eq!(new_game.x, continue_rect.x - 20);
        assert_eq!(
            new_game.width,
            art.button_left.0 + art.button_middle.0 * 3 + art.button_right.0
        );
        assert!(new_game.height > 0);
    }

    #[test]
    fn the_continue_box_labels_follow_the_mode() {
        // ref: 40-53 -- adventure offers a level restart, everything else a
        // brand-new game, and the yes plate is always continue.
        let adventure = ContinueDialog::new(ContinuePrompt::Adventure);
        let labels = adventure.box_dialog.button_labels.clone().expect("pair");
        assert_eq!(labels.0, CONTINUE_LABEL_DEFAULT);
        assert_eq!(labels.1.as_deref(), Some("CANCEL"));
        assert_eq!(adventure.box_dialog.header, "CONTINUE GAME?");
        assert!(adventure.box_dialog.lines.contains("restart the level"));
        assert_eq!(adventure.new_game_label, "Restart Level");

        let other = ContinueDialog::new(ContinuePrompt::Other);
        assert!(other.box_dialog.lines.contains("start a new game"));
        assert_eq!(other.new_game_label, "New Game");
    }

    #[test]
    fn the_continue_box_localization_keeps_the_english_defaults() {
        // ref: GetString(key, def) -- a table that does not know the key must
        // not paint `<Missing ...>`; the English default survives.
        let mut dialog = ContinueDialog::new(ContinuePrompt::Adventure);
        let identity = |key: &str| key.to_string();
        dialog.localized_relayout(&RoughFonts, &identity);
        assert_eq!(dialog.box_dialog.header, "CONTINUE GAME?");
        assert!(dialog.box_dialog.lines.contains("restart the level"));
        assert_eq!(dialog.new_game_label, "Restart Level");

        // and a real table wins over the default
        let table = |key: &str| match key {
            "[CONTINUE_BUTTON]" => "WEITER".to_string(),
            "[CONTINUE_GAME_HEADER]" => "WEITERSPIELEN?".to_string(),
            _ => key.to_string(),
        };
        dialog.localized_relayout(&RoughFonts, &table);
        assert_eq!(dialog.box_dialog.header, "WEITERSPIELEN?");
        assert_eq!(
            dialog.box_dialog.button_labels.as_ref().unwrap().0,
            "WEITER"
        );
    }

    #[test]
    fn the_continue_box_answers_continue_new_game_and_quit() {
        // ref: 155-202 -- the continue plate resumes, the second plate asks
        // for a restart, cancel leaves the level.
        let mut dialog = ContinueDialog::new(ContinuePrompt::Adventure);
        let continue_rect = dialog.box_dialog.yes_button.expect("pair").rect;
        assert!(dialog.mouse_down(continue_rect.x + 4, continue_rect.y + 4));
        assert_eq!(
            dialog.mouse_up(continue_rect.x + 4, continue_rect.y + 4),
            ContinueAnswer::Continue
        );

        let mut dialog = ContinueDialog::new(ContinuePrompt::Adventure);
        let new_game = dialog.new_game.rect;
        assert!(dialog.mouse_down(new_game.x + 4, new_game.y + 4));
        assert_eq!(
            dialog.mouse_up(new_game.x + 4, new_game.y + 4),
            ContinueAnswer::NewGame
        );

        let mut dialog = ContinueDialog::new(ContinuePrompt::Adventure);
        let no_rect = dialog.box_dialog.no_button.expect("cancel").rect;
        assert!(dialog.mouse_down(no_rect.x + 4, no_rect.y + 4));
        assert_eq!(
            dialog.mouse_up(no_rect.x + 4, no_rect.y + 4),
            ContinueAnswer::Quit
        );
    }

    #[test]
    fn the_continue_box_answers_its_keys() {
        // ref: 120-135 -- escape cancels, return and space continue
        let mut dialog = ContinueDialog::new(ContinuePrompt::Adventure);
        assert_eq!(dialog.key_down(0x20), ContinueAnswer::Continue);
        assert_eq!(dialog.key_down(0x0D), ContinueAnswer::Continue);
        assert_eq!(dialog.key_down(0x1B), ContinueAnswer::Quit);
    }
}
