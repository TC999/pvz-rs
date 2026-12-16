//! Seed packet drawing: the card, the seed portrait and the cooldown shade.
//!
//! Clean-room rewrite of `DrawSeedPacket` / `SeedPacketDrawSeed`
//! (SeedPacket.cpp:211-604). The C++ picks a cel of `IMAGE_SEEDS` for the
//! packet background, then draws the plant portrait on top at a per-seed
//! scale/offset, then, while the packet recharges, re-draws both darkened and
//! clipped to the elapsed fraction, and finally prints the seed cost.
//!
//! The per-seed portrait geometry lives in [`seed_portrait`]; everything else
//! follows the draw order above exactly.

use crate::widget::Canvas;
use pvz_core::constants::SEED_PACKET_WIDTH;
use pvz_core::enums::SeedType;
use pvz_core::plant_table::{is_upgrade, plant_cost};
use pvz_core::rect::Rect;

/// The images the packet drawing names. // ref: the Sexy::IMAGE_* globals
pub const IMAGE_SEEDS: &str = "IMAGE_SEEDS";
pub const IMAGE_SEEDPACKET_LARGER: &str = "IMAGE_SEEDPACKET_LARGER";
pub const IMAGE_PACKET_PLANTS: &str = "IMAGE_PACKET_PLANTS";

/// Which cel of `IMAGE_SEEDS` is the packet's background card.
/// // ref: the aPacketBackground switch (SeedPacket.cpp:305-313)
pub fn packet_background(seed_type: SeedType) -> i32 {
    match seed_type {
        SeedType::SeedImitater => 0,
        t if is_upgrade(t) => 1,
        SeedType::SeedBeghouledButtonCrater => 3,
        SeedType::SeedBeghouledButtonShuffle => 4,
        SeedType::SeedSlotMachineSun => 5,
        SeedType::SeedSlotMachineDiamond => 6,
        SeedType::SeedZombiquariumSnorkle => 7,
        SeedType::SeedZombiquariumTrophy => 8,
        _ => 2,
    }
}

/// The portrait placement of one seed inside the packet card.
/// // ref: the aScale/aOffsetX/aOffsetY switch (SeedPacket.cpp:324-528)
pub fn seed_portrait(seed_type: SeedType) -> (f32, f32, f32) {
    use SeedType::*;
    let mut value = (0.5, 5.0, 8.0);
    match seed_type {
        SeedTallnut => value = (0.3, 12.0, 22.0),
        SeedInstantCoffee => value = (0.55, 0.0, 9.0),
        SeedCobcannon => value = (0.26, 6.0, 22.0),
        SeedCactus => value = (0.5, 9.0, 13.0),
        SeedPotatomine => value = (0.4, 8.0, 12.0),
        SeedMagnetshroom => value = (0.5, 5.0, 12.0),
        SeedFumeshroom | SeedPumpkinshell | SeedChomper | SeedDoomshroom | SeedSquash
        | SeedHypnoshroom | SeedSpikeweed | SeedSpikerock | SeedPlantern | SeedTorchwood
        | SeedTanglekelp => value = (0.4, 8.0, 12.0),
        SeedTwinsunflower | SeedGloomshroom => value = (0.45, 7.0, 14.0),
        SeedCattail => value = (0.45, 8.0, 13.0),
        SeedUmbrella => value = (0.5, 5.0, 10.0),
        SeedKernelpult => value = (0.4, 13.0, 14.0),
        SeedCabbagepult => value = (0.4, 15.0, 14.0),
        SeedMelonpult | SeedWintermelon => value = (0.35, 18.0, 19.0),
        SeedGravebuster => value = (0.4, 10.0, 15.0),
        SeedSplitpea => value = (0.45, 12.0, 12.0),
        SeedBlover => value = (0.4, 8.0, 17.0),
        SeedStarfruit => value = (0.5, 6.0, 8.0),
        SeedThreepeater => value = (0.5, 5.0, 10.0),
        SeedGatlingpea => value = (0.5, 2.0, 8.0),
        SeedZombieNormal | SeedZombieTrafficCone | SeedZombiePail => value = (0.35, -3.0, -7.0),
        SeedZombieDancer => value = (0.375, -19.0, -40.0),
        SeedZombiePolevaulter => value = (0.35, -8.0, -12.0),
        SeedZombieLadder | SeedZombieDigger | SeedZombieScreenDoor | SeedZombiePogo => {
            value = (0.35, -3.0, -10.0)
        }
        SeedZombieBungee => value = (0.3, 1.0, -1.0),
        SeedZombieFootball => value = (0.33, -7.0, -9.0),
        SeedZombieBalloon => value = (0.35, -3.0, -5.0),
        SeedZombieImp => value = (0.4, -12.0, -17.0),
        SeedZomboni => value = (0.23, 12.0, 3.0),
        SeedZombieGargantuar => value = (0.23, 4.0, 3.0),
        // the challenge buttons draw no portrait // ref: 518-525
        SeedBeghouledButtonShuffle
        | SeedBeghouledButtonCrater
        | SeedSlotMachineSun
        | SeedSlotMachineDiamond
        | SeedZombiquariumSnorkle
        | SeedZombiquariumTrophy => value = (0.0, 0.0, 0.0),
        _ => {}
    }
    value
}

