//! The in-level tutorial text state machine.
//!
//! ref: Board::UpdateTutorial (Board.cpp:5481-5526), Board::SetTutorialState
//! (5528-5629), Board::ClearCursor (4497-4559), SeedPacket::MouseDown
//! (726-870) and SeedPacket::FlashIfReady (109-132).

use pvz_core::board::{Board, CursorPlant, CursorTool};
use pvz_core::enums::{
    BackgroundType, CoinMotion, CoinType, GameMode, MessageStyle, SeedType, TutorialState,
};
use pvz_core::gameplay::{
    add_plant, board_mouse_down_with_effects, cancel_cursor_with_effects, clear_cursor,
    mouse_down_with_plant_with_effects, set_tutorial_state, start_playing_tutorial,
    update_seed_packets, update_sun_spawning, update_tutorial, update_zombie_spawning,
    ShovelButtonRect, TutorialEffect,
};
use pvz_core::level_init::{init_level, InitLevelFacts};

fn lawn(level: i32) -> Board {
    let mut board = Board::new(BackgroundType::Background1Day, GameMode::GamemodeAdventure);
    init_level(
        &mut board,
        &InitLevelFacts {
            mode: GameMode::GamemodeAdventure,
            level,
            first_time_adventure: true,
            adventure_mode: true,
            is_izombie: false,
            is_scary_potter: false,
            is_whack_a_zombie: false,
            packet_upgrades: 0,
            seeds_available: 49,
            can_spawn_yetis: false,
            player_id: 0,
        },
    );
    board
}

fn has_advice(effects: &[TutorialEffect], label: &str, style: MessageStyle) -> bool {
    effects.iter().any(|effect| {
        matches!(
            effect,
            TutorialEffect::Advice {
                label: found,
                style: found_style,
            } if *found == label && *found_style == style
        )
    })
}

fn has_arrow(effects: &[TutorialEffect]) -> bool {
    effects
        .iter()
        .any(|effect| matches!(effect, TutorialEffect::ShowArrow { .. }))
}

#[test]
fn level_one_start_asks_for_the_peashooter() {
    // ref: 5676-5681 -> 5532-5539
    let mut board = lawn(1);
    let shovel = ShovelButtonRect::default();
    let effects = start_playing_tutorial(&mut board, shovel);

    assert_eq!(
        board.base.tutorial_state,
        TutorialState::TutorialLevel1PickUpPeashooter
    );
    // ref: 5533-5539 -- with no plant yet the clock stays idle (-1); the 400
    // tick pause is armed by the later re-pick of a single-peashooter lawn
    assert_eq!(board.base.tutorial_timer, -1);
    assert!(has_advice(
        &effects,
        "[ADVICE_CLICK_SEED_PACKET]",
        MessageStyle::MessageStyleTutorialLevel1Stay
    ));
    let packet = &board.seed_packets[0];
    assert!(
        effects.contains(&TutorialEffect::ShowArrow {
            x: board.seed_bank.x + packet.x,
            y: board.seed_bank.y + packet.y,
        }),
        "the first arrow points at the peashooter card"
    );
}

#[test]
fn level_one_timer_brings_the_second_line_back() {
    // ref: 5486-5491
    let mut board = lawn(1);
    let shovel = ShovelButtonRect::default();
    start_playing_tutorial(&mut board, shovel);

    // ref: 5533-5544 -- once one peashooter is on the lawn, the recharged
    // packet asks for enough sun and arms the 400 tick pause
    add_plant(
        &mut board,
        2,
        2,
        SeedType::SeedPeashooter,
        SeedType::SeedNone,
    );
    let effects = set_tutorial_state(
        &mut board,
        TutorialState::TutorialLevel1PickUpPeashooter,
        shovel,
    );
    assert_eq!(board.base.tutorial_timer, 400);
    assert!(has_advice(
        &effects,
        "[ADVICE_ENOUGH_SUN]",
        MessageStyle::MessageStyleTutorialLevel1Stay
    ));

    // 399 ticks still leave the timer positive
    for _ in 0..399 {
        assert!(update_tutorial(&mut board, shovel).is_empty());
    }
    assert_eq!(board.base.tutorial_timer, 1);
    let effects = update_tutorial(&mut board, shovel);
    assert_eq!(board.base.tutorial_timer, -1);
    assert!(has_advice(
        &effects,
        "[ADVICE_CLICK_PEASHOOTER]",
        MessageStyle::MessageStyleTutorialLevel1Stay
    ));
    assert!(has_arrow(&effects));
}

