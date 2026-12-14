//! The seed bank strip drawing.
//!
//! Clean-room rewrite of `SeedBank::Draw` (SeedPacket.cpp:929-993). The bank
//! draws its background (with the sliding extra strip for wide banks), the
//! conveyor belt for conveyor levels, the slot machine bank for slot levels,
//! one packet per slot (through [`draw_seed_packet`]), and the sun-money
//! counter at the left.
//!
//! The packet array is a **draw input**: the packets are populated by the
//! gameplay batch that owns the seed-choosing flow; the renderer only paints
//! what it is given, mirroring the C++ which draws from `mSeedPackets`.

use crate::draw_packet::draw_seed_packet;
use crate::widget::Canvas;
use pvz_core::enums::SeedType;
use pvz_core::plant_table::plant_cost;
use pvz_core::seed_bank::{SeedBank, SeedPacket};

/// The images the bank drawing names. // ref: the Sexy::IMAGE_* globals
pub const IMAGE_SEEDBANK: &str = "IMAGE_SEEDBANK";
pub const IMAGE_CONVEYORBELT_BACKDROP: &str = "IMAGE_CONVEYORBELT_BACKDROP";
pub const IMAGE_CONVEYORBELT: &str = "IMAGE_CONVEYORBELT";
pub const IMAGE_SUNBANK: &str = "IMAGE_SUNBANK";

/// ref: FONT_CONTINUUMBOLD14 (SeedPacket.cpp:985)
pub const FONT_CONTINUUMBOLD14: &str = "FONT_CONTINUUMBOLD14";

