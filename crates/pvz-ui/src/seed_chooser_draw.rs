//! The seed chooser screen drawing.
//!
//! Clean-room rewrite of `SeedChooserScreen::Draw` (SeedChooserScreen.cpp:335-431).
//! The C++ draws the chooser backdrop, the "Choose your plants" header, one
//! silhouette or packet per seed slot, the flying packets on top, and the six
//! chooser buttons; the port turns [`SeedDraw`] entries from
//! [`SeedChooserScreen::collect_draws`] into the same draw calls.

use crate::draw_packet::draw_seed_packet;
use crate::seed_chooser::{SeedChooserScreen, SeedDraw};
use crate::widget::Canvas;
use pvz_core::rect::Rect;

/// The images the chooser drawing names. // ref: the Sexy::IMAGE_* globals
pub const IMAGE_SEEDCHOOSER_BACKGROUND: &str = "IMAGE_SEEDCHOOSER_BACKGROUND";
pub const IMAGE_SEEDCHOOSER_IMITATERADDON: &str = "IMAGE_SEEDCHOOSER_IMITATERADDON";
pub const IMAGE_SEEDPACKETSILHOUETTE: &str = "IMAGE_SEEDPACKETSILHOUETTE";

/// ref: FONT_DWARVENTODCRAFT18YELLOW (SeedChooserScreen.cpp:350)
pub const FONT_DWARVENTODCRAFT18YELLOW: &str = "FONT_DWARVENTODCRAFT18YELLOW";

/// ref: "[CHOOSE_YOUR_PLANTS]" at (229, 110), centred (350)
pub const CHOOSE_HEADER: &str = "[CHOOSE_YOUR_PLANTS]";

