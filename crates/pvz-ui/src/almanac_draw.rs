//! The Suburban Almanac drawing.
//!
//! Clean-room rewrite of `AlmanacDialog::Draw / DrawIndex / DrawPlants /
//! DrawZombies` (AlmanacDialog.cpp:257-520). The C++ shows the showcase
//! entities (a live Plant/Zombie reanimation) in the windows; the port draws
//! the page backdrops, the seed grids, the card text and the buttons — the
//! showcase reanimations land with the entity batch.

use crate::almanac::{plant_card_text, plant_ground_for, AlmanacDialog, AlmanacPage, PlantGround};
use crate::draw_packet::draw_seed_packet;
use crate::widget::Canvas;
use pvz_core::enums::SeedType;
#[cfg(test)]
use pvz_core::enums::ZombieType;

/// ref: the Sexy::IMAGE_* globals the almanac names
pub const IMAGE_ALMANAC_INDEXBACK: &str = "IMAGE_ALMANAC_INDEXBACK";
pub const IMAGE_ALMANAC_PLANTBACK: &str = "IMAGE_ALMANAC_PLANTBACK";
pub const IMAGE_ALMANAC_ZOMBIEBACK: &str = "IMAGE_ALMANAC_ZOMBIEBACK";
pub const IMAGE_ALMANAC_GROUNDDAY: &str = "IMAGE_ALMANAC_GROUNDDAY";
pub const IMAGE_ALMANAC_GROUNDNIGHT: &str = "IMAGE_ALMANAC_GROUNDNIGHT";
pub const IMAGE_ALMANAC_GROUNDROOF: &str = "IMAGE_ALMANAC_GROUNDROOF";
pub const IMAGE_ALMANAC_GROUNDPOOL: &str = "IMAGE_ALMANAC_GROUNDPOOL";
pub const IMAGE_ALMANAC_GROUNDNIGHTPOOL: &str = "IMAGE_ALMANAC_GROUNDNIGHTPOOL";
pub const IMAGE_ALMANAC_PLANTCARD: &str = "IMAGE_ALMANAC_PLANTCARD";
pub const IMAGE_ALMANAC_ZOMBIECARD: &str = "IMAGE_ALMANAC_ZOMBIECARD";
pub const IMAGE_ALMANAC_ZOMBIEBLANK: &str = "IMAGE_ALMANAC_ZOMBIEBLANK";
pub const IMAGE_SEEDPACKETFLASH: &str = "IMAGE_SEEDPACKETFLASH";

pub const FONT_HOUSEOFTERROR28: &str = "FONT_HOUSEOFTERROR28";
pub const FONT_HOUSEOFTERROR20: &str = "FONT_HOUSEOFTERROR20";
pub const FONT_DWARVENTODCRAFT24: &str = "FONT_DWARVENTODCRAFT24";
pub const FONT_DWARVENTODCRAFT18YELLOW: &str = "FONT_DWARVENTODCRAFT18YELLOW";
pub const FONT_BRIANNETOD12: &str = "FONT_BRIANNETOD12";

/// ref: GetSeedPosition (522-531)
pub fn seed_position(seed: SeedType) -> (i32, i32) {
    if seed == SeedType::SeedImitater {
        (20, 23)
    } else {
        let v = seed as i32;
        (v % 8 * 52 + 26, v / 8 * 78 + 92)
    }
}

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

