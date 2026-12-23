//! The options dialog drawing.
//!
//! Clean-room rewrite of `NewOptionsDialog::Draw` (NewOptionsDialog.cpp:173-201):
//! the backdrop plus four right-aligned labels (music / sound FX sliders,
//! hardware acceleration / fullscreen checkboxes). The sliders, the checkboxes
//! and the back-to-game button are Sexy controls in the C++; the port paints
//! their art by hand (`Slider::Draw`, `Checkbox::Draw`, `NewLawnButton::Draw`),
//! including the button's own label.

use crate::widget::Canvas;
use pvz_core::rect::Rect;

/// ref: IMAGE_OPTIONS_MENUBACK (175)
pub const IMAGE_OPTIONS_MENUBACK: &str = "IMAGE_OPTIONS_MENUBACK";

/// ref: FONT_DWARVENTODCRAFT18 (195-198)
pub const FONT_DWARVENTODCRAFT18: &str = "FONT_DWARVENTODCRAFT18";
/// ref: `mBackToGameButton->SetFont(FONT_DWARVENTODCRAFT36GREENINSET)` (64)
pub const FONT_DWARVENTODCRAFT36GREENINSET: &str = "FONT_DWARVENTODCRAFT36GREENINSET";
/// ref: `mBackToGameButton->mHiliteFont = FONT_DWARVENTODCRAFT36BRIGHTGREENINSET` (67)
pub const FONT_DWARVENTODCRAFT36BRIGHTGREENINSET: &str = "FONT_DWARVENTODCRAFT36BRIGHTGREENINSET";

/// ref: aTextColor (188)
pub const LABEL_COLOR: u32 = 0xFF_6B_6D_91;

/// ref: GetInteger("OPTION_DLG_SLIDER_LABELS_OFFSET_X", 186) (190)
pub const SLIDER_LABELS_X: i32 = 186;

// The label keys and their English fallbacks. // ref: 195-198 `GetString(...)`
pub const MUSIC_LABEL_KEY: &str = "OPTIONS_MUSIC_LABEL";
pub const MUSIC_LABEL_DEFAULT: &str = "Music";
pub const SOUND_FX_LABEL_KEY: &str = "OPTIONS_SOUNDFX";
pub const SOUND_FX_LABEL_DEFAULT: &str = "Sound FX";
pub const ACCEL_LABEL_KEY: &str = "OPTIONS_3D_ACCELERATION";
pub const ACCEL_LABEL_DEFAULT: &str = "3D Acceleration";
pub const FULL_SCREEN_LABEL_KEY: &str = "OPTIONS_FULL_SCREEN";
pub const FULL_SCREEN_LABEL_DEFAULT: &str = "Full Screen";

/// One label: the localized override when the string table knows the key, the
/// English default otherwise. // ref: `GetString(key, def)`
fn label_text(translate: &dyn Fn(&str) -> String, key: &str, default: &str) -> String {
    match translate(&format!("[{key}]")) {
        text if text == format!("[{key}]") => default.to_string(),
        text if text.starts_with("<Missing ") => default.to_string(),
        text => text,
    }
}
/// ref: GetInteger("OPTION_DLG_CHECKBOX_LABELS_OFFSET_X", 274) (191)
pub const CHECKBOX_LABELS_X: i32 = 274;

/// ref: DoNewOptions(theFromGameSelector) — the offsets shift by the opener
/// (181-187); the selector's dialog is the tall variant.
pub struct OptionsLayout {
    pub from_game_selector: bool,
    /// ref: 167-170 -- zen garden / tree of wisdom push the stone stack down
    pub zen_garden: bool,
    /// ref: 100-111 -- during the level intro Restart and Almanac are hidden
    pub level_intro: bool,
    /// ref: 104 -- `mApp->CanShowAlmanac()`
    pub can_show_almanac: bool,
}

/// ref: IMAGE_OPTIONS_MENUBACK is 423x498; `CenterDialog` puts it at
/// `((800 - w) / 2, (600 - h) / 2)` = (188, 51) (LawnApp.cpp:1947-1950).
pub const DIALOG_ORIGIN: (i32, i32) = (188, 51);
/// ref: `mBackToGameButton->Resize(30, 381, ...)` (NewOptionsDialog.cpp:157)
/// with the 360x100 IMAGE_OPTIONS_BACKTOGAMEBUTTON0 art.
pub const BACK_TO_GAME_ART: (i32, i32) = (360, 100);
pub const BACK_TO_GAME_POS: (i32, i32) = (30, 381);

