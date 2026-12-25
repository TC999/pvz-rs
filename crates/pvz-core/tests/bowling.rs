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
// =====================================================================
// Wall-nut bowling physics (Plant::UpdateBowling, Plant.cpp:2361-2511)
// =====================================================================

/// A bowling board (adventure 1-5) with one plant standing on row `row`.
fn bowling_board_with_plant(seed: SeedType, row: i32) -> (Board, usize) {
    let mut board = bowling_board();
    board.seed_bank = empty_bank(10);
    let index = pvz_core::gameplay::add_plant(&mut board, 0, row, seed, SeedType::SeedNone)
        .expect("the plant lands");
    (board, index)
}

fn roll_ticks(board: &mut Board, ticks: usize) {
    for _ in 0..ticks {
        board.update(true);
    }
}

#[test]
fn a_bowled_wallnut_rolls_to_the_right() {
    // ref: 2363-2375 -- the ball walks right at the `_ground` track's velocity
    // (≈2.81 px/tick, see BOWLING_ROLL_SPEED) until it leaves the lawn
    let (mut board, index) = bowling_board_with_plant(SeedType::SeedWallnut, 2);
    let start = board.plants.get_at(index as u32).unwrap().x;
    roll_ticks(&mut board, 100);
    let now = board.plants.get_at(index as u32).unwrap().x;
    assert!(
        (250..=320).contains(&(now - start)),
        "100 ticks moved the ball {} px",
        now - start
    );
}

/// A plain zombie standing `x` px into the lawn on `row`.
fn test_zombie(x: f32, row: i32) -> pvz_core::zombie::Zombie {
    pvz_core::zombie::Zombie {
        zombie_type: pvz_core::enums::ZombieType::ZombieNormal,
        zombie_phase: pvz_core::enums::ZombiePhase::PhaseZombieNormal,
        zombie_height: pvz_core::enums::ZombieHeight::HeightZombieNormal,
        pos_x: x,
        pos_y: board_row_y(row),
        vel_x: 0.0,
        vel_z: 0.0,
        row,
        altitude: 0.0,
        scale_zombie: 1.0,
        dead: false,
        has_head: true,
        has_arm: true,
        has_object: false,
        in_pool: false,
        on_high_ground: false,
        is_eating: false,
        mind_controlled: false,
        body_health: 270,
        body_max_health: 270,
        helm_type: pvz_core::enums::HelmType::HelmtypeNone,
        helm_health: 0,
        helm_max_health: 0,
        shield_type: pvz_core::enums::ShieldType::ShieldtypeNone,
        shield_health: 0,
        shield_max_health: 0,
        flying_health: 0,
        flying_max_health: 0,
        just_got_shot_counter: 0,
        shield_just_got_shot_counter: 0,
        shield_recoil_counter: 0,
        chilled_counter: 0,
        buttered_counter: 0,
        ice_trap_counter: 0,
        blowing_away: false,
        target_col: -1,
        related_zombie_id: 0,
        render_order: 0,
        width: 120,
        height: 120,
        zombie_rect: pvz_core::rect::Rect::new(36, 0, 42, 115),
        zombie_attack_rect: pvz_core::rect::Rect::new(50, 0, 20, 115),
        from_wave: 1,
        zombie_age: 0,
        anim_ticks_per_frame: 12,
        anim_counter: 0,
        frame: 0,
        dropped_loot: false,
        zombie_fade: -1,
        phase_counter: 0,
        flat_tires: false,
        zamboni_wheelie2: false,
        groan_counter: 0,
        variant: false,
        summon_counter: 0,
        follower_zombie_id: [0; 4],
    }
}

fn board_row_y(row: i32) -> f32 {
    let board = bowling_board();
    board.grid_to_pixel_y(0, row) as f32
}