#[test]
fn level_two_start_teaches_the_sunflower() {
    // ref: 5682-5687, 5492-5505
    let mut board = lawn(2);
    let shovel = ShovelButtonRect::default();
    let effects = start_playing_tutorial(&mut board, shovel);

    assert_eq!(
        board.base.tutorial_state,
        TutorialState::TutorialLevel2PickUpSunflower
    );
    assert_eq!(board.base.tutorial_timer, 500);
    assert!(has_advice(
        &effects,
        "[ADVICE_PLANT_SUNFLOWER1]",
        MessageStyle::MessageStyleTutorialLevel2
    ));
    let packet = &board.seed_packets[1];
    assert!(effects.contains(&TutorialEffect::ShowArrow {
        x: board.seed_bank.x + packet.x,
        y: board.seed_bank.y + packet.y,
    }));

    board.base.tutorial_timer = 1;
    let effects = update_tutorial(&mut board, shovel);
    assert_eq!(board.base.tutorial_timer, -1);
    assert!(has_advice(
        &effects,
        "[ADVICE_PLANT_SUNFLOWER2]",
        MessageStyle::MessageStyleTutorialLevel2
    ));

    // ref: 5501-5504 -- the zombie clock reaching 750 on wave 0 adds the third line
    board.base.zombie_countdown = 750;
    board.base.current_wave = 0;
    let effects = update_tutorial(&mut board, shovel);
    assert!(has_advice(
        &effects,
        "[ADVICE_PLANT_SUNFLOWER3]",
        MessageStyle::MessageStyleTutorialLevel2
    ));
}

#[test]
fn picking_the_sunflower_advances_to_planting() {
    // ref: SeedPacket::MouseDown 841-851
    let mut board = lawn(2);
    board.base.tutorial_state = TutorialState::TutorialLevel2PickUpSunflower;
    board.base.sun_money = 500;
    let x = board.seed_bank.x + board.seed_packets[1].x + 5;
    let y = board.seed_bank.y + board.seed_packets[1].y + 5;

    let (outcome, effects) =
        board_mouse_down_with_effects(&mut board, x, y, ShovelButtonRect::default());
    assert_eq!(
        outcome,
        pvz_core::gameplay::ClickOutcome::PickedUp { packet: 1 }
    );
    assert_eq!(
        board.base.tutorial_state,
        TutorialState::TutorialLevel2PlantSunflower
    );
    assert!(effects.contains(&TutorialEffect::RemoveArrow));
}

#[test]
fn planting_two_sunflowers_shows_more_sunflowers() {
    // ref: 3898-3912
    let mut board = lawn(2);
    board.base.sun_money = 500;
    board.base.tutorial_state = TutorialState::TutorialLevel2PlantSunflower;
    add_plant(
        &mut board,
        1,
        1,
        SeedType::SeedSunflower,
        SeedType::SeedNone,
    );
    board.cursor_plant = Some(CursorPlant {
        seed_type: SeedType::SeedSunflower,
        imitater_type: SeedType::SeedNone,
        seed_bank_index: 1,
    });

    let (outcome, effects) =
        mouse_down_with_plant_with_effects(&mut board, 200, 280, ShovelButtonRect::default());
    assert!(matches!(
        outcome,
        pvz_core::gameplay::ClickOutcome::Planted { .. }
    ));
    assert_eq!(board.count_sun_flowers(), 2);
    assert!(has_advice(
        &effects,
        "[ADVICE_MORE_SUNFLOWERS]",
        MessageStyle::MessageStyleTutorialLevel2
    ));
    // the packet just planted is recharging, so the lesson waits for it
    assert_eq!(
        board.base.tutorial_state,
        TutorialState::TutorialLevel2RefreshSunflower
    );
}

#[test]
fn planting_the_third_sunflower_completes_the_reminder() {
    // ref: 3926-3932
    let mut board = lawn(2);
    board.base.sun_money = 500;
    board.base.tutorial_state = TutorialState::TutorialMoresunPlantSunflower;
    add_plant(
        &mut board,
        1,
        1,
        SeedType::SeedSunflower,
        SeedType::SeedNone,
    );
    add_plant(
        &mut board,
        2,
        1,
        SeedType::SeedSunflower,
        SeedType::SeedNone,
    );
    board.cursor_plant = Some(CursorPlant {
        seed_type: SeedType::SeedSunflower,
        imitater_type: SeedType::SeedNone,
        seed_bank_index: 1,
    });

    let (_, effects) =
        mouse_down_with_plant_with_effects(&mut board, 200, 280, ShovelButtonRect::default());
    assert_eq!(board.count_sun_flowers(), 3);
    assert_eq!(
        board.base.tutorial_state,
        TutorialState::TutorialMoresunCompleted
    );
    assert_eq!(board.base.tutorial_timer, -1);
    assert!(has_advice(
        &effects,
        "[ADVICE_PLANT_SUNFLOWER5]",
        MessageStyle::MessageStyleTutorialLater
    ));
}

