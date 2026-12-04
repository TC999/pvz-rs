//! The award screen: the level-complete trophy, the Zombie Note pages, and the
//! help note the selector's help button opens.
//!
//! Clean-room rewrite of `AwardScreen` (Widget/AwardScreen.cpp) for the paths
//! this port reaches:
//!
//! * `AWARD_HELP_ZOMBIENOTE` — what the selector's help button shows
//!   (GameSelector.cpp:1217-1220). It is a paper note over the day lawn.
//! * `AWARD_FORLEVEL` — the level-end award: a trophy, a shovel, the almanac,
//!   the car keys, the taco, the watering can, the Zombie Note pages, and the
//!   plain "new plant" card every other level shows.
//! * the achievements reel (`mShowingAchievements`) is `AwardScreen::DrawAchievements`
//!   (599-624); it reuses the achievement table from `achievements`.
//!
//! The credit roll (`AWARD_CREDITS_ZOMBIENOTE`) needs `CreditScreen`, which is a
//! separate 79k-line-batch screen and stays out of this module; the type is
//! carried so the state machine can tell it apart.

use crate::widget::Canvas;
use pvz_core::enums::{AwardType, BackgroundType, SeedType};

/// ref: the note backdrop. // ref: AwardScreen.cpp:311-312
pub const IMAGE_ZOMBIE_NOTE: &str = "IMAGE_ZOMBIE_NOTE";
/// ref: 312 — the help note's text page
pub const IMAGE_ZOMBIE_NOTE_HELP: &str = "IMAGE_ZOMBIE_NOTE_HELP";
/// ref: 354 / 366 / 378 / 390 / 402 — the five story-note pages
pub const IMAGE_ZOMBIE_NOTE1: &str = "IMAGE_ZOMBIE_NOTE1";
pub const IMAGE_ZOMBIE_NOTE2: &str = "IMAGE_ZOMBIE_NOTE2";
pub const IMAGE_ZOMBIE_NOTE3: &str = "IMAGE_ZOMBIE_NOTE3";
pub const IMAGE_ZOMBIE_NOTE4: &str = "IMAGE_ZOMBIE_NOTE4";
pub const IMAGE_ZOMBIE_FINAL_NOTE: &str = "IMAGE_ZOMBIE_FINAL_NOTE";
/// ref: DrawBottom (268) — the trophy-background panel
pub const IMAGE_AWARDSCREEN_BACK: &str = "IMAGE_AWARDSCREEN_BACK";
/// ref: 342 / 348 / 360 / 372 / 384 / 396 — the award props
pub const IMAGE_TROPHY_HI_RES: &str = "IMAGE_TROPHY_HI_RES";
pub const IMAGE_SHOVEL_HI_RES: &str = "IMAGE_SHOVEL_HI_RES";
pub const IMAGE_ALMANAC: &str = "IMAGE_ALMANAC";
pub const IMAGE_CARKEYS: &str = "IMAGE_CARKEYS";
pub const IMAGE_TACO: &str = "IMAGE_TACO";
pub const IMAGE_WATERINGCAN: &str = "IMAGE_WATERINGCAN";
pub const IMAGE_SUNFLOWER_TROPHY: &str = "IMAGE_SUNFLOWER_TROPHY";
/// ref: 301 / 310 / 352 / 364 / 376 / 388 / 400 — the note backdrops
pub const IMAGE_BACKGROUND1: &str = "IMAGE_BACKGROUND1";
pub const IMAGE_BACKGROUND2: &str = "IMAGE_BACKGROUND2";
pub const IMAGE_BACKGROUND6BOSS: &str = "IMAGE_BACKGROUND6BOSS";
/// ref: DrawAwardSeed (285-287) — the big seed packet
pub const IMAGE_SEEDS: &str = "IMAGE_SEEDS";
pub const IMAGE_PACKET_PLANTS: &str = "IMAGE_PACKET_PLANTS";
/// ref: the two fonts the screen uses
pub const FONT_DWARVENTODCRAFT24: &str = "FONT_DWARVENTODCRAFT24";
pub const FONT_DWARVENTODCRAFT18YELLOW: &str = "FONT_DWARVENTODCRAFT18YELLOW";
pub const FONT_BRIANNETOD16: &str = "FONT_BRIANNETOD16";
pub const FONT_HOUSEOFTERROR28: &str = "FONT_HOUSEOFTERROR28";
pub const FONT_DWARVENTODCRAFT15: &str = "FONT_DWARVENTODCRAFT15";
pub const FONT_DWARVENTODCRAFT12: &str = "FONT_DWARVENTODCRAFT12";

