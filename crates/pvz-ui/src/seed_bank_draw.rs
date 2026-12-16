//! The seed bank strip drawing.
//!
//! Clean-room rewrite of `SeedBank::Draw` (SeedPacket.cpp:929-993) and the
//! per-packet `SeedPacket::Draw` state machine (606-684). The bank draws its
//! background (with the sliding extra strip for wide banks), the conveyor belt
//! for conveyor levels, the slot machine bank for slot levels, one packet per
//! slot (through [`draw_seed_packet`]), the slot-machine overlay and the
//! sun-money counter at the left.
//!
//! The bank and packets are drawn at their live board coordinates: `bank.x/y`
//! is the widget translation the C++ gets from `BeginDraw`, and every offset
//! inside this module is relative to it.

use crate::draw_packet::{draw_seed_packet, draw_seed_packet_with_cost};
use crate::widget::Canvas;
use pvz_core::board::Board;
use pvz_core::constants::{BOARD_HEIGHT, SEED_PACKET_HEIGHT, SEED_PACKET_WIDTH};
use pvz_core::enums::{GameMode, SeedType, TutorialState};
use pvz_core::rect::Rect;
use pvz_core::seed_bank::{SeedBank, SeedPacket};

/// The shipped `IMAGE_SEEDBANK` sheet size (446x87). // ref: SeedBank::SeedBank
/// (SeedPacket.cpp:921-922) takes the dimensions straight from the image.
const SEEDBANK_IMAGE_WIDTH: i32 = 446;

/// The images the bank drawing names. // ref: the Sexy::IMAGE_* globals
pub const IMAGE_SEEDBANK: &str = "IMAGE_SEEDBANK";
pub const IMAGE_CONVEYORBELT_BACKDROP: &str = "IMAGE_CONVEYORBELT_BACKDROP";
pub const IMAGE_CONVEYORBELT: &str = "IMAGE_CONVEYORBELT";
pub const IMAGE_SUNBANK: &str = "IMAGE_SUNBANK";
pub const IMAGE_SLOTMACHINE_OVERLAY: &str = "IMAGE_SLOTMACHINE_OVERLAY";

/// ref: FONT_CONTINUUMBOLD14 (SeedPacket.cpp:985)
pub const FONT_CONTINUUMBOLD14: &str = "FONT_CONTINUUMBOLD14";

/// One packet's `DrawSeedPacket` arguments after `SeedPacket::Draw` resolved
/// them. // ref: SeedPacket.cpp:606-684
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PacketDrawState {
    /// fraction of the card covered by the recharge shade (0 = ready)
    pub percent_dark: f32,
    /// `aGrayness`: 255 full colour, lower greys the card
    pub grayness: i32,
    /// `aDrawCost`: false on conveyor and slot-machine levels
    pub draw_cost: bool,
    /// `GetCurrentPlantCost` (accelerated survival-endless pricing included)
    pub cost: i32,
}

/// The seed a packet shows: an Imitater paints what it mimics.
fn displayed_seed(packet: &SeedPacket) -> SeedType {
    if packet.packet_type == SeedType::SeedImitater && packet.imitater_type != SeedType::SeedNone {
        packet.imitater_type
    } else {
        packet.packet_type
    }
}

/// ref: GetFlashingColor (PvzpCommon.cpp:969-977)
fn flashing_grayness(counter: u32, flash_time: i32) -> i32 {
    let flash_time = flash_time.max(2);
    let age = (counter % flash_time as u32) as i32;
    let half = flash_time / 2;
    (200 * (half - age).abs() / half + 55).clamp(0, 255)
}