impl OptionsLayout {
    pub fn new(from_game_selector: bool) -> Self {
        Self {
            from_game_selector,
            zen_garden: false,
            level_intro: false,
            can_show_almanac: true,
        }
    }

    /// The in-game menu's variant: the three stone buttons appear.
    pub fn in_game() -> Self {
        Self::new(false)
    }

    /// The zen garden / tree of wisdom variant: Restart and Almanac hide and
    /// the stack drops one row. // ref: 94-99, 167-170
    pub fn zen_garden() -> Self {
        Self {
            from_game_selector: false,
            zen_garden: true,
            level_intro: false,
            can_show_almanac: false,
        }
    }

    /// Where the OK / back-to-game button sits on the canvas.
    /// // ref: 157 + CenterDialog (LawnApp.cpp:1947-1950)
    pub fn back_to_game_rect(&self) -> Rect {
        Rect::new(
            DIALOG_ORIGIN.0 + BACK_TO_GAME_POS.0,
            DIALOG_ORIGIN.1 + BACK_TO_GAME_POS.1,
            BACK_TO_GAME_ART.0,
            BACK_TO_GAME_ART.1,
        )
    }

    /// The label the button draws.
    ///
    /// // ref: 83 -- the selector variant relabels it "[DIALOG_BUTTON_OK]";
    /// in-game it keeps the "[BACK_TO_GAME]" it was built with (52). The caller
    /// localizes the key, so this stays a marker.
    pub fn back_to_game_label(&self) -> &'static str {
        if self.from_game_selector {
            "[DIALOG_BUTTON_OK]"
        } else {
            "[BACK_TO_GAME]"
        }
    }

    /// Where the backdrop sits on the canvas.
    pub fn origin(&self) -> (i32, i32) {
        DIALOG_ORIGIN
    }

    fn music_offset(&self) -> i32 {
        if self.from_game_selector {
            5
        } else {
            0
        }
    }
    fn sfx_offset(&self) -> i32 {
        if self.from_game_selector {
            10
        } else {
            0
        }
    }
    fn accel_offset(&self) -> i32 {
        if self.from_game_selector {
            15
        } else {
            0
        }
    }
    fn fullscreen_offset(&self) -> i32 {
        if self.from_game_selector {
            20
        } else {
            0
        }
    }
}

/// The three stone buttons the in-game menu adds above Back To Game.
///
/// // ref: `NewOptionsDialog::NewOptionsDialog` (NewOptionsDialog.cpp:45-47) +
/// `Resize` (154-156) -- `[VIEW_ALMANAC_BUTTON]`, `[RESTART_LEVEL]` and
/// `[MAIN_MENU_BUTTON]`, each 209x46, stacked 43 px apart starting at y = 241.
/// They are hidden on the selector's variant (82-111), which is why only the
/// in-game menu shows them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OptionsButton {
    ViewAlmanac,
    RestartLevel,
    MainMenu,
}

impl OptionsButton {
    /// The three buttons in the C++'s top-to-bottom order.
    pub const ALL: [OptionsButton; 3] = [
        OptionsButton::ViewAlmanac,
        OptionsButton::RestartLevel,
        OptionsButton::MainMenu,
    ];

    /// The label key the button was built with. // ref: 45-47
    pub fn label_key(self) -> &'static str {
        match self {
            OptionsButton::ViewAlmanac => "[VIEW_ALMANAC_BUTTON]",
            // ref: NewOptionsDialog.cpp:46 builds the plate with
            // "[RESTART_LEVEL]", but this pak maps that key to the confirmation
            // sentence ("Are you sure that you want to restart the level?"),
            // which is the *dialog body* at 366. The short label lives under
            // "[RESTART_LEVEL_BUTTON]", so the plate uses that instead of
            // painting a question across the button.
            OptionsButton::RestartLevel => "[RESTART_LEVEL_BUTTON]",
            OptionsButton::MainMenu => "[MAIN_MENU_BUTTON]",
        }
    }

    /// The English fallback when the string table has no entry.
    pub fn label_default(self) -> &'static str {
        match self {
            OptionsButton::ViewAlmanac => "View Almanac",
            OptionsButton::RestartLevel => "Restart Level",
            OptionsButton::MainMenu => "Main Menu",
        }
    }

    /// Which of the three rows this button occupies. // ref: 154-156
    fn row(self) -> i32 {
        match self {
            OptionsButton::ViewAlmanac => 0,
            OptionsButton::RestartLevel => 1,
            OptionsButton::MainMenu => 2,
        }
    }
}

