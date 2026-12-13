//! The Imitater's "choose a seed to copy" box.
//!
//! Clean-room translation of src/Lawn/Widget/ImitaterDialog.{h,cpp} (186 lines).
//! The C++ subclasses `LawnDialog` and paints a grid of the plants the player
//! owns, each card drawn as an Imitater packet carrying that plant's portrait
//! (`DrawSeedPacket(g, x, y, SEED_IMITATER, aSeedType, ...)`). Picking one
//! installs it on the chooser's Imitater slot and kills the dialog.
//!
//! The port keeps the same split as the other screens: this module owns the
//! layout, the hit test, the tooltip and the drawn cards; the shell owns the
//! window, the fonts and the chooser it feeds.

use crate::dialog::{DialogFonts, LawnDialog, RoughFonts};
use crate::tooltip::{FontMetrics, ToolTipWidget};
use crate::widget::Canvas;
use pvz_core::constants::{SEED_PACKET_HEIGHT, SEED_PACKET_WIDTH};
use pvz_core::enums::{Dialogs, SeedType};
use pvz_core::rect::Rect;

/// ref: IMITATER_DIALOG_WIDTH/HEIGHT (ImitaterDialog.cpp:32-33)
pub const IMITATER_DIALOG_WIDTH: i32 = 500;
pub const IMITATER_DIALOG_HEIGHT: i32 = 600;

/// ref: 36 -- the header the ctor passes
pub const IMITATER_HEADER: &str = "[CHOOSE_SEED_TO_COPY]";
/// ref: 36 -- the footer, never drawn (both buttons are switched off)
pub const IMITATER_FOOTER: &str = "[DIALOG_BUTTON_OK]";

/// ref: 52 -- the grid only lists the seeds before Gatling Pea
pub fn copyable_seed_types() -> impl Iterator<Item = SeedType> {
    (0..SeedType::SeedGatlingpea as i32)
        .map(|index| SeedType::try_from(index).unwrap_or(SeedType::SeedNone))
}

/// The facts the box asks the shell for: which seeds exist, which are banned on
/// this level and which the level does not recommend.
pub struct ImitaterFacts<'a> {
    pub has_seed: Box<dyn Fn(SeedType) -> bool + 'a>,
    pub not_allowed: Box<dyn Fn(SeedType) -> bool + 'a>,
    pub not_recommended: Box<dyn Fn(SeedType) -> u32 + 'a>,
}

/// What a click on the box answered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImitaterAnswer {
    /// still open
    Pending,
    /// the mimic was picked; the caller installs it on the chooser
    Picked(SeedType),
    /// ESC closed the box without picking
    Closed,
}

/// The box's state. // ref: class ImitaterDialog (ImitaterDialog.h:33-74)
pub struct ImitaterDialog {
    pub dialog: LawnDialog,
    pub tool_tip: ToolTipWidget,
    /// ref: mToolTipSeed
    pub tool_tip_seed: i32,
    pub last_mouse_x: i32,
    pub last_mouse_y: i32,
    /// the extra size passed to CalcSize, applied once
    sized: bool,
}

impl Default for ImitaterDialog {
    fn default() -> Self {
        Self::new()
    }
}

impl ImitaterDialog {
    /// ref: 35-46 -- a modal box with both stone buttons switched off
    pub fn new() -> Self {
        let mut dialog = LawnDialog::new(
            Dialogs::DialogImitater as i32,
            IMITATER_HEADER,
            "",
            IMITATER_FOOTER,
            crate::dialog::ButtonMode::YesNo,
        );
        dialog.extra = (0, 0);
        dialog.center = (400, 300);
        // lay out once with rough metrics so the box has a size to grow from
        dialog.layout(&RoughFonts, (0, 0), dialog.center);
        let mut this = Self {
            dialog,
            tool_tip: ToolTipWidget::new(),
            tool_tip_seed: SeedType::SeedNone as i32,
            last_mouse_x: 0,
            last_mouse_y: 0,
            sized: false,
        };
        this.settle(&RoughFonts, &|key: &str| key.to_string());
        this
    }

    /// Resize to the hard-coded 500x600 with the caller's real font metrics.
    /// // ref: 38 -- `CalcSize(IMITATER_DIALOG_WIDTH - mWidth, IMITATER_DIALOG_HEIGHT - mHeight)`
    pub fn settle(&mut self, fonts: &dyn DialogFonts, translate: &dyn Fn(&str) -> String) {
        self.dialog.localized_relayout(fonts, translate);
        if !self.sized {
            let (width, height) = (self.dialog.bounds.width, self.dialog.bounds.height);
            self.dialog.extra = (
                IMITATER_DIALOG_WIDTH - width,
                IMITATER_DIALOG_HEIGHT - height,
            );
            self.dialog.relayout(fonts);
            self.sized = true;
        }
        // ref: 42-45 -- mLawnYesButton/mLawnNoButton are switched off
        self.dialog.yes_button = None;
        self.dialog.no_button = None;
    }

