//! The overlay exit paths (M7-37).
//!
//! Every screen the selector opens used to be a dead end: the C++ closes them
//! through `KillAlmanacDialog`, the store's Back button, the options OK and the
//! award/challenge back arrows, and the port had none of them. These pin the
//! scene-level half of that (the window routes the input).

use pvz_app::scene::{AppSession, OverlayKind, Scene};

fn to_selector() -> AppSession {
    let mut s = AppSession::new(None, false, false);
    s.scene = Scene::Selector;
    s
}

#[test]
fn closing_an_overlay_returns_to_the_selector() {
    for overlay in [
        OverlayKind::Store,
        OverlayKind::Options,
        OverlayKind::Help,
        OverlayKind::ZenGarden,
        OverlayKind::Achievements,
        OverlayKind::Zombatar,
        OverlayKind::Challenge,
        OverlayKind::Almanac {
            seed: pvz_core::enums::SeedType::SeedNone,
            zombie: -1,
        },
    ] {
        let mut s = to_selector();
        s.scene = Scene::Overlay(overlay);
        s.close_overlay();
        assert_eq!(s.scene, Scene::Selector, "{overlay:?} must close");
        assert_eq!(s.scene_age, 0, "{overlay:?} restarts the selector clock");
    }
}

#[test]
fn the_almanac_escape_leaves_a_sub_page_first() {
    // ref: AlmanacDialog.cpp:670-682 -- ESC goes index <- sub-page <- selector
    let mut dialog = pvz_ui::almanac::AlmanacDialog::new();
    dialog.show_plant(pvz_core::enums::SeedType::SeedPeashooter);
    assert_eq!(
        dialog.key_down(0x1B),
        pvz_ui::almanac::AlmanacMouseUp::None,
        "the first ESC goes back to the index"
    );
    assert_eq!(
        dialog.open_page,
        pvz_ui::almanac::AlmanacPage::AlmanacPageIndex
    );
    assert_eq!(
        dialog.key_down(0x1B),
        pvz_ui::almanac::AlmanacMouseUp::Close,
        "the index page closes the dialog"
    );
}

#[test]
fn the_store_back_button_reports_back_to_menu() {
    // ref: StoreScreen.cpp:832-835
    let mut s = to_selector();
    let mut screen = pvz_ui::store::StoreScreen::new(&mut s, pvz_ui::store::StoreIntro::None);
    screen.enable_buttons(true);
    let mut responses = pvz_app::scene::NullStoreResponses;
    screen.button_depress(&mut s, &mut responses, pvz_ui::store::StoreButtonId::Back);
    assert_eq!(screen.result, pvz_ui::store::StoreResult::BackToMenu);
}

#[test]
fn the_achievements_escape_reports_back() {
    // ref: AchievementsScreen.cpp:176-189
    let mut list = pvz_ui::achievements::AchievementsList::default();
    assert_eq!(
        list.key_down(pvz_ui::achievements::ListKey::Escape),
        pvz_ui::achievements::ListAction::Back
    );
    // and the back arrow does the same on release
    let rect = list.back_button_rect();
    assert_eq!(
        list.mouse_up(rect.0 + rect.2 / 2, rect.1 + rect.3 / 2),
        pvz_ui::achievements::ListAction::Back
    );
}
