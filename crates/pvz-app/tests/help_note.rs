//! The selector help note: its door, its art and its alphagrid pages (M7-43).
//!
//! The HELP vase on the selector opens `ShowAwardScreen(AWARD_HELP_ZOMBIENOTE,
//! false)` (GameSelector.cpp:1217-1220). The page the note draws
//! (`IMAGE_ZOMBIE_NOTE_HELP`) is an `<Image ... alphagrid="ZombieNoteHelp">`
//! resource: its colour file is a flat black page and all of the artwork
//! lives in the alphagrid mask, so without the merge the help screen shows a
//! solid black rectangle.

use std::path::Path;

use pvz_app::assets::AssetStore;
use pvz_app::scene::{AppSession, OverlayKind, Scene};
use pvz_core::enums::AwardType;

fn pak() -> Option<std::path::PathBuf> {
    ["main.pak", "../../main.pak", "../../../main.pak"]
        .iter()
        .map(Path::new)
        .find(|p| p.is_file())
        .map(|p| p.to_path_buf())
}

fn help_session() -> AppSession {
    let mut session = AppSession::new(None, false, false);
    session.scene = Scene::Selector;
    session.open_help_note();
    session
}

/// The alphagrid merge: the note page must keep the mask as its alpha channel.
/// // ref: ResourceManager::LoadAlphaGridImage (602-647)
#[test]
fn the_note_pages_take_their_alpha_from_the_alphagrid_mask() {
    let Some(pak) = pak() else {
        return;
    };
    let mut store = AssetStore::open(Some(&pak));
    let index = store
        .ensure_resolved(pvz_ui::award::IMAGE_ZOMBIE_NOTE_HELP)
        .expect("the help page decodes");
    let texture = store.texture(index).expect("decoded");
    let (pixels, _) = texture.rgba.as_chunks::<4>();
    let opaque = pixels.iter().filter(|p| p[3] == 255).count();
    let clear = pixels.iter().filter(|p| p[3] == 0).count();
    let semi = pixels.len() - opaque - clear;
    assert!(opaque > 0, "the page has opaque pixels");
    assert!(
        clear > pixels.len() / 20,
        "the torn edge is cut out by the mask ({} clear of {})",
        clear,
        pixels.len()
    );
    assert!(semi > 0, "the mask has a soft edge");
    // ref: 633 -- only the alpha byte is composited, so the RGB stays the
    // colour file's black: the page is *ink*, and IMAGE_ZOMBIE_NOTE behind it
    // is the parchment. A light page here would mean the mask was ignored and
    // the colour file's own (fully opaque) alpha was kept.
    let ink = pixels
        .iter()
        .filter(|p| p[3] > 0 && p[0] < 90 && p[1] < 90 && p[2] < 90)
        .count();
    assert!(
        ink > opaque / 2,
        "the writing is the opaque part ({ink} of {opaque})"
    );
}

/// Every note page resource is declared with an alphagrid and merges its mask.
#[test]
fn every_note_page_merges_its_mask() {
    let Some(pak) = pak() else {
        return;
    };
    let mut store = AssetStore::open(Some(&pak));
    for id in [
        pvz_ui::award::IMAGE_ZOMBIE_NOTE1,
        pvz_ui::award::IMAGE_ZOMBIE_NOTE2,
        pvz_ui::award::IMAGE_ZOMBIE_NOTE3,
        pvz_ui::award::IMAGE_ZOMBIE_NOTE4,
        pvz_ui::award::IMAGE_ZOMBIE_FINAL_NOTE,
        pvz_ui::award::IMAGE_ZOMBIE_NOTE_HELP,
    ] {
        let Some(index) = store.ensure_resolved(id) else {
            panic!("{id} does not resolve");
        };
        let texture = store.texture(index).expect("decoded");
        let (pixels, _) = texture.rgba.as_chunks::<4>();
        let clear = pixels.iter().filter(|p| p[3] == 0).count();
        assert!(clear > 0, "{id} must take alpha from its mask");
    }
}

