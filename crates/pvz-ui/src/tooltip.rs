//! The tool tip that hovers over seed packets in the chooser.
//!
//! Clean-room translation of `src/Lawn/ToolTipWidget.{h,cpp}` (state, sizing
//! and the auto line-breaker) minus the graphics calls: this layer emits
//! draw ops through the headless [`Canvas`](crate::widget::Canvas), so the
//! layout math stays testable without a renderer. The C++ widget consults
//! `FONT_TINYBOLD` / `FONT_PICO129` globals; here the metrics arrive as a
//! [`FontMetrics`](FontMetrics) parameter, which the renderer backs with
//! fontdue later.
//!
//! Localization note: the C++ `SetLabel`/`SetTitle`/`SetWarningText`
//! run `PvzpStringTranslate` internally. This port receives already
//! localized text — the string table lives above this layer.

use pvz_core::constants::BOARD_HEIGHT;
use pvz_core::rect::Rect;

use crate::widget::{rect_contains, Canvas};

/// What the tooltip needs to know about the two fonts it uses.
///
/// `title` mirrors `FONT_TINYBOLD`, `body` mirrors `FONT_PICO129`.
pub trait FontMetrics {
    /// `CharWidth` for the body font (per-character advance).
    fn body_char_width(&self, c: char) -> i32;
    /// `StringWidth` for the title font.
    fn title_string_width(&self, s: &str) -> i32;
    /// `StringWidth` for the body font.
    fn body_string_width(&self, s: &str) -> i32;
    /// `GetAscent` — both C++ fonts agree closely enough for layout; the
    /// renderer passes each font's real ascent via the two accessors below.
    fn title_ascent(&self) -> i32;
    fn body_ascent(&self) -> i32;
    /// The bitmap-font id the title draws with. The C++ sets FONT_TINYBOLD
    /// (ToolTipWidget.cpp:215) before the title line.
    fn title_font(&self) -> &'static str {
        FONT_TITLE
    }
    /// The bitmap-font id the body, the warning and the wrapped lines draw
    /// with. // ref: ToolTipWidget.cpp:222, 242 -- FONT_PICO129
    fn body_font(&self) -> &'static str {
        FONT_BODY
    }
}

/// ref: FONT_TINYBOLD (ToolTipWidget.cpp:130, 215)
pub const FONT_TITLE: &str = "FONT_TINYBOLD";
/// ref: FONT_PICO129 (ToolTipWidget.cpp:80, 222, 242)
pub const FONT_BODY: &str = "FONT_PICO129";

/// Opening punctuation that must not end a line.
/// // ref: Sexy::IsOpeningPunctuation (Common.h:308-321)
fn is_opening_punctuation(c: char) -> bool {
    matches!(
        c,
        '\u{3008}'
            | '\u{300A}'
            | '\u{300C}'
            | '\u{300E}'
            | '\u{3010}'
            | '\u{3014}'
            | '\u{3016}'
            | '\u{3018}'
            | '\u{301A}'
            | '\u{FF08}'
            | '\u{FF3B}'
            | '\u{FF5B}'
            | '\u{2018}'
            | '\u{201A}'
            | '\u{201B}'
            | '\u{201C}'
    )
}

/// Closing punctuation that must not start a line.
/// // ref: Sexy::IsClosingPunctuation (Common.h:324-341)
fn is_closing_punctuation(c: char) -> bool {
    matches!(
        c,
        '\u{3009}'
            | '\u{300B}'
            | '\u{300D}'
            | '\u{300F}'
            | '\u{3011}'
            | '\u{3015}'
            | '\u{3017}'
            | '\u{3019}'
            | '\u{301B}'
            | '\u{FF09}'
            | '\u{FF3D}'
            | '\u{FF5D}'
            | '\u{2019}'
            | '\u{201D}'
            | '\u{3001}'
            | '\u{3002}'
            | '\u{FF0C}'
            | '\u{FF0E}'
            | '\u{FF01}'
            | '\u{FF1F}'
            | '\u{FF1A}'
            | '\u{FF1B}'
    )
}

/// Characters that allow an auto line-break (CJK ranges and friends).
/// // ref: Sexy::IsAutoBreakChar (Common.h:344-360)
fn is_auto_break_char(c: char) -> bool {
    let v = c as u32;
    if v < 0x80 {
        return false;
    }
    (0x2018..=0x201D).contains(&v)
        || (0x2600..=0x27BF).contains(&v)
        || (0x3000..=0x303F).contains(&v)
        || (0x3040..=0x309F).contains(&v)
        || (0x30A0..=0x30FF).contains(&v)
        || (0x3400..=0x4DBF).contains(&v)
        || (0x4E00..=0x9FFF).contains(&v)
        || (0xAC00..=0xD7AF).contains(&v)
        || (0xF900..=0xFAFF).contains(&v)
        || (0xFE30..=0xFE4F).contains(&v)
        || (0xFF01..=0xFF60).contains(&v)
        || (0x1F300..=0x1FAFF).contains(&v)
        || (0x20000..=0x2FA1F).contains(&v)
}

