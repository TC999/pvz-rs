//! Shovel interaction rules, pinned to Board.cpp.
//!
//! Covers the shovel's hit test (ToolHitTest / MouseHitTestPlant /
//! SpecialPlantHitTest), the plate's interaction gate, a shovel already in
//! hand, the caterpillar-in-a-pumpkin replacement, off-the-ground plants and
//! the ladder a dying plant removes.

use pvz_core::board::{Board, CursorPlant, CursorTool};
use pvz_core::enums::{BackgroundType, GameMode, GridItemType, SeedType, TutorialState};
use pvz_core::gameplay::{
    add_plant, board_mouse_down_with_tool, mouse_down_with_tool, ClickOutcome, ShovelButtonRect,
};
use pvz_core::grid_item::GridItem;

fn lawn_board() -> Board {
    Board::new(BackgroundType::Background1Day, GameMode::GamemodeAdventure)
}

fn shovel_rect() -> ShovelButtonRect {
    ShovelButtonRect {
        x: 609,
        y: 0,
        width: 70,
        height: 72,
    }
}

fn dig_at(
    board: &mut Board,
    x: i32,
    y: i32,
) -> (ClickOutcome, Vec<pvz_core::gameplay::TutorialEffect>) {
    mouse_down_with_tool(board, x, y, shovel_rect())
}

fn plant_dead(board: &Board, index: usize) -> bool {
    board
        .plants
        .get_at(index as u32)
        .map(|p| p.dead)
        .unwrap_or(true)
}

#[test]
fn a_seed_in_hand_keeps_the_shovel_plate_inert() {
    // ref: 4136-4140 + 4570-4573 -- CURSOR_TYPE_PLANT_FROM_BANK is not a
    // free hand, so the plate cannot be picked up; the click falls through to
    // MouseDownWithPlant, which puts the seed back above the lawn
    let mut board = lawn_board();
    board.base.show_shovel = true;
    board.seed_bank.num_packets = 1;
    board.seed_packets[0].packet_type = SeedType::SeedPeashooter;
    board.seed_packets[0].active = false;
    board.cursor_plant = Some(CursorPlant {
        seed_type: SeedType::SeedPeashooter,
        imitater_type: SeedType::SeedNone,
        seed_bank_index: 0,
    });
    let (outcome, _) = board_mouse_down_with_tool(&mut board, 640, 30, shovel_rect());
    assert_ne!(outcome, ClickOutcome::PickedUpTool);
    assert_eq!(board.cursor_tool, None);
    assert_eq!(outcome, ClickOutcome::Dropped);
    assert!(board.cursor_plant.is_none());
}

#[test]
fn a_shovel_in_hand_is_dropped_instead_of_picked_up_again() {
    // ref: 4436-4448 -> MouseDownWithTool 4002-4006 -> ClearCursor 4555-4558:
    // a tool in hand is dispatched before the hit object's switch, and the
    // plate is not hittable while the cursor is already the shovel
    let mut board = lawn_board();
    board.base.show_shovel = true;
    board.base.tutorial_state = TutorialState::TutorialShovelDig;
    board.cursor_tool = Some(CursorTool::Shovel);
    let (outcome, _) = board_mouse_down_with_tool(&mut board, 640, 30, shovel_rect());
    assert_eq!(outcome, ClickOutcome::Dropped);
    assert_eq!(board.cursor_tool, None);
    assert_eq!(
        board.base.tutorial_state,
        TutorialState::TutorialShovelPickup
    );
    assert!(board.pending_sounds.iter().any(|s| *s == "FOLEY_DROP"));
}

#[test]
fn a_shovel_never_digs_a_grave_buster() {
    // ref: 3952-3967 ToolHitTestHelper -- a grave buster is not a shovel
    // target outside the zen garden
    let mut board = lawn_board();
    let index = add_plant(
        &mut board,
        3,
        2,
        SeedType::SeedGravebuster,
        SeedType::SeedNone,
    )
    .unwrap();
    board.cursor_tool = Some(CursorTool::Shovel);
    let x = board.grid_to_pixel_x(3) + 40;
    let y = board.grid_to_pixel_y(3, 2) + 40;
    let (outcome, _) = dig_at(&mut board, x, y);
    assert_eq!(outcome, ClickOutcome::Dropped);
    assert!(!plant_dead(&board, index));
    assert_eq!(board.base.plants_shoveled, 0);
}

#[test]
fn a_lily_pad_under_a_pumpkin_cannot_be_dug_through_the_pumpkin() {
    // ref: 4083-4089 -- the pot / lily hit under a pumpkin returns no plant.
    // Clicking the cell's top edge misses the pumpkin ring (y <= mY + 25),
    // so the grid lookup returns the lily and the guard refuses it.
    let mut board = lawn_board();
    let lily = add_plant(&mut board, 3, 2, SeedType::SeedLilypad, SeedType::SeedNone).unwrap();
    let pumpkin = add_plant(
        &mut board,
        3,
        2,
        SeedType::SeedPumpkinshell,
        SeedType::SeedNone,
    )
    .unwrap();
    board.cursor_tool = Some(CursorTool::Shovel);
    let x = board.grid_to_pixel_x(3) + 40;
    let y = board.grid_to_pixel_y(3, 2) + 10;
    let (outcome, _) = dig_at(&mut board, x, y);
    assert_eq!(outcome, ClickOutcome::Dropped);
    assert!(!plant_dead(&board, lily));
    assert!(!plant_dead(&board, pumpkin));
    assert_eq!(board.base.plants_shoveled, 0);
}