/// ref: `mAlmanacButton->Resize(107, 241, 209, 46)` (154)
pub const STONE_BUTTON_POS: (i32, i32) = (107, 241);
pub const STONE_BUTTON_SIZE: (i32, i32) = (209, 46);
/// ref: 155-156 -- each following button sits 43 px lower
pub const STONE_BUTTON_STEP: i32 = 43;

impl OptionsLayout {
    /// Where one of the three stone buttons sits on the canvas.
    /// // ref: 154-156 + CenterDialog (LawnApp.cpp:1947-1950)
    pub fn stone_button_rect(&self, button: OptionsButton) -> Rect {
        let (ox, oy) = DIALOG_ORIGIN;
        // ref: 167-170 -- the zen garden / tree of wisdom modes push the whole
        // stack down 43 px to leave room for their own first row
        let zen_offset = if self.zen_garden {
            STONE_BUTTON_STEP
        } else {
            0
        };
        Rect::new(
            ox + STONE_BUTTON_POS.0,
            oy + STONE_BUTTON_POS.1 + button.row() * STONE_BUTTON_STEP + zen_offset,
            STONE_BUTTON_SIZE.0,
            STONE_BUTTON_SIZE.1,
        )
    }

    /// Is this button shown?
    ///
    /// // ref: 80-111 -- the selector hides all three (Restart outright, Almanac
    /// and Main Menu by the same `mFromGameSelector` guard); the ice/zen/tree
    /// modes hide Restart (94-99); the level intro hides Restart and Almanac
    /// (100-111).
    pub fn stone_button_visible(&self, button: OptionsButton) -> bool {
        if self.from_game_selector {
            return false;
        }
        match button {
            OptionsButton::RestartLevel => !(self.zen_garden || self.level_intro),
            OptionsButton::ViewAlmanac => {
                !(self.zen_garden || self.level_intro) && self.can_show_almanac
            }
            OptionsButton::MainMenu => true,
        }
    }

    /// Which stone button the point lands on, if any.
    /// // ref: the widget z-order -- the three buttons sit under Back To Game
    pub fn hit_test_stone_button(&self, x: i32, y: i32) -> Option<OptionsButton> {
        for button in OptionsButton::ALL {
            if !self.stone_button_visible(button) {
                continue;
            }
            let rect = self.stone_button_rect(button);
            if x >= rect.x && y >= rect.y && x < rect.x + rect.width && y < rect.y + rect.height {
                return Some(button);
            }
        }
        None
    }
}

/// The four controls the panel owns, in the C++'s z-order.
/// // ref: AddedToManager (121-132) -- sliders and checkboxes, no buttons here
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OptionsControl {
    MusicVolume,
    SfxVolume,
    HardwareAcceleration,
    Fullscreen,
}

impl OptionsControl {
    pub const ALL: [OptionsControl; 4] = [
        OptionsControl::MusicVolume,
        OptionsControl::SfxVolume,
        OptionsControl::HardwareAcceleration,
        OptionsControl::Fullscreen,
    ];
}

/// The slider travel: the slot width minus the knob, i.e. where the knob's
/// left edge can sit. // ref: `Slider`'s `mValue` range over the slot
pub const SLIDER_TRAVEL: i32 = SLIDER_SLOT.0 - SLIDER_KNOB.0;

/// The rect of one control, already offset by the opener.
/// // ref: Resize (150-165) -- the selector variant pushes each row down
pub fn control_rect(control: OptionsControl, layout: &OptionsLayout) -> Rect {
    let (ox, oy) = DIALOG_ORIGIN;
    match control {
        // ref: 150 -- `mMusicVolumeSlider->Resize(199, 116, 135, 40)`
        OptionsControl::MusicVolume => Rect::new(
            ox + 199,
            oy + 116 + layout.music_offset(),
            SLIDER_SLOT.0,
            SLIDER_KNOB.1,
        ),
        // ref: 151
        OptionsControl::SfxVolume => Rect::new(
            ox + 199,
            oy + 143 + layout.sfx_offset(),
            SLIDER_SLOT.0,
            SLIDER_KNOB.1,
        ),
        // ref: 152 -- `Resize(283, 175, 46, 45)`
        OptionsControl::HardwareAcceleration => Rect::new(
            ox + CHECKBOX_POS[0].0,
            oy + CHECKBOX_POS[0].1 + layout.accel_offset(),
            46,
            45,
        ),
        // ref: 153
        OptionsControl::Fullscreen => Rect::new(
            ox + CHECKBOX_POS[1].0,
            oy + CHECKBOX_POS[1].1 + layout.fullscreen_offset(),
            46,
            45,
        ),
    }
}