/// The tooltip state. // ref: class ToolTipWidget (ToolTipWidget.h)
#[derive(Debug, Clone)]
pub struct ToolTipWidget {
    pub title: String,
    pub label: String,
    pub warning_text: String,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    /// C++ starts visible; drawers additionally check the text.
    pub visible: bool,
    pub center: bool,
    pub min_left: i32,
    pub max_bottom: i32,
    /// ref: mGetsLinesWidth — the wrap width chosen by `calculate_size`
    pub gets_lines_width: i32,
    pub warning_flash_counter: i32,
    /// ref: mMaxLinesWidth — caller override (0 = auto)
    pub max_lines_width: i32,
}

impl Default for ToolTipWidget {
    fn default() -> Self {
        Self::new()
    }
}

impl ToolTipWidget {
    /// ref: ToolTipWidget::ToolTipWidget (ToolTipWidget.cpp:31-44)
    pub fn new() -> Self {
        Self {
            title: String::new(),
            label: String::new(),
            warning_text: String::new(),
            x: 0,
            y: 0,
            width: 0,
            height: 0,
            visible: true,
            center: false,
            min_left: 0,
            max_bottom: BOARD_HEIGHT,
            gets_lines_width: 0,
            warning_flash_counter: 0,
            max_lines_width: 0,
        }
    }

    /// ref: ToolTipWidget::FlashWarning (ToolTipWidget.h)
    pub fn flash_warning(&mut self) {
        self.warning_flash_counter = 70;
    }

    /// ref: ToolTipWidget::Update (ToolTipWidget.h)
    pub fn update(&mut self) {
        if self.warning_flash_counter > 0 {
            self.warning_flash_counter -= 1;
        }
    }

    pub fn set_position(&mut self, x: i32, y: i32) {
        self.x = x;
        self.y = y;
    }

    /// ref: ToolTipWidget::SetLabel (ToolTipWidget.cpp:160-164)
    pub fn set_label(&mut self, label: &str, m: &dyn FontMetrics) {
        self.label = label.to_string();
        self.calculate_size(m);
    }

    /// ref: ToolTipWidget::SetTitle (ToolTipWidget.cpp:166-170)
    pub fn set_title(&mut self, title: &str, m: &dyn FontMetrics) {
        self.title = title.to_string();
        self.calculate_size(m);
    }

    /// ref: ToolTipWidget::SetWarningText (ToolTipWidget.cpp:172-176)
    pub fn set_warning_text(&mut self, warning: &str, m: &dyn FontMetrics) {
        self.warning_text = warning.to_string();
        self.calculate_size(m);
    }

    /// Wrap [`label`](Self::label) into lines.
    ///
    /// Faithful port of the C++ walker: hard breaks on `\n`, preferred
    /// breaks on spaces, and mid-word breaks after CJK characters once the
    /// running line exceeds the wrap width.
    /// // ref: ToolTipWidget::GetLines (ToolTipWidget.cpp:46-124)
    #[allow(unused_assignments)] // the C++ keeps assigning break_* past the
                                 // last read; the translation preserves that shape on purpose
    pub fn get_lines(&self, m: &dyn FontMetrics) -> Vec<String> {
        let mut lines = Vec::new();
        let mut line_width = 0;
        let mut line_start = 0usize; // byte offset into label
        let mut break_draw_len: Option<usize> = None; // bytes of the preferred segment
        let mut break_resume_pos = 0usize;
        let mut prev_char = '\0';

        let label = &self.label;
        let mut cursor = 0usize;
        loop {
            if cursor >= label.len() {
                break;
            }
            let char_start = cursor;
            let ch = match label[char_start..].chars().next() {
                Some(c) => c,
                None => break,
            };
            cursor += ch.len_utf8();
            let char_end = cursor;
            if ch == '\r' {
                continue;
            }
            if ch == '\n' {
                lines.push(label[line_start..char_start].to_string());
                line_width = 0;
                line_start = char_end;
                break_draw_len = None;
                prev_char = '\0';
                continue;
            }
            line_width += m.body_char_width(ch);

            if ch == ' ' {
                break_draw_len = Some(char_start - line_start);
                break_resume_pos = char_end;
                if line_width >= self.gets_lines_width {
                    lines.push(label[line_start..line_start + break_draw_len.unwrap()].to_string());
                    // skip the spaces the break consumed
                    let mut resume = break_resume_pos;
                    while label.as_bytes().get(resume) == Some(&b' ') {
                        resume += 1;
                    }
                    cursor = resume;
                    line_start = resume;
                    line_width = 0;
                    break_draw_len = None;
                    prev_char = '\0';
                    continue;
                }
            } else if is_auto_break_char(ch)
                && !is_closing_punctuation(ch)
                && char_start > line_start
                && !is_opening_punctuation(prev_char)
            {
                break_draw_len = Some(char_start - line_start);
                break_resume_pos = char_start;
                if line_width >= self.gets_lines_width {
                    lines.push(label[line_start..line_start + break_draw_len.unwrap()].to_string());
                    cursor = break_resume_pos;
                    line_start = break_resume_pos;
                    line_width = 0;
                    break_draw_len = None;
                    prev_char = '\0';
                    continue;
                }
            }
            prev_char = ch;
        }
        if line_start < label.len() {
            lines.push(label[line_start..].to_string());
        }
        lines
    }

