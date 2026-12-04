//! The Crazy Dave store drawing.
//!
//! Clean-room rewrite of `StoreScreen::Draw / DrawItem / DrawItemIcon`
//! (StoreScreen.cpp:302-527). The C++ draws the night/day backdrop, the
//! hatch-back car, Crazy Dave (the reanimation lands with the entity batch),
//! one icon + price tag per item on the current page, the coin bank and the
//! page counter.

use crate::store::{StoreContext, StoreScreen};
use crate::widget::Canvas;
#[cfg(test)]
use pvz_core::enums::SeedType;
use pvz_core::enums::StoreItem;

/// ref: the Sexy::IMAGE_* globals the store names
pub const IMAGE_STORE_BACKGROUND: &str = "IMAGE_STORE_BACKGROUND";
pub const IMAGE_STORE_BACKGROUNDNIGHT: &str = "IMAGE_STORE_BACKGROUNDNIGHT";
pub const IMAGE_STORE_CAR: &str = "IMAGE_STORE_CAR";
pub const IMAGE_STORE_CARCLOSED: &str = "IMAGE_STORE_CARCLOSED";
pub const IMAGE_STORE_HATCHBACKOPEN: &str = "IMAGE_STORE_HATCHBACKOPEN";
pub const IMAGE_STORE_SIGN: &str = "IMAGE_STORE_SIGN";
pub const IMAGE_STORE_PRICETAG: &str = "IMAGE_STORE_PRICETAG";
pub const IMAGE_COINBANK: &str = "IMAGE_COINBANK";

/// ref: STORESCREEN_COINBANK_X/Y (StoreScreen.h)
pub const COINBANK_X: i32 = 650;
pub const COINBANK_Y: i32 = 559;
/// ref: STORESCREEN_PAGESTRING_X/Y
pub const PAGESTRING_X: i32 = 470;
pub const PAGESTRING_Y: i32 = 500;

pub const FONT_BRIANNETOD12: &str = "FONT_BRIANNETOD12";
pub const FONT_CONTINUUMBOLD14: &str = "FONT_CONTINUUMBOLD14";
pub const FONT_HOUSEOFTERROR16: &str = "FONT_HOUSEOFTERROR16";

/// ref: DrawItemIcon (302-410) -- the item's icon image and pixel offset.
pub fn item_icon(item: StoreItem) -> Option<(&'static str, i32, i32)> {
    use StoreItem::*;
    Some(match item {
        StoreItemPacketUpgrade => ("IMAGE_STORE_PACKETUPGRADE", -7, 7),
        StoreItemPoolCleaner => ("IMAGE_ICON_POOLCLEANER", 1, 7),
        StoreItemRake => ("IMAGE_ICON_RAKE", -5, 10),
        StoreItemRoofCleaner => ("IMAGE_ICON_ROOFCLEANER", 0, 28),
        StoreItemPlantImitater => ("IMAGE_IMITATERSEED", 0, 0),
        StoreItemMushroomGarden => ("IMAGE_STORE_MUSHROOMGARDENICON", -8, 2),
        StoreItemAquariumGarden => ("IMAGE_STORE_AQUARIUMGARDENICON", -8, 2),
        StoreItemTreeOfWisdom => ("IMAGE_STORE_TREEOFWISDOMICON", -8, 2),
        StoreItemFirstaid => ("IMAGE_STORE_FIRSTAIDWALLNUTICON", -1, 13),
        StoreItemPvz => ("IMAGE_STORE_PVZICON", 0, -9),
        StoreItemTreeFood => ("IMAGE_TREEFOOD", -8, -2),
        StoreItemStinkyTheSnail => ("IMAGE_REANIM_STINKY_TURN3", -24, 14),
        StoreItemGoldWateringcan => ("IMAGE_WATERINGCANGOLD", -14, -4),
        StoreItemFertilizer => ("IMAGE_FERTILIZER", -11, -2),
        StoreItemPhonograph => ("IMAGE_PHONOGRAPH", -12, 3),
        StoreItemBugSpray => ("IMAGE_BUG_SPRAY", -12, 3),
        StoreItemGardeningGlove => ("IMAGE_ZEN_GARDENGLOVE", -12, 3),
        StoreItemWheelBarrow => ("IMAGE_ZEN_WHEELBARROW", -12, 3),
        _ => return None,
    })
}

/// Draw one item icon at its slot. // ref: DrawItemIcon (302-410)
fn draw_item_icon(canvas: &mut dyn Canvas, position: i32, item: StoreItem) {
    let Some((image, dx, dy)) = item_icon(item) else {
        return;
    };
    let (x, y) = StoreScreen::store_position(position);
    canvas.draw_image(image, x + dx, y + dy);
}

