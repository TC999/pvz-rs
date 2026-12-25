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
/// ref: 6581-6585 -- a raised flag climbs 14 px out of the trough
pub const PROGRESS_METER_FLAG_RAISE: i32 = 14;

/// The board state `Board::DrawProgressMeter` reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProgressMeterView {
    /// ref: mApp->mGameMode -- picks the mode score text (6543-6569)
    pub game_mode: GameMode,
    /// ref: mProgressMeterWidth -- the filled length, 0..=PROGRESS_METER_COUNTER
    pub width: i32,
    /// ref: mChallenge->mChallengeScore
    pub challenge_score: i32,
    /// ref: mSunMoney
    pub sun_money: i32,
    /// ref: mNumWaves
    pub num_waves: i32,
    /// ref: mCurrentWave
    pub current_wave: i32,
    /// ref: mFlagRaiseCounter -- counts down from 100 as a flag rises
    pub flag_raise_counter: i32,
    /// ref: GetNumWavesPerFlag()
    pub waves_per_flag: i32,
    /// ref: ProgressMeterHasFlags() -- pvz_core::gameplay
    pub has_flags: bool,
}

/// Draw the progress meter. // ref: DrawProgressMeter (6527-6604)
///
/// `translate` is the C++'s `PvzpStringTranslate`: the mode score strings
/// carry `[MATCHES]` / `[SQUIRRELS]` / `[SUN]` / `[BRAINS]` markers, and the
/// caller owns the string table.
pub fn draw_progress_meter(
    canvas: &mut dyn Canvas,
    meter: &ProgressMeterView,
    translate: &dyn Fn(&str) -> String,
) {
    // ref: 6532 -- the empty trough cel at (600, 575)
    canvas.draw_image_cel(IMAGE_FLAGMETER, 600, 575, 0);
    let (cel_width, cel_height) = canvas
        .image_cel_size(IMAGE_FLAGMETER)
        .unwrap_or(FLAGMETER_CEL_SIZE);
    // ref: 6535 -- the fill curve across the 0..PROGRESS_METER_COUNTER range
    let clip_width = progress_meter_strip_width(meter.width);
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
    // ref: 6543-6591 -- the mode score, or the flags at each flag wave
    if let Some(text) = progress_meter_mode_text(meter, translate) {
        // ref: 6541/6543-6569 -- centred on the trough at y 589
        let centre_x = cel_width / 2 + 600;
        canvas.set_font(Some(FONT_DWARVENTODCRAFT12));
        let text_width = canvas.text_width(&text);
        canvas.draw_text(&text, centre_x - text_width / 2, 589, METER_COLOR);
        canvas.set_font(None);
    } else if meter.has_flags {
        draw_progress_meter_flags(canvas, meter, cel_width);
    }
    // ref: 6593 -- the label plaque sits on the trough, in every mode
    canvas.draw_image(IMAGE_FLAGMETERLEVELPROGRESS, 638, 589);
    // ref: 6602-6603 -- the zombie head marks the wave front: it starts at
    // the trough's right end and walks 135 px left as the meter fills
    let head_x = cel_width - progress_meter_head_offset(meter.width) + 580;
    canvas.draw_image_cel(IMAGE_FLAGMETERPARTS, head_x, 572, 0);
}

/// ref: 6570-6591 -- one pole and one flag per flag wave; a flag that has
/// been passed stays up, the current one rises over `flag_raise_counter`.
fn draw_progress_meter_flags(canvas: &mut dyn Canvas, meter: &ProgressMeterView, cel_width: i32) {
    let per_flag = meter.waves_per_flag.max(1);
    let num_flag_waves = meter.num_waves / per_flag;
    let flags_pos_end = 590 + cel_width;
    for flag_wave in 1..=num_flag_waves {
        let total_waves_at_flag = flag_wave * per_flag;
        // ref: 6577-6586 -- the passed flags are up, the current one climbs
        let height = if total_waves_at_flag < meter.current_wave {
            PROGRESS_METER_FLAG_RAISE
        } else if total_waves_at_flag == meter.current_wave {
            meter_curve(
                100,
                0,
                meter.flag_raise_counter,
                0,
                PROGRESS_METER_FLAG_RAISE,
            )
        } else {
            0
        };
        // ref: 6587 -- flags bunch up towards the left as the waves advance
        let x = meter_curve(0, meter.num_waves, total_waves_at_flag, flags_pos_end, 606);
        // ref: 6588-6589 -- cel 1 is the pole, cel 2 the flag
        canvas.draw_image_cel(IMAGE_FLAGMETERPARTS, x, 571, 1);
        canvas.draw_image_cel(IMAGE_FLAGMETERPARTS, x, 572 - height, 2);
    }
}