#[test]
fn a_bowled_wallnut_flattens_what_it_meets() {
    // ref: 2448-2451 -- a plain zombie takes the full 1800
    //
    // The hit test is Plant::FindTargetZombie (4880): the ball's 60-px
    // attack rect against Zombie::GetZombieRect(), i.e. the body box at
    // pos + 36 that is 42 px wide. A zombie standing 20 px ahead of the
    // ball is therefore already in reach; the offsets here used to be +40
    // back when the port compared against a 120-px sprite box.
    let (mut board, index) = bowling_board_with_plant(SeedType::SeedWallnut, 2);
    let ball_x = board.plants.get_at(index as u32).unwrap().x as f32;
    let slot = board
        .zombies
        .alloc(test_zombie(ball_x + 20.0, 2))
        .expect("the zombie lands");
    let before = board.zombies.get_at(slot.index()).unwrap().body_health;

    roll_ticks(&mut board, 5);

    let after = board
        .zombies
        .get_at(slot.index())
        .map(|z| z.body_health)
        .unwrap_or(0);
    assert!(
        after < before,
        "the ball hurt the zombie ({before} -> {after})"
    );
    assert!(
        board.pending_sounds.contains(&"FOLEY_BOWLINGIMPACT"),
        "the impact foley is queued"
    );
}
#[test]
fn an_explode_o_nut_clears_the_row_and_goes_off() {
    // ref: 2405-2418 -- the blast is 90 px wide over one row band, the particle
    // is PARTICLE_POWIE and the nut dies with the hit
    let (mut board, index) = bowling_board_with_plant(SeedType::SeedExplodeONut, 3);
    let ball_x = board.plants.get_at(index as u32).unwrap().x as f32;
    board
        .zombies
        .alloc(test_zombie(ball_x + 20.0, 3))
        .expect("the zombie lands");

    roll_ticks(&mut board, 5);

    assert!(
        board
            .pending_particles
            .iter()
            .any(|p| p.effect == pvz_core::enums::ParticleEffect::ParticlePowie),
        "the blast particle is queued"
    );
    assert!(
        board.pending_sounds.contains(&"SOUND_BOWLINGIMPACT2"),
        "the explosion foley is queued"
    );
    assert!(
        board
            .plants
            .get_at(index as u32)
            .map(|p| p.dead)
            .unwrap_or(true),
        "the explode-o-nut is gone"
    );
}

#[test]
fn the_ball_glances_into_the_next_lane() {
    // ref: 2482-2496 -- after a hit the ball re-aims: the bottom lane sends it
    // up, the top lane sends it down, anything else picks at random
    let (mut board, index) = bowling_board_with_plant(SeedType::SeedWallnut, 0);
    let ball_x = board.plants.get_at(index as u32).unwrap().x as f32;
    board
        .zombies
        .alloc(test_zombie(ball_x + 20.0, 0))
        .expect("the zombie lands");

    roll_ticks(&mut board, 5);

    let plant = board.plants.get_at(index as u32).unwrap();
    assert_eq!(plant.row, 1, "row 0 can only bounce down");
    assert_eq!(plant.state, pvz_core::plant::PlantState::BowlingDown);
}

#[test]
fn a_full_helmet_absorbs_the_hit() {
    // ref: 2435-2447 -- the pail takes 900 off the head and the body is spared
    let (mut board, index) = bowling_board_with_plant(SeedType::SeedWallnut, 2);
    let ball_x = board.plants.get_at(index as u32).unwrap().x as f32;
    let mut zombie = test_zombie(ball_x + 20.0, 2);
    zombie.helm_type = pvz_core::enums::HelmType::HelmtypePail;
    zombie.helm_health = 1100;
    zombie.helm_max_health = 1100;
    let slot = board.zombies.alloc(zombie).expect("the zombie lands");

    roll_ticks(&mut board, 5);

    let after = board.zombies.get_at(slot.index()).unwrap();
    assert_eq!(after.body_health, 270, "the body is untouched");
    assert_eq!(after.helm_health, 200, "the pail took the 900");
    assert!(
        board.pending_sounds.contains(&"FOLEY_SHIELD_HIT"),
        "the pail rings"
    );
}

#[test]
fn a_shield_takes_four_hundred_per_hit() {
    // ref: 2431-2434 -- anything shielded but a door loses 400 off the shield
    let (mut board, index) = bowling_board_with_plant(SeedType::SeedWallnut, 2);
    let ball_x = board.plants.get_at(index as u32).unwrap().x as f32;
    let mut zombie = test_zombie(ball_x + 20.0, 2);
    zombie.shield_type = pvz_core::enums::ShieldType::ShieldtypeNewspaper;
    zombie.shield_health = 150;
    zombie.shield_max_health = 150;
    let slot = board.zombies.alloc(zombie).expect("the zombie lands");

    roll_ticks(&mut board, 5);

    let after = board.zombies.get_at(slot.index()).unwrap();
    assert_eq!(after.body_health, 270, "the body is untouched");
    assert_eq!(
        after.shield_type,
        pvz_core::enums::ShieldType::ShieldtypeNone,
        "the newspaper is torn off"
    );
}

