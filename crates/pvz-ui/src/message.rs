//! The board's on-screen advice line, drawn under the lawn.
//!
//! Clean-room rewrite of `MessageWidget::Draw` (MessageWidget.cpp:363-521).
//! The reanimated-glyph styles (HUGE_WAVE, slot-machine) are not wired yet;
//! the plain-text styles the board actually uses (the tutorial hints, the
//! planting warnings) draw a translucent strip with the wrapped, centred text.

use crate::widget::Canvas;
use pvz_core::enums::MessageStyle;

/// ref: 378 -- the plain hint font (the C++ only reaches it as the outline
/// twin's trigger; `GetFont` never returns it)
pub const FONT_CONTINUUMBOLD14: &str = "FONT_CONTINUUMBOLD14";
/// ref: 460 -- the outline twin (not drawn until the font is available)
pub const FONT_CONTINUUMBOLD14OUTLINE: &str = "FONT_CONTINUUMBOLD14OUTLINE";
/// ref: `MessageWidget::GetFont` (330-351) -- every plain-text style draws
/// with the big House of Terror face, not the small hint font.
pub const FONT_HOUSEOFTERROR28: &str = "FONT_HOUSEOFTERROR28";
/// ref: 353-354 -- the slot machine's own face
pub const FONT_HOUSEOFTERROR16: &str = "FONT_HOUSEOFTERROR16";

/// ref: BOARD_WIDTH (GameConstants.h) -- the message spans the whole lawn
pub const BOARD_WIDTH: i32 = 800;
/// ref: 370-371 -- the default anchor
const DEFAULT_POS_Y: i32 = 596;

/// One message's layout: where the strip sits and how the text aligns.
struct MessageLayout {
    pos_y: i32,
    rect_height: i32,
    color: u32,
    font: &'static str,
}

/// ref: the switch in MessageWidget::Draw (383-454)
fn layout(style: MessageStyle) -> MessageLayout {
    use MessageStyle::*;
    // ref: GetFont (330-355) -- every style in the draw switch uses the big
    // House of Terror face except the slot machine's
    let font = if style == MessageStyleSlotMachine {
        FONT_HOUSEOFTERROR16
    } else {
        FONT_HOUSEOFTERROR28
    };
    match style {
        MessageStyleTutorialLevel1 | MessageStyleTutorialLevel1Stay => MessageLayout {
            pos_y: 400,
            rect_height: 110,
            color: 0xFF_FD_F5_AD,
            font,
        },
        MessageStyleTutorialLevel2
        | MessageStyleTutorialLater
        | MessageStyleTutorialLaterStay
        | MessageStyleHintTallFast
        | MessageStyleHintTallUnlockmessage
        | MessageStyleHintTallLong
        | MessageStyleAchievement => MessageLayout {
            pos_y: 476,
            rect_height: 100,
            color: 0xFF_FD_F5_AD,
            font,
        },
        MessageStyleHintLong | MessageStyleHintFast | MessageStyleHintStay => MessageLayout {
            pos_y: 527,
            rect_height: 55,
            color: 0xFF_FD_F5_AD,
            font,
        },
        MessageStyleBigMiddle | MessageStyleBigMiddleFast => MessageLayout {
            pos_y: 300,
            rect_height: 110,
            color: 0xFF_FD_F5_AD,
            font,
        },
        MessageStyleHouseName => MessageLayout {
            pos_y: 550,
            rect_height: 0,
            color: 0xFF_FF_FF_FF,
            font,
        },
        MessageStyleHugeWave => MessageLayout {
            pos_y: 330,
            rect_height: 0,
            color: 0xFF_FF_00_00,
            font,
        },
        MessageStyleZenGardenLong => MessageLayout {
            pos_y: 514,
            rect_height: 55,
            color: 0xFF_FD_F5_AD,
            font,
        },
        MessageStyleSlotMachine => MessageLayout {
            pos_y: 93,
            rect_height: 0,
            color: 0xFF_FA_FA_00,
            font,
        },
        _ => MessageLayout {
            pos_y: DEFAULT_POS_Y,
            rect_height: 0,
            color: 0xFF_FA_FA_00,
            font,
        },
    }
}

