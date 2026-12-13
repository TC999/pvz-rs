//! The conveyor-belt seed bank and the shovel tutorial.
//!
//! Both are what adventure 1-5 is built out of: the bowling level has no
//! seed packets of its own, so the belt is its whole seed supply, and the
//! opening gate is the shovel tutorial that clears the lawn `Challenge::InitLevel`
//! planted. Every assertion cites the C++ line range it pins.

use pvz_core::board::{Board, CursorTool};
use pvz_core::challenge::{challenge_init_level, challenge_start_level, update_conveyor_belt};
use pvz_core::enums::{BackgroundType, GameMode, SeedType, TutorialState};
use pvz_core::gameplay::{
    board_mouse_down_with_tool, mouse_down_with_tool, packet_was_planted, pick_up_tool,
    set_tutorial_state, ClickOutcome, ShovelButtonRect, TutorialEffect,
};
use pvz_core::seed_bank::{SeedBank, SeedPacket};

fn empty_bank(packets: i32) -> SeedBank {
    SeedBank {
        x: 0,
        y: 0,
        width: 446,
        height: 87,
        num_packets: packets,
        cut_scene_darken: 0,
        conveyor_belt_counter: 0,
    }
}

fn bowling_board() -> Board {
    let mut board = Board::new(BackgroundType::Background1Day, GameMode::GamemodeAdventure);
    board.base.level = 5;
    board.first_time_adventure = true;
    board.finished_adventure = false;
    board.seed_bank = empty_bank(10);
    board
}

fn shovel_rect() -> ShovelButtonRect {
    ShovelButtonRect {
        x: 609,
        y: 0,
        width: 70,
        height: 72,
    }
}

// =====================================================================
// SeedBank conveyor helpers (SeedPacket.cpp:1018-1163)
// =====================================================================

#[test]
fn a_new_seed_slides_in_from_the_right_edge() {
    // ref: SeedBank::AddSeed (1028-1048) -- the first packet starts 515 px to
    // the right of its slot and the belt walks it in one pixel at a time
    let mut bank = empty_bank(10);
    let mut packets = [SeedPacket::default(); 10];
    bank.add_seed(&mut packets, SeedType::SeedWallnut, false);
    assert_eq!(packets[0].packet_type, SeedType::SeedWallnut);
    assert_eq!(packets[0].offset_x, 515);
    assert!(packets[0].active);
    // ref: 1150-1158 -- every fourth tick the offset drops by one
    for _ in 0..8 {
        bank.update_conveyor_belt(&mut packets);
    }
    assert_eq!(packets[0].offset_x, 513, "two steps in eight ticks");
}

#[test]
fn a_second_seed_never_overtakes_the_first() {
    // ref: 1040-1047 -- it lands at least 40 px behind the packet in front
    let mut bank = empty_bank(10);
    let mut packets = [SeedPacket::default(); 10];
    bank.add_seed(&mut packets, SeedType::SeedWallnut, false);
    for _ in 0..400 {
        bank.update_conveyor_belt(&mut packets);
    }
    bank.add_seed(&mut packets, SeedType::SeedExplodeONut, false);
    assert!(packets[1].offset_x >= packets[0].offset_x + 40);
}

#[test]
fn planting_a_belt_seed_closes_the_queue_up() {
    // ref: SeedBank::RemoveSeed (1050-1080) -- the next seed takes the slot
    // with one packet width of extra offset so the strip visibly closes
    let mut bank = empty_bank(10);
    let mut packets = [SeedPacket::default(); 10];
    bank.add_seed(&mut packets, SeedType::SeedWallnut, true);
    bank.add_seed(&mut packets, SeedType::SeedExplodeONut, true);
    assert_eq!(bank.num_seeds_on_conveyor(&packets), 2);

    bank.remove_seed(&mut packets, 0);
    assert_eq!(packets[0].packet_type, SeedType::SeedExplodeONut);
    assert_eq!(packets[0].offset_x, 51, "one packet width of catch-up");
    assert_eq!(bank.num_seeds_on_conveyor(&packets), 1);
}

#[test]
fn a_full_belt_refuses_another_seed() {
    // ref: 1023-1027 -- AddSeed returns early once the queue fills
    let mut bank = empty_bank(2);
    let mut packets = [SeedPacket::default(); 2];
    bank.add_seed(&mut packets, SeedType::SeedWallnut, true);
    bank.add_seed(&mut packets, SeedType::SeedWallnut, true);
    bank.add_seed(&mut packets, SeedType::SeedWallnut, true);
    assert_eq!(bank.num_seeds_on_conveyor(&packets), 2);
}

// =====================================================================
// Challenge::StartLevel / UpdateConveyorBelt
// =====================================================================

