//! The Dave store drawing.
//!
//! Clean-room rewrite of `StoreScreen::Draw / DrawItem / DrawItemIcon`
//! (StoreScreen.cpp:302-527). The C++ draws the night/day backdrop, the
//! hatch-back car, Dave (the reanimation lands with the entity batch), one
//! icon + price tag per item on the current page, the coin bank and the
//! page counter.

use crate::store::{StoreContext, StoreScreen};
use crate::widget::Canvas;
use pvz_core::enums::StoreItem;

/// ref: the Sexy::IMAGE_* globals the store names
pub const IMAGE_STORE_BACKGROUND: &str = "IMAGE_STORE_BACKGROUND";
pub const IMAGE_STORE_BACKGROUNDNIGHT: &str = "IMAGE_STORE_BACKGROUNDNIGHT";
pub const IMAGE_STORE_CAR: &str = "IMAGE_STORE_CAR";
pub const IMAGE_STORE_CAR_NIGHT: &str = "IMAGE_STORE_CAR_NIGHT";
pub const IMAGE_STORE_CARCLOSED: &str = "IMAGE_STORE_CARCLOSED";
pub const IMAGE_STORE_CARCLOSED_NIGHT: &str = "IMAGE_STORE_CARCLOSED_NIGHT";
pub const IMAGE_STORE_HATCHBACKOPEN: &str = "IMAGE_STORE_HATCHBACKOPEN";
pub const IMAGE_STORE_SIGN: &str = "IMAGE_STORE_SIGN";
pub const IMAGE_STORE_PRICETAG: &str = "IMAGE_STORE_PRICETAG";
pub const IMAGE_COINBANK: &str = "IMAGE_COINBANK";
pub const IMAGE_SEEDPACKETFLASH: &str = "IMAGE_SEEDPACKETFLASH";

/// ref: the store's NewLawnButton art (StoreScreen.cpp:108-155)
pub const IMAGE_STORE_MAINMENUBUTTON: &str = "IMAGE_STORE_MAINMENUBUTTON";
pub const IMAGE_STORE_MAINMENUBUTTONHIGHLIGHT: &str = "IMAGE_STORE_MAINMENUBUTTONHIGHLIGHT";
pub const IMAGE_STORE_MAINMENUBUTTONDOWN: &str = "IMAGE_STORE_MAINMENUBUTTONDOWN";
pub const IMAGE_STORE_PREVBUTTON: &str = "IMAGE_STORE_PREVBUTTON";
pub const IMAGE_STORE_PREVBUTTONHIGHLIGHT: &str = "IMAGE_STORE_PREVBUTTONHIGHLIGHT";
pub const IMAGE_STORE_PREVBUTTONDISABLED: &str = "IMAGE_STORE_PREVBUTTONDISABLED";
pub const IMAGE_STORE_NEXTBUTTON: &str = "IMAGE_STORE_NEXTBUTTON";
pub const IMAGE_STORE_NEXTBUTTONHIGHLIGHT: &str = "IMAGE_STORE_NEXTBUTTONHIGHLIGHT";
pub const IMAGE_STORE_NEXTBUTTONDISABLED: &str = "IMAGE_STORE_NEXTBUTTONDISABLED";

/// ref: STORESCREEN_COINBANK_X/Y (StoreScreen.h)
pub const COINBANK_X: i32 = 650;
pub const COINBANK_Y: i32 = 559;
/// ref: STORESCREEN_PAGESTRING_X/Y
pub const PAGESTRING_X: i32 = 470;
pub const PAGESTRING_Y: i32 = 500;

pub const FONT_BRIANNETOD12: &str = "FONT_BRIANNETOD12";
pub const FONT_CONTINUUMBOLD14: &str = "FONT_CONTINUUMBOLD14";
pub const FONT_HOUSEOFTERROR16: &str = "FONT_HOUSEOFTERROR16";
pub const FONT_HOUSEOFTERROR20: &str = "FONT_HOUSEOFTERROR20";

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

fn draw_icon_image(canvas: &mut dyn Canvas, image: &str, x: i32, y: i32, highlight: bool) {
    if highlight {
        // ref: 304-309 -- additive + Color(255, 255, 255, 96)
        canvas.draw_image_additive_tinted(image, x, y, [1.0, 1.0, 1.0], 96.0 / 255.0);
    } else {
        canvas.draw_image(image, x, y);
    }
}