/// ref: BOARD_WIDTH (ConstEnums.h) — the canvas the screen draws in
pub const BOARD_WIDTH: i32 = 800;
pub const BOARD_HEIGHT: i32 = 600;

/// ref: the fade-in length (AwardScreen.cpp:44)
pub const FADE_IN_TICKS: i32 = 180;

/// Which images the screen draws with.
/// // ref: the `mLoadedResourceNames` table (49-135)
pub fn scene_images(award: AwardType, level: i32, paper_note: bool) -> Vec<&'static str> {
    let mut ids = vec![IMAGE_AWARDSCREEN_BACK, IMAGE_SEEDS, IMAGE_PACKET_PLANTS];
    match award {
        AwardType::AwardCreditsZombienote => {
            ids.extend([IMAGE_BACKGROUND6BOSS, IMAGE_ZOMBIE_NOTE]);
        }
        AwardType::AwardHelpZombienote => {
            ids.extend([IMAGE_BACKGROUND1, IMAGE_ZOMBIE_NOTE, IMAGE_ZOMBIE_NOTE_HELP]);
        }
        _ => {
            // ref: 100-132 -- the adventure milestones pick their backdrop + page
            match level {
                10 => ids.extend([IMAGE_BACKGROUND1, IMAGE_ZOMBIE_NOTE, IMAGE_ZOMBIE_NOTE1]),
                20 => ids.extend([IMAGE_BACKGROUND2, IMAGE_ZOMBIE_NOTE, IMAGE_ZOMBIE_NOTE2]),
                30 => ids.extend([IMAGE_BACKGROUND1, IMAGE_ZOMBIE_NOTE, IMAGE_ZOMBIE_NOTE3]),
                40 => ids.extend([IMAGE_BACKGROUND2, IMAGE_ZOMBIE_NOTE, IMAGE_ZOMBIE_NOTE4]),
                50 => ids.extend([
                    IMAGE_BACKGROUND1,
                    IMAGE_ZOMBIE_NOTE,
                    IMAGE_ZOMBIE_FINAL_NOTE,
                ]),
                5 => ids.push(IMAGE_SHOVEL_HI_RES),
                15 => ids.push(IMAGE_ALMANAC),
                25 => ids.push(IMAGE_CARKEYS),
                35 => ids.push(IMAGE_TACO),
                45 => ids.push(IMAGE_WATERINGCAN),
                _ => {}
            }
        }
    }
    if paper_note {
        ids.push(IMAGE_ZOMBIE_NOTE);
    }
    ids
}

/// ref: `AwardScreen::IsPaperNote` (257-264) — the notes fade in over black and
/// stop the music, the other awards fade in over white.
pub fn is_paper_note(award: AwardType, level: i32) -> bool {
    if matches!(
        award,
        AwardType::AwardCreditsZombienote | AwardType::AwardHelpZombienote
    ) {
        return true;
    }
    matches!(level, 10 | 20 | 30 | 40 | 50)
}

/// ref: `PvzpAnimateCurve(180, 0, mFadeInCounter, 255, 0, CURVE_LINEAR)`
/// (420) — the black/white veil the screen opens with.
pub fn fade_alpha(fade_in_counter: i32) -> i32 {
    // the curve runs from 255 at counter 180 down to 0 at counter 0
    if fade_in_counter >= FADE_IN_TICKS {
        return 255;
    }
    if fade_in_counter <= 0 {
        return 0;
    }
    fade_in_counter * 255 / FADE_IN_TICKS
}

/// ref: `PvzpDrawStringWrapped`'s word wrap, used by the note text.
/// Returns the lines the text breaks into at `width` pixels.
pub fn wrap_text(canvas: &dyn Canvas, text: &str, width: i32) -> Vec<String> {
    let mut lines = Vec::new();
    let mut line = String::new();
    for word in text.split(' ') {
        let candidate = if line.is_empty() {
            word.to_string()
        } else {
            format!("{line} {word}")
        };
        if canvas.text_width(&candidate) <= width || line.is_empty() {
            line = candidate;
        } else {
            lines.push(std::mem::take(&mut line));
            line = word.to_string();
        }
    }
    if !line.is_empty() {
        lines.push(line);
    }
    lines
}