    /// The card's top-left corner. // ref: GetSeedPosition (87-91)
    pub fn seed_position(&self, seed: SeedType) -> (i32, i32) {
        let index = seed as i32;
        let column = index.rem_euclid(8);
        let row = index.div_euclid(8);
        (
            self.dialog.bounds.x + column * (SEED_PACKET_WIDTH + 1) + self.dialog.bounds.width / 2
                - 210,
            self.dialog.bounds.y + row * (SEED_PACKET_HEIGHT + 1) + 112,
        )
    }

    /// Which card is under the point. // ref: SeedHitTest (50-65)
    pub fn hit_test(&self, facts: &ImitaterFacts<'_>, x: i32, y: i32) -> Option<SeedType> {
        copyable_seed_types().find(|seed| {
            (facts.has_seed)(*seed) && {
                let (seed_x, seed_y) = self.seed_position(*seed);
                Rect::new(seed_x, seed_y, SEED_PACKET_WIDTH, SEED_PACKET_HEIGHT).contains(x, y)
            }
        })
    }

    /// A press inside the box. // ref: MouseDown (164-186)
    pub fn mouse_down(&mut self, facts: &ImitaterFacts<'_>, x: i32, y: i32) -> ImitaterAnswer {
        self.last_mouse_x = x;
        self.last_mouse_y = y;
        match self.hit_test(facts, x, y) {
            Some(seed) if !(facts.not_allowed)(seed) => ImitaterAnswer::Picked(seed),
            _ => ImitaterAnswer::Pending,
        }
    }

    /// ref: LawnDialog's ESC path (Dialog::KeyDown) -- the box closes with no pick
    pub fn key_down(&self, key: u32) -> ImitaterAnswer {
        const KEYCODE_ESCAPE: u32 = 0x1B;
        if key == KEYCODE_ESCAPE {
            ImitaterAnswer::Closed
        } else {
            ImitaterAnswer::Pending
        }
    }

    /// Whether the pointer wants the hand cursor. // ref: UpdateCursor (67-78)
    pub fn wants_hand_cursor(&self, facts: &ImitaterFacts<'_>, x: i32, y: i32) -> bool {
        self.hit_test(facts, x, y)
            .map(|seed| !(facts.not_allowed)(seed))
            .unwrap_or(false)
    }

    /// ref: ShowToolTip (110-156)
    #[allow(clippy::too_many_arguments)]
    pub fn show_tool_tip(
        &mut self,
        facts: &ImitaterFacts<'_>,
        x: i32,
        y: i32,
        fonts: &dyn FontMetrics,
        name_of: &dyn Fn(SeedType, SeedType) -> String,
        tooltip_of: &dyn Fn(SeedType) -> String,
        strings: &dyn Fn(&str) -> String,
    ) {
        self.last_mouse_x = x;
        self.last_mouse_y = y;
        let Some(seed) = self.hit_test(facts, x, y) else {
            self.remove_tool_tip();
            return;
        };
        if seed as i32 == self.tool_tip_seed {
            return;
        }
        self.remove_tool_tip();
        let warning = if (facts.not_allowed)(seed) {
            "[NOT_ALLOWED_ON_THIS_LEVEL]"
        } else {
            let flags = (facts.not_recommended)(seed);
            if flags != 0 {
                // ref: 133-140 -- the nocturnal flag wins over the generic one
                if flags & (1 << crate::seed_chooser::NOT_RECOMMENDED_NOCTURNAL) != 0 {
                    "[NOCTURNAL_WARNING]"
                } else {
                    "[NOT_RECOMMENDED_FOR_LEVEL]"
                }
            } else {
                ""
            }
        };
        self.tool_tip.set_warning_text(&strings(warning), fonts);
        // ref: 146-147 -- the title carries both names: "Imitater <Plant>"
        self.tool_tip
            .set_title(&name_of(SeedType::SeedImitater, seed), fonts);
        self.tool_tip.set_label(&tooltip_of(seed), fonts);

        let (seed_x, seed_y) = self.seed_position(seed);
        self.tool_tip.x = (SEED_PACKET_WIDTH - self.tool_tip.width) / 2 + seed_x;
        self.tool_tip.y = SEED_PACKET_HEIGHT + seed_y;
        self.tool_tip.visible = true;
        self.tool_tip_seed = seed as i32;
    }