/// Draw one chooser frame.
///
/// `draws` comes from [`SeedChooserScreen::collect_draws`]; `has_imitater`
/// mirrors `mApp->HasSeedType(SEED_IMITATER)` for the grid add-on.
/// // ref: SeedChooserScreen::Draw (335-431)
pub fn draw_seed_chooser(
    canvas: &mut dyn Canvas,
    chooser: &SeedChooserScreen,
    draws: &[SeedDraw],
    has_imitater: bool,
) {
    // ref: 344 -- the backdrop covers the chooser band
    canvas.draw_image(IMAGE_SEEDCHOOSER_BACKGROUND, 0, 87);
    if has_imitater {
        // ref: 345-348 -- the imitater grid add-on
        canvas.draw_image(IMAGE_SEEDCHOOSER_IMITATERADDON, 459, 503);
    }
    // ref: 350 -- the header, DS_ALIGN_CENTER at x 229
    canvas.set_font(Some(FONT_DWARVENTODCRAFT18YELLOW));
    let header_width = canvas.text_width(CHOOSE_HEADER);
    canvas.draw_text(CHOOSE_HEADER, 229 - header_width / 2, 110, 0xFF_FF_FF_FF);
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

    // ref: 421-425 -- the start / random / view-lawn / almanac / store buttons
    // draw through their DialogButton images; the port draws a labelled
    // placeholder rectangle per button until the button batch wires images
    for (button, label) in [
        (&chooser.start_button, "[START!]"),
        (&chooser.view_lawn_button, "[VIEW_LAWN]"),
        (&chooser.almanac_button, "[ALMANAC_BUTTON]"),
        (&chooser.store_button, "[STORE_BUTTON]"),
    ] {
        // the C++ buttons draw their DialogButton images (421-425); the port
        // paints a labelled placeholder panel until the button batch wires them
        canvas.fill_rect(
            Rect::new(button.x, button.y, button.width, button.height),
            0xFF_5A_3A_1E,
        );
        canvas.set_font(Some(FONT_DWARVENTODCRAFT18YELLOW));
        let text_w = canvas.text_width(label);
        canvas.draw_text(
            label,
            button.x + (button.width - text_w) / 2,
            button.y + button.height / 2 + 4,
            0xFF_FF_FF_FF,
        );
        canvas.set_font(None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::seed_chooser::SeedChooserScreen;
    use pvz_core::enums::SeedType;

    /// Records the draw calls.
    #[derive(Default)]
    struct Recorder {
        pub images: Vec<(String, i32, i32)>,
        pub texts: Vec<(String, i32, i32)>,
        pub fills: usize,
    }

    impl Canvas for Recorder {
        fn fill_rect(&mut self, _rect: Rect, _color: u32) {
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
        fn draw_image_rect(&mut self, image: &str, x: i32, y: i32, _src: Rect) {
            self.images.push((image.to_string(), x, y));
        }
        fn draw_image_cel(&mut self, image: &str, x: i32, y: i32, _cel: i32) {
            self.images.push((image.to_string(), x, y));
        }
        fn set_font(&mut self, _font: Option<&str>) {}
    }

    #[test]
    fn the_chooser_draws_backdrop_header_and_slots() {
        // a minimal context: level 1 has peashooter available, no packets
        struct Ctx;
        use crate::seed_chooser::ChooserContext;
        use pvz_core::enums::ZombieType;
        impl ChooserContext for Ctx {
            fn has_seed_type(&self, _s: SeedType) -> bool {
                false
            }
            fn seeds_available(&self) -> i32 {
                6
            }
            fn num_packets(&self) -> i32 {
                0
            }
            fn packet_position_x(&self, _i: i32) -> i32 {
                0
            }
            fn bank_origin(&self) -> (i32, i32) {
                (0, 0)
            }
            fn screen_origin(&self) -> (i32, i32) {
                (0, 0)
            }
            fn seed_not_recommended_for_level(&self, _s: SeedType) -> u32 {
                0
            }
            fn zombie_allowed(&self, _z: ZombieType) -> bool {
                false
            }
            fn stage_has_fog(&self) -> bool {
                false
            }
            fn stage_has_roof(&self) -> bool {
                false
            }
            fn stage_has_pool(&self) -> bool {
                false
            }
            fn level(&self) -> i32 {
                1
            }
            fn level_rand_seed(&self) -> i32 {
                0
            }
            fn num_waves(&self) -> i32 {
                0
            }
            fn zombie_in_wave(&self, _w: i32, _i: i32) -> Option<ZombieType> {
                None
            }
            fn fly_protection_planted(&self) -> bool {
                false
            }
            fn is_survival_repick(&self) -> bool {
                false
            }
            fn is_seed_choosing(&self) -> bool {
                false
            }
            fn purchase(&self, _i: usize) -> u32 {
                0
            }
            fn has_finished_adventure(&self) -> bool {
                false
            }
            fn is_first_time_adventure_mode(&self) -> bool {
                true
            }
            fn can_show_almanac(&self) -> bool {
                true
            }
            fn can_show_store(&self) -> bool {
                true
            }
            fn cheat_keys(&self) -> bool {
                false
            }
            fn app_width(&self) -> i32 {
                800
            }
            fn packet_info(&self, _i: i32) -> Option<(SeedType, bool, i32)> {
                None
            }
            fn rand_below(&mut self, _b: i32) -> i32 {
                0
            }
            fn game_mode(&self) -> pvz_core::enums::GameMode {
                pvz_core::enums::GameMode::GamemodeAdventure
            }
            fn is_adventure_mode(&self) -> bool {
                true
            }
            fn is_trial_stage_locked(&self) -> bool {
                false
            }
            fn is_survival_mode(&self) -> bool {
                false
            }
            fn choose_seeds_on_current_level(&self) -> bool {
                true
            }
            fn is_before_preloading(&self) -> bool {
                false
            }
        }
        let mut ctx = Ctx;
        let chooser = SeedChooserScreen::new(&mut ctx);
        let draws = chooser.collect_draws(&ctx);

        let mut rec = Recorder::default();
        draw_seed_chooser(&mut rec, &chooser, &draws, false);

        // the backdrop, the header, and the level-1 silhouettes
        assert!(rec
            .images
            .contains(&(IMAGE_SEEDCHOOSER_BACKGROUND.to_string(), 0, 87)));
        assert!(
            rec.images
                .iter()
                .all(|(img, _, _)| img != IMAGE_SEEDCHOOSER_IMITATERADDON),
            "no imitater add-on without the seed"
        );
        // the header is centred at 229
        let header = rec
            .texts
            .iter()
            .find(|(t, _, _)| t == CHOOSE_HEADER)
            .unwrap();
        assert_eq!(header.1, 229 - CHOOSE_HEADER.chars().count() as i32 * 3);
    }
}