/// Draw one wrapped, centred block of text.
/// // ref: PvzpDrawStringWrapped + DS_ALIGN_CENTER_VERTICAL_MIDDLE
fn draw_wrapped_centered(
    canvas: &mut dyn Canvas,
    text: &str,
    rect: (i32, i32, i32, i32),
    font: &str,
    color: u32,
) {
    canvas.set_font(Some(font));
    let lines = wrap_text(canvas, text, rect.2);
    // ref: Graphics.cpp:1206 -- the box top plus `ascent - ascentPadding` is
    // the first baseline; `GetLineSpacing` is the gap to the next one
    let offset = canvas.wrapped_text_offset();
    let line_height = canvas.font_line_height();
    let total = lines.len() as i32 * line_height;
    let mut y = rect.1 + (rect.3 - total) / 2 + offset;
    for line in &lines {
        let width = canvas.text_width(line);
        canvas.draw_text(line, rect.0 + (rect.2 - width) / 2, y, color);
        y += line_height;
    }
    canvas.set_font(None);
}

/// Draw one centred string. // ref: PvzpDrawString(..., DS_ALIGN_CENTER)
fn draw_centered(
    canvas: &mut dyn Canvas,
    text: &str,
    center_x: i32,
    y: i32,
    font: &str,
    color: u32,
) {
    canvas.set_font(Some(font));
    let width = canvas.text_width(text);
    canvas.draw_text(text, center_x - width / 2, y, color);
    canvas.set_font(None);
}

/// ref: the title colour on the award panel (269)
pub const TITLE_COLOR: u32 = 0xFF_D5_9F_2B;
/// ref: the award-name colour (270)
pub const AWARD_COLOR: u32 = 0xFFFF_FFFF;
/// ref: the message colour (271)
pub const MESSAGE_COLOR: u32 = 0xFF_28_32_5A;
/// ref: the "found note" caption colour (355)
pub const FOUND_NOTE_COLOR: u32 = 0xFF_FF_C8_00;

/// ref: `AwardScreen::DrawBottom` (266-272)
pub fn draw_bottom(canvas: &mut dyn Canvas, title: &str, award: &str, message: &str) {
    canvas.draw_image(IMAGE_AWARDSCREEN_BACK, 0, 0);
    draw_centered(
        canvas,
        title,
        BOARD_WIDTH / 2,
        58,
        FONT_DWARVENTODCRAFT24,
        TITLE_COLOR,
    );
    draw_centered(
        canvas,
        award,
        BOARD_WIDTH / 2,
        326,
        FONT_DWARVENTODCRAFT18YELLOW,
        AWARD_COLOR,
    );
    draw_wrapped_centered(
        canvas,
        message,
        (285, 360, 230, 90),
        FONT_BRIANNETOD16,
        MESSAGE_COLOR,
    );
}

/// Draw one note page over its backdrop.
/// // ref: 350-356 / 362-368 / 374-380 / 386-392 / 398-404
fn draw_note_page(
    canvas: &mut dyn Canvas,
    background: &str,
    page: &str,
    page_x: i32,
    page_y: i32,
    caption: Option<&str>,
) {
    // ref: DrawImage(IMAGE_BACKGROUND1, -700, -300, 2800, 1200) — the backdrop
    // is stretched well past the canvas
    canvas.draw_image_rect(
        background,
        -700,
        -300,
        pvz_core::rect::Rect::new(0, 0, 2800, 1200),
    );
    canvas.draw_image(IMAGE_ZOMBIE_NOTE, 80, 80);
    canvas.draw_image(page, page_x, page_y);
    if let Some(text) = caption {
        draw_centered(
            canvas,
            text,
            BOARD_WIDTH / 2,
            70,
            FONT_DWARVENTODCRAFT24,
            FOUND_NOTE_COLOR,
        );
    }
}

