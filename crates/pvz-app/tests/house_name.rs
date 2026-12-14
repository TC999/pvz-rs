//! The level's opening advice: the C++ announces whose property the player is
//! defending for 250 ticks (CutScene.cpp:890-926).

use pvz_app::render::advice_text;
use pvz_app::scene::{AppSession, Scene};
use pvz_core::enums::MessageStyle;
use pvz_core::save::player::PlayerInfo;

fn first_time_level(session: &mut AppSession, level: i32) {
    let mut player = PlayerInfo::new();
    player.name = "Dave".into();
    player.level = level;
    player.finished_adventure = 0;
    session.player = Some(player);
    session.level = level;
    session.scene = Scene::Selector;
    session.pre_new_game();
}

#[test]
fn a_fresh_day_level_announces_the_players_house() {
    let mut session = AppSession::new(None, false, false);
    first_time_level(&mut session, 3);
    assert_eq!(session.message.style, MessageStyle::MessageStyleHouseName);
    assert_eq!(session.message.label, "[PLAYERS_HOUSE]");
    // ref: MessageWidget.cpp:150-152 -- the style shows for 250 ticks
    assert_eq!(session.message.duration, 250);
}

#[test]
fn the_pool_levels_announce_the_backyard_and_the_roof_the_roof() {
    let mut pool = AppSession::new(None, false, false);
    // 21 opens with Dave's pitch (501), so the house name is a level 22 case
    first_time_level(&mut pool, 22);
    assert_eq!(pool.message.label, "[PLAYERS_BACKYARD]");

    let mut roof = AppSession::new(None, false, false);
    // 41 opens with Dave's pitch (1201)
    first_time_level(&mut roof, 42);
    assert_eq!(roof.message.label, "[PLAYERS_ROOF]");
}

#[test]
fn a_level_with_dave_does_not_show_the_house_name() {
    // ref: 890-891 -- `mCrazyDaveTime <= 0` is the gate; a first-time
    // level with Dave's pitch stretches mCrazyDaveTime, so no house name
    let mut session = AppSession::new(None, false, false);
    first_time_level(&mut session, 5);
    assert_ne!(session.message.style, MessageStyle::MessageStyleHouseName);
}

#[test]
fn the_draw_path_translates_the_key_and_substitutes_the_name() {
    let translate = |key: &str| {
        if key == "[PLAYERS_HOUSE]" {
            "{PLAYER}'s House".to_string()
        } else {
            key.to_string()
        }
    };
    let text = advice_text(
        "[PLAYERS_HOUSE]",
        MessageStyle::MessageStyleHouseName,
        "Dave",
        &translate,
    );
    assert_eq!(text, "Dave's House");
}