#[test]
fn the_bowling_level_starts_with_one_wallnut_on_the_belt() {
    // ref: Challenge::StartLevel (218-225) -- AddSeed(SEED_WALLNUT),
    // mConveyorBeltCounter = 400, the 200-tick zombie countdown and the stripe
    let mut board = bowling_board();
    let effects = challenge_start_level(&board);
    pvz_core::challenge::apply_board_effects(&mut board, &effects);

    assert_eq!(board.seed_packets[0].packet_type, SeedType::SeedWallnut);
    assert_eq!(board.challenge.conveyor_belt_counter, 400);
    assert_eq!(board.base.zombie_countdown, 200);
    assert_eq!(board.base.zombie_countdown_start, 200);
    assert!(board.challenge.show_bowling_line, "the foul line is up");
}

#[test]
fn the_conveyor_belt_hands_out_wallnuts_and_explode_o_nuts() {
    // ref: 1518-1525 -- the bowling pick table is WALLNUT 85 / EXPLODE_O_NUT 15
    let mut board = bowling_board();
    let effects = challenge_start_level(&board);
    pvz_core::challenge::apply_board_effects(&mut board, &effects);

    // drain the timer, then take twenty picks
    let mut added = Vec::new();
    for _ in 0..8000 {
        let before = board.seed_bank.num_seeds_on_conveyor(&board.seed_packets);
        update_conveyor_belt(&mut board);
        let after = board.seed_bank.num_seeds_on_conveyor(&board.seed_packets);
        if after > before {
            added.push(board.seed_packets[(after - 1) as usize].packet_type);
            if after == board.seed_bank.num_packets {
                // make room so the belt keeps producing
                board.seed_bank.remove_seed(&mut board.seed_packets, 0);
            }
        }
    }
    assert!(added.len() >= 10, "the belt produced {} seeds", added.len());
    assert!(added
        .iter()
        .all(|seed| matches!(seed, SeedType::SeedWallnut | SeedType::SeedExplodeONut)));
}

#[test]
fn the_belt_runs_slower_while_it_is_crowded() {
    // ref: 1405-1406 -- >8 seeds waits 1000 ticks, >6 waits 500, >4 waits 425
    let mut board = bowling_board();
    for _ in 0..9 {
        board
            .seed_bank
            .add_seed(&mut board.seed_packets, SeedType::SeedWallnut, true);
    }
    board.challenge.conveyor_belt_counter = 1;
    update_conveyor_belt(&mut board);
    assert_eq!(board.challenge.conveyor_belt_counter, 1000);

    let mut board = bowling_board();
    for _ in 0..5 {
        board
            .seed_bank
            .add_seed(&mut board.seed_packets, SeedType::SeedWallnut, true);
    }
    board.challenge.conveyor_belt_counter = 1;
    update_conveyor_belt(&mut board);
    assert_eq!(board.challenge.conveyor_belt_counter, 425);
}

#[test]
fn a_planted_belt_packet_leaves_the_belt() {
    // ref: SeedPacket::WasPlanted (872-880) -- a conveyor level removes the
    // packet instead of starting a recharge
    let mut board = bowling_board();
    board
        .seed_bank
        .add_seed(&mut board.seed_packets, SeedType::SeedWallnut, true);
    packet_was_planted(&mut board, 0);
    assert_eq!(board.seed_packets[0].packet_type, SeedType::SeedNone);
    assert!(!board.seed_packets[0].refreshing);
}

// =====================================================================
// The shovel tutorial (Board.cpp:3969-4024, 4257-4271, 5570-5629)
// =====================================================================

#[test]
fn the_tutorial_asks_for_the_shovel_then_a_plant() {
    // ref: 5599-5612 -- the pickup state points the arrow at the plate, the
    // dig state asks for a plant
    let mut board = bowling_board();
    board.base.tutorial_state = TutorialState::TutorialOff;
    let effects = set_tutorial_state(
        &mut board,
        TutorialState::TutorialShovelPickup,
        shovel_rect(),
    );
    assert!(effects.contains(&TutorialEffect::Advice {
        label: "[ADVICE_CLICK_SHOVEL]",
        style: pvz_core::enums::MessageStyle::MessageStyleHintStay,
    }));
    // 5602-5604: the arrow hangs over the middle of the plate
    // x = 609 + 70/2 - 25, y = 0 + 72 - 65
    assert!(effects.contains(&TutorialEffect::ShowArrow { x: 619, y: 7 }));

    let effects = pick_up_tool(&mut board, CursorTool::Shovel, shovel_rect());
    assert_eq!(board.cursor_tool, Some(CursorTool::Shovel));
    assert_eq!(board.base.tutorial_state, TutorialState::TutorialShovelDig);
    assert!(effects.contains(&TutorialEffect::RemoveArrow));
}

