//! Store entry points: the selector door, the magic-taco stop at level 35,
//! and the store's parent tracking for Back.

use pvz_app::scene::{
    route_starting_game, selector_button_clicked, AppSession, OverlayKind, Scene,
};
use pvz_core::save::player::PlayerInfo;
use pvz_ui::selector::SelectorButton;
use pvz_ui::store::StoreScreen;
use std::path::Path;

fn pak() -> Option<std::path::PathBuf> {
    ["main.pak", "../../main.pak", "../../../main.pak"]
        .iter()
        .map(Path::new)
        .find(|p| p.is_file())
        .map(|p| p.to_path_buf())
}

#[test]
fn the_selector_door_opens_the_store_over_the_selector() {
    let mut session = AppSession::new(None, false, false);
    session.scene = Scene::Selector;
    let mut events = Vec::new();
    assert!(selector_button_clicked(
        &mut session,
        SelectorButton::Store,
        &mut events
    ));
    assert_eq!(
        session.scene,
        Scene::Overlay(OverlayKind::Store),
        "the selector's store door shows the store overlay"
    );
    assert!(session.store.is_some());
    assert_eq!(
        session.store_parent,
        Some(Scene::Selector),
        "Back returns to the selector"
    );
    let screen = session.store.as_ref().unwrap();
    assert_eq!(screen.back_button.label, "STORE_MAIN_MENU_BUTTON");
}

#[test]
fn the_magic_taco_at_level_35_opens_the_store_before_the_adventure() {
    // ref: GameSelector.cpp:776-783 -- mNeedsMagicTacoReward + level 35
    let mut session = AppSession::new(None, false, false);
    let mut player = PlayerInfo::default();
    player.level = 35;
    player.finished_adventure = 1;
    player.needs_magic_taco_reward = 1;
    session.player = Some(player);
    session.level = 35;
    let mut events = Vec::new();
    route_starting_game(&mut session, &mut events);
    assert_eq!(session.scene, Scene::Overlay(OverlayKind::Store));
    assert!(session.award_interlude, "closing resumes the adventure");
    let screen = session.store.as_ref().expect("store is open");
    assert_eq!(screen.start_dialog, 601);
    assert!(!screen.hatch_open, "SetupForIntro closes the hatch");
}

#[test]
fn setup_for_intro_disables_the_buttons_and_sets_the_next_level_label() {
    // ref: StoreScreen.cpp:1179-1185
    let mut session = AppSession::new(None, false, false);
    let screen = StoreScreen::new(&mut session, pvz_ui::store::StoreIntro::Dialog(601));
    assert_eq!(screen.start_dialog, 601);
    assert!(!screen.hatch_open);
    assert_eq!(screen.back_button.label, "STORE_NEXT_LEVEL_BUTTON");
    assert!(screen.back_button.disabled);
    assert!(screen.prev_button.disabled);
    assert!(screen.next_button.disabled);
}

#[test]
fn the_store_frame_paints_the_backdrop_items_and_buttons() {
    let Some(pak) = pak() else {
        return;
    };
    let mut assets = pvz_app::assets::AssetStore::open(Some(&pak));
    let mut session = AppSession::new(None, false, false);
    let mut player = PlayerInfo::default();
    player.level = 50;
    player.finished_adventure = 1;
    player.coins = 1234;
    session.player = Some(player);
    session.level = 50;
    session.scene = Scene::Selector;
    let mut events = Vec::new();
    assert!(selector_button_clicked(
        &mut session,
        SelectorButton::Store,
        &mut events
    ));
    let list =
        pvz_app::render::build_frame(&mut session, &mut assets, pvz_render::Canvas::new(800, 600));
    let ids: Vec<&str> = list
        .batches
        .iter()
        .filter_map(|batch| list.batch_sprite(batch).map(|s| s.id.as_str()))
        .collect();
    for expected in [
        "IMAGE_STORE_BACKGROUND",
        "IMAGE_STORE_SIGN",
        "IMAGE_COINBANK",
        "IMAGE_STORE_MAINMENUBUTTON",
        "IMAGE_STORE_PREVBUTTON",
        "IMAGE_STORE_NEXTBUTTON",
        "IMAGE_STORE_PACKETUPGRADE",
        "IMAGE_ICON_POOLCLEANER",
        "IMAGE_ICON_RAKE",
    ] {
        assert!(
            ids.contains(&expected),
            "the store frame must draw {expected} (got {ids:?})"
        );
    }
    assert!(
        session
            .store
            .as_ref()
            .map(|s| s.drawn_once)
            .unwrap_or(false),
        "the first draw arms the preload gate"
    );
}