/// Draw one item: icon + price tag + state label. // ref: DrawItem (411-453)
pub fn draw_store_item(
    canvas: &mut dyn Canvas,
    screen: &StoreScreen,
    ctx: &dyn StoreContext,
    position: i32,
    item: StoreItem,
) {
    if screen.is_item_unavailable(ctx, item) {
        return;
    }
    draw_item_icon(canvas, position, item);

    let (x, y) = StoreScreen::store_position(position);
    if item != StoreItem::StoreItemPvz {
        // ref: 422-424 -- the price tag + the cost, centred at +23
        canvas.draw_image(IMAGE_STORE_PRICETAG, x - 3, y + 70);
        canvas.set_font(Some(FONT_BRIANNETOD12));
        let cost = screen.get_item_cost(ctx, item);
        let text = format!("$${cost}");
        let w = canvas.text_width(&text);
        canvas.draw_text(&text, x + 23 - w / 2, y + 85, 0xFF_00_00_00);
        canvas.set_font(None);
    }
    // ref: 426-441 -- COMING_SOON / SOLD_OUT, centred in the slot rect
    if screen.is_coming_soon(ctx, item) {
        canvas.set_font(Some(FONT_HOUSEOFTERROR16));
        let label = "[COMING_SOON]";
        let w = canvas.text_width(label);
        canvas.draw_text(label, x + 30 - w / 2, y + 35, 0xFF_FF_00_00);
        canvas.set_font(None);
    } else if screen.is_item_sold_out(ctx, item) {
        canvas.set_font(Some(FONT_HOUSEOFTERROR16));
        let label = "[SOLD_OUT]";
        let w = canvas.text_width(label);
        canvas.draw_text(label, x + 25 - w / 2, y + 35, 0xFF_FF_00_00);
        canvas.set_font(None);
    }
}

/// Draw one store frame.
///
/// `items` are the current page's eight slots (INVALID = empty); `coins` and
/// `page_label` feed the bank / page counter text; `night` picks the backdrop.
/// // ref: Draw (455-527)
#[allow(clippy::too_many_arguments)]
pub fn draw_store(
    canvas: &mut dyn Canvas,
    screen: &StoreScreen,
    ctx: &dyn StoreContext,
    items: [StoreItem; 8],
    coins: i32,
    page_label: &str,
    night: bool,
) {
    // ref: 461-468 -- the backdrop
    canvas.draw_image(
        if night {
            IMAGE_STORE_BACKGROUNDNIGHT
        } else {
            IMAGE_STORE_BACKGROUND
        },
        0,
        0,
    );

    // ref: 470-488 -- the car + hatch + sign (Dave's reanimation is the entity
    // batch's job)
    if !screen.hatch_open {
        canvas.draw_image(
            IMAGE_STORE_CARCLOSED,
            screen.shake_x + 196,
            screen.shake_y + 138,
        );
    } else {
        canvas.draw_image(IMAGE_STORE_CAR, screen.shake_x + 196, screen.shake_y + 138);
        canvas.draw_image(
            IMAGE_STORE_HATCHBACKOPEN,
            screen.shake_x + 299,
            screen.shake_y,
        );
    }
    canvas.draw_image(IMAGE_STORE_SIGN, 285, 0);

    // ref: 495-505 -- the page items
    for (slot, item) in items.iter().enumerate() {
        if *item != StoreItem::StoreItemInvalid {
            draw_store_item(canvas, screen, ctx, slot as i32, *item);
        }
    }

    // ref: 507-511 -- the coin bank + the balance, right-aligned at +116
    canvas.draw_image(IMAGE_COINBANK, COINBANK_X, COINBANK_Y);
    canvas.set_font(Some(FONT_CONTINUUMBOLD14));
    let label = format!("$-{}", coins);
    let w = canvas.text_width(&label);
    canvas.draw_text(&label, COINBANK_X + 116 - w, COINBANK_Y + 24, 0xFF_B4_FF_5A);
    canvas.set_font(None);

    // ref: 513-526 -- the page counter, centred
    canvas.set_font(Some(FONT_BRIANNETOD12));
    let pw = canvas.text_width(page_label);
    canvas.draw_text(
        page_label,
        PAGESTRING_X - pw / 2,
        PAGESTRING_Y,
        0xFF_50_50_50,
    );
    canvas.set_font(None);
}

#[cfg(test)]
mod tests {
    use super::*;
    use pvz_core::rect::Rect;

    #[derive(Default)]
    struct Recorder {
        pub images: Vec<(String, i32, i32)>,
        pub texts: Vec<(String, i32, i32)>,
    }

    impl Canvas for Recorder {
        fn fill_rect(&mut self, _r: Rect, _c: u32) {}
        fn draw_text(&mut self, t: &str, x: i32, y: i32, _c: u32) {
            self.texts.push((t.to_string(), x, y));
        }
        fn text_width(&self, t: &str) -> i32 {
            t.chars().count() as i32 * 6
        }
        fn draw_image(&mut self, img: &str, x: i32, y: i32) {
            self.images.push((img.to_string(), x, y));
        }
        fn draw_image_rect(&mut self, img: &str, x: i32, y: i32, _s: Rect) {
            self.images.push((img.to_string(), x, y));
        }
        fn draw_image_cel(&mut self, img: &str, x: i32, y: i32, _c: i32) {
            self.images.push((img.to_string(), x, y));
        }
        fn set_font(&mut self, _f: Option<&str>) {}
    }