/// ref: 6543-6569 -- the score line the challenge modes write into the meter.
fn progress_meter_mode_text(
    meter: &ProgressMeterView,
    translate: &dyn Fn(&str) -> String,
) -> Option<String> {
    use GameMode::*;
    let (score, total, label) = match meter.game_mode {
        GamemodeChallengeBeghouled | GamemodeChallengeBeghouledTwist => {
            (meter.challenge_score, 75, "[MATCHES]")
        }
        GamemodeChallengeSquirrel => (meter.challenge_score, 7, "[SQUIRRELS]"),
        GamemodeChallengeSlotMachine => (meter.sun_money.clamp(0, 2000), 2000, "[SUN]"),
        GamemodeChallengeZombiquarium => (meter.sun_money.clamp(0, 1000), 1000, "[SUN]"),
        mode if is_izombie_mode(mode) => (meter.challenge_score, 5, "[BRAINS]"),
        _ => return None,
    };
    Some(format!("{score}/{total} {}", translate(label)))
}

/// ref: LawnApp::IsIZombieLevel -- the five I, Zombie puzzle modes.
fn is_izombie_mode(mode: GameMode) -> bool {
    (GameMode::GamemodePuzzleIZombie1 as i32..=GameMode::GamemodePuzzleIZombieEndless as i32)
        .contains(&(mode as i32))
}

/// ref: `PvzpAnimateCurve` + `FloatRoundToInt` (PvzpCommon.cpp:178 / 376-379)
/// -- the meter's curves round, so a half-full strip is 72 px, not 71.
fn meter_curve(time_start: i32, time_end: i32, age: i32, from: i32, to: i32) -> i32 {
    pvz_core::curve::animate_curve_f32(
        time_start,
        time_end,
        age,
        from as f32,
        to as f32,
        pvz_core::enums::PvzpCurves::CurveLinear,
    )
    .round() as i32
}

/// ref: 6535 -- the fill width across the 0..PROGRESS_METER_COUNTER range.
fn progress_meter_strip_width(progress: i32) -> i32 {
    let age = progress.clamp(0, PROGRESS_METER_COUNTER);
    meter_curve(
        0,
        PROGRESS_METER_COUNTER,
        age,
        0,
        PROGRESS_METER_STRIP_WIDTH,
    )
}