/// Which control the point lands on. The checkboxes are tested first: on the
/// selector panel the fullscreen row overlaps the accelerator row's box.
/// // ref: the widget z-order (121-132)
pub fn hit_test_control(layout: &OptionsLayout, x: i32, y: i32) -> Option<OptionsControl> {
    for control in [
        OptionsControl::Fullscreen,
        OptionsControl::HardwareAcceleration,
        OptionsControl::MusicVolume,
        OptionsControl::SfxVolume,
    ] {
        let rect = control_rect(control, layout);
        // a slider's hit area is its whole slot row, not just the 10 px art
        let height = if matches!(
            control,
            OptionsControl::MusicVolume | OptionsControl::SfxVolume
        ) {
            SLIDER_SLOT.1.max(SLIDER_KNOB.1)
        } else {
            rect.height
        };
        if x >= rect.x && y >= rect.y && x < rect.x + rect.width && y < rect.y + height {
            return Some(control);
        }
    }
    None
}

/// Where the knob sits for a 0..1 value. // ref: `Slider::Draw`
pub fn knob_x(control: OptionsControl, layout: &OptionsLayout, value: f64) -> i32 {
    let rect = control_rect(control, layout);
    rect.x + (value.clamp(0.0, 1.0) * SLIDER_TRAVEL as f64) as i32
}

/// The value a click at `x` sets on a slider. // ref: `Slider::MouseDown/MouseDrag`
pub fn slider_value_at(control: OptionsControl, layout: &OptionsLayout, x: i32) -> f64 {
    let rect = control_rect(control, layout);
    let travel = SLIDER_TRAVEL.max(1) as f64;
    ((x - rect.x) as f64 / travel).clamp(0.0, 1.0)
}

/// Draw one options frame.
///
/// `music_volume`/`sfx_volume` are 0..1; `hardware_accel`/`fullscreen`/
/// `windowed` mirror the checkbox states (fullscreen checked when not
/// windowed). `translate` localizes the button label, which the C++ resolves
/// once through `SetLabel` (GameButton.cpp:289-292).
/// // ref: Draw (173-201)
pub fn draw_options(
    canvas: &mut dyn Canvas,
    layout: &OptionsLayout,
    music_volume: f64,
    sfx_volume: f64,
    hardware_accel: bool,
    windowed: bool,
    translate: &dyn Fn(&str) -> String,
) {
    // ref: 175 -- the backdrop, centred by CenterDialog (LawnApp.cpp:1947-1950)
    canvas.draw_image(IMAGE_OPTIONS_MENUBACK, DIALOG_ORIGIN.0, DIALOG_ORIGIN.1);

    // the labels are dialog-local; `CenterDialog` offsets the whole panel
    let (ox, oy) = DIALOG_ORIGIN;
    canvas.set_font(Some(FONT_DWARVENTODCRAFT18));
    // ref: 195-198 -- each label is `GetString(KEY, default)`, right-aligned on
    // its column, so a localized properties file overrides the English text
    let label = |key: &str, default: &str| label_text(translate, key, default);
    // ref: 195 -- Music, right-aligned at the slider labels column
    let text = label(MUSIC_LABEL_KEY, MUSIC_LABEL_DEFAULT);
    let w = canvas.text_width(&text);
    canvas.draw_text(
        &text,
        ox + SLIDER_LABELS_X - w,
        oy + 140 + layout.music_offset(),
        LABEL_COLOR,
    );
    // ref: 196 -- Sound FX
    let text = label(SOUND_FX_LABEL_KEY, SOUND_FX_LABEL_DEFAULT);
    let w = canvas.text_width(&text);
    canvas.draw_text(
        &text,
        ox + SLIDER_LABELS_X - w,
        oy + 167 + layout.sfx_offset(),
        LABEL_COLOR,
    );
    // ref: 197 -- 3D Acceleration
    let text = label(ACCEL_LABEL_KEY, ACCEL_LABEL_DEFAULT);
    let w = canvas.text_width(&text);
    canvas.draw_text(
        &text,
        ox + CHECKBOX_LABELS_X - w,
        oy + 197 + layout.accel_offset(),
        LABEL_COLOR,
    );
    // ref: 198 -- Full Screen
    let text = label(FULL_SCREEN_LABEL_KEY, FULL_SCREEN_LABEL_DEFAULT);
    let w = canvas.text_width(&text);
    canvas.draw_text(
        &text,
        ox + CHECKBOX_LABELS_X - w,
        oy + 229 + layout.fullscreen_offset(),
        LABEL_COLOR,
    );
    canvas.set_font(None);

    // ref: 150-153 -- the two sliders and the two checkboxes, all dialog-local
    draw_slider(
        canvas,
        ox + 199,
        oy + 116 + layout.music_offset(),
        music_volume,
    );
    draw_slider(canvas, ox + 199, oy + 143 + layout.sfx_offset(), sfx_volume);
    draw_checkbox(
        canvas,
        ox + CHECKBOX_POS[0].0,
        oy + CHECKBOX_POS[0].1 + layout.accel_offset(),
        hardware_accel,
    );
    draw_checkbox(
        canvas,
        ox + CHECKBOX_POS[1].0,
        oy + CHECKBOX_POS[1].1 + layout.fullscreen_offset(),
        fullscreen_checked(windowed),
    );

    // ref: 154-156 -- the three stone buttons above Back To Game. Only the
    // in-game menu shows them; the selector's variant hides all three.
    for button in OptionsButton::ALL {
        if !layout.stone_button_visible(button) {
            continue;
        }
        let rect = layout.stone_button_rect(button);
        let label = match translate(button.label_key()) {
            text if text == button.label_key() || text.starts_with("<Missing ") => {
                button.label_default().to_string()
            }
            text => text,
        };
        // ref: 45-47 -- plain `MakeButton` stone plates, no over/down art
        crate::dialog::draw_stone_plate(
            canvas,
            rect,
            &label,
            false,
            false,
            crate::dialog::DialogArt::SHIPPED,
        );
    }

    // ref: 49-67 + 157 -- the OK / back-to-game button under the panel
    let back = layout.back_to_game_rect();
    canvas.draw_image(IMAGE_OPTIONS_BACKTOGAMEBUTTON0, back.x, back.y);
    draw_back_to_game_label(canvas, back, layout, translate);
}