/// The award a level hands out. // ref: DrawAwardSeed (274-288)
///
/// `level` is the profile level *before* the increment, matching
/// `GetAwardSeedForLevel(mPlayerInfo->GetLevel() - 1)`.
pub fn award_seed_for(level: i32) -> i32 {
    pvz_core::board::Board::award_seed_for_level(level - 1)
}

/// Draw the whole award screen.
///
/// `strings` resolves the localization keys the C++ passes through
/// `GetString`; the port passes them straight through so an untranslated build
/// shows the bracketed keys exactly like the C++ does.
pub fn draw_award(
    canvas: &mut dyn Canvas,
    award: AwardType,
    level: i32,
    fade_in_counter: i32,
    strings: &dyn Fn(&str, &str) -> String,
) {
    let paper_note = is_paper_note(award, level);

    match award {
        // ref: 308-313 -- the help note the selector opens
        AwardType::AwardHelpZombienote => {
            canvas.draw_image_rect(
                IMAGE_BACKGROUND1,
                -700,
                -300,
                pvz_core::rect::Rect::new(0, 0, 2800, 1200),
            );
            canvas.draw_image(IMAGE_ZOMBIE_NOTE, 80, 80);
            canvas.draw_image(IMAGE_ZOMBIE_NOTE_HELP, 131, 132);
        }
        // ref: 297-307 -- the credit roll's note (the roll itself is CreditScreen)
        AwardType::AwardCreditsZombienote => {
            canvas.draw_image_tinted(IMAGE_BACKGROUND6BOSS, -900, -400, [0.49, 0.78, 1.0], 1.0);
            canvas.fill_rect(
                pvz_core::rect::Rect::new(0, 525, BOARD_WIDTH, BOARD_HEIGHT),
                0x40_00_00_00,
            );
            canvas.draw_image(IMAGE_ZOMBIE_NOTE, 75, 60);
        }
        _ => draw_level_award(canvas, level, strings),
    }

    // ref: 420-422 -- the opening veil
    let alpha = fade_alpha(fade_in_counter);
    if alpha > 0 {
        let veil = if paper_note { 0x0000_0000 } else { 0x00FF_FFFF };
        canvas.fill_rect(
            pvz_core::rect::Rect::new(0, 0, BOARD_WIDTH, BOARD_HEIGHT),
            veil | ((alpha as u32) << 24),
        );
    }
}

/// The adventure / trophy half of the screen. // ref: 314-413
fn draw_level_award(canvas: &mut dyn Canvas, level: i32, strings: &dyn Fn(&str, &str) -> String) {
    let s = |key: &str| strings(key, key);
    match level {
        5 => {
            // ref: 345-349
            draw_bottom(
                canvas,
                &s("[GOT_SHOVEL]"),
                &s("[SHOVEL]"),
                &s("[SHOVEL_DESCRIPTION]"),
            );
            canvas.draw_image(IMAGE_SHOVEL_HI_RES, BOARD_WIDTH / 2 - 60, 137);
        }
        10 => draw_note_page(
            canvas,
            IMAGE_BACKGROUND1,
            IMAGE_ZOMBIE_NOTE1,
            131,
            132,
            Some(&s("[FOUND_NOTE]")),
        ),
        15 => {
            // ref: 357-361
            draw_bottom(
                canvas,
                &s("[FOUND_SUBURBAN_ALMANAC]"),
                &s("[SUBURBAN_ALMANAC]"),
                &s("[SUBURBAN_ALMANAC_DESCRIPTION]"),
            );
            canvas.draw_image(IMAGE_ALMANAC, BOARD_WIDTH / 2 - 80, 160);
        }
        20 => draw_note_page(
            canvas,
            IMAGE_BACKGROUND2,
            IMAGE_ZOMBIE_NOTE2,
            133,
            127,
            Some(&s("[FOUND_NOTE]")),
        ),
        25 => {
            // ref: 369-373
            draw_bottom(
                canvas,
                &s("[FOUND_KEYS]"),
                &s("[KEYS]"),
                &s("[KEYS_DESCRIPTION]"),
            );
            canvas.draw_image(IMAGE_CARKEYS, BOARD_WIDTH / 2 - 70, 160);
        }
        30 => draw_note_page(
            canvas,
            IMAGE_BACKGROUND1,
            IMAGE_ZOMBIE_NOTE3,
            120,
            117,
            Some(&s("[FOUND_NOTE]")),
        ),
        35 => {
            // ref: 381-385
            draw_bottom(
                canvas,
                &s("[FOUND_TACO]"),
                &s("[TACO]"),
                &s("[TACO_DESCRIPTION]"),
            );
            canvas.draw_image(IMAGE_TACO, BOARD_WIDTH / 2 - 70, 160);
        }
        40 => draw_note_page(
            canvas,
            IMAGE_BACKGROUND2,
            IMAGE_ZOMBIE_NOTE4,
            102,
            117,
            Some(&s("[FOUND_NOTE]")),
        ),
        45 => {
            // ref: 393-397
            draw_bottom(
                canvas,
                &s("[FOUND_WATERING_CAN]"),
                &s("[WATERING_CAN]"),
                &s("[WATERING_CAN_DESCRIPTION]"),
            );
            canvas.draw_image(IMAGE_WATERINGCAN, BOARD_WIDTH / 2 - 70, 160);
        }
        50 => draw_note_page(
            canvas,
            IMAGE_BACKGROUND1,
            IMAGE_ZOMBIE_FINAL_NOTE,
            114,
            138,
            Some(&s("[FOUND_NOTE]")),
        ),
        1 => {
            // ref: 405-409 -- finishing the adventure
            draw_bottom(
                canvas,
                &s("[WIN_MESSAGE1]"),
                &s("[SILVER_SUNFLOWER_TROPHY]"),
                &s("[WIN_MESSAGE2]"),
            );
            canvas.draw_image_cel_scaled(
                IMAGE_SUNFLOWER_TROPHY,
                325.0,
                65.0,
                0,
                0.7,
                0.7,
                [1.0, 1.0, 1.0],
            );
        }
        _ => draw_award_seed(canvas, level, strings),
    }
}