/// Draw one almanac frame.
///
/// `has_seed_type` mirrors `mApp->HasSeedType` (only owned seeds show their
/// packets on the plants page).
pub fn draw_almanac(
    canvas: &mut dyn Canvas,
    dialog: &AlmanacDialog,
    has_seed_type: &dyn Fn(SeedType) -> bool,
) {
    let (title, font, title_y, colour) = page_title(dialog.open_page);
    match dialog.open_page {
        AlmanacPage::AlmanacPageIndex => {
            // ref: 259-260
            canvas.draw_image(IMAGE_ALMANAC_INDEXBACK, 0, 0);
            canvas.set_font(Some(font));
            let w = canvas.text_width(title);
            canvas.draw_text(title, 400 - w / 2, title_y, colour);
            canvas.set_font(None);
        }
        AlmanacPage::AlmanacPagePlants => {
            // ref: 278-279
            canvas.draw_image(IMAGE_ALMANAC_PLANTBACK, 0, 0);
            canvas.set_font(Some(font));
            let w = canvas.text_width(title);
            canvas.draw_text(title, 400 - w / 2, title_y, colour);
            canvas.set_font(None);

            // ref: 282-301 -- the owned-seed packet grid
            for value in 0..crate::almanac::NUM_ALMANAC_SEEDS {
                let seed = SeedType::try_from(value).unwrap_or(SeedType::SeedNone);
                if seed == SeedType::SeedNone || !has_seed_type(seed) {
                    continue;
                }
                let (x, y) = seed_position(seed);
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
            }

            // ref: 303-325 -- the ground under the showcase plant
            let ground = ground_image(plant_ground_for(dialog.selected_seed));
            canvas.draw_image(ground, 521, 107);

            // ref: 334 -- the plant card
            canvas.draw_image(IMAGE_ALMANAC_PLANTCARD, 459, 86);
            if let Some(card) = plant_card_text(dialog.selected_seed) {
                // ref: 338 -- the name, centred at 617
                canvas.set_font(Some(FONT_DWARVENTODCRAFT18YELLOW));
                let w = canvas.text_width(&card.name_key);
                canvas.draw_text(&card.name_key, 617 - w / 2, 288, 0xFF_FF_FF_FF);
                canvas.set_font(None);
                // ref: 339 -- the description block
                canvas.set_font(Some(FONT_BRIANNETOD12));
                canvas.draw_text(&card.description_key, 485, 309, 0xFF_28_32_5A);
                // ref: 341-353 -- the cost / recharge lines (hidden on Imitater)
                if let Some(cost) = card.cost {
                    canvas.draw_text(&format!("[COST]: {}", cost), 485, 520, 0xFF_FF_FF_FF);
                    let wait = match card.recharge {
                        crate::almanac::Recharge::Short => "[WAIT_TIME_SHORT]",
                        crate::almanac::Recharge::Long => "[WAIT_TIME_LONG]",
                        crate::almanac::Recharge::VeryLong => "[WAIT_TIME_VERY_LONG]",
                    };
                    canvas.draw_text(&format!("[WAIT_TIME]: {}", wait), 600, 520, 0xFF_28_32_5A);
                }
                canvas.set_font(None);
            }
        }
        AlmanacPage::AlmanacPageZombies => {
            // ref: 358-359
            canvas.draw_image(IMAGE_ALMANAC_ZOMBIEBACK, 0, 0);
            canvas.set_font(Some(font));
            let w = canvas.text_width(title);
            canvas.draw_text(title, 400 - w / 2, title_y, colour);
            canvas.set_font(None);

            // ref: 361-428 -- the zombie grid; the port draws the blank window
            // for every zombie (the showcase reanimation lands with the entity
            // batch), the selected zombie gets the card
            for index in 0..crate::almanac::NUM_ALMANAC_ZOMBIES {
                let zombie = crate::almanac::almanac_zombie_at(index);
                let (x, y) = crate::almanac::zombie_position(zombie);
                canvas.draw_image(IMAGE_ALMANAC_ZOMBIEBLANK, x, y);
            }

            // ref: 459 -- the zombie card
            canvas.draw_image(IMAGE_ALMANAC_ZOMBIECARD, 455, 78);
        }
    }

    // ref: 516-519 -- the close / index / plant / zombie buttons; the port
    // paints a labelled placeholder panel per button until the button batch
    // wires their images
    for (button, label) in [
        (&dialog.close_button, "[CLOSE_BUTTON]"),
        (&dialog.index_button, "[ALMANAC_INDEX]"),
        (&dialog.plant_button, "[VIEW_PLANTS]"),
        (&dialog.zombie_button, "[VIEW_ZOMBIES]"),
    ] {
        if button.no_draw {
            continue;
        }
        canvas.fill_rect(
            pvz_core::rect::Rect::new(button.x, button.y, button.width, button.height),
            0xFF_3A_2A_1E,
        );
        canvas.set_font(Some(FONT_BRIANNETOD12));
        let w = canvas.text_width(label);
        canvas.draw_text(
            label,
            button.x + (button.width - w) / 2,
            button.y + button.height / 2 + 4,
            0xFF_FF_FF_FF,
        );
        canvas.set_font(None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Records the draw calls.
    #[derive(Default)]
    struct Recorder {
        pub images: Vec<(String, i32, i32)>,
        pub texts: Vec<(String, i32, i32)>,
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
        fn set_font(&mut self, _font: Option<&str>) {}
    }

    fn has_seed(seed: SeedType) -> bool {
        // level-12 view: the first ten seeds are owned
        (seed as i32) < 10
    }

    #[test]
    fn the_index_page_draws_its_backdrop_title_and_buttons() {
        let mut dialog = AlmanacDialog::new();
        dialog.set_page(AlmanacPage::AlmanacPageIndex);
        let mut rec = Recorder::default();
        draw_almanac(&mut rec, &dialog, &has_seed);
        assert!(rec
            .images
            .contains(&(IMAGE_ALMANAC_INDEXBACK.to_string(), 0, 0)));
        assert!(rec
            .texts
            .iter()
            .any(|(t, _, _)| t == "[SUBURBAN_ALMANAC_INDEX]"));
        // the index page hides its own tab, shows the other two
        assert!(rec.fills >= 3, "plant/zombie/close placeholders");
    }

    #[test]
    fn the_plants_page_draws_the_grid_ground_and_card() {
        let mut dialog = AlmanacDialog::new();
        dialog.show_plant(SeedType::SeedPeashooter);
        let mut rec = Recorder::default();
        draw_almanac(&mut rec, &dialog, &has_seed);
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
        // the card name / description / cost lines
        assert!(
            rec.texts.iter().any(|(t, _, _)| t.contains("PEASHOOTER")),
            "the card name draws (the raw def name until localization)"
        );
        assert!(rec.texts.iter().any(|(t, _, _)| t.contains("[COST]: 100")));
    }

    #[test]
    fn the_zombies_page_draws_blanks_and_the_card() {
        let mut dialog = AlmanacDialog::new();
        dialog.show_zombie(ZombieType::ZombieNormal);
        let mut rec = Recorder::default();
        draw_almanac(&mut rec, &dialog, &has_seed);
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
        assert!(rec
            .images
            .contains(&(IMAGE_ALMANAC_ZOMBIECARD.to_string(), 455, 78)));
    }
}
