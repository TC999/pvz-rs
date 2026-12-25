//! The zen-garden runtime glued onto a live Board: placement, the tool
//! clicks, moving / selling, the next-garden rotation and Stinky's coins.

use pvz_core::board::Board;
use pvz_core::enums::*;
use pvz_core::rect::Rect;
use pvz_core::save::player::PottedPlant;
use pvz_core::zen_garden::{ZenClock, ZenTool};
use pvz_core::zen_runtime::*;

/// A wall-clock stamp well past 1970 so a zero "last fulfilled" stamp reads
/// as an earlier day (the C++ localtime comparison would too).
const NOW: i64 = 1_700_000_000;

fn clock(now: i64) -> ZenClock {
    ZenClock {
        now,
        tm_year: 0,
        tm_yday: 0,
    }
}

fn board_with_plant() -> Board {
    let mut board = Board::new(BackgroundType::BackgroundGreenhouse, GameMode::GamemodeChallengeZenGarden);
    board.zen.clock = clock(NOW);
    let mut plant = PottedPlant::default();
    plant.seed_type = SeedType::SeedMarigold;
    plant.which_zen_garden = GardenType::GardenMain;
    plant.plant_age = PottedPlantAge::PlantageFull;
    plant.times_fed = 0;
    plant.feedings_per_grow = 3;
    plant.last_watered_time = NOW - 3600;
    plant.x = 1;
    plant.y = 1;
    board.zen.plants.push(plant);
    board
}

fn shovel() -> Rect {
    Rect::new(456, 0, 64, 80)
}

#[test]
fn init_level_places_the_main_garden_plants_and_stinky() {
    let mut board = board_with_plant();
    let mut other = PottedPlant::default();
    other.seed_type = SeedType::SeedPeashooter;
    other.which_zen_garden = GardenType::GardenAquarium;
    board.zen.plants.push(other);
    board
        .zen
        .purchases
        .get_mut(StoreItem::StoreItemStinkyTheSnail as usize)
        .map(|slot| *slot = 1);
    zen_init_level(&mut board);
    assert_eq!(board.zen.placed.len(), 1, "only the main-garden plant");
    assert_eq!(board.zen.placed[0].potted_index, 0);
    assert!(board
        .zen
        .grid_items
        .iter()
        .any(|g| g.grid_item_type == GridItemType::GriditemStinky));
    // the pot and the plant are two entities
    assert_eq!(board.plants.iter().filter(|(_, p)| !p.dead).count(), 2);
    let potted = board
        .plants
        .iter()
        .find(|(_, p)| p.potted_plant_index == 0)
        .expect("plant entity carries the potted index");
    assert_eq!(potted.1.plant_col, 1);
    assert_eq!(potted.1.row, 1);
}

#[test]
fn clicking_the_can_then_the_plant_queues_the_tool_and_water_applies() {
    let mut board = board_with_plant();
    zen_init_level(&mut board);
    // click the watering can plate (not all tools usable -> x = 30)
    let outcome = zen_mouse_down(&mut board, 30 + 10, 10, 0, shovel());
    assert!(matches!(outcome, ZenClickOutcome::ToolPickedUp(ZenButton::WateringCan)));
    assert_eq!(board.zen.cursor_tool, ZenTool::WateringCan);
    // click the plant
    let px = board.zen.placed[0].pixel_x;
    let py = board.zen.placed[0].pixel_y;
    let outcome = zen_mouse_down(&mut board, px + 30, py + 30, 0, shovel());
    assert!(matches!(outcome, ZenClickOutcome::ToolApplied));
    assert_eq!(board.zen.grid_items.len(), 1, "the tool item spawned");
    assert_eq!(board.zen.grid_items[0].grid_item_type, GridItemType::GriditemZenTool);
    // let the animation complete: the shell advances the loop counter
    board.base.main_counter = 60;
    zen_board_update(&mut board);
    board.zen.clock = clock(NOW);
    zen_board_update(&mut board);
    assert!(board.zen.plants[0].times_fed >= 1, "the water applied");
    assert!(board
        .zen
        .grid_items
        .iter()
        .all(|g| g.grid_item_type != GridItemType::GriditemZenTool));
}

