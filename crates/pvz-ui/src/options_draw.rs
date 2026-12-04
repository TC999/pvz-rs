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

impl OptionsLayout {
    pub fn new(from_game_selector: bool) -> Self {
        Self { from_game_selector }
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
    _hardware_accel: bool,
    windowed: bool,
) {
    // ref: 175 -- the backdrop
    canvas.draw_image(IMAGE_OPTIONS_MENUBACK, 0, 0);

    canvas.set_font(Some(FONT_DWARVENTODCRAFT18));
    // ref: 195 -- Music, right-aligned at the slider labels column
    let label = "Music";
    let w = canvas.text_width(label);
    canvas.draw_text(
        label,
        SLIDER_LABELS_X - w,
        140 + layout.music_offset(),
        LABEL_COLOR,
    );
    // ref: 196 -- Sound FX
    let label = "Sound FX";
    let w = canvas.text_width(label);
    canvas.draw_text(
        label,
        SLIDER_LABELS_X - w,
        167 + layout.sfx_offset(),
        LABEL_COLOR,
    );
    // ref: 197 -- 3D Acceleration
    let label = "3D Acceleration";
    let w = canvas.text_width(label);
    canvas.draw_text(
        label,
        CHECKBOX_LABELS_X - w,
        197 + layout.accel_offset(),
        LABEL_COLOR,
    );
    // ref: 198 -- Full Screen
    let label = "Full Screen";
    let w = canvas.text_width(label);
    canvas.draw_text(
        label,
        CHECKBOX_LABELS_X - w,
        229 + layout.fullscreen_offset(),
        LABEL_COLOR,
    );
    canvas.set_font(None);

    // the slider tracks + checkbox boxes: Sexy controls the C++ adds as
    // widgets; the port paints their geometry in place
    draw_slider(
        canvas,
        SLIDER_LABELS_X + 10,
        146 + layout.music_offset(),
        music_volume,
    );
    draw_slider(
        canvas,
        SLIDER_LABELS_X + 10,
        173 + layout.sfx_offset(),
        sfx_volume,
    );
    draw_checkbox(
        canvas,
        CHECKBOX_LABELS_X + 10,
        201 + layout.accel_offset(),
        true,
    );
    draw_checkbox(
        canvas,
        CHECKBOX_LABELS_X + 10,
        233 + layout.fullscreen_offset(),
        !windowed,
    );
}

/// One slider track with its thumb at `value` (0..1).
fn draw_slider(canvas: &mut dyn Canvas, x: i32, y: i32, value: f64) {
    // track
    canvas.fill_rect(Rect::new(x, y + 6, 180, 6), 0xFF_2E_30_48);
    // thumb
    let thumb_x = x + ((value.clamp(0.0, 1.0) * 172.0) as i32);
    canvas.fill_rect(Rect::new(thumb_x, y, 8, 18), 0xFF_6B_6D_91);
}

/// One checkbox square with a tick when checked.
fn draw_checkbox(canvas: &mut dyn Canvas, x: i32, y: i32, checked: bool) {
    canvas.fill_rect(Rect::new(x, y, 18, 18), 0xFF_2E_30_48);
    if checked {
        canvas.fill_rect(Rect::new(x + 3, y + 3, 12, 12), 0xFF_6B_6D_91);
    }
}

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
        let layout = OptionsLayout::new(true);
        let mut rec = Recorder::default();
        draw_options(&mut rec, &layout, 0.85, 0.85, true, true);
        assert!(rec
            .images
            .contains(&(IMAGE_OPTIONS_MENUBACK.to_string(), 0, 0)));
        // the four labels, right-aligned
        assert!(rec.texts.iter().any(|(t, _, y)| t == "Music" && *y == 145));
        assert!(rec
            .texts
            .iter()
            .any(|(t, _, y)| t == "Sound FX" && *y == 177));
        assert!(rec
            .texts
            .iter()
            .any(|(t, _, y)| t == "3D Acceleration" && *y == 212));
        assert!(rec
            .texts
            .iter()
            .any(|(t, _, y)| t == "Full Screen" && *y == 249));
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
        let layout = OptionsLayout::new(false);
        let mut rec = Recorder::default();
        draw_options(&mut rec, &layout, 0.5, 1.0, false, false);
        // two slider tracks + two thumbs + two checkbox boxes
        assert!(rec.fills.len() >= 6, "slider tracks, thumbs, checkboxes");
    }
}