#[test]
fn the_more_sunflowers_reminder_fires_once_on_first_run_level_three() {
    // ref: 5517-5525
    let mut board = lawn(3);
    board.base.tutorial_state = TutorialState::TutorialOff;
    board.base.current_wave = 5;
    board.base.sun_money = 500;
    board.base.tutorial_timer = -1;

    let effects = update_tutorial(&mut board, ShovelButtonRect::default());
    assert_eq!(
        board.base.tutorial_state,
        TutorialState::TutorialMoresunPickUpSunflower
    );
    assert_eq!(board.base.tutorial_timer, 500);
    assert!(board.shown_more_sun_tutorial);
    assert!(has_advice(
        &effects,
        "[ADVICE_PLANT_SUNFLOWER4]",
        MessageStyle::MessageStyleTutorialLaterStay
    ));
    assert!(has_arrow(&effects));

    // the one-shot flag keeps it from firing again on the same board
    board.base.tutorial_state = TutorialState::TutorialOff;
    board.base.tutorial_timer = -1;
    let effects = update_tutorial(&mut board, ShovelButtonRect::default());
    assert!(effects.is_empty());
    assert_eq!(board.base.tutorial_state, TutorialState::TutorialOff);

    // level 5 is excluded from the reminder
    let mut bowling = lawn(5);
    bowling.base.current_wave = 5;
    bowling.base.sun_money = 500;
    bowling.base.tutorial_timer = -1;
    let effects = update_tutorial(&mut bowling, ShovelButtonRect::default());
    assert!(effects.is_empty());
    assert_eq!(bowling.base.tutorial_state, TutorialState::TutorialOff);
}

#[test]
fn the_sun_and_zombie_clocks_wait_for_the_peashooter_lesson() {
    // ref: 5196-5202, 5249-5253
    let mut board = lawn(1);
    board.base.tutorial_state = TutorialState::TutorialLevel1PickUpPeashooter;
    board.base.sun_countdown = 1;
    assert!(!update_sun_spawning(&mut board, true));
    assert_eq!(board.base.sun_countdown, 1, "the sun clock is frozen");

    board.base.zombie_countdown = 1;
    update_zombie_spawning(&mut board, &mut Vec::new());
    assert_eq!(board.base.zombie_countdown, 1, "the wave clock is frozen");

    // ref: 5196-5202 -- one plant is enough to let the sky sun fall again ...
    add_plant(
        &mut board,
        2,
        2,
        SeedType::SeedPeashooter,
        SeedType::SeedNone,
    );
    assert!(update_sun_spawning(&mut board, true));
    // ... but ref: 5249-5253 keeps the wave clock stopped through all three
    // peashooter steps, until the lesson is completed
    update_zombie_spawning(&mut board, &mut Vec::new());
    assert_eq!(board.base.zombie_countdown, 1);
    board.base.tutorial_state = TutorialState::TutorialLevel1Completed;
    update_zombie_spawning(&mut board, &mut Vec::new());
    assert_ne!(
        board.base.zombie_countdown, 1,
        "the wave clock advances again"
    );
}

#[test]
fn a_recharging_card_hands_the_lesson_back() {
    // ref: SeedPacket::FlashIfReady 120-131
    let mut board = lawn(1);
    board.base.tutorial_state = TutorialState::TutorialLevel1RefreshPeashooter;
    board.base.sun_money = 500;
    board.seed_packets[0].active = false;
    board.seed_packets[0].refreshing = true;
    board.seed_packets[0].refresh_time = 1;
    board.seed_packets[0].refresh_counter = 0;

    let effects = update_seed_packets(&mut board);
    assert_eq!(
        board.base.tutorial_state,
        TutorialState::TutorialLevel1PickUpPeashooter
    );
    assert!(has_advice(
        &effects,
        "[ADVICE_CLICK_SEED_PACKET]",
        MessageStyle::MessageStyleTutorialLevel1Stay
    ));
    assert!(has_arrow(&effects));
}