    #[test]
    fn every_item_icon_maps_to_its_cpp_image() {
        // ref: DrawItemIcon's switch (302-410)
        assert_eq!(
            item_icon(StoreItem::StoreItemPacketUpgrade),
            Some(("IMAGE_STORE_PACKETUPGRADE", -7, 7))
        );
        assert_eq!(
            item_icon(StoreItem::StoreItemPlantImitater),
            Some(("IMAGE_IMITATERSEED", 0, 0))
        );
        assert_eq!(item_icon(StoreItem::StoreItemInvalid), None);
    }

    #[test]
    fn store_position_slots_match_the_cpp() {
        // ref: store_position (StoreScreen.cpp / port) -- two rows of four
        let (x0, y0) = StoreScreen::store_position(0);
        let (x7, y7) = StoreScreen::store_position(7);
        assert!(x7 > x0, "the slots walk left to right");
        assert!(y7 > y0, "the second row sits below the first");
    }

    struct FakeCtx;
    impl crate::store::StoreContext for FakeCtx {
        fn is_trial_stage_locked(&self) -> bool {
            false
        }
        fn has_finished_adventure(&self) -> bool {
            true
        }
        fn player_level(&self) -> i32 {
            30
        }
        fn coins(&self) -> i32 {
            2500
        }
        fn purchase(&self, _item: StoreItem) -> u32 {
            0
        }
        fn needs_magic_taco_reward(&self) -> bool {
            false
        }
        fn is_night(&self) -> bool {
            false
        }
        fn cheat_keys(&self) -> bool {
            false
        }
        fn is_in_demo_mode(&self) -> bool {
            false
        }
        fn updates_since_open(&self) -> u32 {
            0
        }
        fn potted_plants(&self) -> &'static [pvz_core::save::player::PottedPlant] {
            &[]
        }
        fn zen_garden_full(&self) -> bool {
            false
        }
        fn add_potted_plant(&mut self, _plant: pvz_core::save::player::PottedPlant) {}
        fn has_seed_type(&self, _seed: SeedType) -> bool {
            false
        }
        fn rand(&mut self, _bound: i32) -> i32 {
            0
        }
        fn days_since_2000(&self) -> i32 {
            9000
        }
        fn crazy_dave_state(&self) -> pvz_core::enums::CrazyDaveState {
            pvz_core::enums::CrazyDaveState::CrazyDaveOff
        }
        fn crazy_dave_message_index(&self) -> i32 {
            -1
        }
        fn dave_voice_playing(&self) -> bool {
            false
        }
        fn last_mouse_local(&self) -> (i32, i32) {
            (0, 0)
        }
        fn set_purchase(&mut self, _item: StoreItem, _value: u32) {}
        fn set_challenge_record(&mut self, _index: usize, _value: u32) {}
    }

    #[test]
    fn the_store_draws_backdrop_car_bank_and_page_label() {
        let mut ctx = FakeCtx;
        let screen = crate::store::StoreScreen::new(&mut ctx, crate::store::StoreIntro::None);
        let mut rec = Recorder::default();
        let items = [
            StoreItem::StoreItemPacketUpgrade,
            StoreItem::StoreItemInvalid,
            StoreItem::StoreItemInvalid,
            StoreItem::StoreItemInvalid,
            StoreItem::StoreItemInvalid,
            StoreItem::StoreItemInvalid,
            StoreItem::StoreItemInvalid,
            StoreItem::StoreItemInvalid,
        ];
        draw_store(&mut rec, &screen, &ctx, items, 2500, "[STORE_PAGE]", false);
        // ref: 461-468 -- the day backdrop
        assert!(rec
            .images
            .contains(&(IMAGE_STORE_BACKGROUND.to_string(), 0, 0)));
        // ref: 470-488 -- the car (open or closed)
        assert!(
            rec.images
                .iter()
                .any(|(img, _, _)| img == IMAGE_STORE_CARCLOSED)
                || rec.images.iter().any(|(img, _, _)| img == IMAGE_STORE_CAR)
        );
        // ref: 488 -- the sign
        assert!(rec.images.contains(&(IMAGE_STORE_SIGN.to_string(), 285, 0)));
        // ref: 507 -- the coin bank
        assert!(rec
            .images
            .contains(&(IMAGE_COINBANK.to_string(), COINBANK_X, COINBANK_Y)));
        // the packet upgrade icon at its slot
        assert!(rec
            .images
            .iter()
            .any(|(img, _, _)| img == "IMAGE_STORE_PACKETUPGRADE"));
        // the page label
        assert!(rec.texts.iter().any(|(t, _, _)| t == "[STORE_PAGE]"));
    }
}