/// ref: `Plant::GetNameString` (Plant.cpp:5037-5052) — the localized name key.
pub fn plant_name_key(seed: SeedType) -> String {
    match pvz_core::plant_table::plant_def(seed) {
        Some(def) => format!("[{}]", def.name),
        None => "[UNKNOWN]".to_string(),
    }
}

/// ref: `Plant::GetToolTip` (Plant.cpp:5054-5059)
pub fn plant_tooltip_key(seed: SeedType) -> String {
    match pvz_core::plant_table::plant_def(seed) {
        Some(def) => format!("[{}_TOOLTIP]", def.name),
        None => "[UNKNOWN_TOOLTIP]".to_string(),
    }
}

/// ref: `DrawAwardSeed` (274-288) — the "new plant" card every other level shows.
fn draw_award_seed(canvas: &mut dyn Canvas, level: i32, strings: &dyn Fn(&str, &str) -> String) {
    let seed_index = award_seed_for(level);
    let seed = SeedType::try_from(seed_index).unwrap_or(SeedType::SeedNone);
    let name_key = plant_name_key(seed);
    let tooltip_key = plant_tooltip_key(seed);
    let name = strings(&name_key, &name_key);
    let tooltip = strings(&tooltip_key, &tooltip_key);
    let title = strings("[NEW_PLANT]", "[NEW_PLANT]");
    draw_bottom(canvas, &title, &name, &tooltip);
    // ref: 285-287 -- the packet draws at 2x around (350, 129)
    crate::draw_packet::draw_seed_packet(
        canvas,
        350.0,
        129.0,
        seed,
        SeedType::SeedNone,
        0.0,
        255,
        false,
        2.0,
    );
}

/// Which background a note page sits on, for the asset preload.
/// // ref: 100-132
pub fn note_background(level: i32) -> Option<&'static str> {
    match level {
        10 | 30 | 50 => Some(IMAGE_BACKGROUND1),
        20 | 40 => Some(IMAGE_BACKGROUND2),
        _ => None,
    }
}

/// The backdrop a background type names, for the credit note.
/// // ref: 301
pub fn credits_background() -> &'static str {
    IMAGE_BACKGROUND6BOSS
}