    /// ref: ToolTipWidget::CalculateSize (ToolTipWidget.cpp:126-158)
    pub fn calculate_size(&mut self, m: &dyn FontMetrics) {
        let title_width = m.title_string_width(&self.title);
        let warning_width = m.body_string_width(&self.warning_text);
        let mut max_width = title_width.max(warning_width);

        self.gets_lines_width = (max_width - 30).max(100);
        if self.max_lines_width > 0 {
            self.gets_lines_width = self.gets_lines_width.min(self.max_lines_width);
        }
        let lines = self.get_lines(m);

        for line in &lines {
            let line_width = m.body_string_width(line);
            max_width = max_width.max(line_width);
        }

        let mut height = 6;
        if !self.title.is_empty() {
            height = m.title_ascent() + 8;
        }
        if !self.warning_text.is_empty() {
            height += m.title_ascent() + 2;
        }
        height += lines.len() as i32 * m.body_ascent();

        self.width = max_width + 10;
        self.height = height + lines.len() as i32 * 2 - 2;
    }

    /// Paint onto a headless canvas. The C++ clamps against the current
    /// graphics translation; the layout layer assumes `trans == (0, 0)`
    /// (the chooser draws the tooltip in absolute board coordinates).
    /// // ref: ToolTipWidget::Draw (ToolTipWidget.cpp:178-249)
    pub fn draw(&self, canvas: &mut dyn Canvas, m: &dyn FontMetrics) {
        if !self.visible {
            return;
        }
        let mut pos_x = self.x;
        if self.center {
            pos_x -= self.width / 2;
        }
        if self.min_left > pos_x {
            pos_x = self.min_left;
        } else if pos_x + self.width > pvz_core::constants::BOARD_WIDTH {
            pos_x = pvz_core::constants::BOARD_WIDTH - self.width;
        }
        let mut pos_y = self.y;
        if pos_y < 0 {
            pos_y = 0;
        } else if self.max_bottom < self.y + self.height {
            pos_y = self.max_bottom - self.height;
        }

        // box: pale yellow fill, black border
        canvas.fill_rect(
            Rect::new(pos_x, pos_y, self.width, self.height),
            0xFF_FF_FF_C8, // Color(255, 255, 200)
        );
        // Canvas has no stroke op; the 1px border is four fills (the C++
        // DrawRect is also just a hollow rect)
        let border = 0xFF_00_00_00;
        canvas.fill_rect(Rect::new(pos_x, pos_y, self.width, 1), border);
        canvas.fill_rect(
            Rect::new(pos_x, pos_y + self.height - 1, self.width, 1),
            border,
        );
        canvas.fill_rect(Rect::new(pos_x, pos_y, 1, self.height), border);
        canvas.fill_rect(
            Rect::new(pos_x + self.width - 1, pos_y, 1, self.height),
            border,
        );
        let mut text_y = pos_y + 1;

        // ref: 215-218 -- the title is FONT_TINYBOLD, the rest FONT_PICO129;
        // the C++ sets the font before each block, never restores it
        canvas.set_font(Some(m.title_font()));
        if !self.title.is_empty() {
            let tw = m.title_string_width(&self.title);
            canvas.draw_text(
                &self.title,
                pos_x + (self.width - tw) / 2,
                text_y + m.title_ascent(),
                0xFF_00_00_00,
            );
            text_y += m.title_ascent() + 2;
        }

        canvas.set_font(Some(m.body_font()));
        if !self.warning_text.is_empty() {
            let ww = m.body_string_width(&self.warning_text);
            // flash: black while the counter's 20-frame cycle is in its first half
            let color = if self.warning_flash_counter > 0 && self.warning_flash_counter % 20 < 10 {
                0xFF_00_00_00
            } else {
                0xFF_FF_00_00
            };
            canvas.draw_text(
                &self.warning_text,
                pos_x + (self.width - ww) / 2,
                text_y + m.body_ascent(),
                color,
            );
            text_y += m.body_ascent() + 2;
        }

        for line in self.get_lines(m) {
            let lw = m.body_string_width(&line);
            canvas.draw_text(
                &line,
                pos_x + (self.width - lw) / 2,
                text_y + m.body_ascent(),
                0xFF_00_00_00,
            );
            text_y += m.body_ascent() + 2;
        }
        canvas.set_font(None);
    }
}

/// Whether a point is inside the tooltip's current rect (test helper).
pub fn tooltip_contains(tt: &ToolTipWidget, x: i32, y: i32) -> bool {
    rect_contains(Rect::new(tt.x, tt.y, tt.width, tt.height), x, y)
}
