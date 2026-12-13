//! The board HUD: the wave progress meter and the level label.
//!
//! Clean-room rewrite of `Board::DrawProgressMeter` (Board.cpp:6527-6630) and
//! `Board::DrawLevel` (6632-6678) for the adventure path — the challenge-mode
//! score strings (Beghouled matches, squirrel counts, slot-machine sun) ride
//! with their challenge batches.
//!
//! The meter only shows when `HasProgressMeter` is true (6488-6508): the
//! fixed-challenge modes always, everything else once the wave counter has
//! started (`mProgressMeterWidth > 0`), except zen/tree/scary-potter.

use crate::widget::Canvas;
use pvz_core::enums::GameMode;

/// ref: IMAGE_FLAGMETER (6532) — two cels: the empty trough, then the fill
/// strip
pub const IMAGE_FLAGMETER: &str = "IMAGE_FLAGMETER";
/// ref: IMAGE_FLAGMETERLEVELPROGRESS (6593) — the "LEVEL PROGRESS" plaque
/// drawn across the trough
pub const IMAGE_FLAGMETERLEVELPROGRESS: &str = "IMAGE_FLAGMETERLEVELPROGRESS";
/// ref: IMAGE_FLAGMETERPARTS (6588-6589 / 6603) — the flag and the zombie
/// head marker; cols="3", so cel 0 is the head, 1 the pole and 2 the flag
pub const IMAGE_FLAGMETERPARTS: &str = "IMAGE_FLAGMETERPARTS";
/// ref: FONT_DWARVENTODCRAFT12 (6546) / FONT_HOUSEOFTERROR16 (6677)
pub const FONT_DWARVENTODCRAFT12: &str = "FONT_DWARVENTODCRAFT12";
pub const FONT_HOUSEOFTERROR16: &str = "FONT_HOUSEOFTERROR16";
/// ref: PROGRESS_METER_COUNTER — the wave counter this meter fills to
pub const PROGRESS_METER_COUNTER: i32 = 150;
/// ref: the meter colour (6542)
pub const METER_COLOR: u32 = 0xFF_E0_BB_62;
/// ref: 6677 — the level label colour
pub const LEVEL_COLOR: u32 = 0xFF_E0_BB_62;

/// The in-level menu button: a stone plate in the top-right corner.
///
/// // ref: `Board::Board` (Board.cpp:195-216) -- every playing board owns a
/// `GameButton` with `mDrawStoneButton = true`, labelled `[MENU_BUTTON]` and
/// sized 117x46 at (681, -10). It slides down with the seed bank and is the
/// only way back to the main menu mid-level (`Board.cpp:4376`).
pub const MENU_BUTTON_X: i32 = 681;
pub const MENU_BUTTON_Y: i32 = -10;
pub const MENU_BUTTON_WIDTH: i32 = 117;
pub const MENU_BUTTON_HEIGHT: i32 = 46;
/// ref: Board.cpp:202/214 -- the zen/tree and upsell modes use a wider plate
pub const MENU_BUTTON_MAIN_X: i32 = 628;
pub const MENU_BUTTON_MAIN_WIDTH: i32 = 163;
/// ref: GameButton.cpp:70 -- the stone plate's label font
pub const FONT_MENU_BUTTON: &str = "FONT_DWARVENTODCRAFT18GREENINSET";

/// The menu button's rect at the current slide offset.
///
/// // ref: `Board::Update` (7117-7122) -- the button's y rides the challenge
/// counter during the level-end slide; otherwise it rests at -10, which puts
/// its lower 36 px on screen.
pub fn menu_button_rect(main_menu: bool) -> pvz_core::rect::Rect {
    if main_menu {
        pvz_core::rect::Rect::new(
            MENU_BUTTON_MAIN_X,
            MENU_BUTTON_Y,
            MENU_BUTTON_MAIN_WIDTH,
            MENU_BUTTON_HEIGHT,
        )
    } else {
        pvz_core::rect::Rect::new(
            MENU_BUTTON_X,
            MENU_BUTTON_Y,
            MENU_BUTTON_WIDTH,
            MENU_BUTTON_HEIGHT,
        )
    }
}

/// Is (`x`, `y`) on the menu button?
/// // ref: `GameButton::IsMouseOver` (229-250) -- a plain rect test, and the
/// part above the top edge (negative y) is not clickable.
pub fn menu_button_hit(x: i32, y: i32, main_menu: bool) -> bool {
    let rect = menu_button_rect(main_menu);
    x >= rect.x && x < rect.x + rect.width && y >= 0 && y < rect.y + rect.height
}

