//! Adventure 4-5 (level 35): the vase-breaker session wiring.
//!
//! ref: LawnApp::IsScaryPotterLevel (2108-2114), Challenge::InitLevel
//! (165-167), Challenge::StartLevel (230-233), Challenge::ScaryPotterMalletPot
//! (3802-3813).

use pvz_app::scene::{apply_exit, selector_adventure_clicked, AppSession, SceneExit};
use pvz_core::board::Board;
use pvz_core::enums::{AdviceType, BackgroundType, ChallengeState, MessageStyle};
use pvz_core::gameplay::ClickOutcome;

fn first_time_session() -> AppSession {
    let mut player = pvz_core::save::player::PlayerInfo::new();
    player.name = "Dave".into();
    player.level = 35;
    player.finished_adventure = 0;
    let mut session = AppSession::new(Some(player), false, false);
    session.level = 35;
    let mut events = Vec::new();
    apply_exit(&mut session, SceneExit::TitleDone, &mut events);
    assert!(selector_adventure_clicked(&mut session, &mut events));
    apply_exit(&mut session, SceneExit::AdventureSelected, &mut events);
    session
}

fn board_of(session: &AppSession) -> &Board {
    session.board.as_ref().expect("the board is up")
}

#[test]
fn level_35_opens_as_the_night_vase_breaker_with_fifteen_pots() {
    let session = first_time_session();
    let board = board_of(&session);
    assert_eq!(board.base.level, 35);
    assert!(board.is_scary_potter_level());
    assert_eq!(board.base.background, BackgroundType::Background2Night);
    assert_eq!(board.base.sun_money, 0);
    assert_eq!(board.seed_bank.num_packets, 1);
    assert_eq!(
        board.seed_packets[0].packet_type,
        pvz_core::enums::SeedType::SeedCherrybomb
    );
    let pots = board
        .grid_items
        .iter()
        .filter(|(_, item)| {
            !item.dead
                && item.grid_item_type == pvz_core::enums::GridItemType::GriditemScaryPot
        })
        .count();
    assert_eq!(pots, 15);
    assert_eq!(board.challenge.scary_potter_pots, 15);
    assert_eq!(board.lawn_mowers.len(), 6, "adventure 4-5 fields all six mowers");
}

#[test]
fn start_playing_shows_the_use_the_shovel_hint() {
    let mut session = first_time_session();
    session.start_playing();
    let board = board_of(&session);
    assert_eq!(board.base.help_index, AdviceType::AdviceUseShovelOnPots);
    assert_eq!(session.message.label, "[ADVICE_USE_SHOVEL_ON_POTS]");
    assert_eq!(session.message.style, MessageStyle::MessageStyleHintStay);
}

#[test]
fn a_pot_click_marks_the_mallet_and_spawns_its_reanimation_state() {
    let mut session = first_time_session();
    session.start_playing();
    let (x, y) = {
        let board = board_of(&session);
        let (_, pot) = board
            .grid_items
            .iter()
            .find(|(_, item)| !item.dead)
            .expect("a pot");
        (
            board.grid_to_pixel_x(pot.grid_x) + 40,
            board.grid_to_pixel_y(pot.grid_x, pot.grid_y) + 40,
        )
    };
    let outcome = session.board_click(x, y);
    assert_eq!(outcome, ClickOutcome::MalletPot);
    let board = board_of(&session);
    assert_eq!(
        board.challenge.challenge_state,
        ChallengeState::StatechallengeScaryPotterMalleting
    );
    assert!(board.pending_sounds.contains(&"FOLEY_SWING"));
    let entry = session.challenge_mallet.as_ref().expect("the hammer reanim");
    assert_eq!(
        Some(entry.path),
        pvz_core::reanim_defs::reanim_file(pvz_core::reanim_defs::ReanimationType::ReanimHammer)
    );
    assert_eq!(entry.layer, Some("anim_pot_open"));
    assert_eq!(entry.anim_rate, 40.0);
    assert!(entry.loop_once_and_hold);

    // a second click while the hammer swings hits nothing (MouseHitTest gate)
    let outcome = session.board_click(x, y);
    assert_eq!(outcome, ClickOutcome::Nothing);
}
#[test]
fn the_stage_clear_line_at_2702_repopulates_the_next_stage() {
    let mut session = first_time_session();
    session.start_playing();
    {
        let board = session.board.as_mut().unwrap();
        let events = pvz_core::challenge::puzzle_next_stage_clear(board);
        assert!(events.contains(&pvz_core::level_end::LevelEndEvent::ClearAdvice));
        assert_eq!(board.challenge.survival_stage, 1);
        assert_eq!(pvz_core::challenge::scary_potter_count_pots(board), 0);
        // PuzzleNextStageClear zeroes it; UpdateLevelEndSequence then arms 100
        // while Dave is on screen.
        board.base.next_survival_stage_counter = 100;
    }
    session.crazy_dave.state = pvz_core::enums::CrazyDaveState::CrazyDaveTalking;
    session.crazy_dave.message_index = 2700;
    let mut strings = pvz_asset::StringTable::new();
    for index in 2700..=2703 {
        strings.insert(&format!("CRAZY_DAVE_{index}"), &format!("line {index}"));
    }
    session.advance_scary_potter_dave(&strings);
    assert_eq!(session.crazy_dave.message_index, 2701);
    assert_eq!(
        pvz_core::challenge::scary_potter_count_pots(session.board.as_ref().unwrap()),
        0
    );
    session.advance_scary_potter_dave(&strings);
    assert_eq!(session.crazy_dave.message_index, 2702);
    assert_eq!(
        pvz_core::challenge::scary_potter_count_pots(session.board.as_ref().unwrap()),
        20,
        "stage 1 layout"
    );
    assert!(session
        .board
        .as_ref()
        .unwrap()
        .pending_sounds
        .contains(&"FOLEY_PLANT"));
}