#[test]
fn a_cattail_in_a_pumpkin_leaves_a_lily_pad_behind() {
    // ref: 4013-4016 -- digging a cattail with a pumpkin over it calls
    // NewPlant(SEED_LILYPAD), so the square still supports the plant
    let mut board = lawn_board();
    let cattail = add_plant(&mut board, 3, 2, SeedType::SeedCattail, SeedType::SeedNone).unwrap();
    let pumpkin = add_plant(
        &mut board,
        3,
        2,
        SeedType::SeedPumpkinshell,
        SeedType::SeedNone,
    )
    .unwrap();
    board.cursor_tool = Some(CursorTool::Shovel);
    let x = board.grid_to_pixel_x(3) + 40;
    let y = board.grid_to_pixel_y(3, 2) + 40;
    let (outcome, _) = dig_at(&mut board, x, y);
    assert_eq!(outcome, ClickOutcome::Dug { col: 3, row: 2 });
    assert!(plant_dead(&board, cattail));
    assert!(!plant_dead(&board, pumpkin));
    assert!(board.plants.iter().any(|(_, p)| {
        !p.dead && p.seed_type == SeedType::SeedLilypad && p.plant_col == 3 && p.row == 2
    }));
}

#[test]
fn a_plant_off_the_ground_is_not_a_shovel_target() {
    // ref: 2180-2183 -- GetPlantsOnLawn skips a plant that NotOnGround()
    // (squashed plants are off the ground)
    let mut board = lawn_board();
    let index = add_plant(
        &mut board,
        3,
        2,
        SeedType::SeedPeashooter,
        SeedType::SeedNone,
    )
    .unwrap();
    board.plants.get_at_mut(index as u32).unwrap().squished = true;
    board.cursor_tool = Some(CursorTool::Shovel);
    let x = board.grid_to_pixel_x(3) + 40;
    let y = board.grid_to_pixel_y(3, 2) + 40;
    let (outcome, _) = dig_at(&mut board, x, y);
    assert_eq!(outcome, ClickOutcome::Dropped);
    assert!(!plant_dead(&board, index));
    assert_eq!(board.base.plants_shoveled, 0);
}

#[test]
fn a_plant_dying_takes_the_ladder_on_its_square() {
    // ref: Plant::Die 4945-4952 -- GetLadderAt -> GridItemDie
    let mut board = lawn_board();
    let plant = add_plant(
        &mut board,
        3,
        2,
        SeedType::SeedPeashooter,
        SeedType::SeedNone,
    )
    .unwrap();
    let ladder = board
        .add_grid_item(GridItem {
            grid_item_type: GridItemType::GriditemLadder,
            grid_x: 3,
            grid_y: 2,
            ..Default::default()
        })
        .unwrap();
    board.cursor_tool = Some(CursorTool::Shovel);
    let x = board.grid_to_pixel_x(3) + 40;
    let y = board.grid_to_pixel_y(3, 2) + 40;
    let (outcome, _) = dig_at(&mut board, x, y);
    assert_eq!(outcome, ClickOutcome::Dug { col: 3, row: 2 });
    assert!(plant_dead(&board, plant));
    assert!(board.grid_items.get_at(ladder.index()).unwrap().dead);
}

#[test]
fn a_pumpkin_ring_is_hit_before_its_grid_square() {
    // ref: 4032-4039 -- a pumpkin with a normal plant inside has a 25 px
    // hole: the centre misses the ring and reaches the plant, the rim hits
    // the pumpkin
    let mut board = lawn_board();
    let peashooter = add_plant(
        &mut board,
        3,
        2,
        SeedType::SeedPeashooter,
        SeedType::SeedNone,
    )
    .unwrap();
    let pumpkin = add_plant(
        &mut board,
        3,
        2,
        SeedType::SeedPumpkinshell,
        SeedType::SeedNone,
    )
    .unwrap();
    let px = board.grid_to_pixel_x(3);
    let py = board.grid_to_pixel_y(3, 2);
    board.cursor_tool = Some(CursorTool::Shovel);
    let (outcome, _) = dig_at(&mut board, px + 40, py + 40);
    assert_eq!(outcome, ClickOutcome::Dug { col: 3, row: 2 });
    assert!(plant_dead(&board, peashooter));
    assert!(!plant_dead(&board, pumpkin));

    let mut board = lawn_board();
    let peashooter = add_plant(
        &mut board,
        3,
        2,
        SeedType::SeedPeashooter,
        SeedType::SeedNone,
    )
    .unwrap();
    let pumpkin = add_plant(
        &mut board,
        3,
        2,
        SeedType::SeedPumpkinshell,
        SeedType::SeedNone,
    )
    .unwrap();
    let px = board.grid_to_pixel_x(3);
    let py = board.grid_to_pixel_y(3, 2);
    board.cursor_tool = Some(CursorTool::Shovel);
    // 30 px from the centre: outside the 25 px hole, inside the 50 px ring
    let (outcome, _) = dig_at(&mut board, px + 40, py + 70);
    assert_eq!(outcome, ClickOutcome::Dug { col: 3, row: 2 });
    assert!(!plant_dead(&board, peashooter));
    assert!(plant_dead(&board, pumpkin));
}