/// The per-packet arguments `SeedPacket::Draw` (SeedPacket.cpp:606-684) hands
/// `DrawSeedPacket`.
///
/// `scene_is_playing` mirrors `mApp->mGameScene == SCENE_PLAYING`: outside a
/// playing scene the bank's `mCutSceneDarken` greys the cards and their shade
/// is dropped. The board owns the rest (mode, tutorial state, wallet,
/// `mMainCounter`).
pub fn packet_draw_state(
    board: &Board,
    packet: &SeedPacket,
    scene_is_playing: bool,
) -> PacketDrawState {
    use SeedType::*;
    use TutorialState::*;

    let mut percent_dark = if !packet.active {
        if packet.refresh_time == 0 {
            1.0
        } else {
            (packet.refresh_time - packet.refresh_counter) as f32 / packet.refresh_time as f32
        }
    } else {
        0.0
    };

    // ref: 639-643 -- a conveyor or slot machine level never draws a cost
    let draw_cost = !(board.has_conveyor_belt_seed_bank() || board.is_slot_machine_level());
    let cost = board.current_plant_cost(packet.packet_type, packet.imitater_type);

    let beghouled = matches!(
        board.game_mode,
        GameMode::GamemodeChallengeBeghouled | GameMode::GamemodeChallengeBeghouledTwist
    );

    // ref: 646-680 -- the aGrayness ladder, in the same order and with the same
    // side effects on aPercentDark. The order is the behaviour: a tutorial
    // flash outranks the cut-scene darken, and the easy-planting cheat only
    // drops the shade when no earlier branch already took over.
    let mut grayness = 255;
    if beghouled && !packet.active {
        grayness = 64;
    } else if !scene_is_playing {
        grayness = board.seed_bank.cut_scene_darken;
        percent_dark = 0.0;
    } else if board.base.tutorial_state == TutorialWhackAZombiePickSeed
        || (board.base.tutorial_state == TutorialLevel1PickUpPeashooter
            && board.base.tutorial_timer == -1
            && packet.packet_type == SeedPeashooter)
        || (matches!(
            board.base.tutorial_state,
            TutorialLevel2PickUpSunflower | TutorialMoresunPickUpSunflower
        ) && packet.packet_type == SeedSunflower)
    {
        grayness = flashing_grayness(board.base.main_counter, 75);
    } else if board.easy_planting_cheat {
        percent_dark = 0.0;
    } else if (!board.can_take_sun_money(cost) && draw_cost)
        || percent_dark > 1.0
        || !board.planting_requirements_met(displayed_seed(packet))
    {
        grayness = 128;
    }

    PacketDrawState {
        percent_dark,
        grayness,
        draw_cost,
        cost,
    }
}