/// The button's own label, centred on its art.
///
/// // ref: `NewLawnButton::Draw` (GameButton.cpp:338-403) -- the offsets are
/// the ones `DoNewOptions` sets up (58-67): `mTextOffsetX/-Y` of -2/-5,
/// `mTranslateX/Y` of 1, the white label colour and the 36 px inset font. The
/// baseline is `(mHeight - ascent/6 + ascent - 1) / 2`, the same formula the
/// port already uses for the dialog's stone buttons.
pub const BACK_TO_GAME_LABEL_COLOR: u32 = 0xFF_FF_FF_FF;

fn draw_back_to_game_label(
    canvas: &mut dyn Canvas,
    back: Rect,
    layout: &OptionsLayout,
    translate: &dyn Fn(&str) -> String,
) {
    canvas.set_font(Some(FONT_DWARVENTODCRAFT36GREENINSET));
    let label = translate(layout.back_to_game_label());
    let text_width = canvas.text_width(&label);
    let ascent = canvas.font_ascent();
    // ref: 344-345 -- aFontX = mTextOffsetX + mTranslateX, likewise for Y.
    // NewOptionsDialog zeroes the translate pair the factory set (58-59), so
    // only the text offsets apply.
    let x = back.x - 2 + (back.width - text_width) / 2;
    let y = back.y - 5 + (back.height - ascent / 6 + ascent - 1) / 2;
    canvas.draw_text(&label, x, y, BACK_TO_GAME_LABEL_COLOR);
    canvas.set_font(None);
}

/// ref: IMAGE_OPTIONS_SLIDERSLOT is 135x10, IMAGE_OPTIONS_SLIDERKNOB2 22x29
/// (NewOptionsDialog.cpp:69-75 + `Resize(199, 116, 135, 40)` at 150-151).
pub const SLIDER_SLOT: (i32, i32) = (135, 10);
pub const SLIDER_KNOB: (i32, i32) = (22, 29);
/// ref: 152-153 -- `Resize(283, 175, 46, 45)` / `Resize(284, 206, 46, 45)`
pub const CHECKBOX_POS: [(i32, i32); 2] = [(283, 175), (284, 206)];

/// One slider: the slot image with the knob at `value` (0..1).
/// // ref: Sexy::Slider::Draw -- the knob rides the slot's usable width
fn draw_slider(canvas: &mut dyn Canvas, x: i32, y: i32, value: f64) {
    canvas.draw_image(IMAGE_OPTIONS_SLIDERSLOT, x, y);
    let travel = (SLIDER_SLOT.0 - SLIDER_KNOB.0).max(1) as f64;
    let knob_x = x + (value.clamp(0.0, 1.0) * travel) as i32;
    canvas.draw_image(
        IMAGE_OPTIONS_SLIDERKNOB2,
        knob_x,
        y - (SLIDER_KNOB.1 - SLIDER_SLOT.1) / 2,
    );
}