/// `true` when the packet draws its portrait. // ref: aDrawSeedInMiddle
pub fn draws_portrait(seed_type: SeedType) -> bool {
    seed_portrait(seed_type).0 > 0.0
}

/// ref: the tall-seed cel shortcut in `SeedPacketDrawSeed`
/// (SeedPacket.cpp:225-276) -- oversized plants use a dedicated `IMAGE_PACKET_PLANTS`
/// cel instead of the scaled portrait when drawn at board scale.
pub fn packet_plants_cel(seed_type: SeedType) -> Option<i32> {
    use SeedType::*;
    let cel = match seed_type {
        SeedPotatomine => 0,
        SeedChomper => 1,
        SeedHypnoshroom => 2,
        SeedTallnut => 3,
        SeedBlover => 4,
        SeedPumpkinshell => 5,
        SeedTwinsunflower => 6,
        SeedCobcannon => 7,
        SeedCabbagepult => 8,
        SeedKernelpult => 9,
        SeedMelonpult => 10,
        SeedWintermelon => 11,
        SeedSpikerock => 12,
        _ => return None,
    };
    Some(cel)
}

/// Draw one seed packet card with its portrait, cooldown shade and cost.
///
/// `percent_dark` is the fraction of the card still covered by the recharge
/// shade (0 = ready), `grayness` 255 draws the card normally while lower
/// values grey it out, and `draw_cost` prints the seed cost. `scale` scales
/// the whole packet (the chooser draws at 1.0).
/// // ref: DrawSeedPacket (SeedPacket.cpp:286-604)
#[allow(clippy::too_many_arguments)]
pub fn draw_seed_packet(
    canvas: &mut dyn Canvas,
    x: f32,
    y: f32,
    seed_type: SeedType,
    imitater_type: SeedType,
    percent_dark: f32,
    grayness: i32,
    draw_cost: bool,
    scale: f32,
) {
    let cost = if draw_cost {
        plant_cost(seed_type, imitater_type, false)
    } else {
        None
    };
    draw_seed_packet_with_cost(
        canvas,
        x,
        y,
        seed_type,
        imitater_type,
        percent_dark,
        grayness,
        cost,
        scale,
    );
}