/// ref: 6602 `PvzpAnimateCurve(0, 150, mProgressMeterWidth, 0, 135,
/// CURVE_LINEAR)` -- how far the head has walked from the right end.
fn progress_meter_head_offset(progress: i32) -> i32 {
    let age = progress.clamp(0, PROGRESS_METER_COUNTER);
    meter_curve(
        0,
        PROGRESS_METER_COUNTER,
        age,
        0,
        PROGRESS_METER_HEAD_TRAVEL,
    )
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

/// Draw the shovel plate.
/// // ref: `Board::DrawShovel` (Board.cpp:6861-6862) -- the stone plate stays
/// on screen for as long as mShowShovel, including while the shovel is in hand.
pub fn draw_shovel_bank(canvas: &mut dyn Canvas, rect: pvz_core::rect::Rect) {
    canvas.draw_image(IMAGE_SHOVELBANK, rect.x, rect.y);
}

/// Draw the idle shovel inside the plate.
/// // ref: `Board::DrawShovel` (Board.cpp:6864-6873) -- the shovel art is
/// hidden while CURSOR_TYPE_SHOVEL holds it; the challenge-state flashing
/// (6866-6870) is not ported.
pub fn draw_shovel_icon(canvas: &mut dyn Canvas, rect: pvz_core::rect::Rect) {
    // ref: 6871 -- the shovel art sits 7 px left and 3 px up inside the plate
    canvas.draw_image(IMAGE_SHOVEL, rect.x - 7, rect.y - 3);
}

/// Draw the plate and the idle shovel inside it.
/// // ref: `Board::DrawShovel` (Board.cpp:6855-6881)
pub fn draw_shovel(canvas: &mut dyn Canvas, rect: pvz_core::rect::Rect) {
    draw_shovel_bank(canvas, rect);
    draw_shovel_icon(canvas, rect);
}

/// ref: IMAGE_WALLNUT_BOWLINGSTRIPE (Challenge.cpp:2155) -- the foul line the
/// wall-nuts are bowled from.
pub const IMAGE_WALLNUT_BOWLINGSTRIPE: &str = "IMAGE_WALLNUT_BOWLINGSTRIPE";

/// The bowling stripe's board-space position.
/// // ref: `Challenge::DrawBackdrop` (Challenge.cpp:2153-2156)
pub const BOWLING_STRIPE_X: i32 = 268;
pub const BOWLING_STRIPE_Y: i32 = 77;

/// The line the level label shows. // ref: DrawLevel (6632-6665)
///
/// `translate` is the C++'s `PvzpStringTranslate`: the C++ builds the adventure
/// line as `PvzpStringTranslate("[LEVEL]") + " " + GetStageString(mLevel)`, so
/// the marker never reaches the screen (it used to read "[LEVEL] 1-1"). Every
/// other mode shows its own challenge name instead.
///
/// The survival mode's flag tally and the endless modes' streak suffix
/// (6642-6664) are not ported: they need `Pluralize` and the board's survival
/// stage, which the HUD's fact table does not carry yet.
pub fn level_label_text(
    level: i32,
    game_mode: GameMode,
    translate: &dyn Fn(&str) -> String,
) -> String {
    // ref: 6635-6637 -- the adventure stage string ("Level 1-1")
    if game_mode == GameMode::GamemodeAdventure {
        return format!("{} {}", translate("[LEVEL]"), stage_string(level));
    }
    // ref: 6639-6641 -- the challenge name
    pvz_core::challenge_defs::challenge_index(game_mode)
        .and_then(pvz_core::challenge_defs::challenge_definition)
        .map(|def| translate(def.name))
        .unwrap_or_default()
}

/// Draw the level label. // ref: DrawLevel (6632-6678)
pub fn draw_level_label(canvas: &mut dyn Canvas, text: &str, has_meter: bool) {
    if text.is_empty() {
        return;
    }
    // ref: 6667-6672 -- right-aligned at (780, 595), or (593, 595) with a meter
    let (x, y) = if has_meter { (593, 595) } else { (780, 595) };
    canvas.set_font(Some(FONT_HOUSEOFTERROR16));
    let w = canvas.text_width(text);
    canvas.draw_text(text, x - w, y, LEVEL_COLOR);
    canvas.set_font(None);
}

/// The board's coin-bank plaque. // ref: Board::DrawUICoinBank (7197-7222)
pub const IMAGE_COINBANK: &str = "IMAGE_COINBANK";
/// ref: 7218 -- the balance's font
pub const COIN_BANK_FONT: &str = crate::message::FONT_CONTINUUMBOLD14;
/// ref: 7205-7206 -- the resting plaque position
pub const COIN_BANK_X: i32 = 57;
/// ref: 7206 -- the plaque's bottom edge sits at y = 599
pub const COIN_BANK_BOTTOM: i32 = 599;
/// ref: 7217 -- the balance colour (180, 255, 90)
pub const COIN_BANK_COLOR: u32 = 0x00_B4_FF_5A;

/// Format a coin total the way the original does. // ref: LawnApp::GetMoneyString (3119-3134)
///
/// The stored unit is a tenth of a displayed dollar, so `1` shows as `$10`.
pub fn get_money_string(amount: i32) -> String {
    let value = amount as i64 * 10;
    if value > 999_999 {
        format!(
            "${},{:03},{:03}",
            value / 1_000_000,
            (value % 1_000_000) / 1000,
            value % 1000
        )
    } else if value > 9_999 {
        format!("${},{:03}", value / 1000, value % 1000)
    } else {
        format!("${value}")
    }
}

/// Draw the coin-bank plaque and the balance.
///
/// // ref: Board::DrawUICoinBank (Board.cpp:7197-7222) -- the plaque fades in
/// at the bottom-left after collecting money and stays for the fade countdown;
/// in the zen garden (or while Crazy Dave talks) it sits at x = 450 - board mX.
/// `relocated` is the caller's `mGameMode == ZEN_GARDEN || mCrazyDaveState != OFF`.
pub fn draw_coin_bank(
    canvas: &mut dyn Canvas,
    fade_count: i32,
    coins: i32,
    relocated: bool,
    board_offset_x: i32,
) {
    if fade_count <= 0 {
        return;
    }
    let height = canvas
        .image_cel_size(IMAGE_COINBANK)
        .map(|(_, h)| h)
        // IMAGE_COINBANK is 128x31 in the shipped main.pak
        .unwrap_or(31);
    let pos_y = COIN_BANK_BOTTOM - height;
    let pos_x = if relocated {
        450 - board_offset_x
    } else {
        COIN_BANK_X
    };
    // ref: 7213-7215 -- alpha = clamp(255 * fadeCount / 15, 0, 255)
    let alpha = (255 * fade_count / 15).clamp(0, 255) as u32;
    canvas.draw_image_tinted(
        IMAGE_COINBANK,
        pos_x,
        pos_y,
        [1.0, 1.0, 1.0],
        alpha as f32 / 255.0,
    );
    // ref: 7217-7220 -- right-aligned balance at +116, +24
    let label = get_money_string(coins);
    canvas.set_font(Some(COIN_BANK_FONT));
    let width = canvas.text_width(&label);
    canvas.draw_text(
        &label,
        pos_x + 116 - width,
        pos_y + 24,
        (alpha << 24) | COIN_BANK_COLOR,
    );
    canvas.set_font(None);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Recorder {
        pub images: Vec<(String, i32, i32)>,
        pub rects: Vec<(String, i32, i32, pvz_core::rect::Rect)>,
        pub cels: Vec<(String, i32, i32, i32)>,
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
        fn draw_image_cel(&mut self, img: &str, x: i32, y: i32, cel: i32) {
            self.cels.push((img.to_string(), x, y, cel));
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

    /// The default adventure meter: no flags, no score line.
    fn adventure_meter(width: i32) -> ProgressMeterView {
        ProgressMeterView {
            game_mode: GameMode::GamemodeAdventure,
            width,
            challenge_score: 0,
            sun_money: 0,
            num_waves: 20,
            current_wave: 8,
            flag_raise_counter: 0,
            waves_per_flag: 10,
            has_flags: false,
        }
    }

    fn draw_meter(rec: &mut Recorder, meter: &ProgressMeterView) {
        let translate = |key: &str| key.to_string();
        draw_progress_meter(rec, meter, &translate);
    }

    #[test]
    fn the_meter_draws_the_trough_and_the_fill_strip_in_place() {
        let mut rec = Recorder::default();
        draw_meter(&mut rec, &adventure_meter(PROGRESS_METER_COUNTER));
        // ref: 6532 -- the trough cel at (600, 575)
        assert!(rec
            .cels
            .contains(&(IMAGE_FLAGMETER.to_string(), 600, 575, 0)));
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
            draw_meter(&mut rec, &adventure_meter(progress));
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
            .cels
            .contains(&(IMAGE_FLAGMETERPARTS.to_string(), 603, 572, 0)));

        // a half-full meter is 72 px: the curve rounds, per FloatRoundToInt
        let mut half = Recorder::default();
        draw_meter(&mut half, &adventure_meter(PROGRESS_METER_COUNTER / 2));
        let (_, _, _, src) = half
            .rects
            .iter()
            .find(|(img, ..)| img == IMAGE_FLAGMETER)
            .expect("the half meter draws");
        assert_eq!(src.width, 72, "half of 143 rounds up, per FloatRoundToInt");
        // ref: 6602 -- the head has walked 68 px of its 135 at the half way
        assert!(half
            .cels
            .contains(&(IMAGE_FLAGMETERPARTS.to_string(), 670, 572, 0)));

        // ref: 6498-6499 -- before the first wave the width is 0: no strip
        // (the trough and the plaque are still drawn, 6532 / 6593)
        let mut empty = Recorder::default();
        draw_meter(&mut empty, &adventure_meter(0));
        assert!(
            !empty.rects.iter().any(|(img, ..)| img == IMAGE_FLAGMETER),
            "no strip before the first wave"
        );
        assert!(empty
            .cels
            .contains(&(IMAGE_FLAGMETER.to_string(), 600, 575, 0)));
        assert!(empty
            .images
            .contains(&(IMAGE_FLAGMETERLEVELPROGRESS.to_string(), 638, 589)));
        // the head still waits at the trough's right end (6602)
        assert!(empty
            .cels
            .contains(&(IMAGE_FLAGMETERPARTS.to_string(), 738, 572, 0)));
    }

    #[test]
    fn the_flags_rise_and_slide_left_as_the_waves_advance() {
        // ref: 6570-6591 -- one pole+flag per flag wave, from x = 748 down
        // to 606; a passed flag stays 14 px up, the current one climbs.
        let mut passed = Recorder::default();
        let meter = ProgressMeterView {
            has_flags: true,
            current_wave: 10,
            ..adventure_meter(PROGRESS_METER_COUNTER)
        };
        draw_meter(&mut passed, &meter);
        // flag wave 1 (waves 10): x = 748 + 10/20 * (606 - 748) = 677
        assert!(passed
            .cels
            .contains(&(IMAGE_FLAGMETERPARTS.to_string(), 677, 571, 1)));
        // ... and its flag is fully raised (height 14, counter 0)
        assert!(passed
            .cels
            .contains(&(IMAGE_FLAGMETERPARTS.to_string(), 677, 558, 2)));
        // flag wave 2 (waves 20) is still ahead: pole at the left end, flag down
        assert!(passed
            .cels
            .contains(&(IMAGE_FLAGMETERPARTS.to_string(), 606, 571, 1)));
        assert!(passed
            .cels
            .contains(&(IMAGE_FLAGMETERPARTS.to_string(), 606, 572, 2)));

        // mid-raise: flag_raise_counter 50 is half of the 14 px climb
        let mut rising = Recorder::default();
        let meter = ProgressMeterView {
            has_flags: true,
            current_wave: 10,
            flag_raise_counter: 50,
            ..adventure_meter(PROGRESS_METER_COUNTER)
        };
        draw_meter(&mut rising, &meter);
        assert!(rising
            .cels
            .contains(&(IMAGE_FLAGMETERPARTS.to_string(), 677, 565, 2)));

        // an earlier wave leaves every flag down
        let mut early = Recorder::default();
        let meter = ProgressMeterView {
            has_flags: true,
            current_wave: 5,
            ..adventure_meter(PROGRESS_METER_COUNTER)
        };
        draw_meter(&mut early, &meter);
        assert!(early
            .cels
            .contains(&(IMAGE_FLAGMETERPARTS.to_string(), 677, 572, 2)));
        assert!(!early
            .cels
            .iter()
            .any(|(_, _, y, cel)| *cel == 2 && *y < 572));
    }

    #[test]
    fn the_challenge_modes_write_their_score_into_the_meter() {
        // ref: 6543-6569 -- Beghouled counts matches out of 75, the squirrel
        // level out of 7, I, Zombie eats 5 brains; the text is centred on the
        // trough at y 589.
        let mut rec = Recorder::default();
        let meter = ProgressMeterView {
            game_mode: GameMode::GamemodeChallengeBeghouled,
            challenge_score: 3,
            ..adventure_meter(PROGRESS_METER_COUNTER)
        };
        draw_meter(&mut rec, &meter);
        let (text, x, y) = rec
            .texts
            .iter()
            .find(|(t, ..)| t.contains("[MATCHES]"))
            .expect("the score line draws");
        assert_eq!(text, "3/75 [MATCHES]");
        assert_eq!(*y, 589);
        // the recorder's glyphs are 6 px, centred on the trough (x = 679)
        assert_eq!(*x, 679 - text.chars().count() as i32 * 6 / 2);
        // the score line replaces the flags (the C++ else-if chain)
        assert!(!rec.cels.iter().any(|(_, _, _, cel)| *cel == 1));

        let mut zombie = Recorder::default();
        let meter = ProgressMeterView {
            game_mode: GameMode::GamemodePuzzleIZombie3,
            challenge_score: 2,
            ..adventure_meter(PROGRESS_METER_COUNTER)
        };
        draw_meter(&mut zombie, &meter);
        assert!(zombie.texts.iter().any(|(t, ..)| t == "2/5 [BRAINS]"));

        // the slot machine clamps its sun reading to 0..=2000
        let mut slot = Recorder::default();
        let meter = ProgressMeterView {
            game_mode: GameMode::GamemodeChallengeSlotMachine,
            sun_money: 2500,
            ..adventure_meter(PROGRESS_METER_COUNTER)
        };
        draw_meter(&mut slot, &meter);
        assert!(slot.texts.iter().any(|(t, ..)| t == "2000/2000 [SUN]"));
    }
    #[test]
    fn the_level_label_right_aligns_at_the_meter_position() {
        let mut rec = Recorder::default();
        // the vanilla table translates [LEVEL] to "Level"
        let translate = |key: &str| {
            if key == "[LEVEL]" {
                "Level".to_string()
            } else {
                key.to_string()
            }
        };
        let text = level_label_text(12, GameMode::GamemodeAdventure, &translate);
        assert_eq!(text, "Level 2-2", "the marker is translated");
        draw_level_label(&mut rec, &text, true);
        let drawn = rec
            .texts
            .iter()
            .find(|(t, _, _)| t.contains("Level"))
            .expect("the level label draws");
        assert!(drawn.1 < 700, "right-aligned at 593 minus its width");
        assert!(drawn.0.contains("2-2"), "level 12 renders as 2-2");
    }

    #[test]
    fn a_challenge_board_labels_its_mode_name() {
        // ref: 6639-6641 -- the non-adventure line is the challenge name
        let translate = |key: &str| key.to_string();
        let text = level_label_text(1, GameMode::GamemodeChallengeWallnutBowling, &translate);
        assert_eq!(text, "[WALL_NUT_BOWLING]");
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

    #[test]
    fn money_string_matches_the_original_format() {
        // ref: LawnApp::GetMoneyString (3119-3134) -- stored tenths of a dollar
        assert_eq!(get_money_string(0), "$0");
        assert_eq!(get_money_string(1), "$10");
        assert_eq!(get_money_string(999), "$9990");
        assert_eq!(get_money_string(1000), "$10,000");
        assert_eq!(get_money_string(12345), "$123,450");
        assert_eq!(get_money_string(100000), "$1,000,000");
    }

    #[test]
    fn the_coin_bank_draws_the_balance_at_bottom_left() {
        // ref: Board::DrawUICoinBank (7197-7222) -- x=57, y=599-IMAGE height
        let mut rec = Recorder::default();
        draw_coin_bank(&mut rec, 1000, 123, false, 0);
        assert!(rec
            .images
            .iter()
            .any(|(img, x, y)| img == IMAGE_COINBANK && *x == 57 && *y == 599 - 31));
        let (label, x, y) = rec
            .texts
            .iter()
            .find(|(t, _, _)| t == "$1230")
            .expect("the balance draws");
        assert_eq!(*x, 57 + 116 - 5 * 6, "right-aligned at +116");
        assert_eq!(*y, 599 - 31 + 24);

        // a zero fade count hides the plaque
        let mut rec = Recorder::default();
        draw_coin_bank(&mut rec, 0, 123, false, 0);
        assert!(rec.images.is_empty());
        assert!(rec.texts.is_empty());

        // ref: 7207-7210 -- the zen garden / Dave talks use 450 - board offset
        let mut rec = Recorder::default();
        draw_coin_bank(&mut rec, 1000, 5, true, 100);
        assert!(rec
            .images
            .iter()
            .any(|(img, x, _)| img == IMAGE_COINBANK && *x == 350));
    }
}
