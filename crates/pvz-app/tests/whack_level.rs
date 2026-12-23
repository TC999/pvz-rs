//! Adventure 2-5 (level 15): Whack-a-Zombie.
//!
//! ref: LawnApp::IsWhackAZombieLevel (2092-2101), Challenge::StartLevel
//! (187-199), Challenge::MouseDownWhackAZombie (945-991),
//! Challenge::ClearCursor (1127-1130).

use pvz_app::scene::{apply_exit, selector_adventure_clicked, AppSession, SceneExit};
use pvz_core::board::{Board, CursorTool};
use pvz_core::enums::{SeedType, ZombieType};
use pvz_core::gameplay::ClickOutcome;

/// A first-time profile sitting on adventure level 15.
fn first_time_session() -> AppSession {
    let mut player = pvz_core::save::player::PlayerInfo::new();
    player.name = "Dave".into();
    player.level = 15;
    player.finished_adventure = 0;
    let mut session = AppSession::new(Some(player), false, false);
    session.level = 15;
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
fn level_15_is_whack_a_zombie_with_three_packets_and_no_sun() {
    let session = first_time_session();
    let board = board_of(&session);
    assert_eq!(board.base.level, 15);
    assert!(board.is_whack_a_zombie_level());
    assert_eq!(board.base.sun_money, 0);
    assert_eq!(board.base.num_waves, 8);
    assert_eq!(board.seed_bank.num_packets, 3);
    assert_eq!(board.seed_packets[0].packet_type, SeedType::SeedPotatomine);
    assert_eq!(board.seed_packets[1].packet_type, SeedType::SeedGravebuster);
    assert_eq!(board.seed_packets[2].packet_type, SeedType::SeedCherrybomb);
}

#[test]
fn start_playing_hands_out_the_hammer_cursor() {
    let mut session = first_time_session();
    assert_eq!(
        board_of(&session).cursor_tool,
        None,
        "no hammer during the intro"
    );
    session.start_playing();
    let board = board_of(&session);
    assert_eq!(board.cursor_tool, Some(CursorTool::Hammer));
    assert_eq!(board.cursor_hammer_anim_time, 1.0);
}

#[test]
fn a_click_on_a_zombie_swings_the_hammer_in_play() {
    let mut session = first_time_session();
    session.start_playing();
    let index = {
        let board = session.board.as_mut().unwrap();
        let index = pvz_core::gameplay::add_zombie_in_row(board, ZombieType::ZombieNormal, 2, 0)
            .expect("zombie spawns");
        let zombie = board.zombies.get_at_mut(index as u32).unwrap();
        zombie.pos_x = 300.0;
        zombie.pos_y = 280.0;
        zombie.vel_x = 0.0;
        index
    };
    let outcome = session.board_click(357, 330);
    assert_eq!(outcome, ClickOutcome::Hammered);
    let board = board_of(&session);
    assert!(board.zombies.get_at(index as u32).unwrap().dead);
    assert_eq!(board.cursor_hammer_anim_time, 0.2);
    assert_eq!(board.cursor_tool, Some(CursorTool::Hammer));
}