/// ref: SeedBank::Draw (929-993)
///
/// `slot_machine` / `conveyor` route the background: the caller owns the
/// level flags (the C++ reads them off `Board`/`LawnApp`).
/// `darken_active` mirrors `mApp->mGameScene != SCENE_PLAYING`: while the
/// cutscene runs the packets take the bank's `cut_scene_darken` grayness and
/// their shade is dropped.
#[allow(clippy::too_many_arguments)]
pub fn draw_seed_bank(
    canvas: &mut dyn Canvas,
    bank: &SeedBank,
    packets: &[SeedPacket],
    sun_money: i32,
    sun_being_collected: i32,
    out_of_money_counter: i32,
    darken_active: bool,
    slot_machine: bool,
    conveyor: bool,
) {
    // ref: 942-958 -- three bank flavours
    if slot_machine {
        canvas.draw_image(IMAGE_SUNBANK, 0, 0);
    } else if conveyor {
        canvas.draw_image(IMAGE_CONVEYORBELT_BACKDROP, 83, 0);
        // ref: 949 -- the belt scrolls on a 6-cel strip
        canvas.draw_image_cel(
            IMAGE_CONVEYORBELT,
            90,
            63,
            bank.conveyor_belt_counter / 4 % 6,
        );
    } else {
        // ref: 954-957 -- the extra strip slides in on wide banks
        let extra = SeedBank::extra_width(bank.num_packets);
        let src = pvz_core::rect::Rect::new(bank.width - extra - 12, 0, extra + 12, bank.height);
        canvas.draw_image(IMAGE_SEEDBANK, 0, 0);
        canvas.draw_image_rect(IMAGE_SEEDBANK, bank.width - 12, 0, src);
    }

    // The C++ hides the whole strip only before the cutscene preloads
    // (931-934); darken_active tints the *packets*, never the plate, so the
    // strip stays on screen through the whole intro.
    // ref: 960-968 -- one packet per slot. The C++ widget owns mBoard and
    // reads the sun wallet itself (SeedPacket::Draw 646-680); the port passes it
    // in, which is why `sun_money` exists even for the conveyor bank.
    let can_afford = |packet: &SeedPacket| {
        if packet.packet_type == SeedType::SeedNone {
            return true;
        }
        let cost = plant_cost(packet.packet_type, packet.imitater_type, false).unwrap_or(0);
        // ref: Board::CanTakeSunMoney (8484-8487) -- the sun already in flight
        // counts, which is why the card brightens as the sun is clicked, not
        // when it lands
        cost <= sun_money + sun_being_collected
    };
    for packet in packets.iter().take(bank.num_packets as usize) {
        if packet.packet_type == SeedType::SeedNone {
            continue;
        }
        // ref: 606-619 + 652-656 -- the recharge shade fraction. The intro drops
        // the shade entirely and greys the whole card with mCutSceneDarken.
        let percent_dark = if darken_active || packet.active {
            0.0
        } else if packet.refresh_time == 0 {
            1.0
        } else {
            (packet.refresh_time - packet.refresh_counter) as f32 / packet.refresh_time as f32
        };
        // ref: 652-680 -- the draw-time grayness. A cut scene or a recharging
        // card greys the card, and a charged card the wallet cannot pay for is
        // greyed too: 128 over an *empty* shade. Without that branch a card
        // kept its full colour after the cooldown ended even though the player
        // had no sun for it, so the only cue left was the click's buzzer.
        let grayness = if darken_active {
            bank.cut_scene_darken
        } else if packet.active && !can_afford(packet) && !conveyor {
            128
        } else {
            255
        };
        let x = packet.x + packet.offset_x;
        draw_seed_packet(
            canvas,
            x as f32,
            packet.y as f32,
            packet.packet_type,
            packet.imitater_type,
            percent_dark,
            grayness,
            true,
            1.0,
        );
    }

    // ref: 970 -- clear any per-packet clip
    canvas.set_font(None);

    // ref: 976-986 -- the sun money counter
    if !conveyor {
        let text = sun_money.max(0).to_string();
        // ref: 980-983 -- mOutOfMoneyCounter > 0 && % 20 < 10 flashes red
        let red = out_of_money_counter > 0 && out_of_money_counter % 20 < 10;
        let color = if red { 0xFF_FF_00_00 } else { 0xFF_00_00_00 };
        canvas.set_font(Some(FONT_CONTINUUMBOLD14));
        // ref: 985 -- DS_ALIGN_CENTER at (34, 78)
        let width = canvas.text_width(&text);
        canvas.draw_text(&text, 34 - width / 2, 78, color);
        canvas.set_font(None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::widget::Canvas;
    use pvz_core::rect::Rect;

    /// Records what a draw call looked like.
    #[derive(Default)]
    struct Recorder {
        pub texts: Vec<(String, i32, i32, u32)>,
        pub fonts: Vec<Option<String>>,
        pub images: Vec<String>,
        pub cels: Vec<(String, i32, [f32; 3])>,
    }

    impl Canvas for Recorder {
        fn fill_rect(&mut self, _rect: Rect, _color: u32) {}
        fn draw_text(&mut self, text: &str, x: i32, y: i32, color: u32) {
            self.texts.push((text.to_string(), x, y, color));
        }
        fn text_width(&self, text: &str) -> i32 {
            text.chars().count() as i32 * 4
        }
        fn draw_image(&mut self, image: &str, _x: i32, _y: i32) {
            self.images.push(image.to_string());
        }
        fn draw_image_rect(&mut self, image: &str, _x: i32, _y: i32, _src: Rect) {
            self.images.push(image.to_string());
        }
        fn draw_image_cel_scaled(
            &mut self,
            image: &str,
            _x: f32,
            _y: f32,
            cel: i32,
            _sx: f32,
            _sy: f32,
            tint: [f32; 3],
        ) {
            self.cels.push((image.to_string(), cel, tint));
        }
        fn set_font(&mut self, font: Option<&str>) {
            self.fonts.push(font.map(|f| f.to_string()));
        }
    }

    fn bank_with(num_packets: i32) -> SeedBank {
        SeedBank {
            x: 0,
            y: 0,
            width: 446,
            height: 87,
            num_packets,
            cut_scene_darken: 255,
            conveyor_belt_counter: 0,
        }
    }

    #[test]
    fn the_bank_draws_background_packets_and_the_sun_counter() {
        let mut rec = Recorder::default();
        let mut packet = SeedPacket::default();
        packet.packet_type = SeedType::SeedPeashooter;
        packet.active = true;
        packet.x = 85;
        packet.y = 8;
        draw_seed_bank(
            &mut rec,
            &bank_with(1),
            &[packet],
            250,
            0,
            0,
            false,
            false,
            false,
        );

        // background first, then the packet's own images
        assert!(rec.images.contains(&IMAGE_SEEDBANK.to_string()));
        // the packet's cost text first, then the sun counter
        assert_eq!(rec.texts.len(), 2, "packet cost + sun counter");
        // the sun counter: "250" centered at 34, at y=78, black
        assert_eq!(rec.texts[1].0, "250");
        assert_eq!(rec.texts[1].2, 78);
        assert_eq!(rec.texts[1].3, 0xFF_00_00_00);
    }

    #[test]
    fn the_out_of_money_flash_uses_red() {
        let mut rec = Recorder::default();
        draw_seed_bank(&mut rec, &bank_with(0), &[], 0, 0, 5, false, false, false);
        assert_eq!(rec.texts[0].3, 0xFF_FF_00_00);

        // off the flash window it goes back to black
        let mut rec2 = Recorder::default();
        draw_seed_bank(&mut rec2, &bank_with(0), &[], 0, 0, 15, false, false, false);
        assert_eq!(rec2.texts[0].3, 0xFF_00_00_00);
    }

    #[test]
    fn an_unaffordable_ready_card_is_greyed_until_the_sun_arrives() {
        // ref: SeedPacket::Draw (646-680) -- a *charged* card the wallet cannot
        // pay for still takes grayness 128, over an empty shade. Missing this
        // branch left the card at full colour the moment its cooldown ended,
        // even though the player had no sun for it.
        let packet = SeedPacket {
            packet_type: SeedType::SeedPeashooter, // 100 sun
            active: true,
            x: 85,
            y: 8,
            ..SeedPacket::default()
        };

        let card_tint = |sun: i32, collected: i32| -> [f32; 3] {
            let mut rec = Recorder::default();
            draw_seed_bank(
                &mut rec,
                &bank_with(1),
                &[packet],
                sun,
                collected,
                0,
                false,
                false,
                false,
            );
            rec.cels
                .iter()
                .find(|(image, cel, _)| image == "IMAGE_SEEDS" && *cel == 2)
                .map(|(_, _, tint)| *tint)
                .expect("the card background is drawn")
        };

        let grey = 128.0 / 255.0;
        for channel in card_tint(50, 0) {
            assert!(
                (channel - grey).abs() < 1e-4,
                "50 sun < 100: the card is grey"
            );
        }
        // ref: Board::CanTakeSunMoney -- the sun already in flight counts, so the
        // card brightens as the sun is clicked, not when it lands
        assert_eq!(card_tint(50, 50), [1.0, 1.0, 1.0]);
        // and with enough sun the card is at full colour
        assert_eq!(card_tint(100, 0), [1.0, 1.0, 1.0]);
    }

    #[test]
    fn a_darkened_bank_still_paints_its_plate() {
        // ref: 931-934 -- only `IsBeforePreloading` hides the strip; the cutscene
        // darken tints the *packets*, never the plate. Hiding the whole bank on
        // the darken kept the strip off screen for the entire intro and for the
        // seed chooser, which sits over it.
        let mut rec = Recorder::default();
        draw_seed_bank(&mut rec, &bank_with(0), &[], 100, 0, 0, true, false, false);
        assert!(rec.images.contains(&IMAGE_SEEDBANK.to_string()));
        assert_eq!(rec.texts.len(), 1, "the sun counter still paints");
    }
}