/// The selector's HELP door opens the note and parks the session in the overlay.
/// // ref: GameSelector.cpp:1217-1220
#[test]
fn the_help_door_opens_the_paper_note() {
    let mut session = AppSession::new(None, false, false);
    session.scene = Scene::Selector;
    let mut events = Vec::new();
    let handled = pvz_app::scene::selector_button_clicked(
        &mut session,
        pvz_ui::selector::SelectorButton::Help,
        &mut events,
    );
    assert!(handled);
    assert_eq!(session.scene, Scene::Overlay(OverlayKind::Help));
    let screen = session.award.as_ref().expect("the note is up");
    assert_eq!(screen.award_type, AwardType::AwardHelpZombienote);
    assert!(screen.is_paper());
    assert_eq!(screen.start_button.label, "[MAIN_MENU_BUTTON]");
}

/// The note's button and both keyboard exits all resolve to an action; a click
/// in the middle of the note's [MAIN_MENU_BUTTON] is the Start path the app turns
/// into `KillAwardScreen(); ShowGameSelector();`.
/// // ref: StartButtonPressed (484-488) + KeyDown (452-472) + MouseUp (591-595)
#[test]
fn every_way_out_of_the_note_returns_to_the_selector() {
    let mut session = help_session();
    let rect = session.award.as_ref().unwrap().start_button.rect;
    let (x, y) = (rect.x + rect.width / 2, rect.y + rect.height / 2);
    assert_eq!(
        session.award.as_ref().unwrap().mouse_up(x, y),
        pvz_ui::award::AwardAction::Start
    );
    // a click on the note itself (not on a button) does nothing
    assert_eq!(
        session.award.as_ref().unwrap().mouse_up(400, 200),
        pvz_ui::award::AwardAction::None
    );
    // the three keys all leave: SPACE/RETURN press start, ESC falls back to
    // start because the help note hides the menu plate (460-470)
    let screen = session.award.as_ref().unwrap();
    for key in [
        pvz_ui::award::AwardKey::Space,
        pvz_ui::award::AwardKey::Enter,
        pvz_ui::award::AwardKey::Escape,
    ] {
        assert_eq!(screen.key_down(key), pvz_ui::award::AwardAction::Start);
    }
    // and closing the overlay lands back on the selector
    session.close_overlay();
    assert_eq!(session.scene, Scene::Selector);
}

/// The note fades in over black once the door opens.
/// // ref: 44 + 420-422 + 449
#[test]
fn the_note_starts_behind_a_black_veil() {
    let mut session = help_session();
    assert_eq!(
        session.award.as_ref().unwrap().fade_in_counter,
        pvz_ui::award::FADE_IN_TICKS
    );
    for _ in 0..10 {
        pvz_app::scene::tick(&mut session, 0.0, &mut Vec::new());
    }
    assert_eq!(
        session.award.as_ref().unwrap().fade_in_counter,
        pvz_ui::award::FADE_IN_TICKS - 10
    );
}

/// The note paints its page plus the [MAIN_MENU_BUTTON] over it.
/// // ref: AwardScreen::Draw (290-423)
#[test]
fn the_note_draws_its_page_and_button() {
    let Some(pak) = pak() else {
        return;
    };
    let mut store = AssetStore::open(Some(&pak));
    let mut session = help_session();
    // run the veil out so the picture is the settled one
    for _ in 0..pvz_ui::award::FADE_IN_TICKS {
        if let Some(screen) = session.award.as_mut() {
            screen.update((0, 0), false, false);
        }
    }
    let list =
        pvz_app::render::build_frame(&mut session, &mut store, pvz_render::Canvas::new(800, 600));
    let note_help = store
        .sprite_of(pvz_ui::award::IMAGE_ZOMBIE_NOTE_HELP)
        .expect("the page is registered");
    assert!(
        list.batches.iter().any(|b| b.sprite == Some(note_help)),
        "the help page is on screen"
    );
    // the button art and its label
    let button = store
        .sprite_of(pvz_ui::award::IMAGE_SEEDCHOOSER_BUTTON)
        .expect("the button art is registered");
    assert!(
        list.batches.iter().any(|b| b.sprite == Some(button)),
        "[MAIN_MENU_BUTTON] is on screen"
    );
    // the settled note has no veil: the last batch is not a full-screen fill
    let full_screen_fill = list.batches.iter().any(|b| {
        b.sprite.is_none()
            && b.quads
                .iter()
                .any(|q| q.quad.corners[0].0 <= -0.99 && q.quad.corners[2].0 >= 0.99)
    });
    assert!(!full_screen_fill, "the veil is gone once the fade lands");
}
