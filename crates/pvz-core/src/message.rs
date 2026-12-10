//! The board's on-screen advice line: a message the board shows at the bottom
//! (or middle) of the lawn, e.g. the tutorial hints, the planting warnings and
//! the challenge prompts.
//!
//! Clean-room translation of `MessageWidget` (MessageWidget.cpp): the pure
//! state half. The reanimated-glyph styles (HUGE_WAVE, slot-machine) and the
//! drawing live in the view layer; this module keeps the label, the style and
//! the countdown so a message is deterministic and easy to drive.

use crate::enums::MessageStyle;

/// ref: MessageWidget.cpp:104-177 -- the label and its style, plus the
/// remaining display time in frames.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Message {
    /// The untranslated label (a "[KEY]" marker or a literal string). The view
    /// layer translates it before drawing.
    pub label: &'static str,
    /// The style that picks the position, the font and the display time.
    pub style: MessageStyle,
    /// Frames left on screen. `MessageStyle::STAY` styles never count down.
    pub duration: i32,
    /// A queued label that replaces the current one when it ends. The C++
    /// stores this for the reanim path; the port keeps it for parity.
    pub next_label: &'static str,
    pub next_style: MessageStyle,
}

impl Message {
    pub const fn none() -> Self {
        Self {
            label: "",
            style: MessageStyle::MessageStyleOff,
            duration: 0,
            next_label: "",
            next_style: MessageStyle::MessageStyleOff,
        }
    }

    /// ref: MessageWidget::SetLabel (104-177) -- set a new message.
    ///
    /// The reanim path queues the replacement; the plain path (the styles the
    /// board actually uses) swaps it in at once and picks the duration.
    pub fn set(&mut self, label: &'static str, style: MessageStyle) {
        if matches!(
            style,
            MessageStyle::MessageStyleHintLong
                | MessageStyle::MessageStyleBigMiddle
                | MessageStyle::MessageStyleZenGardenLong
                | MessageStyle::MessageStyleHintTallLong
        ) {
            self.duration = 1500;
        } else if matches!(style, MessageStyle::MessageStyleHintTallUnlockmessage) {
            self.duration = 500;
        } else if matches!(
            style,
            MessageStyle::MessageStyleHintFast
                | MessageStyle::MessageStyleHintTallFast
                | MessageStyle::MessageStyleBigMiddleFast
                | MessageStyle::MessageStyleTutorialLevel1
                | MessageStyle::MessageStyleTutorialLevel2
                | MessageStyle::MessageStyleTutorialLater
        ) {
            self.duration = 500;
        } else if matches!(
            style,
            MessageStyle::MessageStyleHintStay
                | MessageStyle::MessageStyleTutorialLevel1Stay
                | MessageStyle::MessageStyleTutorialLaterStay
        ) {
            self.duration = 10000;
        } else if style == MessageStyle::MessageStyleHouseName {
            self.duration = 250;
        } else if style == MessageStyle::MessageStyleHugeWave {
            self.duration = 750;
        } else if style == MessageStyle::MessageStyleSlotMachine {
            self.duration = 750;
        } else if style == MessageStyle::MessageStyleAchievement {
            self.duration = 250;
        } else {
            self.duration = 0;
        }
        self.label = label;
        self.style = style;
        self.next_label = "";
        self.next_style = MessageStyle::MessageStyleOff;
    }

    /// ref: MessageWidget::ClearLabel / ClearAdvice -- hide the message.
    pub fn clear(&mut self) {
        self.style = MessageStyle::MessageStyleOff;
        self.duration = 0;
    }

    /// Whether a message is currently on screen.
    pub fn is_being_displayed(&self) -> bool {
        self.style != MessageStyle::MessageStyleOff && self.duration > 0
    }

    /// ref: MessageWidget::Update (238-256) -- count the message down. The
    /// STAY styles (duration >= 10000) never expire on their own.
    pub fn update(&mut self) {
        if self.duration < 10000 && self.duration > 0 {
            self.duration -= 1;
            if self.duration == 0 {
                if self.next_style != MessageStyle::MessageStyleOff {
                    let label = self.next_label;
                    let style = self.next_style;
                    self.set(label, style);
                } else {
                    self.style = MessageStyle::MessageStyleOff;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fast_hint_counts_down_and_hides() {
        let mut m = Message::none();
        m.set("[ADVICE_TEST]", MessageStyle::MessageStyleHintFast);
        assert_eq!(m.duration, 500);
        assert!(m.is_being_displayed());
        for _ in 0..500 {
            m.update();
        }
        assert!(!m.is_being_displayed());
    }

    #[test]
    fn a_stay_hint_never_expires() {
        let mut m = Message::none();
        m.set(
            "[ADVICE_TEST]",
            MessageStyle::MessageStyleTutorialLevel1Stay,
        );
        assert_eq!(m.duration, 10000);
        for _ in 0..20000 {
            m.update();
        }
        assert!(m.is_being_displayed(), "STAY messages do not time out");
    }

    #[test]
    fn clear_hides_the_message() {
        let mut m = Message::none();
        m.set("[ADVICE_TEST]", MessageStyle::MessageStyleHintFast);
        m.clear();
        assert!(!m.is_being_displayed());
    }
}
