//! The options dialog drawing.
//!
//! Clean-room rewrite of `NewOptionsDialog::Draw` (NewOptionsDialog.cpp:173-201):
//! the backdrop plus four right-aligned labels (music / sound FX sliders,
//! hardware acceleration / fullscreen checkboxes). The sliders and checkboxes
//! themselves are Sexy controls — the port paints their track/box placeholders
//! until the widget batch wires them.

use crate::widget::Canvas;
use pvz_core::rect::Rect;

/// ref: IMAGE_OPTIONS_MENUBACK (175)
pub const IMAGE_OPTIONS_MENUBACK: &str = "IMAGE_OPTIONS_MENUBACK";

/// ref: FONT_DWARVENTODCRAFT18 (195-198)
pub const FONT_DWARVENTODCRAFT18: &str = "FONT_DWARVENTODCRAFT18";

/// ref: aTextColor (188)
pub const LABEL_COLOR: u32 = 0xFF_6B_6D_91;

/// ref: GetInteger("OPTION_DLG_SLIDER_LABELS_OFFSET_X", 186) (190)
pub const SLIDER_LABELS_X: i32 = 186;
/// ref: GetInteger("OPTION_DLG_CHECKBOX_LABELS_OFFSET_X", 274) (191)
pub const CHECKBOX_LABELS_X: i32 = 274;

/// ref: DoNewOptions(theFromGameSelector) — the offsets shift by the opener
/// (181-187); the selector's dialog is the tall variant.
pub struct OptionsLayout {
    pub from_game_selector: bool,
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
        Self { from_game_selector }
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

/// Draw one options frame.
///
/// `music_volume`/`sfx_volume` are 0..1; `hardware_accel`/`fullscreen`/
/// `windowed` mirror the checkbox states (fullscreen checked when not
/// windowed). // ref: Draw (173-201)
pub fn draw_options(
    canvas: &mut dyn Canvas,
    layout: &OptionsLayout,
    music_volume: f64,
    sfx_volume: f64,
    hardware_accel: bool,
    windowed: bool,
) {
    // ref: 175 -- the backdrop, centred by CenterDialog (LawnApp.cpp:1947-1950)
    canvas.draw_image(IMAGE_OPTIONS_MENUBACK, DIALOG_ORIGIN.0, DIALOG_ORIGIN.1);

    // the labels are dialog-local; `CenterDialog` offsets the whole panel
    let (ox, oy) = DIALOG_ORIGIN;
    canvas.set_font(Some(FONT_DWARVENTODCRAFT18));
    // ref: 195 -- Music, right-aligned at the slider labels column
    let label = "Music";
    let w = canvas.text_width(label);
    canvas.draw_text(
        label,
        ox + SLIDER_LABELS_X - w,
        oy + 140 + layout.music_offset(),
        LABEL_COLOR,
    );
    // ref: 196 -- Sound FX
    let label = "Sound FX";
    let w = canvas.text_width(label);
    canvas.draw_text(
        label,
        ox + SLIDER_LABELS_X - w,
        oy + 167 + layout.sfx_offset(),
        LABEL_COLOR,
    );
    // ref: 197 -- 3D Acceleration
    let label = "3D Acceleration";
    let w = canvas.text_width(label);
    canvas.draw_text(
        label,
        ox + CHECKBOX_LABELS_X - w,
        oy + 197 + layout.accel_offset(),
        LABEL_COLOR,
    );
    // ref: 198 -- Full Screen
    let label = "Full Screen";
    let w = canvas.text_width(label);
    canvas.draw_text(
        label,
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
        !windowed,
    );

    // ref: 49-67 + 157 -- the OK / back-to-game button under the panel
    let back = layout.back_to_game_rect();
    canvas.draw_image(IMAGE_OPTIONS_BACKTOGAMEBUTTON0, back.x, back.y);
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

    #[test]
    fn the_options_draw_backdrop_and_four_labels() {
        // ref: NewOptionsDialog.cpp:175 + CenterDialog (LawnApp.cpp:1947-1950)
        // -- the panel is centred, so the backdrop lands at (188, 51) and the
        // labels carry the same origin offset
        let layout = OptionsLayout::new(true);
        let mut rec = Recorder::default();
        draw_options(&mut rec, &layout, 0.85, 0.85, true, true);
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
    fn the_sliders_and_checkboxes_draw_their_controls() {
        // ref: 150-153 -- the controls are Sexy widgets in the C++, so their
        // art is drawn with images, not fills; the recorder counts images
        let layout = OptionsLayout::new(false);
        let mut rec = Recorder::default();
        draw_options(&mut rec, &layout, 0.5, 1.0, false, false);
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