/// Draw the menu button. // ref: `GameButton::Draw` (138-149) ->
/// `DrawStoneButton` (41-75)
pub fn draw_menu_button(
    canvas: &mut dyn Canvas,
    label: &str,
    is_over: bool,
    is_down: bool,
    main_menu: bool,
    art: crate::dialog::DialogArt,
) {
    let rect = menu_button_rect(main_menu);
    // the plate hangs off the top edge (y = -10), so it is drawn at its own
    // origin; the part above y = 0 simply lands outside the canvas. The C++
    // relies on the same thing -- there is no clip on the button.
    crate::dialog::draw_stone_plate(canvas, rect, label, is_down, is_over, art);
}

/// ref: HasProgressMeter (6488-6508)
pub fn has_progress_meter(game_mode: GameMode, progress_meter_width: i32) -> bool {
    use GameMode::*;
    if matches!(
        game_mode,
        GamemodeChallengeBeghouled
            | GamemodeChallengeBeghouledTwist
            | GamemodeChallengeFinalBoss
            | GamemodeChallengeSlotMachine
            | GamemodeChallengeSquirrel
            | GamemodePuzzleIZombie1
            | GamemodePuzzleIZombie2
            | GamemodePuzzleIZombie3
            | GamemodePuzzleIZombie4
            | GamemodePuzzleIZombie5
            | GamemodePuzzleIZombie6
            | GamemodePuzzleIZombie7
            | GamemodePuzzleIZombie8
            | GamemodePuzzleIZombie9
    ) {
        return true;
    }
    if progress_meter_width == 0 {
        return false;
    }
    if matches!(game_mode, GamemodeChallengeZenGarden | GamemodeTreeOfWisdom)
        || ((game_mode as i32) >= (GamemodeScaryPotter1 as i32)
            && (game_mode as i32) <= (GamemodeScaryPotterEndless as i32))
    {
        return false;
    }
    true
}

/// ref: GetStageString (LawnApp.cpp) — "1-1" .. "5-10" for adventure levels.
pub fn stage_string(level: i32) -> String {
    let stage = (level - 1) / 10 + 1;
    let sub = level - (stage - 1) * 10;
    format!("{stage}-{sub}")
}

/// ref: IMAGE_FLAGMETER -- two cels stacked in one 158x54 sheet (`rows="2"`
/// in PROPERTIES/RESOURCES.XML), so a cel is 158x27. The C++ reads this off
/// the loaded image (`GetCelWidth`); the port asks the canvas and falls back
/// to the shipped art size when the sprite is not resolved yet.
pub const FLAGMETER_CEL_SIZE: (i32, i32) = (158, 27);
/// ref: 6535-6538 -- the fill strip spans the trough's inner 143 px (the
/// destination is pinned 7 px inside the cel's right edge).
pub const PROGRESS_METER_STRIP_WIDTH: i32 = 143;
/// ref: 6602 -- the zombie head walks this far left over a full meter
pub const PROGRESS_METER_HEAD_TRAVEL: i32 = 135;

/// Draw the progress meter. // ref: DrawProgressMeter (6527-6604)
pub fn draw_progress_meter(canvas: &mut dyn Canvas, progress: i32) {
    // ref: 6532 -- the empty trough cel at (600, 575)
    canvas.draw_image_cel(IMAGE_FLAGMETER, 600, 575, 0);
    let (cel_width, cel_height) = canvas
        .image_cel_size(IMAGE_FLAGMETER)
        .unwrap_or(FLAGMETER_CEL_SIZE);
    // ref: 6535 -- the fill curve across the 0..PROGRESS_METER_COUNTER range
    let clip_width = progress_meter_strip_width(progress);
    if clip_width > 0 {
        // ref: 6536-6538 -- the filled part is the strip cel's right-hand
        // end: the destination walks left as the meter fills (`aCelWidth -
        // aClipWidth + 593`) and the source starts `7` px inside the strip
        // cel's right edge (`aCelWidth - aClipWidth - 7`, second cel row).
        canvas.draw_image_rect(
            IMAGE_FLAGMETER,
            cel_width - clip_width + 593,
            575,
            pvz_core::rect::Rect::new(
                cel_width - clip_width - 7,
                cel_height,
                clip_width,
                cel_height,
            ),
        );
    }
    // ref: 6593 -- the label plaque sits on the trough, in every mode
    canvas.draw_image(IMAGE_FLAGMETERLEVELPROGRESS, 638, 589);
    // ref: 6602-6603 -- the zombie head marks the wave front: it starts at
    // the trough's right end and walks 135 px left as the meter fills. (The
    // C++ skips it in the beghouled / zombiquarium / squirrel / slot /
    // izombie / boss modes, 6594-6601; those modes draw their score into
    // the meter instead and their HUD batches own that gate here.)
    let head_x = cel_width - progress_meter_head_offset(progress) + 580;
    canvas.draw_image_cel(IMAGE_FLAGMETERPARTS, head_x, 572, 0);
}