/// `DrawSeedPacket` with the cost already resolved by the caller.
///
/// The board's seed packets print `Board::GetCurrentPlantCost` (the accelerated
/// survival-endless pricing included) while the chooser / award / almanac print
/// `Plant::GetCost`; passing the number in keeps both paths on the one draw.
/// `None` = `theDrawCost == false` (no cost line at all).
/// // ref: DrawSeedPacket (SeedPacket.cpp:286-604, cost branch 564-601)
#[allow(clippy::too_many_arguments)]
pub fn draw_seed_packet_with_cost(
    canvas: &mut dyn Canvas,
    x: f32,
    y: f32,
    seed_type: SeedType,
    imitater_type: SeedType,
    percent_dark: f32,
    grayness: i32,
    cost: Option<i32>,
    scale: f32,
) {
    // ref: 288-292 -- the imitater shows the mimicked seed
    let resolved = if seed_type == SeedType::SeedImitater && imitater_type != SeedType::SeedNone {
        imitater_type
    } else {
        seed_type
    };

    // the gray/dark tint rides on the canvas colour
    let tint = if grayness != 255 {
        let g = grayness as f32 / 255.0;
        [g, g, g]
    } else if percent_dark > 0.0 {
        [0.5, 0.5, 0.5] // ref: 301 -- Color(128, 128, 128)
    } else {
        [1.0, 1.0, 1.0]
    };

    let background = packet_background(seed_type);
    // ref: 315-322 -- the enlarged board-space packet, or the normal card
    if scale > 1.0 {
        canvas.draw_image_cel_scaled(
            IMAGE_SEEDPACKET_LARGER,
            x,
            y,
            0,
            scale * 0.5,
            scale * 0.5,
            tint,
        );
    } else {
        canvas.draw_image_cel_scaled(IMAGE_SEEDS, x, y, background, scale, scale, tint);
    }

    let (portrait_scale, offset_x, offset_y) = seed_portrait(resolved);
    let offset_x = offset_x * scale;
    let offset_y = (offset_y + 1.0) * scale;
    let draws_portrait = draws_portrait(resolved);

    // ref: 225-276 -- the oversized plants each own a cel of IMAGE_PACKET_PLANTS,
    // but only while the graphics scale is <= 1: a scaled-up packet (the award
    // screen's 2x card) falls through to the plant portrait too.
    // The port used to draw cel 0 (the potato mine) for *every* seed, which is
    // why the level-1 peashooter packet showed a potato mine.
    let packet_cel = if scale <= 1.0 {
        packet_plants_cel(resolved)
    } else {
        None
    };
    if let Some(cel) = packet_cel {
        canvas.draw_image_cel_scaled(IMAGE_PACKET_PLANTS, x, y, cel, scale, scale, tint);
    } else if draws_portrait {
        // ref: 277-283 -- everything else goes through Plant::DrawSeedType,
        // which paints the plant's reanimation at the packet's scale/offset.
        // The port has no ReanimatorCache, so the shell hands the draw path the
        // seed and the placement and lets it render the plant reanimation.
        canvas.draw_seed_portrait(
            resolved,
            x + offset_x,
            y + offset_y,
            portrait_scale * scale,
            tint,
        );
    }

    // ref: 550-562 -- the recharge shade re-draws the card and the portrait
    // darkened, clipped to the elapsed height
    if percent_dark > 0.0 {
        let darkness_height = (68.0 * percent_dark).round() as i32 + 2;
        let clip = Rect::new(x as i32, y as i32, SEED_PACKET_WIDTH, darkness_height);
        // ref: SeedPacket.cpp:554 -- the recharge shade redraws at Color(64,64,64),
        // darker than the 128 base so its progress is visible.
        let shade_tint = [0.25, 0.25, 0.25];
        canvas.draw_image_cel_clipped(
            IMAGE_SEEDS,
            x as i32,
            y as i32,
            background,
            clip,
            shade_tint,
        );
        if let Some(cel) = packet_cel {
            canvas.draw_image_cel_clipped(
                IMAGE_PACKET_PLANTS,
                x as i32,
                y as i32,
                cel,
                clip,
                shade_tint,
            );
        } else if draws_portrait {
            // ref: 558-561 -- the portrait is redrawn inside the same clip, so
            // the part below the shade stays bright.
            canvas.draw_seed_portrait_clipped(
                resolved,
                x + offset_x,
                y + offset_y,
                portrait_scale * scale,
                shade_tint,
                clip,
            );
        }
    }

    // ref: 564-601 -- the seed cost in the bottom-right of the card
    if let Some(cost) = cost {
        let text = cost.to_string();
        // ref: 583-585 -- FONT_PICO129, right edge at 32, baseline at 54
        canvas.set_font(Some(FONT_PICO129));
        let text_x = x as i32 + 32 - canvas.text_width(&text);
        // ref: 584-585 -- `aTextOffsetY = GetAscent() + 54`, and
        // `PvzpDrawString` treats that y as the baseline. The port's
        // `draw_text` also treats y as the baseline (it subtracts the ascent
        // internally), so it must add the ascent itself -- without it the cost
        // sat `ascent` pixels too high on the card.
        let text_y = y as i32 + canvas.font_ascent() + 54;
        canvas.draw_text(&text, text_x, text_y, 0xFF_00_00_00);
        canvas.set_font(None);
    }
}