/// ref: MessageWidget::Draw (363-521) -- draw a translated message.
///
/// `remaining` is the widget's countdown: the house-name style fades out over
/// its last ticks (`aColor.mAlpha = clamp(mDuration * 15, 0, 255)`).
pub fn draw_message(canvas: &mut dyn Canvas, text: &str, style: MessageStyle, remaining: i32) {
    if text.is_empty() || style == MessageStyle::MessageStyleOff {
        return;
    }
    let mut l = layout(style);
    // ref: 426-430 / 471-475 -- MESSAGE_STYLE_HOUSE_NAME sets aFadeOut, so the
    // line dims as its 250 ticks run out
    if style == MessageStyle::MessageStyleHouseName {
        let alpha = (remaining.saturating_mul(15)).clamp(0, 255) as u32;
        l.color = (l.color & 0x00FF_FFFF) | (alpha << 24);
    }
    canvas.set_font(Some(l.font));
    let width = canvas.text_width(text);

    if l.rect_height > 0 {
        // ref: 477-485 -- the translucent strip + the vertically-centred text
        canvas.fill_rect(
            pvz_core::rect::Rect::new(0, l.pos_y, BOARD_WIDTH, l.rect_height),
            0x80_00_00_00,
        );
        let rect = (0, l.pos_y, BOARD_WIDTH, l.rect_height);
        let offset = canvas.wrapped_text_offset();
        let line_height = canvas.font_line_height();
        let lines = crate::award::wrap_text(canvas, text, BOARD_WIDTH);
        let total = lines.len() as i32 * line_height;
        let mut y = rect.1 + (rect.3 - total) / 2 + offset;
        for line in &lines {
            let w = canvas.text_width(line);
            canvas.draw_text(line, rect.0 + (rect.2 - w) / 2, y, l.color);
            y += line_height;
        }
    } else {
        // ref: 487-495 -- centred without a strip
        canvas.draw_text(text, (BOARD_WIDTH - width) / 2, l.pos_y, l.color);
    }
    canvas.set_font(None);
}

#[cfg(test)]
mod tests {
    use super::*;

        #[derive(Default)]
        struct Recorder {
            rects: Vec<(i32, i32, i32, i32)>,
            texts: Vec<(String, i32, i32, u32)>,
        }

    impl Canvas for Recorder {
        fn fill_rect(&mut self, r: pvz_core::rect::Rect, _c: u32) {
            self.rects.push((r.x, r.y, r.width, r.height));
        }
            fn draw_text(&mut self, t: &str, x: i32, y: i32, _c: u32) {
                self.texts.push((t.to_string(), x, y, _c));
            }
        fn text_width(&self, t: &str) -> i32 {
            t.chars().count() as i32 * 6
        }
    }

    #[test]
    fn a_bottom_hint_draws_the_strip_at_527() {
        // ref: 408-416 -- HINT_FAST sits at y=527 with a 55 px strip
        let mut rec = Recorder::default();
        draw_message(
            &mut rec,
            "Can't plant there",
            MessageStyle::MessageStyleHintFast,
            500,
        );
        assert!(rec
            .rects
            .iter()
            .any(|(_x, y, w, h)| *y == 527 && *w == BOARD_WIDTH && *h == 55));
        assert!(!rec.texts.is_empty(), "the hint text draws");
    }

    #[test]
    fn an_off_message_draws_nothing() {
        let mut rec = Recorder::default();
        draw_message(&mut rec, "hidden", MessageStyle::MessageStyleOff, 0);
        assert!(rec.rects.is_empty() && rec.texts.is_empty());
    }

    #[test]
    fn a_big_middle_message_sits_at_300() {
        let mut rec = Recorder::default();
        draw_message(
            &mut rec,
            "A HUGE WAVE",
            MessageStyle::MessageStyleBigMiddle,
            750,
        );
        assert!(rec.rects.iter().any(|(_x, y, _w, _h)| *y == 300 && *y != 0));
    }

    #[test]
    fn the_huge_wave_banner_draws_red_text_at_330_without_a_strip() {
        // ref: MessageWidget::Draw (432-435) -- MESSAGE_STYLE_HUGE_WAVE:
        // aPosY = 330, red, no translucent strip; the reanimated-glyph style
        // still shows the red text
        let mut rec = Recorder::default();
        draw_message(&mut rec, "HUGE_WAVE", MessageStyle::MessageStyleHugeWave, 750);
        assert!(rec.rects.is_empty(), "the huge-wave banner has no strip");
        assert_eq!(rec.texts.len(), 1);
        let (text, x, y, color) = &rec.texts[0];
        assert_eq!(text, "HUGE_WAVE");
        assert_eq!(*y, 330);
        assert_eq!(*color, 0xFF_FF_00_00, "red");
        let expected_x = (BOARD_WIDTH - text.chars().count() as i32 * 6) / 2;
        assert_eq!(*x, expected_x, "centred on the board");
    }
}
