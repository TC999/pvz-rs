//! The three confirmation windows: Quit, Leave Game and Restart Level.
//!
//! The boxes are opened before the bitmap fonts are decoded and before the
//! `[KEY]` text is translated, but the renderer paints a localized copy laid
//! out with the real fonts. The hit-test geometry therefore drifted from the
//! picture by more than a button height, so most of the painted stone plate
//! was dead. These pin the fix: after the shell syncs the box (what every
//! press / release / hover does), a click on the *painted* plate answers, and
//! each box carries the labels the original puts on its buttons.

use std::path::{Path, PathBuf};

use pvz_app::assets::AssetStore;
use pvz_app::scene::{restart_prompt_keys, AppSession, DialogIntent, Scene};
use pvz_core::enums::GameMode;
use pvz_ui::dialog::{DialogResult, LawnDialog};

fn pak() -> Option<PathBuf> {
    ["main.pak", "../../main.pak", "../../../main.pak"]
        .iter()
        .map(Path::new)
        .find(|p| p.is_file())
        .map(|p| p.to_path_buf())
}

/// A store with the dialog fonts decoded, i.e. the metrics the window has when
/// the player can actually click it.
fn store() -> Option<AssetStore> {
    let pak = pak()?;
    let mut store = AssetStore::open(Some(&pak));
    for font in [
        pvz_ui::dialog::FONT_HEADER,
        pvz_ui::dialog::FONT_LINES,
        pvz_ui::dialog::FONT_BUTTON,
    ] {
        assert!(store.ensure_font_decoded(font), "{font} must decode");
    }
    Some(store)
}

/// What the shell does before a hit test.
fn sync(s: &mut AppSession, store: &AssetStore) {
    let modal = s.dialog.as_mut().expect("a modal box");
    pvz_app::render::sync_dialog_layout(&mut modal.dialog, store);
}

fn rect_centre(rect: pvz_core::rect::Rect) -> (i32, i32) {
    (rect.x + rect.width / 2, rect.y + rect.height / 2)
}

/// One full click on a painted plate, including the geometry sync the shell
/// runs at the start of both the press and the release.
fn click_plate(s: &mut AppSession, store: &AssetStore, yes: bool) -> DialogResult {
    let rect = {
        let modal = s.dialog.as_ref().expect("a modal box");
        let button = if yes {
            modal.dialog.yes_button
        } else {
            modal.dialog.no_button
        };
        button.expect("the plate").rect
    };
    let (x, y) = rect_centre(rect);
    let mut modal = s.dialog.take().expect("a modal box");
    assert!(modal.dialog.mouse_down(x, y), "the painted plate armed");
    // the release path syncs again; the held flag has to survive the relayout
    pvz_app::render::sync_dialog_layout(&mut modal.dialog, store);
    let result = modal.dialog.mouse_up(x, y);
    s.dialog = Some(modal);
    result
}

fn label_pair(dialog: &LawnDialog) -> (String, String) {
    let (yes, no) = dialog.button_label();
    (
        yes.unwrap_or_default().to_string(),
        no.unwrap_or_default().to_string(),
    )
}

#[test]
fn the_quit_window_clicks_where_it_is_painted() {
    // ref: LawnApp::ConfirmQuit (1770-1777)
    let Some(store) = store() else {
        return;
    };
    let mut s = AppSession::new(None, false, false);
    s.open_quit_confirm();
    // the opening (rough, untranslated) layout is not the drawn one
    let rough = s.dialog.as_ref().unwrap().dialog.yes_button.unwrap().rect;
    sync(&mut s, &store);
    let drawn = s.dialog.as_ref().unwrap().dialog.yes_button.unwrap().rect;
    assert_ne!(
        rough.y, drawn.y,
        "the box is taller once the real header/body are measured"
    );

    // the label pair: [QUIT_BUTTON] / CANCEL, not OK / CANCEL
    let dialog = &s.dialog.as_ref().unwrap().dialog;
    // localized pack: compare against the table, not the English wording
    assert_eq!(
        label_pair(dialog),
        (
            store.strings().translate("[QUIT_BUTTON]"),
            "CANCEL".to_string()
        )
    );

    assert_eq!(click_plate(&mut s, &store, true), DialogResult::Yes);
    assert_eq!(s.resolve_dialog(DialogResult::Yes), DialogIntent::Quit);
}

#[test]
fn the_leave_window_clicks_where_it_is_painted() {
    // ref: LawnApp::DoConfirmBackToMain (593-608)
    let Some(store) = store() else {
        return;
    };
    let mut s = AppSession::new(None, false, false);
    s.open_back_to_main_confirm();
    sync(&mut s, &store);

    let dialog = &s.dialog.as_ref().unwrap().dialog;
    assert_eq!(
        label_pair(dialog),
        (
            store.strings().translate("[LEAVE_BUTTON]"),
            store.strings().translate("[DIALOG_BUTTON_CANCEL]")
        )
    );

    assert_eq!(click_plate(&mut s, &store, true), DialogResult::Yes);
    s.resolve_dialog(DialogResult::Yes);
    assert_eq!(s.scene, Scene::Selector);
    assert!(s.board.is_none(), "the board is gone");
}