/// ref: FONT_PICO129 (SeedPacket.cpp:583)
pub const FONT_PICO129: &str = "FONT_PICO129";

#[cfg(test)]
mod tests {
    use super::*;
    use pvz_core::enums::SeedType;

    #[test]
    fn packet_backgrounds_follow_the_cpp_switch() {
        // ref: SeedPacket.cpp:305-313
        assert_eq!(packet_background(SeedType::SeedImitater), 0);
        assert_eq!(packet_background(SeedType::SeedGatlingpea), 1, "an upgrade");
        assert_eq!(packet_background(SeedType::SeedPeashooter), 2);
        assert_eq!(packet_background(SeedType::SeedBeghouledButtonCrater), 3);
        assert_eq!(packet_background(SeedType::SeedBeghouledButtonShuffle), 4);
        assert_eq!(packet_background(SeedType::SeedSlotMachineSun), 5);
        assert_eq!(packet_background(SeedType::SeedSlotMachineDiamond), 6);
        assert_eq!(packet_background(SeedType::SeedZombiquariumSnorkle), 7);
        assert_eq!(packet_background(SeedType::SeedZombiquariumTrophy), 8);
    }

    #[test]
    fn portraits_match_the_cpp_geometry_table() {
        // ref: the switch at SeedPacket.cpp:324-528
        let (scale, x, y) = seed_portrait(SeedType::SeedTallnut);
        assert_eq!((scale, x, y), (0.3, 12.0, 22.0));
        let (scale, x, y) = seed_portrait(SeedType::SeedMelonpult);
        assert_eq!((scale, x, y), (0.35, 18.0, 19.0));
        let (scale, x, y) = seed_portrait(SeedType::SeedPeashooter);
        assert_eq!((scale, x, y), (0.5, 5.0, 8.0), "the default");
        // the challenge buttons draw no portrait at all
        assert_eq!(seed_portrait(SeedType::SeedBeghouledButtonShuffle).0, 0.0);
    }

    #[test]
    fn oversized_plants_map_to_their_packet_plants_cel() {
        // ref: SeedPacket.cpp:225-276
        assert_eq!(packet_plants_cel(SeedType::SeedPotatomine), Some(0));
        assert_eq!(packet_plants_cel(SeedType::SeedChomper), Some(1));
        assert_eq!(packet_plants_cel(SeedType::SeedTallnut), Some(3));
        assert_eq!(packet_plants_cel(SeedType::SeedSpikerock), Some(12));
        assert_eq!(packet_plants_cel(SeedType::SeedPeashooter), None);
    }