/// The background enum the note path would load, so the app can reuse its own
/// loader.
pub fn note_background_type(level: i32) -> Option<BackgroundType> {
    match level {
        10 | 30 | 50 => Some(BackgroundType::Background1Day),
        20 | 40 => Some(BackgroundType::Background2Night),
        _ => None,
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Recorder {
        pub images: Vec<(String, i32, i32)>,
        pub rects: Vec<(String, i32, i32, i32, i32)>,
        pub texts: Vec<(String, i32, i32)>,
        pub fills: Vec<(i32, i32, i32, i32, u32)>,
    }

    impl Canvas for Recorder {
        fn fill_rect(&mut self, r: pvz_core::rect::Rect, c: u32) {
            self.fills.push((r.x, r.y, r.width, r.height, c));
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
        fn draw_image_rect(&mut self, img: &str, x: i32, y: i32, src: pvz_core::rect::Rect) {
            self.rects
                .push((img.to_string(), x, y, src.width, src.height));
        }
        fn draw_image_cel_scaled(
            &mut self,
            img: &str,
            x: f32,
            y: f32,
            _cel: i32,
            _sx: f32,
            _sy: f32,
            _tint: [f32; 3],
        ) {
            self.images.push((img.to_string(), x as i32, y as i32));
        }
        fn set_font(&mut self, _f: Option<&str>) {}
    }

    fn pass_through(key: &str, default: &str) -> String {
        if default.is_empty() {
            key.to_string()
        } else {
            default.to_string()
        }
    }

    #[test]
    fn the_help_note_is_a_paper_note() {
        // ref: 257-264
        assert!(is_paper_note(AwardType::AwardHelpZombienote, 1));
        assert!(is_paper_note(AwardType::AwardCreditsZombienote, 1));
        // the story notes are paper too
        for level in [10, 20, 30, 40, 50] {
            assert!(
                is_paper_note(AwardType::AwardForlevel, level),
                "level {level}"
            );
        }
        assert!(!is_paper_note(AwardType::AwardForlevel, 5));
        assert!(!is_paper_note(AwardType::AwardForlevel, 15));
    }

    #[test]
    fn the_help_note_draws_the_lawn_and_both_note_pages() {
        // ref: 308-313
        let mut canvas = Recorder::default();
        draw_award(
            &mut canvas,
            AwardType::AwardHelpZombienote,
            1,
            0,
            &pass_through,
        );
        let images: Vec<&str> = canvas.images.iter().map(|(i, _, _)| i.as_str()).collect();
        assert!(images.contains(&IMAGE_ZOMBIE_NOTE));
        assert!(images.contains(&IMAGE_ZOMBIE_NOTE_HELP));
        // the backdrop is drawn stretched well past the canvas
        assert!(canvas
            .rects
            .iter()
            .any(|(i, _, _, w, h)| i == IMAGE_BACKGROUND1 && *w == 2800 && *h == 1200));
    }

    #[test]
    fn the_fade_veil_covers_the_screen_while_it_runs() {
        // ref: 420-422
        let mut canvas = Recorder::default();
        draw_award(
            &mut canvas,
            AwardType::AwardHelpZombienote,
            1,
            FADE_IN_TICKS,
            &pass_through,
        );
        let veil = canvas.fills.last().expect("the veil");
        assert_eq!(veil.4 >> 24, 255, "fully opaque at the start");
        assert_eq!(veil.4 & 0x00FF_FFFF, 0, "black for a paper note");

        let mut canvas = Recorder::default();
        draw_award(&mut canvas, AwardType::AwardForlevel, 5, 0, &pass_through);
        assert!(canvas.fills.is_empty(), "no veil once the fade is done");
    }

    #[test]
    fn a_trophy_level_draws_the_award_panel_and_the_prop() {
        // ref: 345-349
        let mut canvas = Recorder::default();
        draw_award(&mut canvas, AwardType::AwardForlevel, 5, 0, &pass_through);
        let images: Vec<&str> = canvas.images.iter().map(|(i, _, _)| i.as_str()).collect();
        assert!(images.contains(&IMAGE_AWARDSCREEN_BACK));
        assert!(images.contains(&IMAGE_SHOVEL_HI_RES));
        assert!(canvas.texts.iter().any(|(t, _, _)| t == "[GOT_SHOVEL]"));
    }

    #[test]
    fn the_story_levels_draw_their_note_pages() {
        // ref: 350-404
        for (level, page, bg) in [
            (10, IMAGE_ZOMBIE_NOTE1, IMAGE_BACKGROUND1),
            (20, IMAGE_ZOMBIE_NOTE2, IMAGE_BACKGROUND2),
            (30, IMAGE_ZOMBIE_NOTE3, IMAGE_BACKGROUND1),
            (40, IMAGE_ZOMBIE_NOTE4, IMAGE_BACKGROUND2),
            (50, IMAGE_ZOMBIE_FINAL_NOTE, IMAGE_BACKGROUND1),
        ] {
            let mut canvas = Recorder::default();
            draw_award(
                &mut canvas,
                AwardType::AwardForlevel,
                level,
                0,
                &pass_through,
            );
            let images: Vec<&str> = canvas.images.iter().map(|(i, _, _)| i.as_str()).collect();
            assert!(images.contains(&IMAGE_ZOMBIE_NOTE), "level {level}");
            assert!(images.contains(&page), "level {level} page");
            assert!(
                canvas.rects.iter().any(|(i, _, _, _, _)| i == bg),
                "level {level} backdrop"
            );
            assert!(canvas.texts.iter().any(|(t, _, _)| t == "[FOUND_NOTE]"));
        }
    }

    #[test]
    fn a_plain_level_draws_the_new_plant_card() {
        // ref: 410-413
        let mut canvas = Recorder::default();
        draw_award(&mut canvas, AwardType::AwardForlevel, 2, 0, &pass_through);
        assert!(canvas.texts.iter().any(|(t, _, _)| t == "[NEW_PLANT]"));
        // level 2 awards the second seed: the sunflower
        assert!(canvas.texts.iter().any(|(t, _, _)| t == "[SUNFLOWER]"));
        assert!(canvas
            .texts
            .iter()
            .any(|(t, _, _)| t == "[SUNFLOWER_TOOLTIP]"));
    }

    #[test]
    fn the_award_seed_follows_the_cpp_curve() {
        // ref: GetAwardSeedForLevel
        // level 2 -> area 1, sub 2 -> seed index 2 - 1 = 1 (sunflower)
        assert_eq!(award_seed_for(2), 1);
        // level 5 -> sub 5 -> -1 -> 4 (potato mine)
        assert_eq!(award_seed_for(5), 4);
        // level 10 -> sub 10 -> -2 -> 8
        assert_eq!(award_seed_for(10), 8);
        // past the cap the award pins at 40
        assert_eq!(award_seed_for(60), 40);
    }

    #[test]
    fn the_help_note_preloads_its_two_images() {
        let ids = scene_images(AwardType::AwardHelpZombienote, 1, true);
        assert!(ids.contains(&IMAGE_BACKGROUND1));
        assert!(ids.contains(&IMAGE_ZOMBIE_NOTE));
        assert!(ids.contains(&IMAGE_ZOMBIE_NOTE_HELP));
    }

    #[test]
    fn word_wrap_breaks_on_spaces_within_the_width() {
        let canvas = Recorder::default();
        // 6 px per char: "aaaa bbbb" is 54 px wide, so a 30 px box fits one word
        let lines = wrap_text(&canvas, "aaaa bbbb", 30);
        assert_eq!(lines, vec!["aaaa".to_string(), "bbbb".to_string()]);
        // a wide box keeps it on one line
        let lines = wrap_text(&canvas, "aaaa bbbb", 300);
        assert_eq!(lines, vec!["aaaa bbbb".to_string()]);
    }

    #[test]
    fn the_fade_curve_is_linear_from_180_to_0() {
        assert_eq!(fade_alpha(180), 255);
        assert_eq!(fade_alpha(0), 0);
        assert_eq!(fade_alpha(90), 127);
        assert_eq!(fade_alpha(-5), 0);
        assert_eq!(fade_alpha(500), 255);
    }

    #[test]
    fn the_note_backgrounds_match_the_level_table() {
        assert_eq!(note_background(10), Some(IMAGE_BACKGROUND1));
        assert_eq!(note_background(20), Some(IMAGE_BACKGROUND2));
        assert_eq!(note_background(30), Some(IMAGE_BACKGROUND1));
        assert_eq!(note_background(40), Some(IMAGE_BACKGROUND2));
        assert_eq!(note_background(50), Some(IMAGE_BACKGROUND1));
        assert_eq!(note_background(7), None);
        assert_eq!(credits_background(), IMAGE_BACKGROUND6BOSS);
    }
}
