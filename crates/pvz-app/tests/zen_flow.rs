//! Zen-garden entry: the selector door builds the garden board and the
//! runtime's clicks reach the core from the session.

use pvz_app::scene::{selector_button_clicked, tick, AppSession, Scene};
use pvz_core::enums::{
    BackgroundType, GameMode, GardenType, PottedPlantAge, SeedType, StoreItem,
};
use pvz_core::rect::Rect;
use pvz_core::save::player::{PlayerInfo, PottedPlant, PURCHASE_COUNT_OFFSET};
use pvz_core::zen_garden::ZenTool;
use pvz_core::zen_runtime::{ZenButton, ZenClickOutcome};
use pvz_ui::selector::SelectorButton;

fn garden_profile() -> PlayerInfo {
    let mut player = PlayerInfo::default();
    player.level = 10;
    player.finished_adventure = 1;
    let mut plant = PottedPlant::default();
    plant.seed_type = SeedType::SeedMarigold;
    plant.which_zen_garden = GardenType::GardenMain;
    plant.plant_age = PottedPlantAge::PlantageSmall;
    plant.x = 2;
    plant.y = 1;
    player.potted_plants.push(plant);
    player.purchases[StoreItem::StoreItemFertilizer as usize] = PURCHASE_COUNT_OFFSET + 2;
    player
}

fn session_in_garden() -> AppSession {
    let mut session = AppSession::new(None, false, false);
    session.player = Some(garden_profile());
    session.level = 10;
    session.scene = Scene::Selector;
    let mut events = Vec::new();
    assert!(selector_button_clicked(
        &mut session,
        SelectorButton::ZenGarden,
        &mut events
    ));
    let mut guard = 0;
    while session.scene != Scene::Playing && guard < 4000 {
        let mut events = Vec::new();
        tick(&mut session, 1.0, &mut events);
        // the shell turns the cutscene's StartPlaying event into the scene exit
        if events.contains(&pvz_app::scene::SceneEvent::StartPlaying) {
            pvz_app::scene::apply_exit(
                &mut session,
                pvz_app::scene::SceneExit::IntroFinished,
                &mut Vec::new(),
            );
        }
        guard += 1;
    }
    session
}

#[test]
fn selector_garden_door_builds_the_garden_board() {
    let mut session = AppSession::new(None, false, false);
    session.player = Some(garden_profile());
    session.level = 10;
    session.scene = Scene::Selector;
    let mut events = Vec::new();
    assert!(selector_button_clicked(
        &mut session,
        SelectorButton::ZenGarden,
        &mut events
    ));
    assert_eq!(session.game_mode, GameMode::GamemodeChallengeZenGarden);
    assert_eq!(session.scene, Scene::LevelIntro, "the intro opens the board");
    let board = session.board.as_ref().expect("the garden board is built");
    assert_eq!(board.base.background, BackgroundType::BackgroundGreenhouse);
    assert_eq!(board.zen.placed.len(), 1, "the main-garden plant is placed");
    assert_eq!(board.zen.plants.len(), 1);
}

#[test]
fn the_garden_reaches_playing_and_ticks_its_clock() {
    let mut session = session_in_garden();
    let mut events = Vec::new();
    assert_eq!(session.scene, Scene::Playing);
    assert!(session.menu_button_visible, "the main menu plate is up");
    assert!(session.store_button_visible, "the zen shop plate is up");
    tick(&mut session, 1.0, &mut events);
    let board = session.board.as_ref().unwrap();
    assert!(board.zen.clock.now > 1_600_000_000, "the wall clock is set");
    assert_eq!(board.zen.placed.len(), 1);
}

#[test]
fn clicking_the_can_plate_picks_up_the_tool_through_the_session() {
    let mut session = session_in_garden();
    let shovel = Rect::new(456, 0, 64, 80);
    let outcome = session.zen_click(30 + 10, 10, 0, shovel);
    assert!(matches!(
        outcome,
        ZenClickOutcome::ToolPickedUp(ZenButton::WateringCan)
    ));
    let board = session.board.as_ref().unwrap();
    assert_eq!(board.zen.cursor_tool, ZenTool::WateringCan);
}

#[test]
fn opening_the_store_from_the_garden_switches_to_the_zen_page() {
    let mut session = session_in_garden();
    session.open_zen_store();
    assert_eq!(session.scene, Scene::Overlay(pvz_app::scene::OverlayKind::Store));
    let screen = session.store.as_ref().expect("store open");
    assert_eq!(screen.page, pvz_core::enums::StorePages::StorePageZen1);
    assert_eq!(session.store_parent, Some(Scene::Playing));
}