    /// A normal seed must not borrow the potato mine's cel.
    ///
    /// The packet used to draw cel 0 of `IMAGE_PACKET_PLANTS` for *every* seed
    /// that was not oversized, and cel 0 is the potato mine -- which is why the
    /// level-1 peashooter card showed a potato mine. Only the seeds in the
    /// oversized table may take a cel; the rest go through the portrait hook.
    #[test]
    fn only_the_oversized_seeds_take_a_packet_plants_cel() {
        // ref: SeedPacket.cpp:225-276 -- the cel ladder names these and nothing else
        for seed in [
            SeedType::SeedPotatomine,
            SeedType::SeedChomper,
            SeedType::SeedHypnoshroom,
            SeedType::SeedTallnut,
            SeedType::SeedBlover,
            SeedType::SeedPumpkinshell,
            SeedType::SeedTwinsunflower,
            SeedType::SeedCobcannon,
            SeedType::SeedCabbagepult,
            SeedType::SeedKernelpult,
            SeedType::SeedMelonpult,
            SeedType::SeedWintermelon,
            SeedType::SeedSpikerock,
        ] {
            assert!(packet_plants_cel(seed).is_some(), "{seed:?} has a cel");
        }
        // the level-1 seed is the one that regressed
        assert_eq!(
            packet_plants_cel(SeedType::SeedPeashooter),
            None,
            "the peashooter draws its reanimation portrait, not a packet cel"
        );
        assert!(draws_portrait(SeedType::SeedPeashooter));
    }

    /// A drawn packet asks for the seed's own portrait, never cel 0.
    #[test]
    fn a_peashooter_packet_requests_its_own_portrait() {
        use crate::widget::Canvas;
        use pvz_core::rect::Rect;
        use std::cell::RefCell;

        #[derive(Default)]
        struct Recorder {
            portraits: RefCell<Vec<SeedType>>,
            cels: RefCell<Vec<(String, i32)>>,
            font: Option<String>,
        }
        impl Canvas for Recorder {
            fn fill_rect(&mut self, _r: Rect, _c: u32) {}
            fn draw_text(&mut self, _t: &str, _x: i32, _y: i32, _c: u32) {}
            fn text_width(&self, t: &str) -> i32 {
                t.chars().count() as i32 * 4
            }
            fn draw_image_cel(&mut self, image: &str, _x: i32, _y: i32, cel: i32) {
                self.cels.borrow_mut().push((image.to_string(), cel));
            }
            fn draw_image_cel_scaled(
                &mut self,
                image: &str,
                _x: f32,
                _y: f32,
                cel: i32,
                _sx: f32,
                _sy: f32,
                _t: [f32; 3],
            ) {
                self.cels.borrow_mut().push((image.to_string(), cel));
            }
            fn draw_seed_portrait(
                &mut self,
                seed: SeedType,
                _x: f32,
                _y: f32,
                _scale: f32,
                _tint: [f32; 3],
            ) {
                self.portraits.borrow_mut().push(seed);
            }
            fn set_font(&mut self, font: Option<&str>) {
                self.font = font.map(|f| f.to_string());
            }
        }

        let mut rec = Recorder::default();
        draw_seed_packet(
            &mut rec,
            0.0,
            0.0,
            SeedType::SeedPeashooter,
            SeedType::SeedNone,
            0.0,
            255,
            true,
            1.0,
        );
        assert_eq!(
            rec.portraits.borrow().as_slice(),
            &[SeedType::SeedPeashooter],
            "the card asks for the peashooter's portrait"
        );
        // the only cel drawn is the card background; no IMAGE_PACKET_PLANTS cel
        assert!(
            rec.cels
                .borrow()
                .iter()
                .all(|(image, _)| image != IMAGE_PACKET_PLANTS),
            "the packet must not paint a IMAGE_PACKET_PLANTS cel: {:?}",
            rec.cels.borrow()
        );
    }