/// ref: 6535 `PvzpAnimateCurve(0, PROGRESS_METER_COUNTER, width, 0, 143,
/// CURVE_LINEAR)`, which rounds (`FloatRoundToInt`, PvzpCommon.cpp:178): a
/// half-full meter is 72 px, not the 71 a truncating division gives.
fn progress_meter_strip_width(progress: i32) -> i32 {
    let age = progress.clamp(0, PROGRESS_METER_COUNTER);
    let width = pvz_core::curve::animate_curve_f32(
        0,
        PROGRESS_METER_COUNTER,
        age,
        0.0,
        PROGRESS_METER_STRIP_WIDTH as f32,
        pvz_core::enums::PvzpCurves::CurveLinear,
    );
    width.round() as i32
}

/// ref: 6602 `PvzpAnimateCurve(0, 150, mProgressMeterWidth, 0, 135,
/// CURVE_LINEAR)` -- how far the head has walked from the right end.
fn progress_meter_head_offset(progress: i32) -> i32 {
    let age = progress.clamp(0, PROGRESS_METER_COUNTER);
    let offset = pvz_core::curve::animate_curve_f32(
        0,
        PROGRESS_METER_COUNTER,
        age,
        0.0,
        PROGRESS_METER_HEAD_TRAVEL as f32,
        pvz_core::enums::PvzpCurves::CurveLinear,
    );
    offset.round() as i32
}

/// ref: IMAGE_SHOVELBANK (Board.cpp:6862) -- the stone plate the shovel sits in
pub const IMAGE_SHOVELBANK: &str = "IMAGE_SHOVELBANK";
/// ref: IMAGE_SHOVEL (Board.cpp:6871) -- the shovel itself
pub const IMAGE_SHOVEL: &str = "IMAGE_SHOVEL";

/// The shovel button's rect.
/// // ref: `Board::GetShovelButtonRect` (Board.cpp:1278-1286)
///
/// The plate sits just right of the seed bank, so its x is the bank's extra
/// width plus 456. `bank_width`/`bank_height` are `IMAGE_SHOVELBANK`'s own
/// size -- the C++ reads them off the loaded image, the port takes them from
/// the asset store so the rect and the quad agree.
pub fn shovel_button_rect(
    extra_width: i32,
    bank_width: i32,
    bank_height: i32,
    slot_machine: bool,
    squirrel: bool,
) -> pvz_core::rect::Rect {
    // ref: 1281-1284 -- the slot machine and squirrel levels park the plate at
    // a fixed x, because their bank is a different width
    let x = if slot_machine || squirrel {
        600
    } else {
        extra_width + 456
    };
    pvz_core::rect::Rect::new(x, 0, bank_width, bank_height)
}

/// Draw the shovel button.
/// // ref: `Board::DrawShovel` (Board.cpp:6855-6881)
pub fn draw_shovel(canvas: &mut dyn Canvas, rect: pvz_core::rect::Rect) {
    canvas.draw_image(IMAGE_SHOVELBANK, rect.x, rect.y);
    // ref: 6871 -- the shovel art sits 7 px left and 3 px up inside the plate
    canvas.draw_image(IMAGE_SHOVEL, rect.x - 7, rect.y - 3);
}

/// ref: IMAGE_WALLNUT_BOWLINGSTRIPE (Challenge.cpp:2155) -- the foul line the
/// wall-nuts are bowled from.
pub const IMAGE_WALLNUT_BOWLINGSTRIPE: &str = "IMAGE_WALLNUT_BOWLINGSTRIPE";