    /// ref: RemoveToolTip (158-162)
    pub fn remove_tool_tip(&mut self) {
        self.tool_tip.visible = false;
        self.tool_tip_seed = SeedType::SeedNone as i32;
    }

    /// ref: Draw (93-108) -- the frame, one Imitater card per owned seed, then
    /// the tooltip
    pub fn draw(
        &self,
        canvas: &mut dyn Canvas,
        facts: &ImitaterFacts<'_>,
        metrics: &dyn FontMetrics,
    ) {
        self.dialog.draw(canvas);
        for seed in copyable_seed_types() {
            if !(facts.has_seed)(seed) {
                continue;
            }
            let (x, y) = self.seed_position(seed);
            let grayed = (facts.not_allowed)(seed) || (facts.not_recommended)(seed) != 0;
            // ref: 104 -- DrawSeedPacket(SEED_IMITATER, aSeedType, ...)
            crate::draw_packet::draw_seed_packet(
                canvas,
                x as f32,
                y as f32,
                SeedType::SeedImitater,
                seed,
                0.0,
                if grayed { 115 } else { 255 },
                true,
                1.0,
            );
        }
        if self.tool_tip.visible {
            self.tool_tip.draw(canvas, metrics);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::widget::Canvas;

    /// Records the draw calls.
    #[derive(Default)]
    struct Recorder {
        images: Vec<(String, i32, i32)>,
        cards: Vec<(String, i32, i32)>,
    }

    impl Canvas for Recorder {
        fn fill_rect(&mut self, _rect: Rect, _color: u32) {}
        fn draw_text(&mut self, _text: &str, _x: i32, _y: i32, _color: u32) {}
        fn text_width(&self, text: &str) -> i32 {
            text.chars().count() as i32 * 6
        }
        fn draw_image(&mut self, image: &str, x: i32, y: i32) {
            self.images.push((image.to_string(), x, y));
        }
        fn draw_image_cel_scaled(
            &mut self,
            image: &str,
            x: f32,
            y: f32,
            _cel: i32,
            _sx: f32,
            _sy: f32,
            _tint: [f32; 3],
        ) {
            self.cards.push((image.to_string(), x as i32, y as i32));
        }
    }

    /// The tooltip metrics; the box only needs them when a tooltip is up.
    struct TipMetrics;

    impl FontMetrics for TipMetrics {
        fn body_char_width(&self, _c: char) -> i32 {
            6
        }
        fn title_string_width(&self, s: &str) -> i32 {
            s.chars().count() as i32 * 7
        }
        fn body_string_width(&self, s: &str) -> i32 {
            s.chars().count() as i32 * 6
        }
        fn title_ascent(&self) -> i32 {
            12
        }
        fn body_ascent(&self) -> i32 {
            10
        }
    }

    struct Facts {
        owned: Vec<SeedType>,
        banned: Vec<SeedType>,
    }

    macro_rules! facts_of {
        ($facts:expr) => {{
            let facts = &$facts;
            ImitaterFacts {
                has_seed: Box::new(|seed: SeedType| facts.owned.contains(&seed)),
                not_allowed: Box::new(|seed: SeedType| facts.banned.contains(&seed)),
                not_recommended: Box::new(|_seed: SeedType| 0u32),
            }
        }};
    }

    #[test]
    fn the_box_is_the_hard_coded_size() {
        // ref: 32-38 -- 500x600 after CalcSize (tile rounding may miss by one)
        let dialog = ImitaterDialog::new();
        assert_eq!(dialog.dialog.header, IMITATER_HEADER);
        assert!(
            dialog.dialog.yes_button.is_none() && dialog.dialog.no_button.is_none(),
            "both stone buttons are off"
        );
        assert!(
            (dialog.dialog.bounds.width - IMITATER_DIALOG_WIDTH).abs() < 100,
            "width {}",
            dialog.dialog.bounds.width
        );
        assert!(
            (dialog.dialog.bounds.height - IMITATER_DIALOG_HEIGHT).abs() < 60,
            "height {}",
            dialog.dialog.bounds.height
        );
    }

    #[test]
    fn the_grid_runs_eight_columns_then_the_next_row() {
        // ref: GetSeedPosition (87-91) -- 51 x 71 cells
        let dialog = ImitaterDialog::new();
        let (x0, y0) = dialog.seed_position(SeedType::SeedPeashooter);
        let (x1, _) = dialog.seed_position(SeedType::SeedSunflower);
        // the ninth seed starts the second row
        let second_row = SeedType::try_from(8).expect("seed 8 exists");
        let (_, y8) = dialog.seed_position(second_row);
        assert_eq!(x1 - x0, SEED_PACKET_WIDTH + 1);
        assert!(y8 > y0);
        assert_eq!(
            x0,
            dialog.dialog.bounds.x + dialog.dialog.bounds.width / 2 - 210
        );
    }

    #[test]
    fn a_click_on_an_owned_card_picks_the_mimic() {
        // ref: MouseDown (164-186)
        let facts = Facts {
            owned: vec![SeedType::SeedPeashooter],
            banned: Vec::new(),
        };
        let mut dialog = ImitaterDialog::new();
        let (x, y) = dialog.seed_position(SeedType::SeedPeashooter);
        assert_eq!(
            dialog.mouse_down(&facts_of!(facts), x + 10, y + 10),
            ImitaterAnswer::Picked(SeedType::SeedPeashooter)
        );
        // an empty area and an unowned card do nothing
        assert_eq!(
            dialog.mouse_down(&facts_of!(facts), x + 10, y + 200),
            ImitaterAnswer::Pending
        );
        let (sx, sy) = dialog.seed_position(SeedType::SeedSunflower);
        assert_eq!(
            dialog.mouse_down(&facts_of!(facts), sx + 10, sy + 10),
            ImitaterAnswer::Pending
        );
    }

    #[test]
    fn a_banned_seed_refuses_the_pick_and_the_hand() {
        // ref: 70 + 170 -- SeedNotAllowedToPick blocks both
        let facts = Facts {
            owned: vec![SeedType::SeedPeashooter],
            banned: vec![SeedType::SeedPeashooter],
        };
        let mut dialog = ImitaterDialog::new();
        let (x, y) = dialog.seed_position(SeedType::SeedPeashooter);
        assert_eq!(
            dialog.mouse_down(&facts_of!(facts), x + 10, y + 10),
            ImitaterAnswer::Pending
        );
        assert!(!dialog.wants_hand_cursor(&facts_of!(facts), x + 10, y + 10));
    }

    #[test]
    fn escape_closes_the_box() {
        let dialog = ImitaterDialog::new();
        assert_eq!(dialog.key_down(0x1B), ImitaterAnswer::Closed);
        assert_eq!(dialog.key_down(0x20), ImitaterAnswer::Pending);
    }

    #[test]
    fn the_box_paints_a_card_per_owned_seed() {
        // ref: Draw (93-108) -- the frame, then one Imitater card per seed
        let facts = Facts {
            owned: vec![SeedType::SeedPeashooter, SeedType::SeedSunflower],
            banned: Vec::new(),
        };
        let dialog = ImitaterDialog::new();
        let mut rec = Recorder::default();
        dialog.draw(&mut rec, &facts_of!(facts), &TipMetrics);
        assert!(rec
            .images
            .iter()
            .any(|(id, _, _)| id == crate::dialog::IMAGE_DIALOG_TOPLEFT));
        let cards: Vec<_> = rec
            .cards
            .iter()
            .filter(|(id, _, _)| id == crate::draw_packet::IMAGE_SEEDS)
            .collect();
        assert_eq!(cards.len(), 2, "one card per owned seed");
        let (x, y) = dialog.seed_position(SeedType::SeedSunflower);
        assert!(cards.iter().any(|(_, cx, cy)| *cx == x && *cy == y));
    }

    #[test]
    fn the_tooltip_names_the_imitated_plant() {
        // ref: ShowToolTip (110-156)
        let facts = Facts {
            owned: vec![SeedType::SeedPeashooter],
            banned: Vec::new(),
        };
        let mut dialog = ImitaterDialog::new();
        let (x, y) = dialog.seed_position(SeedType::SeedPeashooter);
        let name_of = |seed: SeedType, mimic: SeedType| format!("{seed:?}+{mimic:?}");
        let tooltip_of = |_seed: SeedType| "Shoots peas".to_string();
        let strings = |key: &str| key.replace("[NOT_", "NOT ");
        dialog.show_tool_tip(
            &facts_of!(facts),
            x + 10,
            y + 10,
            &TipMetrics,
            &name_of,
            &tooltip_of,
            &strings,
        );
        assert!(dialog.tool_tip.visible);
        assert_eq!(
            dialog.tool_tip.title, "SeedImitater+SeedPeashooter",
            "the title carries both names"
        );
        assert_eq!(dialog.tool_tip.label, "Shoots peas");
        // off the card the tooltip goes away
        dialog.show_tool_tip(
            &facts_of!(facts),
            x,
            y + 400,
            &TipMetrics,
            &name_of,
            &tooltip_of,
            &strings,
        );
        assert!(!dialog.tool_tip.visible);
    }
}