    /// A packet drawn larger than 1x does not take the `IMAGE_PACKET_PLANTS`
    /// shortcut: `SeedPacketDrawSeed` gates every cel branch on `mScaleX <= 1`.
    #[test]
    fn a_scaled_packet_falls_back_to_the_portrait() {
        use crate::widget::Canvas;
        use pvz_core::rect::Rect;

        #[derive(Default)]
        struct R {
            cels: Vec<(String, i32)>,
            portraits: Vec<SeedType>,
        }
        impl Canvas for R {
            fn fill_rect(&mut self, _r: Rect, _c: u32) {}
            fn draw_text(&mut self, _t: &str, _x: i32, _y: i32, _c: u32) {}
            fn text_width(&self, t: &str) -> i32 {
                t.chars().count() as i32 * 4
            }
            fn draw_image_cel_scaled(
                &mut self,
                image: &str,
                _x: f32,
                _y: f32,
                cel: i32,
                _sx: f32,
                _sy: f32,
                _t: [f32; 3],
            ) {
                self.cels.push((image.to_string(), cel));
            }
            fn draw_seed_portrait(
                &mut self,
                seed: SeedType,
                _x: f32,
                _y: f32,
                _scale: f32,
                _tint: [f32; 3],
            ) {
                self.portraits.push(seed);
            }
        }

        let mut rec = R::default();
        // Tall-nut has a packet cel, but at 2x the original draws its portrait
        draw_seed_packet(
            &mut rec,
            0.0,
            0.0,
            SeedType::SeedTallnut,
            SeedType::SeedNone,
            0.0,
            255,
            false,
            2.0,
        );
        assert_eq!(rec.portraits, vec![SeedType::SeedTallnut]);
        assert!(
            rec.cels
                .iter()
                .all(|(image, _)| image != IMAGE_PACKET_PLANTS),
            "a 2x packet must not use a IMAGE_PACKET_PLANTS cel"
        );
        // the enlarged card background is the larger sheet's cel 0
        assert!(rec.cels.contains(&(IMAGE_SEEDPACKET_LARGER.to_string(), 0)));
    }

    /// The recharge shade is a *height*, one that follows what is left.
    // ref: SeedPacket.cpp:550-552 -- aDarknessHeight = 68 * aPercentDark + 2
    #[test]
    fn the_recharge_shade_height_follows_the_remaining_percentage() {
        use crate::widget::Canvas;
        use pvz_core::rect::Rect;
        use std::cell::RefCell;

        #[derive(Default)]
        struct Recorder {
            clips: RefCell<Vec<Rect>>,
        }
        impl Canvas for Recorder {
            fn fill_rect(&mut self, _r: Rect, _c: u32) {}
            fn draw_text(&mut self, _t: &str, _x: i32, _y: i32, _c: u32) {}
            fn text_width(&self, t: &str) -> i32 {
                t.chars().count() as i32 * 4
            }
            fn draw_image_cel_clipped(
                &mut self,
                _image: &str,
                _x: i32,
                _y: i32,
                _cel: i32,
                clip: Rect,
                _tint: [f32; 3],
            ) {
                self.clips.borrow_mut().push(clip);
            }
        }
        let shade_height = |percent: f32| {
            let mut rec = Recorder::default();
            draw_seed_packet(
                &mut rec,
                10.0,
                20.0,
                SeedType::SeedPeashooter,
                SeedType::SeedNone,
                percent,
                255,
                true,
                1.0,
            );
            let clips = rec.clips.borrow();
            assert!(!clips.is_empty(), "a recharging card paints its shade");
            let clip = clips[0];
            assert_eq!(clip.x, 10, "the shade is anchored to the card");
            assert_eq!(clip.y, 20);
            assert_eq!(clip.width, SEED_PACKET_WIDTH);
            clip.height
        };

        // a card that just started recharging is fully covered
        assert_eq!(shade_height(1.0), 70, "68 + 2");
        // half of the recharge left: half a card of shade
        assert_eq!(shade_height(0.5), 36);
        // and nothing once the card is ready
        let mut ready = Recorder::default();
        draw_seed_packet(
            &mut ready,
            10.0,
            20.0,
            SeedType::SeedPeashooter,
            SeedType::SeedNone,
            0.0,
            255,
            true,
            1.0,
        );
        assert!(
            ready.clips.borrow().is_empty(),
            "a ready card is never shaded"
        );
    }
}
