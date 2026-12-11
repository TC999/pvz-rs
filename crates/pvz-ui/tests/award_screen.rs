//! The award screen: the help note the selector opens, its three buttons and
//! the opening fade (M7-43).
//!
//! // ref: Widget/AwardScreen.cpp -- the ctor (40-253), Update (425-450),
//! KeyDown (452-472), StartButtonPressed (474-573) and MouseUp (583-597).

use pvz_core::enums::AwardType;
use pvz_core::rect::Rect;
use pvz_ui::award::{AwardAction, AwardKey, AwardScreen, FADE_IN_TICKS, IMAGE_SEEDCHOOSER_BUTTON};

fn help_note() -> AwardScreen {
    AwardScreen::new(AwardType::AwardHelpZombienote, 1, false)
}

#[test]
fn the_help_note_has_one_button_that_goes_back_to_the_menu() {
    // ref: 199-204 -- [MAIN_MENU_BUTTON], the top-right plate is hidden
    let screen = help_note();
    assert_eq!(screen.start_button.label, "[MAIN_MENU_BUTTON]");
    assert!(!screen.start_button.no_draw);
    assert!(screen.menu_button.no_draw);
    assert!(screen.menu_button.disabled);
    assert!(screen.continue_button.no_draw);
    // the art the ctor assigns (138-146)
    assert_eq!(screen.start_button.normal, Some(IMAGE_SEEDCHOOSER_BUTTON));
    assert_eq!(
        screen.start_button.over, None,
        "no over art: it uses the glow"
    );
}

#[test]
fn a_paper_note_slides_its_button_down_twenty_pixels() {
    // ref: 146 + 248 -- Resize(324, 500, ...) then `mY += 20`
    let screen = help_note();
    assert_eq!(screen.start_button.rect, Rect::new(324, 520, 156, 42));
    assert!(screen.is_paper());
    // a non-note award keeps the plain rect
    let award = AwardScreen::new(AwardType::AwardForlevel, 5, true);
    assert!(!award.is_paper());
    assert_eq!(award.start_button.rect, Rect::new(324, 500, 156, 42));
    assert_eq!(award.start_button.label, "[NEXT_LEVEL_BUTTON]");
}

#[test]
fn the_note_opens_behind_a_black_veil_that_fades_out() {
    // ref: 44 + 420-421 + 449
    let mut screen = help_note();
    assert_eq!(screen.fade_in_counter, FADE_IN_TICKS);
    assert_eq!(screen.veil_alpha(), 255);
    for _ in 0..(FADE_IN_TICKS / 2) {
        screen.update((0, 0), false, false);
    }
    assert_eq!(screen.veil_alpha(), 127);
    for _ in 0..(FADE_IN_TICKS / 2) {
        screen.update((0, 0), false, false);
    }
    assert_eq!(screen.fade_in_counter, 0);
    assert_eq!(screen.veil_alpha(), 0);
    // the counter never goes negative
    screen.update((0, 0), false, false);
    assert_eq!(screen.fade_in_counter, 0);
}

#[test]
fn a_click_on_the_button_reports_the_menu_action() {
    // ref: 587-588 -- `mStartButton->IsMouseOver()` -> StartButtonPressed
    let mut screen = help_note();
    let rect = screen.start_button.rect;
    let (x, y) = (rect.x + rect.width / 2, rect.y + rect.height / 2);
    screen.update((x, y), false, false);
    assert!(screen.start_button.is_over);
    assert!(screen.wants_hand_cursor());
    assert_eq!(screen.mouse_up(x, y), AwardAction::Start);
    // a click outside every button does nothing
    assert_eq!(screen.mouse_up(10, 10), AwardAction::None);
}

#[test]
fn a_disabled_or_hidden_button_never_reports_the_pointer() {
    // ref: `GameButton::IsMouseOver` (229-233)
    let mut screen = help_note();
    let rect = screen.menu_button.rect;
    let (x, y) = (rect.x + rect.width / 2, rect.y + rect.height / 2);
    screen.update((x, y), false, false);
    assert!(
        !screen.menu_button.is_over,
        "the plate is hidden on the note"
    );
    assert_eq!(screen.mouse_up(x, y), AwardAction::None);
    // a message box swallows the hover as well (236-237)
    screen.update((x, y), false, true);
    assert!(!screen.start_button.is_over);
}

#[test]
fn space_and_escape_both_leave_the_help_note() {
    // ref: 452-472 -- SPACE/RETURN press start; ESC falls back to start when
    // the menu plate is hidden, and the help note always hides it
    let screen = help_note();
    assert_eq!(screen.key_down(AwardKey::Space), AwardAction::Start);
    assert_eq!(screen.key_down(AwardKey::Enter), AwardAction::Start);
    assert_eq!(screen.key_down(AwardKey::Escape), AwardAction::Start);
    // with a live plate (an adventure award) ESC takes the menu instead
    let award = AwardScreen::new(AwardType::AwardForlevel, 5, true);
    assert!(!award.menu_button.no_draw);
    assert_eq!(award.key_down(AwardKey::Escape), AwardAction::Menu);
    assert_eq!(award.key_down(AwardKey::Space), AwardAction::Start);
}