/// ref: SeedBank::Draw (SeedPacket.cpp:929-993)
///
/// `scene_is_playing` mirrors `mApp->mGameScene == SCENE_PLAYING`. Every
/// coordinate is offset by the bank's live `x/y` (the C++ widget translation),
/// so the intro slide and the 10 px rest offset land where the original puts
/// them.
pub fn draw_seed_bank(canvas: &mut dyn Canvas, board: &Board, scene_is_playing: bool) {
    let bank = &board.seed_bank;
    let packets = &board.seed_packets;
    let x0 = bank.x;
    let y0 = bank.y;
    let slot_machine = board.is_slot_machine_level();
    let conveyor = board.has_conveyor_belt_seed_bank();

    // ref: 942-958 -- three bank flavours
    if slot_machine {
        canvas.draw_image(IMAGE_SUNBANK, x0, y0);
    } else if conveyor {
        canvas.draw_image(IMAGE_CONVEYORBELT_BACKDROP, x0 + 83, y0);
        // ref: 949 -- the belt scrolls on a 6-cel strip
        canvas.draw_image_cel(
            IMAGE_CONVEYORBELT,
            x0 + 90,
            y0 + 63,
            bank.conveyor_belt_counter / 4 % 6,
        );
        // ref: 950 -- the belt's window: cards still sliding in stay inside it
        canvas.set_clip_rect(Some(Rect::new(x0 + 90, y0, 501, BOARD_HEIGHT)));
    } else {
        // ref: 954-957 -- the extra strip slides out on wide banks. The source
        // and the destination both use the sheet's own width (446), not the
        // widened mWidth the bank reports.
        let extra = SeedBank::extra_width(bank.num_packets);
        let (sheet_width, sheet_height) = canvas
            .image_cel_size(IMAGE_SEEDBANK)
            .unwrap_or((SEEDBANK_IMAGE_WIDTH, bank.height));
        let src = Rect::new(sheet_width - extra - 12, 0, extra + 12, sheet_height);
        canvas.draw_image(IMAGE_SEEDBANK, x0, y0);
        canvas.draw_image_rect(IMAGE_SEEDBANK, x0 + sheet_width - 12, y0, src);
    }

    let count = bank.num_packets.max(0).min(packets.len() as i32) as usize;
    for packet in packets.iter().take(count) {
        if packet.packet_type == SeedType::SeedNone {
            continue;
        }

        // ref: 621-630 -- a slot-machine packet rolls vertically: the outgoing
        // card leaves the top while the next one comes in from the bottom,
        // both grey and clipped to the packet's own 50x70 window.
        if packet.slot_machine_countdown > 0 {
            let offset_y =
                (-(SEED_PACKET_HEIGHT as f32) * packet.slot_machining_position).round() as i32;
            let card_x = x0 + packet.x;
            let card_y = y0 + packet.y;
            canvas.set_clip_rect(Some(Rect::new(
                card_x,
                card_y,
                SEED_PACKET_WIDTH,
                SEED_PACKET_HEIGHT,
            )));
            draw_seed_packet(
                canvas,
                card_x as f32,
                (card_y + offset_y) as f32,
                packet.packet_type,
                SeedType::SeedNone,
                0.0,
                128,
                false,
                1.0,
            );
            draw_seed_packet(
                canvas,
                card_x as f32,
                (card_y + SEED_PACKET_HEIGHT + offset_y) as f32,
                packet.slot_machining_next_seed,
                SeedType::SeedNone,
                0.0,
                128,
                false,
                1.0,
            );
            canvas.set_clip_rect(None);
            continue;
        }

        // ref: 631-683 -- the normal packet: resolve its greyness/shade/cost,
        // then draw it at mOffsetX (the conveyor slide) from the bank origin.
        let state = packet_draw_state(board, packet, scene_is_playing);
        let cost = state.draw_cost.then_some(state.cost);
        let x = x0 + packet.x + packet.offset_x;
        let y = y0 + packet.y;
        draw_seed_packet_with_cost(
            canvas,
            x as f32,
            y as f32,
            packet.packet_type,
            packet.imitater_type,
            state.percent_dark,
            state.grayness,
            cost,
            1.0,
        );
    }

    // ref: 970 -- clear the per-packet / belt clip
    canvas.set_clip_rect(None);

    // ref: 971-974 -- the slot-machine handle plate sits over the strip
    if slot_machine && bank.y > -bank.height {
        canvas.draw_image(IMAGE_SLOTMACHINE_OVERLAY, x0 + 189, y0 - 2);
    }

    // ref: 976-986 -- the sun money counter
    if !conveyor {
        let text = board.base.sun_money.max(0).to_string();
        // ref: 980-983 -- mOutOfMoneyCounter > 0 && % 20 < 10 flashes red
        let red = board.base.out_of_money_counter > 0 && board.base.out_of_money_counter % 20 < 10;
        let color = if red { 0xFF_FF_00_00 } else { 0xFF_00_00_00 };
        canvas.set_font(Some(FONT_CONTINUUMBOLD14));
        // ref: 985 -- DS_ALIGN_CENTER at (34, 78)
        let width = canvas.text_width(&text);
        canvas.draw_text(&text, x0 + 34 - width / 2, y0 + 78, color);
        canvas.set_font(None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::draw_packet::IMAGE_SEEDS;
    use crate::widget::Canvas;
    use pvz_core::enums::BackgroundType;
    use pvz_core::rect::Rect;

    /// Records what a draw call looked like.
    #[derive(Default)]
    struct Recorder {
        pub texts: Vec<(String, i32, i32, u32)>,
        pub fonts: Vec<Option<String>>,
        pub images: Vec<(String, i32, i32)>,
        pub rects: Vec<(String, i32, i32, Rect)>,
        pub cels: Vec<(String, i32, i32, i32, [f32; 3])>,
        pub clipped: Vec<(String, i32, Rect, [f32; 3])>,
        pub portraits: Vec<(SeedType, f32, f32, f32, [f32; 3])>,
        pub clipped_portraits: Vec<(SeedType, f32, f32, f32, [f32; 3], Rect)>,
        pub clip_calls: Vec<Option<Rect>>,
    }

    impl Recorder {
        fn card_tint(&self) -> [f32; 3] {
            self.cels
                .iter()
                .find(|(image, cel, _, _, _)| image == IMAGE_SEEDS && *cel == 2)
                .map(|(_, _, _, _, tint)| *tint)
                .expect("the card background is drawn")
        }
    }

    impl Canvas for Recorder {
        fn fill_rect(&mut self, _rect: Rect, _color: u32) {}
        fn draw_text(&mut self, text: &str, x: i32, y: i32, color: u32) {
            self.texts.push((text.to_string(), x, y, color));
        }
        fn text_width(&self, text: &str) -> i32 {
            text.chars().count() as i32 * 4
        }
        fn draw_image(&mut self, image: &str, x: i32, y: i32) {
            self.images.push((image.to_string(), x, y));
        }
        fn draw_image_rect(&mut self, image: &str, x: i32, y: i32, src: Rect) {
            self.rects.push((image.to_string(), x, y, src));
        }
        fn draw_image_cel(&mut self, image: &str, x: i32, y: i32, cel: i32) {
            self.cels
                .push((image.to_string(), cel, x, y, [1.0, 1.0, 1.0]));
        }
        fn draw_image_cel_scaled(
            &mut self,
            image: &str,
            x: f32,
            y: f32,
            cel: i32,
            _sx: f32,
            _sy: f32,
            tint: [f32; 3],
        ) {
            self.cels
                .push((image.to_string(), cel, x as i32, y as i32, tint));
        }
        fn draw_image_cel_clipped(
            &mut self,
            image: &str,
            x: i32,
            _y: i32,
            _cel: i32,
            clip: Rect,
            tint: [f32; 3],
        ) {
            self.clipped.push((image.to_string(), x, clip, tint));
        }
        fn draw_seed_portrait(
            &mut self,
            seed: SeedType,
            x: f32,
            y: f32,
            scale: f32,
            tint: [f32; 3],
        ) {
            self.portraits.push((seed, x, y, scale, tint));
        }
        fn draw_seed_portrait_clipped(
            &mut self,
            seed: SeedType,
            x: f32,
            y: f32,
            scale: f32,
            tint: [f32; 3],
            clip: Rect,
        ) {
            self.clipped_portraits.push((seed, x, y, scale, tint, clip));
        }
        fn set_font(&mut self, font: Option<&str>) {
            self.fonts.push(font.map(|f| f.to_string()));
        }
        fn set_clip_rect(&mut self, clip: Option<Rect>) {
            self.clip_calls.push(clip);
        }
    }

    fn board_with(num_packets: i32, x: i32, y: i32) -> Board {
        let mut board = Board::new(BackgroundType::Background1Day, GameMode::GamemodeAdventure);
        board.seed_bank.num_packets = num_packets;
        board.seed_bank.width = 446 + SeedBank::extra_width(num_packets);
        board.seed_bank.x = x;
        board.seed_bank.y = y;
        board
    }

    fn peashooter(x: i32, y: i32) -> SeedPacket {
        SeedPacket {
            packet_type: SeedType::SeedPeashooter,
            active: true,
            x,
            y,
            ..SeedPacket::default()
        }
    }

    #[test]
    fn the_bank_draws_background_packets_and_the_sun_counter() {
        let mut board = board_with(1, 10, 0);
        let mut packet = peashooter(85, 8);
        packet.packet_type = SeedType::SeedPeashooter;
        board.seed_packets[0] = packet;
        board.base.sun_money = 250;

        let mut rec = Recorder::default();
        draw_seed_bank(&mut rec, &board, true);

        // the plate is translated by the bank's live position, like the C++ widget
        assert!(rec.images.contains(&(IMAGE_SEEDBANK.to_string(), 10, 0)));
        // the packet's cost text first, then the sun counter
        assert_eq!(rec.texts.len(), 2, "packet cost + sun counter");
        assert_eq!(rec.texts[0].0, "100");
        assert_eq!(rec.texts[0].1, 10 + 85 + 32 - 12);
        // the sun counter: "250" centred on the bank origin + (34, 78), black
        assert_eq!(rec.texts[1].0, "250");
        assert_eq!(rec.texts[1].1, 10 + 34 - 6);
        assert_eq!(rec.texts[1].2, 78);
        assert_eq!(rec.texts[1].3, 0xFF_00_00_00);
    }

    #[test]
    fn the_packet_is_drawn_at_the_bank_plus_its_slide_offset() {
        let mut board = board_with(1, 10, 20);
        let mut packet = peashooter(85, 8);
        packet.offset_x = 30;
        board.seed_packets[0] = packet;

        let mut rec = Recorder::default();
        draw_seed_bank(&mut rec, &board, true);

        let card = rec
            .cels
            .iter()
            .find(|(image, cel, _, _, _)| image == IMAGE_SEEDS && *cel == 2)
            .expect("the card background is drawn");
        assert_eq!((card.2, card.3), (10 + 85 + 30, 20 + 8));
    }

    #[test]
    fn a_wide_bank_draws_the_extra_strip_from_the_sheet_width() {
        // ref: 954-957 -- the strip starts at IMAGE_SEEDBANK->mWidth - 12
        let board = board_with(8, 0, 0);
        let mut rec = Recorder::default();
        draw_seed_bank(&mut rec, &board, true);

        let strip = rec
            .rects
            .iter()
            .find(|(image, _, _, _)| image == IMAGE_SEEDBANK)
            .expect("the extra strip is drawn");
        assert_eq!((strip.1, strip.2), (446 - 12, 0));
        // 446 (sheet) - 76 (extra for 8 packets) - 12, width 76 + 12
        assert_eq!(strip.3, Rect::new(358, 0, 88, 87));
    }

    #[test]
    fn the_out_of_money_flash_uses_red() {
        let mut board = board_with(0, 0, 0);
        board.base.out_of_money_counter = 5;
        let mut rec = Recorder::default();
        draw_seed_bank(&mut rec, &board, true);
        assert_eq!(rec.texts[0].3, 0xFF_FF_00_00);

        // off the flash window it goes back to black
        board.base.out_of_money_counter = 15;
        let mut rec2 = Recorder::default();
        draw_seed_bank(&mut rec2, &board, true);
        assert_eq!(rec2.texts[0].3, 0xFF_00_00_00);
    }

    #[test]
    fn an_unaffordable_ready_card_is_greyed_until_the_sun_arrives() {
        // ref: SeedPacket::Draw (646-680) -- a *charged* card the wallet cannot
        // pay for still takes grayness 128, over an empty shade.
        let mut board = board_with(1, 0, 0);
        board.seed_packets[0] = peashooter(85, 8);

        let card_tint = |board: &Board| -> [f32; 3] {
            let mut rec = Recorder::default();
            draw_seed_bank(&mut rec, board, true);
            rec.card_tint()
        };

        let grey = 128.0 / 255.0;
        board.base.sun_money = 50;
        for channel in card_tint(&board) {
            assert!(
                (channel - grey).abs() < 1e-4,
                "50 sun < 100: the card is grey"
            );
        }

        // ref: Board::CanTakeSunMoney -- sun in flight counts; add a sun being
        // collected worth 50 to the wallet's 50
        let id = board
            .add_coin_at(
                300,
                100,
                pvz_core::enums::CoinType::CoinLargesun,
                pvz_core::enums::CoinMotion::CoinMotionCoin,
            )
            .expect("a big sun");
        board
            .coins
            .get_at_mut(id.index())
            .unwrap()
            .is_being_collected = true;
        assert_eq!(card_tint(&board), [1.0, 1.0, 1.0]);

        // and with enough sun the card is at full colour
        board.base.sun_money = 100;
        board
            .coins
            .get_at_mut(id.index())
            .unwrap()
            .is_being_collected = false;
        assert_eq!(card_tint(&board), [1.0, 1.0, 1.0]);
    }

    #[test]
    fn a_darkened_bank_still_paints_its_plate() {
        // ref: 931-934 -- only IsBeforePreloading hides the strip; the cutscene
        // darken tints the *packets*, never the plate.
        let board = board_with(0, 0, 0);
        let mut rec = Recorder::default();
        draw_seed_bank(&mut rec, &board, false);
        assert!(rec.images.contains(&(IMAGE_SEEDBANK.to_string(), 0, 0)));
        assert_eq!(rec.texts.len(), 1, "the sun counter still paints");
    }

    #[test]
    fn a_conveyor_bank_clips_the_strip_and_drops_the_cost() {
        // ref: 946-951 + 639-643 -- the belt has its own backdrop and a
        // viewport; its packets carry no cost line and no sun counter shows.
        let mut board = Board::new(
            BackgroundType::Background1Day,
            GameMode::GamemodeChallengeShovel,
        );
        board.seed_bank.num_packets = 1;
        board.seed_bank.x = 10;
        board.seed_bank.y = 0;
        board.seed_packets[0] = peashooter(91, 8);
        board.seed_packets[0].offset_x = 200;

        let mut rec = Recorder::default();
        draw_seed_bank(&mut rec, &board, true);

        assert!(rec
            .images
            .contains(&(IMAGE_CONVEYORBELT_BACKDROP.to_string(), 10 + 83, 0)));
        assert!(rec
            .cels
            .iter()
            .any(|(image, _, x, y, _)| image == IMAGE_CONVEYORBELT && *x == 10 + 90 && *y == 63));
        assert!(
            rec.texts.is_empty(),
            "conveyor packets draw no cost and the wallet counter is hidden"
        );
        assert_eq!(
            rec.clip_calls,
            vec![Some(Rect::new(10 + 90, 0, 501, BOARD_HEIGHT)), None],
            "the belt viewport is set for the packets and cleared at the end"
        );
        // the card slides with its offset inside the belt
        let card = rec
            .cels
            .iter()
            .find(|(image, cel, _, _, _)| image == IMAGE_SEEDS && *cel == 2)
            .unwrap();
        assert_eq!((card.2, card.3), (10 + 91 + 200, 8));
    }

    #[test]
    fn a_slot_machine_bank_draws_the_overlay_and_no_cost() {
        // ref: 942-974 -- the slot machine has its own plate, the handle plate
        // paints over the packets, and the packets carry no cost.
        let mut board = Board::new(
            BackgroundType::Background1Day,
            GameMode::GamemodeChallengeSlotMachine,
        );
        board.seed_bank.num_packets = 1;
        board.seed_bank.x = 10;
        board.seed_packets[0] = peashooter(247, 0);

        let mut rec = Recorder::default();
        draw_seed_bank(&mut rec, &board, true);

        assert!(rec.images.contains(&(IMAGE_SUNBANK.to_string(), 10, 0)));
        assert!(rec
            .images
            .contains(&(IMAGE_SLOTMACHINE_OVERLAY.to_string(), 10 + 189, -2)));
        assert!(
            rec.texts.iter().all(|(text, _, _, _)| text == "0"),
            "only the sun counter shows; a slot-machine packet draws no cost"
        );
    }

    #[test]
    fn a_rolling_slot_packet_draws_two_clipped_cards() {
        // ref: 621-630 -- the outgoing and incoming seeds both paint grey,
        // offset by -mHeight * position, clipped to the packet window.
        let mut board = Board::new(
            BackgroundType::Background1Day,
            GameMode::GamemodeChallengeSlotMachine,
        );
        board.seed_bank.num_packets = 1;
        board.seed_bank.x = 10;
        board.seed_bank.y = 0;
        let mut packet = peashooter(247, 4);
        packet.slot_machine_countdown = 10;
        packet.slot_machining_position = 0.5;
        packet.slot_machining_next_seed = SeedType::SeedSunflower;
        board.seed_packets[0] = packet;

        let mut rec = Recorder::default();
        draw_seed_bank(&mut rec, &board, true);

        let cards: Vec<_> = rec
            .cels
            .iter()
            .filter(|(image, cel, _, _, _)| image == IMAGE_SEEDS && (*cel == 2 || *cel == 1))
            .collect();
        // peashooter card at -35; sunflower (cel 2 too) at +70-35
        assert_eq!(cards.len(), 2, "one card per rolling seed");
        assert_eq!((cards[0].2, cards[0].3), (10 + 247, 4 - 35));
        assert_eq!((cards[1].2, cards[1].3), (10 + 247, 4 + 70 - 35));
        assert!(
            rec.texts.iter().all(|(text, _, _, _)| text == "0"),
            "rolling cards carry no cost; only the sun counter paints"
        );
        assert!(
            rec.clip_calls.contains(&Some(Rect::new(
                10 + 247,
                4,
                SEED_PACKET_WIDTH,
                SEED_PACKET_HEIGHT
            ))),
            "the roll is clipped to the packet window"
        );
    }

    #[test]
    fn the_beghouled_grayness_is_64_while_the_packet_is_spent() {
        // ref: 647-651 -- inactive Beghouled cards grey to 64, not 128
        let mut board = Board::new(
            BackgroundType::Background1Day,
            GameMode::GamemodeChallengeBeghouled,
        );
        board.base.sun_money = 500;
        let mut packet = peashooter(85, 8);
        packet.active = false;
        packet.refresh_time = 0;
        let state = packet_draw_state(&board, &packet, true);
        assert_eq!(state.grayness, 64);
        assert_eq!(
            state.percent_dark, 1.0,
            "the Beghouled branch keeps the shade"
        );

        // an active Beghouled card is normal
        packet.active = true;
        assert_eq!(packet_draw_state(&board, &packet, true).grayness, 255);
    }

    #[test]
    fn the_tutorial_card_flashes_with_the_main_counter() {
        // ref: 657-672 -- the peashooter/sunflower tutorial cards pulse between
        // 55 and 255 by GetFlashingColor(mMainCounter, 75).
        let mut board = board_with(1, 0, 0);
        board.base.sun_money = 500;
        board.base.main_counter = 18;
        board.base.tutorial_state = TutorialState::TutorialLevel1PickUpPeashooter;
        board.base.tutorial_timer = -1;
        let mut packet = peashooter(85, 8);
        // 200 * |37 - 18| / 37 + 55 = 157
        assert_eq!(packet_draw_state(&board, &packet, true).grayness, 157);

        // the timer gate is part of the level-1 branch
        board.base.tutorial_timer = 0;
        assert_eq!(packet_draw_state(&board, &packet, true).grayness, 255);
        board.base.tutorial_timer = -1;

        // another seed does not flash
        packet.packet_type = SeedType::SeedSunflower;
        assert_eq!(packet_draw_state(&board, &packet, true).grayness, 255);

        // the level-2 / moresun sunflower branches flash it
        for state in [
            TutorialState::TutorialLevel2PickUpSunflower,
            TutorialState::TutorialMoresunPickUpSunflower,
        ] {
            board.base.tutorial_state = state;
            assert_eq!(
                packet_draw_state(&board, &packet, true).grayness,
                157,
                "{state:?} flashes the sunflower"
            );
        }

        // whack-a-zombie flashes whatever packet is in the slot
        board.base.tutorial_state = TutorialState::TutorialWhackAZombiePickSeed;
        packet.packet_type = SeedType::SeedPeashooter;
        assert_eq!(packet_draw_state(&board, &packet, true).grayness, 157);
    }

    #[test]
    fn an_unmet_requirement_greys_the_card_like_the_original() {
        // ref: 677-680 -- an upgrade with no base plant on the lawn takes 128
        let mut board = board_with(1, 0, 0);
        board.base.sun_money = 500;
        let mut packet = peashooter(85, 8);
        packet.packet_type = SeedType::SeedGatlingpea;
        assert!(!board.planting_requirements_met(SeedType::SeedGatlingpea));
        assert_eq!(packet_draw_state(&board, &packet, true).grayness, 128);

        // with plenty of sun and no requirement, an ordinary seed is full colour
        packet.packet_type = SeedType::SeedPeashooter;
        assert_eq!(packet_draw_state(&board, &packet, true).grayness, 255);
    }

    #[test]
    fn the_cut_scene_darken_and_easy_cheat_only_drop_the_shade_where_cpp_says() {
        // ref: 652-656 / 673-676 -- the intro uses mCutSceneDarken and no shade
        let mut board = board_with(1, 0, 0);
        board.seed_bank.cut_scene_darken = 128;
        let mut packet = peashooter(85, 8);
        packet.active = false;
        packet.refresh_time = 750;
        packet.refresh_counter = 0;
        let state = packet_draw_state(&board, &packet, false);
        assert_eq!(state.grayness, 128);
        assert_eq!(state.percent_dark, 0.0);

        // easy planting: shade dropped, still full colour
        let state = packet_draw_state(&board, &packet, true);
        assert_eq!(state.percent_dark, 1.0, "a fresh recharge is fully shaded");
        board.easy_planting_cheat = true;
        let state = packet_draw_state(&board, &packet, true);
        assert_eq!(state.percent_dark, 0.0);
        assert_eq!(state.grayness, 255);
    }

    #[test]
    fn a_conveyor_packet_ignores_the_wallet_and_has_no_draw_cost() {
        let mut board = Board::new(
            BackgroundType::Background1Day,
            GameMode::GamemodeChallengeShovel,
        );
        board.base.sun_money = 0;
        let packet = peashooter(91, 8);
        let state = packet_draw_state(&board, &packet, true);
        assert!(!state.draw_cost);
        assert_eq!(state.grayness, 255, "the conveyor needs no sun");
    }

    #[test]
    fn the_cost_label_uses_the_current_cost() {
        // ref: 564-581 -- accelerated pricing prints GetCurrentPlantCost
        let mut board = Board::new(
            BackgroundType::Background1Day,
            GameMode::GamemodeSurvivalEndlessStage1,
        );
        board.base.sun_money = 9999;
        let mut packet = peashooter(85, 8);
        packet.packet_type = SeedType::SeedGatlingpea;
        // no gatling on the lawn yet -> base cost; the accelerated branch
        // still goes through current_plant_cost, which equals the base cost.
        let base = packet_draw_state(&board, &packet, true).cost;
        assert_eq!(
            base,
            board.current_plant_cost(packet.packet_type, packet.imitater_type)
        );
    }
}
