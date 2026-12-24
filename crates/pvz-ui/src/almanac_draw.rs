//! The Suburban Almanac drawing.
//!
//! Clean-room rewrite of `AlmanacDialog::Draw / DrawIndex / DrawPlants /
//! DrawZombies` (AlmanacDialog.cpp:257-520). The showcase entities (a live
//! Plant/Zombie) are drawn through the Canvas showcase hooks the app installs;
//! the UI only decides which entity and where.

use crate::almanac::{
    almanac_zombie_at, plant_card_text, plant_ground_for, plant_showcase_position, seed_hit_test,
    seed_position, zombie_card_title, zombie_description_kind, zombie_ground_for, zombie_hit_test,
    zombie_is_shown, zombie_position, zombie_showcase_draws_shadow, zombie_showcase_offset,
    AlmanacContext, AlmanacDialog, AlmanacPage, PlantGround, Recharge, ZombieDescription,
    ALMANAC_INDEXPLANT_POSITION, ALMANAC_INDEXZOMBIE_POSITION, ALMANAC_ZOMBIE_POSITION,
    NUM_ALMANAC_SEEDS, NUM_ALMANAC_ZOMBIES,
};
use crate::draw_packet::draw_seed_packet;
use crate::widget::Canvas;
use pvz_core::enums::{SeedType, ZombieType};

/// ref: the Sexy::IMAGE_* globals the almanac names
pub const IMAGE_ALMANAC_INDEXBACK: &str = "IMAGE_ALMANAC_INDEXBACK";
pub const IMAGE_ALMANAC_PLANTBACK: &str = "IMAGE_ALMANAC_PLANTBACK";
pub const IMAGE_ALMANAC_ZOMBIEBACK: &str = "IMAGE_ALMANAC_ZOMBIEBACK";
pub const IMAGE_ALMANAC_GROUNDDAY: &str = "IMAGE_ALMANAC_GROUNDDAY";
pub const IMAGE_ALMANAC_GROUNDNIGHT: &str = "IMAGE_ALMANAC_GROUNDNIGHT";
pub const IMAGE_ALMANAC_GROUNDROOF: &str = "IMAGE_ALMANAC_GROUNDROOF";
pub const IMAGE_ALMANAC_GROUNDPOOL: &str = "IMAGE_ALMANAC_GROUNDPOOL";
pub const IMAGE_ALMANAC_GROUNDNIGHTPOOL: &str = "IMAGE_ALMANAC_GROUNDNIGHTPOOL";
pub const IMAGE_ALMANAC_GROUNDICE: &str = "IMAGE_ALMANAC_GROUNDICE";
pub const IMAGE_ALMANAC_PLANTCARD: &str = "IMAGE_ALMANAC_PLANTCARD";
pub const IMAGE_ALMANAC_ZOMBIECARD: &str = "IMAGE_ALMANAC_ZOMBIECARD";
pub const IMAGE_ALMANAC_ZOMBIEBLANK: &str = "IMAGE_ALMANAC_ZOMBIEBLANK";
pub const IMAGE_ALMANAC_ZOMBIEWINDOW: &str = "IMAGE_ALMANAC_ZOMBIEWINDOW";
pub const IMAGE_ALMANAC_ZOMBIEWINDOW2: &str = "IMAGE_ALMANAC_ZOMBIEWINDOW2";
pub const IMAGE_ALMANAC_IMITATER: &str = "IMAGE_ALMANAC_IMITATER";
pub const IMAGE_SEEDPACKETFLASH: &str = "IMAGE_SEEDPACKETFLASH";

pub const FONT_HOUSEOFTERROR28: &str = "FONT_HOUSEOFTERROR28";
pub const FONT_HOUSEOFTERROR20: &str = "FONT_HOUSEOFTERROR20";
pub const FONT_DWARVENTODCRAFT24: &str = "FONT_DWARVENTODCRAFT24";
pub const FONT_DWARVENTODCRAFT18YELLOW: &str = "FONT_DWARVENTODCRAFT18YELLOW";
pub const FONT_DWARVENTODCRAFT18GREENINSET: &str = "FONT_DWARVENTODCRAFT18GREENINSET";
pub const FONT_BRIANNETOD12: &str = "FONT_BRIANNETOD12";

/// The header/title line of a page. // ref: 260 / 279 / 359
fn page_title(page: AlmanacPage) -> (&'static str, &'static str, i32, u32) {
    match page {
        // (text, font, y, colour)
        AlmanacPage::AlmanacPageIndex => (
            "[SUBURBAN_ALMANAC_INDEX]",
            FONT_HOUSEOFTERROR28,
            60,
            0xFF_DC_DC_DC,
        ),
        AlmanacPage::AlmanacPagePlants => (
            "[SUBURBAN_ALMANAC_PLANTS]",
            FONT_HOUSEOFTERROR20,
            48,
            0xFF_D5_9F_2B,
        ),
        AlmanacPage::AlmanacPageZombies => (
            "[SUBURBAN_ALMANAC_ZOMBIES]",
            FONT_DWARVENTODCRAFT24,
            54,
            0xFF_00_C4_00,
        ),
    }
}