/// The state of the Full Screen box.
///
/// `is_windowed` is the app's `mIsWindowed`: true means a normal window, so
/// the box is checked only when the app is *not* windowed. Both the draw and
/// the click path go through here, so a checked box can never be read as
/// "go windowed" again.
/// // ref: NewOptionsDialog.cpp:77 -- `MakeNewCheckbox(..., !theApp->mIsWindowed)`
pub fn fullscreen_checked(is_windowed: bool) -> bool {
    !is_windowed
}

/// One checkbox: the unchecked art with the checked art on top when set.
/// // ref: Sexy::Checkbox::Draw -- IMAGE_OPTIONS_CHECKBOX0/1
fn draw_checkbox(canvas: &mut dyn Canvas, x: i32, y: i32, checked: bool) {
    canvas.draw_image(IMAGE_OPTIONS_CHECKBOX0, x, y);
    if checked {
        canvas.draw_image(IMAGE_OPTIONS_CHECKBOX1, x, y);
    }
}

/// ref: the slider/checkbox art the dialog loads (NewOptionsDialog.cpp:69-78)
pub const IMAGE_OPTIONS_SLIDERSLOT: &str = "IMAGE_OPTIONS_SLIDERSLOT";
pub const IMAGE_OPTIONS_SLIDERKNOB2: &str = "IMAGE_OPTIONS_SLIDERKNOB2";
pub const IMAGE_OPTIONS_CHECKBOX0: &str = "IMAGE_OPTIONS_CHECKBOX0";
pub const IMAGE_OPTIONS_CHECKBOX1: &str = "IMAGE_OPTIONS_CHECKBOX1";
pub const IMAGE_OPTIONS_BACKTOGAMEBUTTON0: &str = "IMAGE_OPTIONS_BACKTOGAMEBUTTON0";
pub const IMAGE_OPTIONS_BACKTOGAMEBUTTON2: &str = "IMAGE_OPTIONS_BACKTOGAMEBUTTON2";

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Recorder {
        pub images: Vec<(String, i32, i32)>,
        pub texts: Vec<(String, i32, i32)>,
        pub fills: Vec<(i32, i32, i32, i32)>,
    }

    impl Canvas for Recorder {
        fn fill_rect(&mut self, r: Rect, _c: u32) {
            self.fills.push((r.x, r.y, r.width, r.height));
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
        fn set_font(&mut self, _f: Option<&str>) {}
    }

    /// The stand-in for the string table: `[KEY]` markers resolve, plain text
    /// passes through. // ref: PvzpStringTranslate
    fn translate(text: &str) -> String {
        match text {
            "[DIALOG_BUTTON_OK]" => "OK".to_string(),
            "[BACK_TO_GAME]" => "Back To Game".to_string(),
            other => other.to_string(),
        }
    }

    #[test]
    fn the_in_game_menu_shows_three_stone_buttons() {
        // ref: NewOptionsDialog.cpp:45-47 + 154-156 -- View Almanac, Restart
        // Level and Main Menu, each 209x46, stacked 43 px apart from y = 241
        let layout = OptionsLayout::in_game();
        for button in OptionsButton::ALL {
            assert!(
                layout.stone_button_visible(button),
                "{button:?} shows in game"
            );
        }
        let almanac = layout.stone_button_rect(OptionsButton::ViewAlmanac);
        assert_eq!(
            (almanac.x, almanac.y, almanac.width, almanac.height),
            (295, 292, 209, 46)
        );
        let restart = layout.stone_button_rect(OptionsButton::RestartLevel);
        assert_eq!(restart.y - almanac.y, 43, "the rows are 43 px apart");
        let main = layout.stone_button_rect(OptionsButton::MainMenu);
        assert_eq!(main.y - restart.y, 43);

        // the selector's variant hides all three (82-111)
        let selector = OptionsLayout::new(true);
        for button in OptionsButton::ALL {
            assert!(!selector.stone_button_visible(button));
        }
    }

    #[test]
    fn the_stone_buttons_hit_test_inside_their_rows() {
        let layout = OptionsLayout::in_game();
        assert_eq!(
            layout.hit_test_stone_button(400, 300),
            Some(OptionsButton::ViewAlmanac)
        );
        assert_eq!(
            layout.hit_test_stone_button(400, 345),
            Some(OptionsButton::RestartLevel)
        );
        assert_eq!(
            layout.hit_test_stone_button(400, 390),
            Some(OptionsButton::MainMenu)
        );
        assert_eq!(
            layout.hit_test_stone_button(400, 200),
            None,
            "above the stack"
        );
        assert_eq!(
            layout.hit_test_stone_button(100, 300),
            None,
            "left of the stack"
        );
    }

    #[test]
    fn the_zen_garden_hides_restart_and_drops_the_stack() {
        // ref: 94-99 + 167-170
        let layout = OptionsLayout::zen_garden();
        assert!(!layout.stone_button_visible(OptionsButton::RestartLevel));
        assert!(!layout.stone_button_visible(OptionsButton::ViewAlmanac));
        assert!(layout.stone_button_visible(OptionsButton::MainMenu));
        let main = layout.stone_button_rect(OptionsButton::MainMenu);
        // the zen mode pushes the whole stack down one row
        assert_eq!(main.y, 51 + 241 + 2 * 43 + 43);
    }

    #[test]
    fn the_in_game_menu_draws_its_three_plates() {
        let mut rec = Recorder::default();
        draw_options(
            &mut rec,
            &OptionsLayout::in_game(),
            0.5,
            0.5,
            true,
            true,
            &translate,
        );
        // the three labels render, not their raw keys
        for text in ["View Almanac", "Restart Level", "Main Menu"] {
            assert!(
                rec.texts.iter().any(|(t, _, _)| t == text),
                "{text} was drawn; got {:?}",
                rec.texts
                    .iter()
                    .map(|(t, _, _)| t.as_str())
                    .collect::<Vec<_>>()
            );
        }
    }

    #[test]
    fn the_full_screen_box_is_checked_only_when_not_windowed() {
        // ref: NewOptionsDialog.cpp:77 -- `MakeNewCheckbox(..., !mIsWindowed)`.
        // The box and the flag are inverses; getting this backwards made the
        // menu's "Full Screen" row act as a "go windowed" switch.
        assert!(!fullscreen_checked(true), "a windowed app leaves it clear");
        assert!(
            fullscreen_checked(false),
            "a fullscreen app shows it checked"
        );

        // and the drawn tick follows the same rule: the overlay is drawn at the
        // fullscreen box's own origin only when the box is checked
        let layout = OptionsLayout::new(false);
        let tick_at = |windowed: bool| {
            let mut rec = Recorder::default();
            draw_options(&mut rec, &layout, 0.5, 0.5, false, windowed, &translate);
            rec.images.iter().any(|(id, x, y)| {
                id == IMAGE_OPTIONS_CHECKBOX1
                    && *x == DIALOG_ORIGIN.0 + CHECKBOX_POS[1].0
                    && *y == DIALOG_ORIGIN.1 + CHECKBOX_POS[1].1
            })
        };
        assert!(!tick_at(true), "windowed draws no fullscreen tick");
        assert!(tick_at(false), "fullscreen draws the tick");
    }

    #[test]
    fn the_options_draw_backdrop_and_four_labels() {
        // ref: NewOptionsDialog.cpp:175 + CenterDialog (LawnApp.cpp:1947-1950)
        // -- the panel is centred, so the backdrop lands at (188, 51) and the
        // labels carry the same origin offset
        let layout = OptionsLayout::new(true);
        let mut rec = Recorder::default();
        draw_options(&mut rec, &layout, 0.85, 0.85, true, true, &translate);
        assert!(rec.images.contains(&(
            IMAGE_OPTIONS_MENUBACK.to_string(),
            DIALOG_ORIGIN.0,
            DIALOG_ORIGIN.1
        )));
        // the four labels, right-aligned on their columns
        let at = |label: &str| {
            rec.texts
                .iter()
                .find(|(t, _, _)| t == label)
                .map(|(_, x, y)| (*x, *y))
        };
        let right_aligned = |column: i32, text: &str, row: i32| {
            (
                DIALOG_ORIGIN.0 + column - text.chars().count() as i32 * 6,
                DIALOG_ORIGIN.1 + row,
            )
        };
        assert_eq!(
            at("Music"),
            Some(right_aligned(SLIDER_LABELS_X, "Music", 145))
        );
        assert_eq!(
            at("Sound FX"),
            Some(right_aligned(SLIDER_LABELS_X, "Sound FX", 177))
        );
        assert_eq!(
            at("3D Acceleration"),
            Some(right_aligned(CHECKBOX_LABELS_X, "3D Acceleration", 212))
        );
        assert_eq!(
            at("Full Screen"),
            Some(right_aligned(CHECKBOX_LABELS_X, "Full Screen", 249))
        );
    }

    #[test]
    fn the_selector_offset_shifts_the_rows() {
        let plain = OptionsLayout::new(false);
        assert_eq!(plain.music_offset(), 0);
        assert_eq!(plain.sfx_offset(), 0);
        assert_eq!(plain.accel_offset(), 0);
        assert_eq!(plain.fullscreen_offset(), 0);
        // ref: 181-187 -- the selector variant shifts by 5/10/15/20
        let from_selector = OptionsLayout::new(true);
        assert_eq!(from_selector.music_offset(), 5);
        assert_eq!(from_selector.sfx_offset(), 10);
        assert_eq!(from_selector.accel_offset(), 15);
        assert_eq!(from_selector.fullscreen_offset(), 20);
    }

    #[test]
    fn every_control_is_clickable_at_its_own_centre() {
        // ref: Resize (150-165) -- each widget owns the rect it was given
        for from_selector in [false, true] {
            let layout = OptionsLayout::new(from_selector);
            for control in OptionsControl::ALL {
                let rect = control_rect(control, &layout);
                let hit =
                    hit_test_control(&layout, rect.x + rect.width / 2, rect.y + rect.height / 2);
                assert_eq!(hit, Some(control), "{control:?} selector={from_selector}");
            }
        }
    }

    #[test]
    fn a_slider_click_maps_to_a_volume() {
        // ref: Slider's value range -- the knob's left edge rides the slot
        let layout = OptionsLayout::new(false);
        let rect = control_rect(OptionsControl::MusicVolume, &layout);
        assert_eq!(
            slider_value_at(OptionsControl::MusicVolume, &layout, rect.x),
            0.0
        );
        assert_eq!(
            slider_value_at(OptionsControl::MusicVolume, &layout, rect.x + SLIDER_TRAVEL),
            1.0
        );
        // a click past either end clamps
        assert_eq!(
            slider_value_at(OptionsControl::MusicVolume, &layout, rect.x - 50),
            0.0
        );
        assert_eq!(
            slider_value_at(OptionsControl::MusicVolume, &layout, rect.x + 500),
            1.0
        );
    }

    #[test]
    fn the_selector_panel_pushes_the_rows_down() {
        // ref: 159-165 -- the selector variant shifts by 5/10/15/20
        let plain = OptionsLayout::new(false);
        let tall = OptionsLayout::new(true);
        for control in OptionsControl::ALL {
            let a = control_rect(control, &plain);
            let b = control_rect(control, &tall);
            assert_eq!(a.x, b.x, "{control:?} keeps its column");
            assert!(b.y > a.y, "{control:?} moves down on the selector panel");
        }
    }

    #[test]
    fn the_knob_follows_the_value() {
        let layout = OptionsLayout::new(false);
        let rect = control_rect(OptionsControl::SfxVolume, &layout);
        assert_eq!(knob_x(OptionsControl::SfxVolume, &layout, 0.0), rect.x);
        assert_eq!(
            knob_x(OptionsControl::SfxVolume, &layout, 1.0),
            rect.x + SLIDER_TRAVEL
        );
        // and a value outside 0..1 clamps instead of leaving the slot
        assert_eq!(
            knob_x(OptionsControl::SfxVolume, &layout, 5.0),
            rect.x + SLIDER_TRAVEL
        );
    }

    #[test]
    fn the_sliders_and_checkboxes_draw_their_controls() {
        // ref: 150-153 -- the controls are Sexy widgets in the C++, so their
        // art is drawn with images, not fills; the recorder counts images
        let layout = OptionsLayout::new(false);
        let mut rec = Recorder::default();
        draw_options(&mut rec, &layout, 0.5, 1.0, false, false, &translate);
        let count = |id: &str| rec.images.iter().filter(|(i, _, _)| i == id).count();
        assert_eq!(count(IMAGE_OPTIONS_SLIDERSLOT), 2, "two slider tracks");
        assert_eq!(count(IMAGE_OPTIONS_SLIDERKNOB2), 2, "two thumbs");
        assert_eq!(count(IMAGE_OPTIONS_CHECKBOX0), 2, "two checkboxes");
        // the second checkbox starts checked (fullscreen), so its overlay draws
        assert_eq!(count(IMAGE_OPTIONS_CHECKBOX1), 1);
        // the OK / back-to-game button closes the panel
        assert_eq!(count(IMAGE_OPTIONS_BACKTOGAMEBUTTON0), 1);
        let _ = &rec.fills;
    }
}