#[test]
fn digging_the_last_peashooter_completes_the_tutorial() {
    // ref: 4017-4020 + 5618-5622 -- the last peashooter rewinds the intro and
    // re-arms Dave's bowling pitch
    let mut board = bowling_board();
    board.base.tutorial_state = TutorialState::TutorialShovelDig;
    board.seed_bank.num_packets = 0;
    // the three level-5 tutorial plants (Challenge::InitLevel 168-173)
    let effects = challenge_init_level(&board, false);
    pvz_core::challenge::apply_board_effects(&mut board, &effects);
    assert_eq!(board.count_plant_by_type(SeedType::SeedPeashooter), 3);

    // the three cells Challenge::InitLevel`s NewPlant calls used
    let cells: Vec<(i32, i32)> = board
        .plants
        .iter()
        .filter(|(_, plant)| !plant.dead)
        .map(|(_, plant)| (plant.plant_col, plant.row))
        .collect();
    let mut dug = 0;
    for (col, row) in cells {
        let x = board.grid_to_pixel_x(col) + 40;
        let y = board.grid_to_pixel_y(col, row);
        board.cursor_tool = Some(CursorTool::Shovel);
        let (outcome, effects) = mouse_down_with_tool(&mut board, x, y, shovel_rect());
        assert!(
            matches!(outcome, ClickOutcome::Dug { .. }),
            "the shovel dug at ({col},{row})"
        );
        dug += 1;
        if effects
            .iter()
            .any(|e| matches!(e, TutorialEffect::RewindCutscene { .. }))
        {
            break;
        }
    }
    assert_eq!(dug, 3, "three digs move the tutorial along three times");
    assert_eq!(
        board.base.tutorial_state,
        TutorialState::TutorialShovelCompleted
    );
    assert_eq!(board.count_plant_by_type(SeedType::SeedPeashooter), 0);
}

#[test]
fn a_bowling_level_only_lets_the_shovel_at_its_plants() {
    // ref: 2149-2150 -- GetPlantsOnLawn returns nothing on a bowling level
    // except during the shovel tutorial
    let mut board = bowling_board();
    let effects = challenge_init_level(&board, false);
    pvz_core::challenge::apply_board_effects(&mut board, &effects);

    board.base.tutorial_state = TutorialState::TutorialOff;
    assert_eq!(
        board.plants_on_lawn(5, 1).normal_plant,
        None,
        "a bowling lawn has no plant hit test"
    );
    board.base.tutorial_state = TutorialState::TutorialShovelDig;
    assert!(
        board.plants_on_lawn(5, 1).normal_plant.is_some(),
        "the tutorial is the exception"
    );
}

#[test]
fn the_shovel_plate_takes_the_click_before_the_packets() {
    // ref: 4128-4140 -- the plate is hit-tested first
    let mut board = bowling_board();
    board.base.show_shovel = true;
    let (outcome, _) = board_mouse_down_with_tool(&mut board, 640, 30, shovel_rect());
    assert_eq!(outcome, ClickOutcome::PickedUpTool);
    assert_eq!(board.cursor_tool, Some(CursorTool::Shovel));
}

#[test]
fn the_shovel_has_no_target_on_an_empty_square() {
    // ref: 3982-4024 -- a click that hits no plant drops the tool
    let mut board = bowling_board();
    board.cursor_tool = Some(CursorTool::Shovel);
    let (outcome, _) = board_mouse_down_with_tool(&mut board, 400, 400, shovel_rect());
    assert_eq!(outcome, ClickOutcome::Dropped);
    // ref: 4005-4006 -- an empty square drops the shovel back on its plate
    assert_eq!(board.cursor_tool, None);
}
#[test]
fn a_mid_level_save_keeps_the_belt_running_and_the_stripe_up() {
    // ref: SyncChallengeTailPortable (SaveGame.cpp:714-738) -- chunk 19 carries
    // mConveyorBeltCounter and mShowBowlingLine, so a save taken during 1-5
    // resumes with its belt and its foul line
    use pvz_core::save::board_save::BoardSave;

    let mut board = bowling_board();
    board.challenge.conveyor_belt_counter = 321;
    board.challenge.show_bowling_line = true;
    board.challenge.last_conveyor_seed_type = SeedType::SeedExplodeONut;
    board
        .seed_bank
        .add_seed(&mut board.seed_packets, SeedType::SeedWallnut, true);

    let bytes = BoardSave::capture_from(&board).to_bytes();
    let save = BoardSave::from_bytes(&bytes).expect("the save round-trips");
    let mut back = bowling_board();
    save.apply_to(&mut back);

    assert_eq!(back.challenge.conveyor_belt_counter, 321);
    assert!(back.challenge.show_bowling_line);
    assert_eq!(
        back.challenge.last_conveyor_seed_type,
        SeedType::SeedExplodeONut
    );
}
#[test]
fn a_wallnut_has_to_be_bowled_from_the_left_columns() {
    // ref: Board::CanPlantAt (2695) -> Challenge::CanPlantAt (2196-2201)
    let board_ = bowling_board();
    assert_eq!(
        board_.can_plant_at(2, 0, SeedType::SeedWallnut),
        pvz_core::enums::PlantingReason::PlantingOk
    );
    assert_eq!(
        board_.can_plant_at(3, 0, SeedType::SeedWallnut),
        pvz_core::enums::PlantingReason::PlantingNotPassedLine
    );
}