/// The ground backdrop id for the plant page. // ref: 303-325
fn ground_image(ground: PlantGround) -> &'static str {
    match ground {
        PlantGround::Pool { night: true } => IMAGE_ALMANAC_GROUNDNIGHTPOOL,
        PlantGround::Pool { night: false } => IMAGE_ALMANAC_GROUNDPOOL,
        PlantGround::Night => IMAGE_ALMANAC_GROUNDNIGHT,
        PlantGround::Roof => IMAGE_ALMANAC_GROUNDROOF,
        PlantGround::Day => IMAGE_ALMANAC_GROUNDDAY,
    }
}

/// ref: DrawZombies 436-437 -- the zombie page's ground backdrop.
fn zombie_ground_image(zombie: ZombieType) -> &'static str {
    if zombie_ground_for(zombie) {
        IMAGE_ALMANAC_GROUNDICE
    } else {
        IMAGE_ALMANAC_GROUNDDAY
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum TextAlign {
    Left,
    Right,
}

/// ref: Sexy::IsOpeningPunctuation (Common.h:308-321) -- opening
/// punctuation must not sit at the end of a line.
fn is_opening_punctuation(ch: char) -> bool {
    matches!(
        ch,
        '〈' | '《'
            | '「'
            | '『'
            | '【'
            | '〔'
            | '〖'
            | '〘'
            | '〚'
            | '（'
            | '［'
            | '｛'
            | '‘'
            | '‚'
            | '‛'
            | '“'
    )
}

/// ref: Sexy::IsClosingPunctuation (Common.h:324-341) -- closing
/// punctuation must not sit at the start of a line.
fn is_closing_punctuation(ch: char) -> bool {
    matches!(
        ch,
        '〉' | '》'
            | '」'
            | '』'
            | '】'
            | '〕'
            | '〗'
            | '〙'
            | '〛'
            | '）'
            | '］'
            | '｝'
            | '’'
            | '”'
            | '、'
            | '。'
            | '，'
            | '．'
            | '！'
            | '？'
            | '：'
            | '；'
    )
}

/// ref: Sexy::IsAutoBreakChar (Common.h:344-361) -- the non-ASCII ranges a
/// line may break before.
fn is_auto_break_char(ch: char) -> bool {
    let value = ch as u32;
    value >= 0x80
        && ((0x2018..=0x201D).contains(&value)
            || (0x2600..=0x27BF).contains(&value)
            || (0x3000..=0x303F).contains(&value)
            || (0x3040..=0x309F).contains(&value)
            || (0x30A0..=0x30FF).contains(&value)
            || (0x3400..=0x4DBF).contains(&value)
            || (0x4E00..=0x9FFF).contains(&value)
            || (0xAC00..=0xD7AF).contains(&value)
            || (0xF900..=0xFAFF).contains(&value)
            || (0xFE30..=0xFE4F).contains(&value)
            || (0xFF01..=0xFF60).contains(&value)
            || (0x1F300..=0x1FAFF).contains(&value)
            || (0x20000..=0x2FA1F).contains(&value))
}

/// The advance of one glyph in the active font. The bitmap font measures a
/// string as the sum of its glyph widths (ImageFont::StringWidth), so one
/// character's width is independent of its neighbours.
fn glyph_width(canvas: &dyn Canvas, ch: char) -> i32 {
    let mut buffer = [0u8; 4];
    canvas.text_width(ch.encode_utf8(&mut buffer))
}

/// Draw one wrapped line of cells. Consecutive same-colour cells are drawn as
/// one string so kerning-free runs keep their exact advance.
#[allow(clippy::too_many_arguments)]
fn draw_line_cells(
    canvas: &mut dyn Canvas,
    cells: &[(char, u32)],
    start: usize,
    end: usize,
    left: i32,
    y: i32,
    width: i32,
    align: TextAlign,
) {
    if start >= end {
        return;
    }
    let line_width: i32 = cells[start..end]
        .iter()
        .map(|(ch, _)| glyph_width(canvas, *ch))
        .sum();
    let mut pen_x = match align {
        TextAlign::Left => left,
        TextAlign::Right => (left + width - line_width).max(left),
    };
    let mut i = start;
    while i < end {
        let color = cells[i].1;
        let mut segment = String::new();
        let mut j = i;
        while j < end && cells[j].1 == color {
            segment.push(cells[j].0);
            j += 1;
        }
        canvas.draw_text(&segment, pen_x, y, color);
        pen_x += canvas.text_width(&segment);
        i = j;
    }
}

/// Draw a localized string with its `{FORMAT}` control codes, wrapped into
/// `width` pixels.
///
/// // ref: PvzpDrawStringWrapped / PvzpWriteString (PvzpStringFile.cpp:227-298,
/// 311-500) -- a line breaks at spaces, before a CJK auto-break character
/// (never after opening punctuation or before closing punctuation), at a
/// literal newline, and -- when a too-long run has no break point -- by
/// force at the current character, always keeping at least one character on
/// the line. The old space-only walk let a Chinese description (which has no
/// spaces) run straight past the card.
#[allow(clippy::too_many_arguments)]
fn draw_formatted_block(
    canvas: &mut dyn Canvas,
    text: &str,
    left: i32,
    top: i32,
    width: i32,
    font: &str,
    line_height: i32,
    default_color: u32,
    align: TextAlign,
) {
    let runs = crate::string_format::parse_runs(text, default_color);
    canvas.set_font(Some(font));
    let cells: Vec<(char, u32)> = runs
        .iter()
        .flat_map(|run| {
            let color = run.color;
            run.text
                .chars()
                .filter(|ch| *ch != '\r')
                .map(move |ch| (ch, color))
        })
        .collect();
    let mut pen_y = top;
    let mut line_start = 0usize;
    // ref: aBreakDrawLen / aBreakResumePos / aBreakSkipSpaces
    let mut break_point: Option<(usize, usize, bool)> = None;
    let mut line_width = 0i32;
    let mut prev_char = '\0';
    let mut i = 0usize;
    while i < cells.len() {
        let (ch, _) = cells[i];
        if ch == '\n' {
            draw_line_cells(canvas, &cells, line_start, i, left, pen_y, width, align);
            pen_y += line_height;
            i += 1;
            line_start = i;
            break_point = None;
            line_width = 0;
            prev_char = '\0';
            continue;
        }
        if ch == ' ' {
            break_point = Some((i, i + 1, true));
        } else if is_auto_break_char(ch)
            && !is_closing_punctuation(ch)
            && i > line_start
            && !is_opening_punctuation(prev_char)
        {
            break_point = Some((i, i, false));
        }
        line_width += glyph_width(canvas, ch);
        prev_char = ch;
        if line_width > width {
            match break_point {
                Some((end, resume, skip_spaces)) => {
                    draw_line_cells(canvas, &cells, line_start, end, left, pen_y, width, align);
                    let mut next = resume;
                    if skip_spaces {
                        while next < cells.len() && cells[next].0 == ' ' {
                            next += 1;
                        }
                    }
                    pen_y += line_height;
                    i = next;
                    line_start = i;
                }
                None => {
                    // no break point: force break, keeping at least one char
                    let mut draw_end = i;
                    if draw_end <= line_start {
                        draw_end = i + 1;
                    }
                    draw_line_cells(
                        canvas, &cells, line_start, draw_end, left, pen_y, width, align,
                    );
                    pen_y += line_height;
                    i = draw_end;
                    line_start = i;
                }
            }
            break_point = None;
            line_width = 0;
            prev_char = '\0';
            continue;
        }
        i += 1;
    }
    if line_start < cells.len() {
        draw_line_cells(
            canvas,
            &cells,
            line_start,
            cells.len(),
            left,
            pen_y,
            width,
            align,
        );
    }
    canvas.set_font(None);
}

/// Draw one almanac button. // ref: GameButton::Draw (138-219)
fn draw_button(
    canvas: &mut dyn Canvas,
    button: &crate::almanac::AlmanacButtonState,
    translate: &dyn Fn(&str) -> String,
) {
    if button.no_draw {
        return;
    }
    let label = translate(&format!("[{}]", button.label));
    if button.draw_stone_button {
        crate::dialog::draw_stone_plate(
            canvas,
            pvz_core::rect::Rect::new(button.x, button.y, button.width, button.height),
            &label,
            button.is_button_down(),
            button.is_over,
            crate::dialog::DialogArt::SHIPPED,
        );
        return;
    }
    let is_down = button.is_button_down();
    let (shift_x, shift_y) = if is_down { (1, 1) } else { (0, 0) };
    if let Some(image) = button.paint() {
        canvas.draw_image(image, button.x + shift_x, button.y + shift_y);
    }
    if !label.is_empty() && !button.font.is_empty() {
        canvas.set_font(Some(button.font));
        let text_width = canvas.text_width(&label);
        let ascent = canvas.font_ascent();
        let mut x = button.x + button.text_offset.0 + (button.width - text_width) / 2;
        let mut y = button.y + button.text_offset.1 + (button.height - ascent / 6 + ascent - 1) / 2;
        if is_down {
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
    if (button.is_over || is_down) && button.over_overlay_image.is_some() {
        if let Some(overlay) = button.over_overlay_image {
            canvas.draw_image_additive(overlay, button.x, button.y);
        }
    }
}

/// Draw one almanac frame.
///
/// // ref: AlmanacDialog::Draw (497-520) -- the three pages, then the four
/// buttons.
pub fn draw_almanac(
    canvas: &mut dyn Canvas,
    dialog: &AlmanacDialog,
    ctx: &dyn AlmanacContext,
    translate: &dyn Fn(&str) -> String,
) {
    let (title_key, font, title_y, colour) = page_title(dialog.open_page);
    let title = translate(title_key);
    let title = title.as_str();
    let (mouse_x, mouse_y) = dialog.pointer;
    match dialog.open_page {
        AlmanacPage::AlmanacPageIndex => {
            // ref: 257-274
            canvas.draw_image(IMAGE_ALMANAC_INDEXBACK, 0, 0);
            canvas.set_font(Some(font));
            let w = canvas.text_width(title);
            canvas.draw_text(title, 400 - w / 2, title_y, colour);
            canvas.set_font(None);
            // the index page's sunflower and plain zombie
            canvas.draw_plant_showcase(
                SeedType::SeedSunflower,
                ALMANAC_INDEXPLANT_POSITION.0 as f32,
                ALMANAC_INDEXPLANT_POSITION.1 as f32,
            );
            canvas.draw_zombie_showcase(
                ZombieType::ZombieNormal,
                ALMANAC_INDEXZOMBIE_POSITION.0,
                ALMANAC_INDEXZOMBIE_POSITION.1,
                (0.0, 0.0),
                false,
            );
        }
        AlmanacPage::AlmanacPagePlants => {
            // ref: 276-354
            canvas.draw_image(IMAGE_ALMANAC_PLANTBACK, 0, 0);
            canvas.set_font(Some(font));
            let w = canvas.text_width(title);
            canvas.draw_text(title, 400 - w / 2, title_y, colour);
            canvas.set_font(None);

            // ref: 281-301 -- the owned-seed packet grid
            let mouse_on = seed_hit_test(
                ctx,
                dialog.open_page,
                dialog.mouse_visible,
                mouse_x,
                mouse_y,
            );
            for value in 0..NUM_ALMANAC_SEEDS {
                let seed = SeedType::try_from(value).unwrap_or(SeedType::SeedNone);
                if seed == SeedType::SeedNone || !ctx.has_seed_type(seed) {
                    continue;
                }
                let (x, y) = seed_position(seed);
                if seed == SeedType::SeedImitater {
                    // ref: 288-293 -- the hovered Imitater paints a second copy
                    if seed == mouse_on {
                        canvas.draw_image(IMAGE_ALMANAC_IMITATER, x, y);
                    }
                    canvas.draw_image(IMAGE_ALMANAC_IMITATER, x, y);
                } else {
                    draw_seed_packet(
                        canvas,
                        x as f32,
                        y as f32,
                        seed,
                        SeedType::SeedNone,
                        0.0,
                        255,
                        true,
                        1.0,
                    );
                    // ref: 297-298 -- the hover flash
                    if seed == mouse_on {
                        canvas.draw_image(IMAGE_SEEDPACKETFLASH, x, y);
                    }
                }
            }

            // ref: 303-325 -- the ground under the showcase plant
            let ground = ground_image(plant_ground_for(dialog.selected_seed));
            canvas.draw_image(ground, 521, 107);
            // ref: 327-332 -- the live showcase plant
            let (px, py) = plant_showcase_position(dialog.selected_seed);
            canvas.draw_plant_showcase(dialog.selected_seed, px, py);

            // ref: 334 -- the plant card
            canvas.draw_image(IMAGE_ALMANAC_PLANTCARD, 459, 86);
            if let Some(card) = plant_card_text(dialog.selected_seed) {
                // ref: 338 -- the name, centred at 617
                let name = translate(&card.name_key);
                canvas.set_font(Some(FONT_DWARVENTODCRAFT18YELLOW));
                let w = canvas.text_width(&name);
                canvas.draw_text(&name, 617 - w / 2, 288, 0xFF_FF_FF_FF);
                canvas.set_font(None);
                // ref: 339 -- the description block, wrapped into the card's
                // 258x230 text box
                let description = translate(&card.description_key);
                draw_formatted_block(
                    canvas,
                    &description,
                    485,
                    309,
                    258,
                    FONT_BRIANNETOD12,
                    14,
                    0xFF_28_32_5A,
                    TextAlign::Left,
                );
                // ref: 341-353 -- the cost / recharge lines (hidden on Imitater)
                if let Some(cost) = card.cost {
                    let cost_label = translate("[COST]");
                    let cost_text = format!("{{KEYWORD}}{cost_label}:{{STAT}} {cost}");
                    draw_formatted_block(
                        canvas,
                        &cost_text,
                        485,
                        520,
                        134,
                        FONT_BRIANNETOD12,
                        14,
                        0xFF_FF_FF_FF,
                        TextAlign::Left,
                    );
                    let wait_key = match card.recharge {
                        Recharge::Short => "[WAIT_TIME_SHORT]",
                        Recharge::Long => "[WAIT_TIME_LONG]",
                        Recharge::VeryLong => "[WAIT_TIME_VERY_LONG]",
                    };
                    let wait = translate(wait_key);
                    let wait_label = translate("[WAIT_TIME]");
                    let recharge_text = format!("{{KEYWORD}}{wait_label}: {{STAT}}{wait}");
                    draw_formatted_block(
                        canvas,
                        &recharge_text,
                        600,
                        520,
                        139,
                        FONT_BRIANNETOD12,
                        14,
                        0xFF_28_32_5A,
                        TextAlign::Right,
                    );
                }
            }
        }
        AlmanacPage::AlmanacPageZombies => {
            // ref: 356-495
            canvas.draw_image(IMAGE_ALMANAC_ZOMBIEBACK, 0, 0);
            canvas.set_font(Some(font));
            let w = canvas.text_width(title);
            canvas.draw_text(title, 400 - w / 2, title_y, colour);
            canvas.set_font(None);

            // ref: 361-434 -- the 26 windows
            let mouse_on = zombie_hit_test(
                ctx,
                dialog.open_page,
                dialog.mouse_visible,
                mouse_x,
                mouse_y,
            );
            for index in 0..NUM_ALMANAC_ZOMBIES {
                let zombie = almanac_zombie_at(index);
                if zombie == ZombieType::ZombieInvalid {
                    continue;
                }
                let (x, y) = zombie_position(zombie);
                if !zombie_is_shown(ctx, zombie) {
                    // ref: 369-370
                    canvas.draw_image(IMAGE_ALMANAC_ZOMBIEBLANK, x, y);
                    continue;
                }
                // ref: 373-382 -- the window, then its hover highlight
                canvas.draw_image(IMAGE_ALMANAC_ZOMBIEWINDOW, x, y);
                if zombie == mouse_on {
                    canvas.draw_image_additive_tinted(
                        IMAGE_ALMANAC_ZOMBIEWINDOW,
                        x,
                        y,
                        [1.0, 1.0, 1.0],
                        48.0 / 255.0,
                    );
                }
                // ref: 384-420 -- the zombie thumbnail (half scale, clipped to
                // the 72x72 window); the Yeti silhouette is black at 40/255
                let (tint, alpha) = if crate::almanac::zombie_has_silhouette(ctx, zombie) {
                    ([0.0, 0.0, 0.0], 40.0 / 255.0)
                } else {
                    ([1.0, 1.0, 1.0], 1.0)
                };
                let clip = pvz_core::rect::Rect::new(x + 2, y + 2, 72, 72);
                canvas.draw_zombie_thumbnail(zombie, x, y, clip, tint, alpha);
                // ref: 422-431 -- the second window frame over the thumbnail
                canvas.draw_image(IMAGE_ALMANAC_ZOMBIEWINDOW2, x, y);
                if zombie == mouse_on {
                    canvas.draw_image_additive_tinted(
                        IMAGE_ALMANAC_ZOMBIEWINDOW2,
                        x,
                        y,
                        [1.0, 1.0, 1.0],
                        48.0 / 255.0,
                    );
                }
            }

            // ref: 436-437 -- the ground under the showcase zombie
            canvas.draw_image(zombie_ground_image(dialog.selected_zombie), 518, 110);
            // ref: 438-458 -- the showcase zombie, unless it is a silhouette
            if !crate::almanac::zombie_has_silhouette(ctx, dialog.selected_zombie) {
                let offset = zombie_showcase_offset(dialog.selected_zombie);
                let shadow = zombie_showcase_draws_shadow(dialog.selected_zombie);
                canvas.draw_zombie_showcase(
                    dialog.selected_zombie,
                    ALMANAC_ZOMBIE_POSITION.0,
                    ALMANAC_ZOMBIE_POSITION.1,
                    offset,
                    shadow,
                );
            }
            // ref: 459 -- the zombie card
            canvas.draw_image(IMAGE_ALMANAC_ZOMBIECARD, 455, 78);

            // ref: 461-463 -- the card title ("???" while a silhouette)
            let title_text = zombie_card_title(ctx, dialog.selected_zombie);
            let name = if title_text == "???" {
                "???".to_string()
            } else {
                translate(&format!("[{title_text}]"))
            };
            canvas.set_font(Some(FONT_DWARVENTODCRAFT18GREENINSET));
            let w = canvas.text_width(&name);
            canvas.draw_text(&name, 613 - w / 2, 362, 0xFF_BE_FF_EB);
            canvas.set_font(None);

            // ref: 465-494 -- the description body or the placeholder
            let description_rect = (
                484,
                if dialog.selected_zombie == ZombieType::ZombieZamboni {
                    372
                } else {
                    377
                },
                258,
                170,
            );
            match zombie_description_kind(ctx, dialog.selected_zombie) {
                ZombieDescription::Body => {
                    let zombie_name = pvz_core::zombie_defs::zombie_def(dialog.selected_zombie)
                        .map(|d| d.name)
                        .unwrap_or("ZOMBIE");
                    let description = translate(&format!("[{zombie_name}_DESCRIPTION]"));
                    draw_formatted_block(
                        canvas,
                        &description,
                        description_rect.0,
                        description_rect.1,
                        description_rect.2,
                        FONT_BRIANNETOD12,
                        14,
                        0xFF_28_32_5A,
                        TextAlign::Left,
                    );
                }
                ZombieDescription::NotEncounteredYet => {
                    let text = translate("[NOT_ENCOUNTERED_YET]");
                    canvas.set_font(Some(FONT_BRIANNETOD12));
                    let w = canvas.text_width(&text);
                    let ascent = canvas.font_ascent();
                    canvas.draw_text(
                        &text,
                        description_rect.0 + (description_rect.2 - w) / 2,
                        description_rect.1 + (description_rect.3 + ascent) / 2,
                        0xFF_28_32_5A,
                    );
                    canvas.set_font(None);
                }
            }
        }
    }

    // ref: 516-519 -- the four buttons
    draw_button(canvas, &dialog.close_button, translate);
    draw_button(canvas, &dialog.index_button, translate);
    draw_button(canvas, &dialog.plant_button, translate);
    draw_button(canvas, &dialog.zombie_button, translate);
}

// =====================================================================
#[cfg(test)]
mod tests {
    use super::*;
    use crate::almanac::AlmanacState;
    use crate::almanac::IMAGE_ALMANAC_CLOSEBUTTON;

    /// Records the draw calls.
    #[derive(Default)]
    struct Recorder {
        pub images: Vec<(String, i32, i32)>,
        pub texts: Vec<(String, i32, i32)>,
        pub plant_showcases: Vec<(SeedType, i32, i32)>,
        pub zombie_showcases: Vec<(ZombieType, i32, i32)>,
        pub thumbnails: Vec<(ZombieType, i32, i32, [f32; 3], f32)>,
        pub additive: Vec<(String, i32, i32, f32)>,
        pub fills: usize,
    }

    impl Canvas for Recorder {
        fn fill_rect(&mut self, _rect: pvz_core::rect::Rect, _color: u32) {
            self.fills += 1;
        }
        fn draw_text(&mut self, text: &str, x: i32, y: i32, _color: u32) {
            self.texts.push((text.to_string(), x, y));
        }
        fn text_width(&self, text: &str) -> i32 {
            text.chars().count() as i32 * 6
        }
        fn draw_image(&mut self, image: &str, x: i32, y: i32) {
            self.images.push((image.to_string(), x, y));
        }
        fn draw_image_additive_tinted(
            &mut self,
            image: &str,
            x: i32,
            y: i32,
            _tint: [f32; 3],
            alpha: f32,
        ) {
            self.additive.push((image.to_string(), x, y, alpha));
            self.images.push((image.to_string(), x, y));
        }
        fn draw_image_rect(&mut self, image: &str, x: i32, y: i32, _src: pvz_core::rect::Rect) {
            self.images.push((image.to_string(), x, y));
        }
        fn draw_image_cel(&mut self, image: &str, x: i32, y: i32, _cel: i32) {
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
            self.images.push((image.to_string(), x as i32, y as i32));
        }
        fn draw_plant_showcase(&mut self, seed: SeedType, x: f32, y: f32) {
            self.plant_showcases.push((seed, x as i32, y as i32));
        }
        fn draw_zombie_showcase(
            &mut self,
            zombie: ZombieType,
            x: f32,
            y: f32,
            _offset: (f32, f32),
            _shadow: bool,
        ) {
            self.zombie_showcases.push((zombie, x as i32, y as i32));
        }
        fn draw_zombie_thumbnail(
            &mut self,
            zombie: ZombieType,
            x: i32,
            y: i32,
            _clip: pvz_core::rect::Rect,
            tint: [f32; 3],
            alpha: f32,
        ) {
            self.thumbnails.push((zombie, x, y, tint, alpha));
        }
        fn set_font(&mut self, _font: Option<&str>) {}
    }

    /// A minimal context: the first ten seeds are owned, level 0 (nothing
    /// shown yet) unless a test overrides it.
    #[derive(Default)]
    struct Ctx {
        level: i32,
        finished: bool,
        can_spawn_yetis: bool,
        trial: bool,
        defeats: AlmanacState,
    }

    impl AlmanacContext for Ctx {
        fn has_seed_type(&self, seed: SeedType) -> bool {
            (seed as i32) < 10
        }
        fn player_level(&self) -> i32 {
            self.level
        }
        fn finished_adventure_count(&self) -> u32 {
            if self.finished {
                1
            } else {
                0
            }
        }
        fn has_finished_adventure(&self) -> bool {
            self.finished
        }
        fn is_trial_stage_locked(&self) -> bool {
            self.trial
        }
        fn can_spawn_yetis(&self) -> bool {
            self.can_spawn_yetis
        }
        fn zombie_defeated(&self, zombie: ZombieType) -> bool {
            self.defeats.zombie_defeated[zombie as usize]
        }
    }

    fn tr(key: &str) -> String {
        key.to_string()
    }

    #[test]
    fn the_index_page_draws_its_backdrop_title_and_buttons() {
        let mut dialog = AlmanacDialog::new();
        dialog.set_page(AlmanacPage::AlmanacPageIndex);
        let mut rec = Recorder::default();
        let ctx = Ctx::default();
        draw_almanac(&mut rec, &dialog, &ctx, &tr);
        assert!(rec
            .images
            .contains(&(IMAGE_ALMANAC_INDEXBACK.to_string(), 0, 0)));
        assert!(rec
            .texts
            .iter()
            .any(|(t, _, _)| t == "[SUBURBAN_ALMANAC_INDEX]"));
        // the index page hides its own tab, shows the other two
        assert!(rec
            .images
            .contains(&(IMAGE_ALMANAC_CLOSEBUTTON.to_string(), 676, 567)));
        assert!(rec
            .images
            .contains(&("IMAGE_SEEDCHOOSER_BUTTON".to_string(), 130, 345)));
        // sunflower + plain zombie showcases
        assert!(rec
            .plant_showcases
            .iter()
            .any(|(s, _, _)| *s == SeedType::SeedSunflower));
        assert!(rec
            .zombie_showcases
            .iter()
            .any(|(z, _, _)| *z == ZombieType::ZombieNormal));
    }

    #[test]
    fn the_plants_page_draws_the_grid_ground_and_card() {
        let mut dialog = AlmanacDialog::new();
        dialog.show_plant(SeedType::SeedPeashooter);
        let mut rec = Recorder::default();
        let ctx = Ctx::default();
        draw_almanac(&mut rec, &dialog, &ctx, &tr);
        assert!(rec
            .images
            .contains(&(IMAGE_ALMANAC_PLANTBACK.to_string(), 0, 0)));
        // the peashooter packet at its grid slot
        let (x, y) = seed_position(SeedType::SeedPeashooter);
        assert!(
            rec.images
                .iter()
                .any(|(img, ix, iy)| img == "IMAGE_SEEDS" && *ix == x && *iy == y),
            "the peashooter packet draws at its slot"
        );
        // the day ground + the card
        assert!(rec
            .images
            .contains(&(IMAGE_ALMANAC_GROUNDDAY.to_string(), 521, 107)));
        assert!(rec
            .images
            .contains(&(IMAGE_ALMANAC_PLANTCARD.to_string(), 459, 86)));
        // the live showcase plant at its per-seed placement
        let (px, py) = plant_showcase_position(SeedType::SeedPeashooter);
        assert!(rec
            .plant_showcases
            .iter()
            .any(|(s, x, y)| *s == SeedType::SeedPeashooter && *x == px as i32 && *y == py as i32));
        // the card name / description / cost lines
        assert!(
            rec.texts.iter().any(|(t, _, _)| t.contains("PEASHOOTER")),
            "the card name draws (the raw def name until localization)"
        );
        assert!(rec.texts.iter().any(|(t, _, _)| t.contains("[COST]")));
    }

    #[test]
    fn the_zombies_page_draws_blanks_until_anything_is_revealed() {
        let mut dialog = AlmanacDialog::new();
        dialog.show_zombie(ZombieType::ZombieNormal);
        let mut rec = Recorder::default();
        let ctx = Ctx::default();
        draw_almanac(&mut rec, &dialog, &ctx, &tr);
        assert!(rec
            .images
            .contains(&(IMAGE_ALMANAC_ZOMBIEBACK.to_string(), 0, 0)));
        // every zombie slot gets a blank window
        let blanks = rec
            .images
            .iter()
            .filter(|(img, _, _)| img == IMAGE_ALMANAC_ZOMBIEBLANK)
            .count();
        assert_eq!(blanks, crate::almanac::NUM_ALMANAC_ZOMBIES as usize);
        assert_eq!(rec.thumbnails.len(), 0);
        assert!(rec
            .images
            .contains(&(IMAGE_ALMANAC_ZOMBIECARD.to_string(), 455, 78)));
    }

    #[test]
    fn a_finished_adventure_shows_every_zombie_window_and_the_showcase() {
        let mut dialog = AlmanacDialog::new();
        dialog.show_zombie(ZombieType::ZombieBoss);
        let mut rec = Recorder::default();
        let ctx = Ctx {
            finished: true,
            level: 50,
            ..Ctx::default()
        };
        draw_almanac(&mut rec, &dialog, &ctx, &tr);
        let windows = rec
            .images
            .iter()
            .filter(|(img, _, _)| img == IMAGE_ALMANAC_ZOMBIEWINDOW)
            .count();
        // 26 shown windows; Yeti shows as a silhouette window too
        assert!(windows >= 26, "all windows draw (got {windows})");
        assert_eq!(rec.thumbnails.len(), 26);
        // the selected boss showcase draws at the almanac position
        assert!(rec
            .zombie_showcases
            .iter()
            .any(|(z, x, y)| *z == ZombieType::ZombieBoss
                && *x == ALMANAC_ZOMBIE_POSITION.0 as i32
                && *y == ALMANAC_ZOMBIE_POSITION.1 as i32));
        // ground ice only for the zamboni/bobsled pair
        assert!(rec
            .images
            .contains(&(IMAGE_ALMANAC_GROUNDDAY.to_string(), 518, 110)));
    }

    #[test]
    fn hovering_a_thumbnail_paints_the_additive_highlight() {
        let mut dialog = AlmanacDialog::new();
        dialog.show_zombie(ZombieType::ZombieNormal);
        let (zx, zy) = zombie_position(ZombieType::ZombieNormal);
        dialog.mouse_visible = true;
        dialog.pointer = (zx + 5, zy + 5);
        let mut rec = Recorder::default();
        let ctx = Ctx {
            level: 1,
            ..Ctx::default()
        };
        draw_almanac(&mut rec, &dialog, &ctx, &tr);
        assert!(
            rec.additive
                .iter()
                .any(|(img, x, y, a)| img == IMAGE_ALMANAC_ZOMBIEWINDOW
                    && *x == zx
                    && *y == zy
                    && (*a - 48.0 / 255.0).abs() < 1e-6),
            "the hovered window gets the additive highlight"
        );
    }

    #[test]
    fn the_plant_page_hovers_the_packet_and_imitater_art() {
        let mut dialog = AlmanacDialog::new();
        dialog.show_plant(SeedType::SeedPeashooter);
        let (x, y) = seed_position(SeedType::SeedPeashooter);
        dialog.pointer = (x + 5, y + 5);
        let mut rec = Recorder::default();
        let ctx = Ctx::default();
        draw_almanac(&mut rec, &dialog, &ctx, &tr);
        assert!(rec
            .images
            .contains(&(IMAGE_SEEDPACKETFLASH.to_string(), x, y)));
        // a level with the Imitater owns it: the dedicated art draws
        let mut dialog = AlmanacDialog::new();
        dialog.show_plant(SeedType::SeedImitater);
        struct AllSeeds;
        impl AlmanacContext for AllSeeds {
            fn has_seed_type(&self, _seed: SeedType) -> bool {
                true
            }
            fn player_level(&self) -> i32 {
                0
            }
            fn finished_adventure_count(&self) -> u32 {
                0
            }
            fn has_finished_adventure(&self) -> bool {
                false
            }
            fn is_trial_stage_locked(&self) -> bool {
                false
            }
            fn can_spawn_yetis(&self) -> bool {
                false
            }
            fn zombie_defeated(&self, _zombie: ZombieType) -> bool {
                false
            }
        }
        let mut rec = Recorder::default();
        draw_almanac(&mut rec, &dialog, &AllSeeds, &tr);
        assert!(rec
            .images
            .contains(&(IMAGE_ALMANAC_IMITATER.to_string(), 20, 23)));
    }

    #[test]
    fn the_button_art_follows_the_hover_state() {
        let mut dialog = AlmanacDialog::new();
        dialog.set_page(AlmanacPage::AlmanacPageIndex);
        dialog.close_button.is_over = true;
        let mut rec = Recorder::default();
        let ctx = Ctx::default();
        draw_almanac(&mut rec, &dialog, &ctx, &tr);
        assert!(rec.images.contains(&(
            crate::almanac::IMAGE_ALMANAC_CLOSEBUTTONHIGHLIGHT.to_string(),
            676,
            567
        )));
    }

    #[test]
    fn chinese_text_wraps_inside_the_box_without_spaces() {
        // ref: PvzpStringFile.cpp:387-395 -- CJK characters are auto-break
        // points, so a space-less Chinese description must still wrap
        let mut rec = Recorder::default();
        let text = "这是一个很长的中文描述文本需要换行显示";
        draw_formatted_block(
            &mut rec,
            text,
            0,
            0,
            60,
            FONT_BRIANNETOD12,
            14,
            0xFF_28_32_5A,
            TextAlign::Left,
        );
        assert!(
            rec.texts.len() >= 2,
            "the text must wrap, got {:?}",
            rec.texts
        );
        for (line, x, _) in &rec.texts {
            assert!(*x >= 0 && *x < 60, "line starts inside the box");
            assert!(
                line.chars().count() <= 10,
                "line exceeds the 60 px box: {line}"
            );
        }
        let joined: String = rec.texts.iter().map(|(text, _, _)| text.as_str()).collect();
        assert_eq!(joined, text, "wrapping must not drop characters");
    }

    #[test]
    fn long_words_force_break_at_the_box_edge() {
        // ref: PvzpStringFile.cpp:430-453 -- no break point: force break at
        // the current character, keeping at least one character per line
        let mut rec = Recorder::default();
        let text = "Supercalifragilistic";
        draw_formatted_block(
            &mut rec,
            text,
            0,
            0,
            60,
            FONT_BRIANNETOD12,
            14,
            0xFF_FF_FF_FF,
            TextAlign::Left,
        );
        assert!(rec.texts.len() > 1, "a too-long word must wrap");
        for (line, _, _) in &rec.texts {
            assert!(
                line.chars().count() <= 10,
                "line exceeds the 60 px box: {line}"
            );
        }
        let joined: String = rec.texts.iter().map(|(text, _, _)| text.as_str()).collect();
        assert_eq!(joined, text);
    }
}