#[test]
fn a_fresh_save_cannot_use_the_menu_plate() {
    // ref: 175-179 -- `!HasFinishedAdventure() && aLevel <= 3`
    let screen = AwardScreen::new(AwardType::AwardForlevel, 2, false);
    assert!(screen.menu_button.no_draw);
    assert!(screen.menu_button.disabled);
    // from level 4 on the plate is live even without a finished adventure
    let screen = AwardScreen::new(AwardType::AwardForlevel, 4, false);
    assert!(!screen.menu_button.no_draw);
}

#[test]
fn the_pressed_frame_shifts_the_art_one_pixel() {
    // ref: 200-205 + 208 -- the down image draws at (1, 1) with the label
    let mut screen = help_note();
    let rect = screen.start_button.rect;
    let (x, y) = (rect.x + 10, rect.y + 10);
    screen.update((x, y), false, false);
    assert_eq!(
        screen.start_button.paint(),
        Some((IMAGE_SEEDCHOOSER_BUTTON, (0, 0)))
    );
    screen.update((x, y), true, false);
    assert!(screen.start_button.is_button_down());
    assert_eq!(
        screen.start_button.paint(),
        Some((IMAGE_SEEDCHOOSER_BUTTON, (1, 1)))
    );
}

#[test]
fn a_credit_note_swaps_in_the_play_button() {
    // ref: 181-198
    let screen = AwardScreen::new(AwardType::AwardCreditsZombienote, 1, false);
    assert_eq!(screen.start_button.label, "[ROLL_CREDITS]");
    // 192 -- Resize(325, 505, 190, 73); 248 then adds the paper-note 20 px
    assert_eq!(screen.start_button.rect, Rect::new(325, 525, 190, 73));
    assert_eq!(screen.start_button.text_offset, (33, -2));
    assert_eq!(screen.start_button.button_offset, (-2, 8));
    assert!(screen.start_button.disabled_art.is_none());
}

#[test]
fn the_level_milestones_pick_their_own_labels() {
    // ref: 218-223
    for (level, label) in [
        (15, "[VIEW_ALMANAC_BUTTON]"),
        (25, "[CONTINUE_BUTTON]"),
        (35, "[CONTINUE_BUTTON]"),
        (45, "[CONTINUE_BUTTON]"),
        (7, "[NEXT_LEVEL_BUTTON]"),
    ] {
        let screen = AwardScreen::new(AwardType::AwardForlevel, level, true);
        assert_eq!(screen.start_button.label, label, "level {level}");
    }
}
#[test]
fn the_earned_reel_takes_over_and_its_continue_lands() {
    // ref: 57-85 (the items) + 235-242 (the buttons hide) + 427-442 (the slide)
    let mut earned = [false; 20];
    let mut shown = [false; 20];
    earned[0] = true;
    let items = pvz_ui::achievements::build_reel(&earned, &mut shown);
    assert_eq!(items.len(), 1);
    assert!(shown[0], "the reel marks the achievement shown");

    let mut screen =
        AwardScreen::new(AwardType::AwardForlevel, 20, true).with_achievements(items);
    assert!(screen.showing_achievements);
    // the note's own buttons hide while the reel plays
    assert!(screen.start_button.no_draw && screen.start_button.disabled);
    assert!(screen.menu_button.no_draw && screen.menu_button.disabled);
    assert!(screen.continue_button.no_draw && screen.continue_button.disabled);

    // the reel slides in; the continue button appears once the last card lands
    let mut ticks = 0;
    while screen.continue_button.disabled && ticks < 600 {
        screen.update((0, 0), false, false);
        ticks += 1;
    }
    assert!(!screen.continue_button.disabled, "continue after {ticks} ticks");
    assert_eq!(
        screen.achievement_items[0].y,
        screen.achievement_items[0].dest_y
    );

    // continuing dismisses the reel and brings the note's buttons back
    screen.dismiss_reel();
    assert!(!screen.showing_achievements);
    assert!(!screen.start_button.no_draw);
    assert!(screen.continue_button.no_draw && screen.continue_button.disabled);
}

#[test]
fn an_empty_reel_leaves_the_note_alone() {
    // ref: 80-82 -- no unshown achievements means no reel at all
    let screen = AwardScreen::new(AwardType::AwardForlevel, 20, true).with_achievements(Vec::new());
    assert!(!screen.showing_achievements);
    assert!(!screen.start_button.no_draw);
}