#[test]
fn the_ball_leaves_the_lawn_at_the_right_edge() {
    // ref: 2373-2374 -- past the lawn's right edge the ball is gone
    let (mut board, index) = bowling_board_with_plant(SeedType::SeedWallnut, 2);
    if let Some(plant) = board.plants.get_at_mut(index as u32) {
        // already at the edge: one step takes it past BOARD_WIDTH
        plant.x = pvz_core::constants::BOARD_WIDTH;
    }
    roll_ticks(&mut board, 5);
    assert!(
        board
            .plants
            .get_at(index as u32)
            .map(|p| p.dead)
            .unwrap_or(true),
        "the ball rolled off the lawn"
    );
}
#[test]
fn the_lawn_stays_put_for_everything_but_the_nuts() {
    // ref: 2363-2376 -- UpdateBowling runs for every plant on a bowling board,
    // but only the wall-nut family carries the roll track; the level-5
    // tutorial peashooters must not wander off
    let (mut board, index) = bowling_board_with_plant(SeedType::SeedPeashooter, 2);
    let before = {
        let plant = board.plants.get_at(index as u32).unwrap();
        (plant.x, plant.row, plant.y)
    };
    roll_ticks(&mut board, 200);
    let after = {
        let plant = board.plants.get_at(index as u32).unwrap();
        (plant.x, plant.row, plant.y)
    };
    assert_eq!(before, after, "a peashooter does not roll");
}
// =====================================================================
// The board pointer and the right click (Board.cpp:2902-3001, 3587-3592)
// =====================================================================

#[test]
fn the_pointer_is_a_hand_over_anything_clickable() {
    // ref: Board::UpdateCursor (2930-2953) -- the menu plate, the shovel
    // plate, a coin and a charged packet all ask for CURSOR_HAND
    let mut board = bowling_board();
    board.base.show_shovel = true;
    let shovel = pvz_core::rect::Rect::new(609, 0, 70, 72);
    // empty lawn
    assert_eq!(
        pvz_core::gameplay::cursor_kind(&board, 400, 400, false, Some(shovel)),
        pvz_core::gameplay::CursorKind::Arrow
    );
    // over the shovel plate
    assert_eq!(
        pvz_core::gameplay::cursor_kind(&board, 640, 30, false, Some(shovel)),
        pvz_core::gameplay::CursorKind::Hand
    );
    // over the menu plate
    assert_eq!(
        pvz_core::gameplay::cursor_kind(&board, 400, 400, true, Some(shovel)),
        pvz_core::gameplay::CursorKind::Hand
    );
    // a charged packet in the bank
    board.seed_bank.update_width(1);
    board
        .seed_bank
        .add_seed(&mut board.seed_packets, SeedType::SeedWallnut, true);
    board.seed_packets[0].x = 91;
    board.seed_packets[0].y = 8;
    assert_eq!(
        pvz_core::gameplay::cursor_kind(&board, 100, 20, false, Some(shovel)),
        pvz_core::gameplay::CursorKind::Hand
    );
    // the same packet while it recharges is not a target
    board.seed_packets[0].active = false;
    assert_eq!(
        pvz_core::gameplay::cursor_kind(&board, 100, 20, false, Some(shovel)),
        pvz_core::gameplay::CursorKind::Arrow
    );
}

#[test]
fn a_right_click_puts_the_seed_back_in_its_packet() {
    // ref: Board::MouseDownWithPlant (3587-3592) -- RefreshSeedPacketFromCursor
    // + FOLEY_DROP
    let mut board = bowling_board();
    board
        .seed_bank
        .add_seed(&mut board.seed_packets, SeedType::SeedWallnut, true);
    board.cursor_plant = Some(pvz_core::board::CursorPlant {
        seed_type: SeedType::SeedWallnut,
        imitater_type: SeedType::SeedNone,
        seed_bank_index: 0,
    });
    board.seed_packets[0].active = false;

    let outcome = pvz_core::gameplay::cancel_cursor(&mut board);

    assert_eq!(outcome, ClickOutcome::Dropped);
    assert_eq!(board.cursor_plant, None);
    assert!(
        board.seed_packets[0].active,
        "the packet is clickable again"
    );
    assert!(board.pending_sounds.contains(&"FOLEY_DROP"));
}

#[test]
fn a_right_click_drops_the_shovel_too() {
    // ref: Board::MouseDownWithTool (3984-3988) -- ClearCursor + FOLEY_DROP
    let mut board = bowling_board();
    board.cursor_tool = Some(pvz_core::board::CursorTool::Shovel);
    let outcome = pvz_core::gameplay::cancel_cursor(&mut board);
    assert_eq!(outcome, ClickOutcome::Dropped);
    assert_eq!(board.cursor_tool, None);
    assert!(board.pending_sounds.contains(&"FOLEY_DROP"));
}

#[test]
fn a_right_click_with_an_empty_cursor_does_nothing() {
    let mut board = bowling_board();
    assert_eq!(
        pvz_core::gameplay::cancel_cursor(&mut board),
        ClickOutcome::Nothing
    );
    assert!(board.pending_sounds.is_empty());
}