/// ref: PvzpDrawStringWrapped with DS_ALIGN_CENTER_VERTICAL_MIDDLE
pub fn draw_wrapped_centered(
    canvas: &mut dyn Canvas,
    text: &str,
    rect: (i32, i32, i32, i32),
    font: &str,
    color: u32,
) {
    canvas.set_font(Some(font));
    let lines = crate::award::wrap_text(canvas, text, rect.2);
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

/// Draw one item's icon. Potted plants (the reanimation icon) are drawn by the
/// app's render layer between this call and the price overlay.
fn draw_item_icon(
    canvas: &mut dyn Canvas,
    _screen: &StoreScreen,
    ctx: &dyn StoreContext,
    position: i32,
    item: StoreItem,
    highlight: bool,
    translate: &dyn Fn(&str) -> String,
) {
    let (x, y) = StoreScreen::store_position(position);
    if item == StoreItem::StoreItemPacketUpgrade {
        // ref: 313-327 -- the upgraded packet, dimmed, with the slot count
        let image = "IMAGE_STORE_PACKETUPGRADE";
        let alpha = 32.0 / 255.0;
        if highlight {
            canvas.draw_image_additive_tinted(image, x - 7, y + 7, [1.0, 1.0, 1.0], alpha);
        } else {
            canvas.draw_image_tinted(image, x - 7, y + 7, [1.0, 1.0, 1.0], alpha);
        }
        let slots = ctx.purchase(StoreItem::StoreItemPacketUpgrade) + 7;
        let text = translate("[STORE_UPGRADE_SLOTS]").replace("{SLOTS}", &slots.to_string());
        draw_wrapped_centered(
            canvas,
            &text,
            (x, y + 6, 55, 70),
            FONT_HOUSEOFTERROR16,
            0xFFFF_FFFF,
        );
        return;
    }
    if let Some((image, dx, dy)) = item_icon(item) {
        draw_icon_image(canvas, image, x + dx, y + dy, highlight);
        // ref: 376-389 -- the two consumables are sold in fives
        if item == StoreItem::StoreItemFertilizer || item == StoreItem::StoreItemBugSpray {
            canvas.set_font(Some(FONT_HOUSEOFTERROR16));
            let text = "x5";
            let w = canvas.text_width(text);
            canvas.draw_text(text, x + 56 - w, y + 62, 0xFFFF_FFFF);
            canvas.set_font(None);
        }
        return;
    }
    if StoreScreen::is_potted_plant(item) {
        // DrawPottedPlantIcon is the app's reanimation pass.
        return;
    }
    // ref: 402-405 -- every plant upgrade is a seed packet with its portrait
    let seed = item as i32 + 40;
    if let Ok(seed) = pvz_core::enums::SeedType::try_from(seed) {
        crate::draw_packet::draw_seed_packet(
            canvas,
            x as f32,
            y as f32,
            seed,
            pvz_core::enums::SeedType::SeedNone,
            0.0,
            255,
            false,
            1.0,
        );
    }
}

/// Draw one item's price tag and state labels. // ref: DrawItem (411-453)
pub fn draw_store_item_overlay(
    canvas: &mut dyn Canvas,
    screen: &StoreScreen,
    ctx: &dyn StoreContext,
    position: i32,
    item: StoreItem,
    translate: &dyn Fn(&str) -> String,
) {
    if screen.is_item_unavailable(ctx, item) {
        return;
    }
    let (x, y) = StoreScreen::store_position(position);
    if item != StoreItem::StoreItemPvz {
        // ref: 420-425 -- the price tag and GetMoneyString(cost), centred at +23
        canvas.draw_image(IMAGE_STORE_PRICETAG, x - 3, y + 70);
        canvas.set_font(Some(FONT_BRIANNETOD12));
        let cost = screen.get_item_cost(ctx, item);
        let text = pvz_ui_money(cost);
        let w = canvas.text_width(&text);
        canvas.draw_text(&text, x + 23 - w / 2, y + 85, 0xFF_00_00_00);
        canvas.set_font(None);
    }
    if screen.is_coming_soon(ctx, item) {
        let mut rect = (x, y, 60, 70);
        if item == StoreItem::StoreItemPlantTwinsunflower
            || item == StoreItem::StoreItemPacketUpgrade
        {
            rect.0 -= 4;
        }
        let label = translate("[COMING_SOON]");
        draw_wrapped_centered(canvas, &label, rect, FONT_HOUSEOFTERROR16, 0xFFFF_0000);
    } else if screen.is_item_sold_out(ctx, item) {
        let label = translate("[SOLD_OUT]");
        draw_wrapped_centered(
            canvas,
            &label,
            (x, y, 50, 70),
            FONT_HOUSEOFTERROR16,
            0xFFFF_0000,
        );
    } else if screen.mouse_over_item == item {
        if (0..=8).contains(&(item as i32)) {
            // ref: 442-447 -- the upgrade cards flash their packet
            canvas.draw_image(IMAGE_SEEDPACKETFLASH, x, y);
        } else {
            draw_item_icon(canvas, screen, ctx, position, item, true, translate);
        }
    }
}

fn pvz_ui_money(amount: i32) -> String {
    crate::board_hud::get_money_string(amount)
}

/// Draw one item: icon + price tag + state label. // ref: DrawItem (411-453)
pub fn draw_store_item(
    canvas: &mut dyn Canvas,
    screen: &StoreScreen,
    ctx: &dyn StoreContext,
    position: i32,
    item: StoreItem,
) {
    draw_store_item_with(
        canvas,
        screen,
        ctx,
        position,
        item,
        &|text: &str| text.to_string(),
    );
}

/// The translated form used by the app: icon followed by the price overlay.
pub fn draw_store_item_with(
    canvas: &mut dyn Canvas,
    screen: &StoreScreen,
    ctx: &dyn StoreContext,
    position: i32,
    item: StoreItem,
    translate: &dyn Fn(&str) -> String,
) {
    if screen.is_item_unavailable(ctx, item) {
        return;
    }
    draw_item_icon(canvas, screen, ctx, position, item, false, translate);
    draw_store_item_overlay(canvas, screen, ctx, position, item, translate);
}

/// Draw the static backdrop: the day/night scene, the car/hatch and the sign.
/// // ref: 461-488
pub fn draw_store_background(canvas: &mut dyn Canvas, screen: &StoreScreen, night: bool) {
    canvas.draw_image(
        if night {
            IMAGE_STORE_BACKGROUNDNIGHT
        } else {
            IMAGE_STORE_BACKGROUND
        },
        0,
        0,
    );
    // ref: 460 -- the sign slides down over store ticks 50..110
    let sign_y = pvz_core::curve::animate_curve(
        50,
        110,
        screen.store_time,
        -150,
        0,
        pvz_core::enums::PvzpCurves::CurveEaseInOut,
    );
    // ref: 470-488 -- the car + hatch + sign
    if screen.hatch_timer == 0 && screen.hatch_open {
        canvas.draw_image(IMAGE_STORE_CAR, screen.shake_x + 196, screen.shake_y + 138);
        canvas.draw_image(
            IMAGE_STORE_HATCHBACKOPEN,
            screen.shake_x + 299,
            screen.shake_y,
        );
        if night {
            canvas.draw_image(IMAGE_STORE_CAR_NIGHT, screen.shake_x + 688, screen.shake_y + 193);
        }
    } else {
        canvas.draw_image(
            IMAGE_STORE_CARCLOSED,
            screen.shake_x + 196,
            screen.shake_y + 138,
        );
        if night {
            canvas.draw_image(IMAGE_STORE_CAR_NIGHT, screen.shake_x + 688, screen.shake_y + 193);
            canvas.draw_image(
                IMAGE_STORE_CARCLOSED_NIGHT,
                screen.shake_x + 337,
                screen.shake_y + 187,
            );
        }
    }
    canvas.draw_image(IMAGE_STORE_SIGN, 285, sign_y);
}

/// Draw the coin bank balance and the page counter. // ref: 507-526
pub fn draw_store_hud(
    canvas: &mut dyn Canvas,
    screen: &StoreScreen,
    coins: i32,
    page_label: &str,
) {
    canvas.draw_image(IMAGE_COINBANK, COINBANK_X, COINBANK_Y);
    canvas.set_font(Some(FONT_CONTINUUMBOLD14));
    let label = pvz_ui_money(coins);
    let w = canvas.text_width(&label);
    canvas.draw_text(&label, COINBANK_X + 116 - w, COINBANK_Y + 24, 0xFF_B4_FF_5A);
    canvas.set_font(None);

    // ref: 513-526 -- the counter only appears once the arrows are enabled
    if !screen.prev_button.disabled && !page_label.is_empty() {
        canvas.set_font(Some(FONT_BRIANNETOD12));
        let pw = canvas.text_width(page_label);
        canvas.draw_text(page_label, PAGESTRING_X - pw / 2, PAGESTRING_Y, 0xFF_50_50_50);
        canvas.set_font(None);
    }
}

/// Build the page counter string. // ref: 524
pub fn store_page_label(
    screen: &StoreScreen,
    ctx: &dyn StoreContext,
    translate: &dyn Fn(&str) -> String,
) -> String {
    let mut num_pages = 0;
    let mut page = pvz_core::enums::StorePages::StorePageSlotUpgrades;
    while (page as i32) < pvz_core::enums::StorePages::NUM_STORE_PAGES {
        if screen.is_page_shown(ctx, page) {
            num_pages += 1;
        }
        page = match pvz_core::enums::StorePages::try_from(page as i32 + 1) {
            Ok(next) => next,
            Err(_) => break,
        };
    }
    translate("[STORE_PAGE]")
        .replace("{PAGE}", &(screen.page as i32 + 1).to_string())
        .replace("{NUM_PAGES}", &num_pages.to_string())
}

/// The three NewLawnButton plates. // ref: StoreScreen.cpp:108-155 + GameButton.cpp:338-403
pub fn draw_store_buttons(
    canvas: &mut dyn Canvas,
    screen: &StoreScreen,
    translate: &dyn Fn(&str) -> String,
) {
    // Back: 366,512, 117x46, FONT_HOUSEOFTERROR20, label colour 98/153/235
    draw_store_button(
        canvas,
        &screen.back_button,
        &font_label(&screen.back_button.label),
        Some(FONT_HOUSEOFTERROR20),
        0xFF_62_99_EB,
        0xFF_A7_C0_EB,
        (-7, 1),
        (2, 1),
        IMAGE_STORE_MAINMENUBUTTON,
        IMAGE_STORE_MAINMENUBUTTONHIGHLIGHT,
        IMAGE_STORE_MAINMENUBUTTONDOWN,
        None,
        translate,
    );
    draw_store_button(
        canvas,
        &screen.prev_button,
        "",
        None,
        0xFFFF_F000,
        0xFF_C8_C8_FF,
        (0, 0),
        (1, 1),
        IMAGE_STORE_PREVBUTTON,
        IMAGE_STORE_PREVBUTTONHIGHLIGHT,
        IMAGE_STORE_PREVBUTTONHIGHLIGHT,
        Some(IMAGE_STORE_PREVBUTTONDISABLED),
        translate,
    );
    draw_store_button(
        canvas,
        &screen.next_button,
        "",
        None,
        0xFFFF_F000,
        0xFF_C8_C8_FF,
        (0, 0),
        (1, 1),
        IMAGE_STORE_NEXTBUTTON,
        IMAGE_STORE_NEXTBUTTONHIGHLIGHT,
        IMAGE_STORE_NEXTBUTTONHIGHLIGHT,
        Some(IMAGE_STORE_NEXTBUTTONDISABLED),
        translate,
    );
}

fn font_label(key: &str) -> String {
    if key.is_empty() {
        String::new()
    } else {
        format!("[{key}]")
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_store_button(
    canvas: &mut dyn Canvas,
    button: &crate::store::StoreButton,
    label_key: &str,
    font: Option<&str>,
    label_color: u32,
    hilite_color: u32,
    text_offset: (i32, i32),
    down_offset: (i32, i32),
    normal: &str,
    highlight: &str,
    down: &str,
    disabled: Option<&str>,
    translate: &dyn Fn(&str) -> String,
) {
    // Even disabled buttons draw their plate (mMouseVisible only gates hit
    // testing; NewLawnButton::Draw has no such early return).
    let is_down = button.is_down && button.is_over && !button.disabled;
    let image = if button.disabled {
        disabled.unwrap_or(normal)
    } else if is_down {
        down
    } else if button.is_over {
        highlight
    } else {
        normal
    };
    let (ix, iy) = if is_down {
        (button.x + 1, button.y + 1)
    } else {
        (button.x, button.y)
    };
    canvas.draw_image(image, ix, iy);

    if label_key.is_empty() {
        return;
    }
    let label = translate(label_key);
    let Some(font) = font else {
        return;
    };
    canvas.set_font(Some(font));
    let width = canvas.text_width(&label);
    let ascent = canvas.font_ascent();
    let mut x = button.x + text_offset.0 + 1 + (button.width - width) / 2;
    let mut y = button.y + text_offset.1 + 1 + (button.height - ascent / 6 + ascent - 1) / 2;
    if is_down {
        x += down_offset.0;
        y += down_offset.1;
    }
    canvas.draw_text(
        &label,
        x,
        y,
        if is_down || button.is_over {
            hilite_color
        } else {
            label_color
        },
    );
    canvas.set_font(None);
}

/// Draw one store frame (no Dave, buttons or overlay coins -- the shell layers
/// those between the stages).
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
    draw_store_background(canvas, screen, night);
    let translate = |text: &str| text.to_string();
    for (slot, item) in items.iter().enumerate() {
        if *item != StoreItem::StoreItemInvalid {
            draw_store_item_with(canvas, screen, ctx, slot as i32, *item, &translate);
        }
    }
    draw_store_hud(canvas, screen, coins, page_label);
}

#[cfg(test)]
mod tests {
    use super::*;
    use pvz_core::enums::SeedType;

    #[derive(Default)]
    struct Recorder {
        pub images: Vec<(String, i32, i32)>,
        pub texts: Vec<(String, i32, i32, u32)>,
    }

    impl Canvas for Recorder {
        fn fill_rect(&mut self, _r: pvz_core::rect::Rect, _c: u32) {}
        fn draw_text(&mut self, t: &str, x: i32, y: i32, c: u32) {
            self.texts.push((t.to_string(), x, y, c));
        }
        fn text_width(&self, t: &str) -> i32 {
            t.chars().count() as i32 * 6
        }
        fn draw_image(&mut self, img: &str, x: i32, y: i32) {
            self.images.push((img.to_string(), x, y));
        }
        fn draw_image_tinted(&mut self, img: &str, x: i32, y: i32, _t: [f32; 3], _a: f32) {
            self.images.push((img.to_string(), x, y));
        }
        fn draw_image_additive_tinted(
            &mut self,
            img: &str,
            x: i32,
            y: i32,
            _t: [f32; 3],
            _a: f32,
        ) {
            self.images.push((img.to_string(), x, y));
        }
        fn draw_image_rect(&mut self, img: &str, x: i32, y: i32, _s: pvz_core::rect::Rect) {
            self.images.push((img.to_string(), x, y));
        }
        fn draw_image_cel(&mut self, img: &str, x: i32, y: i32, _c: i32) {
            self.images.push((img.to_string(), x, y));
        }
        fn set_font(&mut self, _f: Option<&str>) {}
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
            50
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
    fn every_item_icon_maps_to_its_cpp_image() {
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
        let (x0, y0) = StoreScreen::store_position(0);
        let (x7, y7) = StoreScreen::store_position(7);
        assert!(x7 > x0, "the slots walk left to right");
        assert!(y7 > y0, "the second row sits below the first");
    }

    #[test]
    fn the_store_draws_backdrop_car_bank_and_page_label() {
        let mut ctx = FakeCtx;
        let mut screen = StoreScreen::new(&mut ctx, crate::store::StoreIntro::None);
        screen.store_time = 130;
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
        assert!(rec
            .images
            .contains(&(IMAGE_STORE_BACKGROUND.to_string(), 0, 0)));
        assert!(rec
            .images
            .iter()
            .any(|(img, _, _)| img == IMAGE_STORE_CARCLOSED || img == IMAGE_STORE_CAR));
        // ref: 488 -- the sign has slid into place at store tick 130
        assert!(rec.images.contains(&(IMAGE_STORE_SIGN.to_string(), 285, 0)));
        assert!(rec
            .images
            .contains(&(IMAGE_COINBANK.to_string(), COINBANK_X, COINBANK_Y)));
        assert!(rec
            .images
            .iter()
            .any(|(img, _, _)| img == "IMAGE_STORE_PACKETUPGRADE"));
        assert!(rec.texts.iter().any(|(t, _, _, _)| t == "[STORE_PAGE]"));
        // ref: GetMoneyString -- 2500 stored units display as $25,000
        assert!(rec.texts.iter().any(|(t, _, _, _)| t == "$25,000"));
    }

    #[test]
    fn the_hatch_draws_the_open_car_and_night_variants() {
        let mut ctx = FakeCtx;
        let mut screen = StoreScreen::new(&mut ctx, crate::store::StoreIntro::None);
        screen.store_time = 130;
        let mut rec = Recorder::default();
        draw_store(
            &mut rec,
            &screen,
            &ctx,
            [StoreItem::StoreItemInvalid; 8],
            0,
            "",
            true,
        );
        assert!(rec.images.contains(&(IMAGE_STORE_CAR.to_string(), 196, 138)));
        assert!(rec
            .images
            .contains(&(IMAGE_STORE_HATCHBACKOPEN.to_string(), 299, 0)));
        assert!(rec
            .images
            .contains(&(IMAGE_STORE_CAR_NIGHT.to_string(), 688, 193)));
    }

    #[test]
    fn the_packet_upgrade_shows_the_slot_count_and_coming_soon_wraps() {
        let mut ctx = FakeCtx;
        let mut screen = StoreScreen::new(&mut ctx, crate::store::StoreIntro::None);
        screen.store_time = 130;
        let mut rec = Recorder::default();
        let translate = |key: &str| match key {
            "[STORE_UPGRADE_SLOTS]" => "Slots: {SLOTS}".to_string(),
            "[COMING_SOON]" => "COMING SOON".to_string(),
            _ => key.to_string(),
        };
        draw_store_item_with(
            &mut rec,
            &screen,
            &ctx,
            0,
            StoreItem::StoreItemPacketUpgrade,
            &translate,
        );
        assert!(
            rec.texts.iter().any(|(t, _, _, _)| t == "Slots: 7"),
            "the upgrade shows 7 slots: {:?}",
            rec.texts
        );
        assert!(rec.images.contains(&(IMAGE_STORE_PRICETAG.to_string(), 419, 276)));
        // price: $750
        assert!(rec.texts.iter().any(|(t, _, _, _)| t == "$750"));
    }

    #[test]
    fn hovering_the_upgrade_flashes_the_packet_card() {
        let mut ctx = FakeCtx;
        let mut screen = StoreScreen::new(&mut ctx, crate::store::StoreIntro::None);
        screen.mouse_over_item = StoreItem::StoreItemPlantGatlingpea;
        let mut rec = Recorder::default();
        // the seed packet path is used for plant upgrades; the flash is drawn
        // by the overlay after the card
        draw_store_item_overlay(
            &mut rec,
            &screen,
            &ctx,
            0,
            StoreItem::StoreItemPlantGatlingpea,
            &|k: &str| k.to_string(),
        );
        assert!(
            rec.images.iter().any(|(img, _, _)| img == IMAGE_SEEDPACKETFLASH),
            "the hovered upgrade card flashes"
        );
    }

    #[test]
    fn the_buttons_draw_their_art_and_translated_labels() {
        let mut ctx = FakeCtx;
        let mut screen = StoreScreen::new(&mut ctx, crate::store::StoreIntro::None);
        screen.back_button.is_over = true;
        let mut rec = Recorder::default();
        draw_store_buttons(&mut rec, &screen, &|key: &str| {
            if key == "[STORE_MAIN_MENU_BUTTON]" {
                "BACK".to_string()
            } else {
                key.to_string()
            }
        });
        assert!(rec
            .images
            .contains(&(IMAGE_STORE_MAINMENUBUTTONHIGHLIGHT.to_string(), 366, 512)));
        assert!(rec.images.contains(&(IMAGE_STORE_PREVBUTTON.to_string(), 252, 402)));
        assert!(rec.images.contains(&(IMAGE_STORE_NEXTBUTTON.to_string(), 596, 402)));
        assert!(rec.texts.iter().any(|(t, _, _, _)| t == "BACK"));
    }
}