/// The bowling stripe's board-space position.
/// // ref: `Challenge::DrawBackdrop` (Challenge.cpp:2153-2156)
pub const BOWLING_STRIPE_X: i32 = 268;
pub const BOWLING_STRIPE_Y: i32 = 77;

/// Draw the level label. // ref: DrawLevel (6632-6678)
pub fn draw_level_label(canvas: &mut dyn Canvas, level: i32, has_meter: bool) {
    // ref: 6635-6637 -- the adventure stage string ("[LEVEL] 1-1")
    let text = format!("[LEVEL] {}", stage_string(level));
    // ref: 6667-6672 -- right-aligned at (780, 595), or (593, 595) with a meter
    let (x, y) = if has_meter { (593, 595) } else { (780, 595) };
    canvas.set_font(Some(FONT_HOUSEOFTERROR16));
    let w = canvas.text_width(&text);
    canvas.draw_text(&text, x - w, y, LEVEL_COLOR);
    canvas.set_font(None);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Recorder {
        pub images: Vec<(String, i32, i32)>,
        pub rects: Vec<(String, i32, i32, pvz_core::rect::Rect)>,
        pub texts: Vec<(String, i32, i32)>,
    }

    impl Canvas for Recorder {
        fn fill_rect(&mut self, _r: pvz_core::rect::Rect, _c: u32) {}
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
            self.rects.push((img.to_string(), x, y, src));
        }
        fn image_cel_size(&self, img: &str) -> Option<(i32, i32)> {
            (img == IMAGE_FLAGMETER).then_some(FLAGMETER_CEL_SIZE)
        }
        fn draw_image_cel(&mut self, img: &str, x: i32, y: i32, _c: i32) {
            self.images.push((img.to_string(), x, y));
        }
        fn set_font(&mut self, _f: Option<&str>) {}
    }

    #[test]
    fn has_progress_meter_follows_the_cpp_table() {
        // ref: 6488-6508
        use GameMode::*;
        assert!(has_progress_meter(GamemodeChallengeBeghouled, 0));
        assert!(has_progress_meter(GamemodePuzzleIZombie1, 0));
        assert!(!has_progress_meter(GamemodeAdventure, 0), "no waves yet");
        assert!(has_progress_meter(GamemodeAdventure, 500), "waves started");
        assert!(!has_progress_meter(GamemodeChallengeZenGarden, 500));
        assert!(!has_progress_meter(GamemodeTreeOfWisdom, 500));
    }

    #[test]
    fn stage_string_splits_the_level() {
        // ref: GetStageString
        assert_eq!(stage_string(1), "1-1");
        assert_eq!(stage_string(10), "1-10");
        assert_eq!(stage_string(11), "2-1");
        assert_eq!(stage_string(45), "5-5");
    }

    #[test]
    fn the_meter_draws_the_trough_and_the_fill_strip_in_place() {
        let mut rec = Recorder::default();
        draw_progress_meter(&mut rec, PROGRESS_METER_COUNTER);
        // ref: 6532 -- the trough cel at (600, 575)
        assert!(rec
            .images
            .contains(&(IMAGE_FLAGMETER.to_string(), 600, 575)));
        let (_, dst_x, dst_y, src) = rec
            .rects
            .iter()
            .find(|(img, ..)| img == IMAGE_FLAGMETER)
            .expect("the fill strip draws");
        // ref: 6536-6538 -- a full meter is the strip's whole 143 px, drawn
        // with its right edge 7 px inside the 158-px cel at x = 600, i.e.
        // dst x = 158 - 143 + 593 = 608 and src x = 158 - 143 - 7 = 8.
        assert_eq!(*dst_x, 608, "the filled bar ends inside the trough");
        assert_eq!(*dst_y, 575, "same row as the trough");
        assert_eq!((src.x, src.y), (8, 27), "the strip cel (row 1)");
        assert_eq!((src.width, src.height), (143, 27), "the whole strip");

        // 600..758 is the trough, so the bar must live inside it at every
        // level: it hangs on the trough's right end and grows leftward.
        for progress in [1, 37, 75, 149, PROGRESS_METER_COUNTER] {
            let mut rec = Recorder::default();
            draw_progress_meter(&mut rec, progress);
            let (_, dst_x, _, src) = rec
                .rects
                .iter()
                .find(|(img, ..)| img == IMAGE_FLAGMETER)
                .expect("the strip draws once there is progress");
            assert_eq!(src.x + src.width, 151, "the strip's right edge is fixed");
            assert_eq!(*dst_x + src.width, 751, "the bar ends 7 px inside the cel");
            assert!(*dst_x >= 608, "the bar never leaves the trough");
        }
        // ref: 6593 -- the plaque is drawn on the trough
        assert!(rec
            .images
            .contains(&(IMAGE_FLAGMETERLEVELPROGRESS.to_string(), 638, 589)));
        // ref: 6602 -- a full meter puts the head at 158 - 135 + 580 = 603
        assert!(rec
            .images
            .contains(&(IMAGE_FLAGMETERPARTS.to_string(), 603, 572)));

        // a half-full meter is 72 px: the curve rounds, per FloatRoundToInt
        let mut half = Recorder::default();
        draw_progress_meter(&mut half, PROGRESS_METER_COUNTER / 2);
        let (_, _, _, src) = half
            .rects
            .iter()
            .find(|(img, ..)| img == IMAGE_FLAGMETER)
            .expect("the half meter draws");
        assert_eq!(src.width, 72, "half of 143 rounds up, per FloatRoundToInt");
        // ref: 6602 -- the head has walked 68 px of its 135 at the half way
        assert!(half
            .images
            .contains(&(IMAGE_FLAGMETERPARTS.to_string(), 670, 572)));

        // ref: 6498-6499 -- before the first wave the width is 0: no strip
        // (the trough and the plaque are still drawn, 6532 / 6593)
        let mut empty = Recorder::default();
        draw_progress_meter(&mut empty, 0);
        assert!(
            !empty.rects.iter().any(|(img, ..)| img == IMAGE_FLAGMETER),
            "no strip before the first wave"
        );
        assert!(empty
            .images
            .contains(&(IMAGE_FLAGMETER.to_string(), 600, 575)));
        assert!(empty
            .images
            .contains(&(IMAGE_FLAGMETERLEVELPROGRESS.to_string(), 638, 589)));
        // the head still waits at the trough's right end (6602)
        assert!(empty
            .images
            .contains(&(IMAGE_FLAGMETERPARTS.to_string(), 738, 572)));
    }

    #[test]
    fn the_level_label_right_aligns_at_the_meter_position() {
        let mut rec = Recorder::default();
        draw_level_label(&mut rec, 12, true);
        let text = rec
            .texts
            .iter()
            .find(|(t, _, _)| t.contains("[LEVEL]"))
            .expect("the level label draws");
        assert!(text.1 < 700, "right-aligned at 593 minus its width");
        assert!(text.0.contains("2-2"), "level 12 renders as 2-2");
    }

    #[test]
    fn the_menu_button_sits_in_the_top_right_corner() {
        // ref: Board.cpp:195-216 -- a stone plate at (681, -10), 117x46,
        // labelled [MENU_BUTTON]; the zen/tree modes use 628/163.
        let rect = menu_button_rect(false);
        assert_eq!(
            (rect.x, rect.y, rect.width, rect.height),
            (681, -10, 117, 46)
        );
        let main = menu_button_rect(true);
        assert_eq!(
            (main.x, main.y, main.width, main.height),
            (628, -10, 163, 46)
        );

        // the plate hangs off the top edge, so only y >= 0 is clickable
        assert!(menu_button_hit(700, 10, false));
        assert!(
            !menu_button_hit(700, -5, false),
            "off-screen is not clickable"
        );
        assert!(!menu_button_hit(700, 40, false), "below the plate");
        assert!(!menu_button_hit(600, 10, false), "left of the plate");
    }

    #[test]
    fn the_menu_button_draws_a_stone_plate_with_its_label() {
        let mut rec = Recorder::default();
        draw_menu_button(
            &mut rec,
            "[MENU_BUTTON]",
            false,
            false,
            false,
            crate::dialog::DialogArt::SHIPPED,
        );
        // ref: GameButton.cpp:43-45 -- the three stone slices
        let names: Vec<&str> = rec.images.iter().map(|(i, _, _)| i.as_str()).collect();
        assert!(names.contains(&crate::dialog::IMAGE_BUTTON_LEFT));
        assert!(names.contains(&crate::dialog::IMAGE_BUTTON_MIDDLE));
        assert!(names.contains(&crate::dialog::IMAGE_BUTTON_RIGHT));
        assert!(rec.texts.iter().any(|(t, _, _)| t == "[MENU_BUTTON]"));
    }
}
