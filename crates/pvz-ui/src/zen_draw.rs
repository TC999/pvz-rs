//! The Zen Garden overlay drawing.
//!
//! The C++ runs the Zen Garden as a Board scene
//! (`GAMEMODE_CHALLENGE_ZEN_GARDEN`): `Board::DrawBackdrop` shows the
//! mushroom-garden backdrop fullscreen and the zen tools ride the bottom
//! toolbar. The port paints the backdrop plus the tool-bar placeholder — the
//! potted-plant entities land with the entity batch.
//!
//! ref: Board::DrawBackdrop (Board.cpp:5853-5866) — the mushroom-garden and
//! greenhouse backdrops draw at (0, 0) without the board offset, unlike the
//! lawn backdrops.

use crate::widget::Canvas;

/// ref: the Sexy::IMAGE_* globals Board::DrawBackdrop names for the zen scenes
pub const IMAGE_BACKGROUND_MUSHROOMGARDEN: &str = "IMAGE_BACKGROUND_MUSHROOMGARDEN";
pub const IMAGE_BACKGROUND_GREENHOUSE: &str = "IMAGE_BACKGROUND_GREENHOUSE";
pub const IMAGE_AQUARIUM1: &str = "IMAGE_AQUARIUM1";

/// Which zen scene is showing. // ref: GardenType (ZenGarden.h)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ZenScene {
    /// the main mushroom garden
    MushroomGarden,
    /// the greenhouse (the winter shelter)
    Greenhouse,
    /// the aquarium
    Aquarium,
}

/// Draw one zen garden frame's backdrop. // ref: DrawBackdrop 5893-5900
pub fn draw_zen_backdrop(canvas: &mut dyn Canvas, scene: ZenScene) {
    let image = match scene {
        ZenScene::MushroomGarden => IMAGE_BACKGROUND_MUSHROOMGARDEN,
        ZenScene::Greenhouse => IMAGE_BACKGROUND_GREENHOUSE,
        ZenScene::Aquarium => IMAGE_AQUARIUM1,
    };
    // ref: 5893-5895 -- the zen backdrops draw at the origin (no board offset)
    canvas.draw_image(image, 0, 0);
}

/// The zen tool bar: the watering can / fertilizer / phonograph / bug spray
/// buttons ride the bottom-left, the shovel and wheel-barrow the bottom-right.
/// ref: DrawZenButtons (Board.cpp:6715) — the port paints labelled
/// placeholder panels until the button batch wires their images.
pub fn draw_zen_toolbar(canvas: &mut dyn Canvas) {
    for (label, x, y) in [
        ("[WATERING_CAN]", 10, 520),
        ("[FERTILIZER]", 110, 520),
        ("[PHONOGRAPH]", 210, 520),
        ("[BUG_SPRAY]", 310, 520),
    ] {
        canvas.fill_rect(pvz_core::rect::Rect::new(x, y, 90, 60), 0xFF_2A_3A_1E);
        canvas.draw_text(label, x + 8, y + 30, 0xFF_FF_FF_FF);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Recorder {
        pub images: Vec<(String, i32, i32)>,
        pub texts: Vec<String>,
        pub fills: usize,
    }

    impl Canvas for Recorder {
        fn fill_rect(&mut self, _r: pvz_core::rect::Rect, _c: u32) {
            self.fills += 1;
        }
        fn draw_text(&mut self, t: &str, _x: i32, _y: i32, _c: u32) {
            self.texts.push(t.to_string());
        }
        fn text_width(&self, t: &str) -> i32 {
            t.chars().count() as i32 * 6
        }
        fn draw_image(&mut self, img: &str, x: i32, y: i32) {
            self.images.push((img.to_string(), x, y));
        }
        fn set_font(&mut self, _f: Option<&str>) {}
    }

    #[test]
    fn the_mushroom_backdrop_draws_at_the_origin() {
        let mut rec = Recorder::default();
        draw_zen_backdrop(&mut rec, ZenScene::MushroomGarden);
        assert!(
            rec.images
                .contains(&(IMAGE_BACKGROUND_MUSHROOMGARDEN.to_string(), 0, 0))
        );
    }

    #[test]
    fn the_aquarium_uses_its_own_backdrop() {
        let mut rec = Recorder::default();
        draw_zen_backdrop(&mut rec, ZenScene::Aquarium);
        assert!(rec.images.contains(&(IMAGE_AQUARIUM1.to_string(), 0, 0)));
    }

    #[test]
    fn the_toolbar_draws_four_tool_panels() {
        let mut rec = Recorder::default();
        draw_zen_toolbar(&mut rec);
        assert_eq!(rec.fills, 4);
        assert!(rec.texts.iter().any(|t| t == "[WATERING_CAN]"));
        assert!(rec.texts.iter().any(|t| t == "[BUG_SPRAY]"));
    }
}