#[test]
fn glove_moves_a_plant_between_grid_cells() {
    let mut board = board_with_plant();
    board
        .zen
        .purchases
        .get_mut(StoreItem::StoreItemGardeningGlove as usize)
        .map(|slot| *slot = 1);
    zen_init_level(&mut board);
    // glove plate: watering can 64 wide precedes it -> x = 30 + 64
    let outcome = zen_mouse_down(&mut board, 94 + 10, 10, 0, shovel());
    assert!(matches!(outcome, ZenClickOutcome::ToolPickedUp(ZenButton::Glove)));
    let px = board.zen.placed[0].pixel_x;
    let py = board.zen.placed[0].pixel_y;
    let outcome = zen_mouse_down(&mut board, px + 30, py + 30, 0, shovel());
    assert!(matches!(outcome, ZenClickOutcome::PickedUpPlant(0)));
    // drop it at grid (3, 2)
    let gx = 3;
    let gy = 2;
    let tx = pvz_core::zen_garden::grid_to_pixel_x(BackgroundType::BackgroundGreenhouse, gx, gy);
    let ty = pvz_core::zen_garden::grid_to_pixel_y(BackgroundType::BackgroundGreenhouse, gx, gy);
    let outcome = zen_mouse_down(&mut board, tx + 30, ty + 30, 0, shovel());
    assert!(matches!(outcome, ZenClickOutcome::ToolApplied));
    assert_eq!((board.zen.placed[0].grid_x, board.zen.placed[0].grid_y), (gx, gy));
    assert_eq!((board.zen.plants[0].x, board.zen.plants[0].y), (gx, gy));
    assert_eq!(board.zen.cursor_tool, ZenTool::Normal);
}

#[test]
fn money_sign_opens_the_sale_and_yes_sells() {
    let mut board = board_with_plant();
    board.finished_adventure = true;
    zen_init_level(&mut board);
    // money sign: only the can and the money sign are usable; the can's plate
    // comes first -> x = 30 + 64
    let outcome = zen_mouse_down(&mut board, 94 + 10, 10, 0, shovel());
    assert!(matches!(outcome, ZenClickOutcome::ToolPickedUp(ZenButton::MoneySign)));
    let px = board.zen.placed[0].pixel_x;
    let py = board.zen.placed[0].pixel_y;
    let outcome = zen_mouse_down(&mut board, px + 30, py + 30, 0, shovel());
    let price = match outcome {
        ZenClickOutcome::SellPrompt(sale) => sale.price,
        other => panic!("expected a sale prompt, got {:?}", other),
    };
    assert!(board.zen.pending_sale.is_some());
    zen_confirm_sale(&mut board, true);
    assert!(board.zen.plants.is_empty(), "the record is compacted away");
    assert!(board.zen.placed.is_empty());
    assert_eq!(board.pending_player_coins, price);
    assert!(board.zen.pending_sale.is_none());
}

#[test]
fn next_garden_rotates_to_the_mushroom_garden_and_re_inits() {
    let mut board = board_with_plant();
    board
        .zen
        .purchases
        .get_mut(StoreItem::StoreItemMushroomGarden as usize)
        .map(|slot| *slot = 1);
    board.zen.plants[0].which_zen_garden = GardenType::GardenMushroom;
    zen_init_level(&mut board);
    assert_eq!(board.zen.placed.len(), 0, "not in the main garden yet");
    let to_tree = zen_next_garden(&mut board);
    assert!(!to_tree);
    assert_eq!(board.zen.garden_type, GardenType::GardenMushroom);
    assert_eq!(board.base.background, BackgroundType::BackgroundMushroomGarden);
    assert_eq!(board.zen.placed.len(), 1, "the mushroom-garden plant");
}

#[test]
fn stinky_collects_a_coin_under_his_feet() {
    let mut board = board_with_plant();
    board
        .zen
        .purchases
        .get_mut(StoreItem::StoreItemStinkyTheSnail as usize)
        .map(|slot| *slot = 1);
    board.zen.clock = clock(NOW);
    zen_init_level(&mut board);
    let stinky_index = board
        .zen
        .grid_items
        .iter()
        .position(|g| g.grid_item_type == GridItemType::GriditemStinky)
        .expect("stinky spawned");
    // park Stinky on a coin
    let stinky = &mut board.zen.grid_items[stinky_index];
    stinky.grid_item_state = GridItemState::GriditemStinkyWalkingLeft;
    stinky.pos_x = 300.0;
    stinky.pos_y = 200.0;
    stinky.goal_x = 300.0;
    stinky.goal_y = 200.0;
    board
        .add_coin_at(300, 170, CoinType::CoinSilver, CoinMotion::CoinMotionFromPresent);
    board.zen.clock = clock(NOW);
    zen_board_update(&mut board);
    let collected = board.coins.iter().any(|(_, c)| c.is_being_collected);
    assert!(collected, "Stinky started the pickup");
}