#[test]
fn collecting_sun_hands_a_recharged_packet_back_to_the_lesson() {
    // ref: Coin::Collect 1266-1277 + Coin::MouseDown 1395-1398
    let mut board = lawn(1);
    board.base.tutorial_state = TutorialState::TutorialLevel1RefreshPeashooter;
    // one peashooter planted, the packet just came off recharge, and collecting
    // this sun is exactly what makes it affordable again
    add_plant(
        &mut board,
        2,
        2,
        SeedType::SeedPeashooter,
        SeedType::SeedNone,
    );
    board.base.sun_money = 75;
    board.seed_packets[0].active = true;
    board.seed_packets[0].refreshing = false;
    board
        .add_coin_at(100, 100, CoinType::CoinSun, CoinMotion::CoinMotionFromSky)
        .expect("a sun coin");

    let (outcome, effects) =
        board_mouse_down_with_effects(&mut board, 110, 110, ShovelButtonRect::default());
    assert_eq!(outcome, pvz_core::gameplay::ClickOutcome::CollectedCoin);
    assert_eq!(
        board.base.tutorial_state,
        TutorialState::TutorialLevel1PickUpPeashooter
    );
    assert_eq!(board.base.tutorial_timer, 400);
    assert!(has_advice(
        &effects,
        "[ADVICE_ENOUGH_SUN]",
        MessageStyle::MessageStyleTutorialLevel1Stay
    ));
    assert!(has_advice(
        &effects,
        "[ADVICE_CLICKED_ON_SUN]",
        MessageStyle::MessageStyleTutorialLevel1Stay
    ));
}

#[test]
fn clearing_the_cursor_steps_the_lesson_back() {
    // ref: Board::ClearCursor 4529-4558
    let mut board = lawn(1);
    board.base.tutorial_state = TutorialState::TutorialLevel1PlantPeashooter;
    board.cursor_plant = Some(CursorPlant {
        seed_type: SeedType::SeedPeashooter,
        imitater_type: SeedType::SeedNone,
        seed_bank_index: 0,
    });

    let (outcome, effects) = cancel_cursor_with_effects(&mut board, ShovelButtonRect::default());
    assert_eq!(outcome, pvz_core::gameplay::ClickOutcome::Dropped);
    assert_eq!(
        board.base.tutorial_state,
        TutorialState::TutorialLevel1PickUpPeashooter
    );
    assert!(has_advice(
        &effects,
        "[ADVICE_CLICK_SEED_PACKET]",
        MessageStyle::MessageStyleTutorialLevel1Stay
    ));

    // the shovel is the other hand that walks back to "click the shovel"
    board.base.tutorial_state = TutorialState::TutorialShovelDig;
    board.cursor_tool = Some(CursorTool::Shovel);
    let shovel = ShovelButtonRect {
        x: 100,
        y: 100,
        width: 50,
        height: 50,
    };
    let (outcome, effects) = cancel_cursor_with_effects(&mut board, shovel);
    assert_eq!(outcome, pvz_core::gameplay::ClickOutcome::Dropped);
    assert_eq!(
        board.base.tutorial_state,
        TutorialState::TutorialShovelPickup
    );
    assert!(has_advice(
        &effects,
        "[ADVICE_CLICK_SHOVEL]",
        MessageStyle::MessageStyleHintStay
    ));
    assert!(effects.contains(&TutorialEffect::ShowArrow { x: 100, y: 85 }));
}

#[test]
fn clear_cursor_only_rewinds_the_lesson_it_owns() {
    // ref: 4529-4558 -- e.g. the peashooter completed state is left alone
    let mut board = lawn(1);
    board.base.tutorial_state = TutorialState::TutorialLevel1Completed;
    board.cursor_plant = Some(CursorPlant {
        seed_type: SeedType::SeedPeashooter,
        imitater_type: SeedType::SeedNone,
        seed_bank_index: 0,
    });
    let effects = clear_cursor(&mut board, ShovelButtonRect::default());
    assert!(effects.is_empty());
    assert!(board.cursor_plant.is_none());
    assert_eq!(
        board.base.tutorial_state,
        TutorialState::TutorialLevel1Completed
    );

    // set_tutorial_state writes the state after reporting its effects
    let mut effects = set_tutorial_state(
        &mut board,
        TutorialState::TutorialLevel1PickUpPeashooter,
        ShovelButtonRect::default(),
    );
    assert_eq!(
        board.base.tutorial_state,
        TutorialState::TutorialLevel1PickUpPeashooter
    );
    assert!(!effects.is_empty());
    effects.clear();
}