#[test]
fn the_restart_window_clicks_where_it_is_painted() {
    // ref: NewOptionsDialog::ButtonDepress (NewOptionsDialog.cpp:342-384)
    let Some(store) = store() else {
        return;
    };
    let mut s = AppSession::new(None, false, false);
    s.open_restart_confirm();
    // the restart box is the worst case: the translated header is much
    // narrower than the "[RESTART_LEVEL_HEADER]" marker, so even the column
    // moved
    let rough = s.dialog.as_ref().unwrap().dialog.yes_button.unwrap().rect;
    sync(&mut s, &store);
    let drawn = s.dialog.as_ref().unwrap().dialog.yes_button.unwrap().rect;
    assert_ne!(rough.x, drawn.x, "the box narrows once translated");
    assert_ne!(rough.y, drawn.y);

    let dialog = &s.dialog.as_ref().unwrap().dialog;
    assert_eq!(
        label_pair(dialog),
        (
            store.strings().translate("[RESTART_LABEL]"),
            store.strings().translate("[DIALOG_BUTTON_CANCEL]")
        )
    );

    assert_eq!(click_plate(&mut s, &store, true), DialogResult::Yes);
    assert_eq!(
        s.resolve_dialog(DialogResult::Yes),
        DialogIntent::RestartLevel
    );
    assert_eq!(s.scene, Scene::LevelIntro);
    let board = s.board.as_ref().expect("a fresh board");
    assert_eq!(
        board.base.prev_board_result,
        pvz_core::enums::BoardResult::BoardresultRestart,
        "the restart intro is the short one"
    );
    assert_eq!(
        s.board_result,
        pvz_core::enums::BoardResult::BoardresultNone,
        "the fresh board consumed the result"
    );
}

#[test]
fn the_three_windows_answer_cancel_on_the_painted_no_plate() {
    let Some(store) = store() else {
        return;
    };
    for open in [
        AppSession::open_quit_confirm as fn(&mut AppSession),
        AppSession::open_back_to_main_confirm,
        AppSession::open_restart_confirm,
    ] {
        let mut s = AppSession::new(None, false, false);
        open(&mut s);
        sync(&mut s, &store);
        assert_eq!(click_plate(&mut s, &store, false), DialogResult::No);
        assert_eq!(s.resolve_dialog(DialogResult::No), DialogIntent::Dismiss);
    }
}

#[test]
fn the_restart_prompt_follows_the_mode() {
    // ref: NewOptionsDialog::ButtonDepress (348-367)
    assert_eq!(
        restart_prompt_keys(GameMode::GamemodeScaryPotter1),
        ("[RESTART_PUZZLE_HEADER]", "[RESTART_PUZZLE_BODY]")
    );
    assert_eq!(
        restart_prompt_keys(GameMode::GamemodePuzzleIZombie1),
        ("[RESTART_PUZZLE_HEADER]", "[RESTART_PUZZLE_BODY]")
    );
    assert_eq!(
        restart_prompt_keys(GameMode::GamemodeSurvivalNormalStage1),
        ("[RESTART_SURVIVAL_HEADER]", "[RESTART_SURVIVAL_BODY]")
    );
    assert_eq!(
        restart_prompt_keys(GameMode::GamemodeChallengeWarAndPeas),
        ("[RESTART_CHALLENGE_HEADER]", "[RESTART_CHALLENGE_BODY]")
    );
    assert_eq!(
        restart_prompt_keys(GameMode::GamemodeAdventure),
        ("[RESTART_LEVEL_HEADER]", "[RESTART_LEVEL_BODY]")
    );
}

/// Every mode's restart prompt and both labels exist in the shipped pak.
///
/// // ref: NewOptionsDialog.cpp:348-371 -- the C++ would draw a bare
/// `<Missing ...>` body for any key the table lacks.
#[test]
fn every_restart_key_and_both_labels_resolve() {
    let Some(store) = store() else {
        return;
    };
    let t = store.strings();
    for mode in [
        GameMode::GamemodeAdventure,
        GameMode::GamemodeScaryPotter1,
        GameMode::GamemodePuzzleIZombie1,
        GameMode::GamemodeChallengeWarAndPeas,
        GameMode::GamemodeSurvivalNormalStage1,
    ] {
        let (header, body) = restart_prompt_keys(mode);
        for key in [header, body] {
            let value = t.translate(key);
            assert!(!value.contains("Missing"), "{key} resolves, got {value}");
        }
    }
    let restart = t.translate("[RESTART_LABEL]");
    let cancel = t.translate("[DIALOG_BUTTON_CANCEL]");
    assert!(
        !restart.is_empty() && !restart.contains("Missing"),
        "restart label: {restart:?}"
    );
    assert!(
        !cancel.is_empty() && !cancel.contains("Missing"),
        "cancel label: {cancel:?}"
    );
}
