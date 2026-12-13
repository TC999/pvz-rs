//! The seed chooser screen drawing.
//!
//! Clean-room rewrite of SeedChooserScreen::Draw (SeedChooserScreen.cpp:335-431).
//! The C++ draws the chooser backdrop, the "Choose your plants" header, one
//! silhouette or packet per seed slot, the flying packets on top, the six
//! chooser buttons and the seed tooltip; the port turns SeedDraw entries from
//! SeedChooserScreen::collect_draws into the same draw calls.

use crate::dialog::{draw_stone_plate, DialogArt};
use crate::draw_packet::draw_seed_packet;
use crate::seed_chooser::{ChooserButton, SeedChooserScreen, SeedDraw};
use crate::tooltip::FontMetrics;
use crate::widget::Canvas;
use pvz_core::rect::Rect;

/// The images the chooser drawing names. // ref: the Sexy::IMAGE_* globals
pub const IMAGE_SEEDCHOOSER_BACKGROUND: &str = "IMAGE_SEEDCHOOSER_BACKGROUND";
pub const IMAGE_SEEDCHOOSER_IMITATERADDON: &str = "IMAGE_SEEDCHOOSER_IMITATERADDON";
pub const IMAGE_SEEDPACKETSILHOUETTE: &str = "IMAGE_SEEDPACKETSILHOUETTE";

/// ref: FONT_DWARVENTODCRAFT18YELLOW (SeedChooserScreen.cpp:350) -- the header
/// font, re-exported so the shell decodes the same id the button art uses.
pub use crate::seed_chooser::FONT_DWARVENTODCRAFT18YELLOW;

/// ref: "[CHOOSE_YOUR_PLANTS]" at (229, 110), centred (350)
pub const CHOOSE_HEADER: &str = "[CHOOSE_YOUR_PLANTS]";

/// Draw one chooser frame.
///
/// draws comes from SeedChooserScreen::collect_draws; has_imitater mirrors
/// mApp->HasSeedType(SEED_IMITATER) for the grid add-on. strings translates the
/// [KEY] labels the way PvzpStringTranslate does inside the C++ draw calls, and
/// metrics sizes the seed tooltip.
/// // ref: SeedChooserScreen::Draw (335-431)
#[allow(clippy::too_many_arguments)]
pub fn draw_seed_chooser(
    canvas: &mut dyn Canvas,
    chooser: &SeedChooserScreen,
    draws: &[SeedDraw],
    has_imitater: bool,
    strings: &dyn Fn(&str) -> String,
    metrics: &dyn FontMetrics,
) {
    // ref: 344 -- the backdrop covers the chooser band
    canvas.draw_image(IMAGE_SEEDCHOOSER_BACKGROUND, 0, 87);
    if has_imitater {
        // ref: 345-348 -- the imitater grid add-on
        canvas.draw_image(IMAGE_SEEDCHOOSER_IMITATERADDON, 459, 503);
    }
    // ref: 350 -- the header, DS_ALIGN_CENTER at x 229
    canvas.set_font(Some(FONT_DWARVENTODCRAFT18YELLOW));
    let header = strings(CHOOSE_HEADER);
    let header_width = canvas.text_width(&header);
    canvas.draw_text(&header, 229 - header_width / 2, 110, 0xFF_FF_FF_FF);
    canvas.set_font(None);

    // ref: 352-374 -- the grid and bank silhouettes, then the packets
    for draw in draws {
        match *draw {
            SeedDraw::Silhouette { x, y } => {
                canvas.draw_image(IMAGE_SEEDPACKETSILHOUETTE, x, y);
            }
            SeedDraw::Packet {
                x,
                y,
                seed_type,
                imitater_type,
                grayness,
            } => {
                draw_seed_packet(
                    canvas,
                    x as f32,
                    y as f32,
                    seed_type,
                    imitater_type,
                    0.0,
                    grayness,
                    true,
                    1.0,
                );
            }
        }
    }

    // ref: 410 -- the Imitater packet button, over the packets it opens.
    // (the flying packets are the trailing SeedDraw::Packet entries of
    // collect_draws, exactly like 411-419)
    draw_chooser_button(canvas, &chooser.imitater_button, strings);

    // ref: 421-425 -- the plates at the foot of the panel
    draw_chooser_button(canvas, &chooser.start_button, strings);
    draw_chooser_button(canvas, &chooser.random_button, strings);
    draw_chooser_button(canvas, &chooser.view_lawn_button, strings);
    draw_chooser_button(canvas, &chooser.almanac_button, strings);
    draw_chooser_button(canvas, &chooser.store_button, strings);
    // ref: 426-429 -- the menu plate draws with the chooser widget translation
    // removed, so it keeps its board-space corner while the panel slides; the
    // port draws in absolute space already
    draw_chooser_button(canvas, &chooser.menu_button, strings);

    // ref: 430 -- the seed tooltip, last of all
    if chooser.tool_tip.visible {
        chooser.tool_tip.draw(canvas, metrics);
    }
}

/// One GameButton. // ref: GameButton::Draw (138-219)
///
/// The stone plate (mDrawStoneButton) goes through the tiled IMAGE_BUTTON_*
/// slices; every other button paints its image, then its label, then the
/// additive hover glow.
pub fn draw_chooser_button(
    canvas: &mut dyn Canvas,
    button: &ChooserButton,
    strings: &dyn Fn(&str) -> String,
) {
    if button.no_draw {
        return;
    }
    // ref: 62-63 -- the labels carry a [KEY] marker; anything else (the debug
    // plate's "(Debug Play)") is literal text
    let label = if button.label.starts_with('[') {
        strings(button.label)
    } else {
        button.label.to_string()
    };

    if button.draw_stone_button {
        // ref: 145-148 -- DrawStoneButton owns the whole paint, label included
        draw_stone_plate(
            canvas,
            Rect::new(button.x, button.y, button.width, button.height),
            &label,
            button.is_button_down(),
            button.is_over,
            DialogArt::SHIPPED,
        );
        return;
    }

    let is_down = button.is_button_down();
    // ref: 200-205 -- a held button draws its art one pixel down-right
    let (shift_x, shift_y) = if is_down { (1, 1) } else { (0, 0) };
    if let Some(image) = button.paint() {
        canvas.draw_image(image, button.x + shift_x, button.y + shift_y);
    }

    if !label.is_empty() && !button.font.is_empty() {
        // ref: 156-166 -- the label is centred on the rect (mLabelJustify is
        // the default BUTTON_LABEL_CENTER) and its baseline rides the height
        canvas.set_font(Some(button.font));
        let text_width = canvas.text_width(&label);
        let ascent = canvas.font_ascent();
        let mut x = button.x + button.text_offset.0 + (button.width - text_width) / 2;
        let mut y = button.y + button.text_offset.1 + (button.height - ascent / 6 + ascent - 1) / 2;
        if is_down {
            // ref: 208 -- the pressed label shifts with the art
            x += 1;
            y += 1;
        }
        let color = if button.is_over || is_down {
            button.label_hilite_color
        } else {
            button.label_color
        };
        canvas.draw_text(&label, x, y, color);
        canvas.set_font(None);
    }

    // ref: 191-196 -- the additive glow rides on top while the pointer is over
    if (button.is_over || is_down) && button.over_overlay.is_some() {
        if let Some(overlay) = button.over_overlay {
            canvas.draw_image_additive(overlay, button.x, button.y);
        }
    }
}
