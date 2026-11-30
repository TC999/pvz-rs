//! TitleScreen state machine: logo sequence, loading bar physics, start gating.
//!
//! The C++ reads progress from a loading thread, which makes it hard to test.
//! This port takes progress as a parameter, so every branch below is
//! deterministic.

use pvz_core::rect::Rect;
use pvz_ui::title::{
    start_button_y, LoadingBar, TitleAction, TitleScreen, TitleState, BAR_REST_Y, TOTAL_BAR_WIDTH,
};

fn screen() -> TitleScreen {
    TitleScreen::new(Rect::new(0, 0, 800, 600), false)
}

#[test]
fn nothing_happens_before_the_first_paint() {
    let mut s = screen();
    assert_eq!(s.title_state, TitleState::WaitingForFirstDraw);
    assert!(s.update(0.5).is_empty());
    assert_eq!(s.title_state, TitleState::WaitingForFirstDraw);

    s.mark_drawn();
    s.update(0.5);
    assert_eq!(s.title_state, TitleState::PopcapLogo);
}

#[test]
fn logo_stage_lengths_depend_on_the_partner_logo_setting() {
    // ref: TitleScreen.cpp:232-239 — 150 with partner logo, else 200
    let mut plain = TitleScreen::new(Rect::new(0, 0, 800, 600), false);
    plain.mark_drawn();
    plain.update(0.0);
    assert_eq!(plain.state_duration, 200);

    let mut partner = TitleScreen::new(Rect::new(0, 0, 800, 600), true);
    partner.mark_drawn();
    partner.update(0.0);
    assert_eq!(partner.state_duration, 150);
}

#[test]
fn logo_sequence_reaches_the_screen_stage() {
    let mut s = screen();
    s.mark_drawn();
    s.update(0.0);
    assert_eq!(s.title_state, TitleState::PopcapLogo);

    // burn the popcap logo counter down
    for _ in 0..300 {
        s.update(0.0);
    }
    assert_eq!(s.title_state, TitleState::Screen);
}

#[test]
fn partner_logo_runs_between_the_two_other_stages() {
    let mut s = TitleScreen::new(Rect::new(0, 0, 800, 600), true);
    s.mark_drawn();
    s.update(0.0);
    assert_eq!(s.title_state, TitleState::PopcapLogo);

    for _ in 0..300 {
        s.update(0.0);
    }
    assert_eq!(s.title_state, TitleState::PartnerLogo);

    for _ in 0..300 {
        s.update(0.0);
    }
    assert_eq!(s.title_state, TitleState::Screen);
}

#[test]
fn loading_bar_fills_and_stops_at_99_percent_while_loading() {
    let mut bar = LoadingBar::default();
    for _ in 0..2000 {
        bar.update(0.5, false);
    }
    // ref: TitleScreen.cpp:344-348 — capped just under full until the thread ends
    assert!(bar.width <= TOTAL_BAR_WIDTH * 0.99 + 0.001);
    assert!(!bar.is_full());
}

#[test]
fn loading_bar_reaches_full_once_loading_completes() {
    let mut bar = LoadingBar::default();
    for _ in 0..2000 {
        bar.update(1.0, true);
    }
    assert!(bar.is_full());
    assert!((bar.width - TOTAL_BAR_WIDTH).abs() < 0.001);
}

#[test]
fn sprout_triggers_fire_once_each_as_the_bar_passes_them() {
    let mut bar = LoadingBar::default();
    let mut fired = Vec::new();
    for _ in 0..2000 {
        fired.extend(bar.update(1.0, true));
    }
    // five trigger points, each crossing once
    assert_eq!(fired, vec![0, 1, 2, 3, 4]);
}

#[test]
fn bar_never_exceeds_the_configured_total_width() {
    let mut bar = LoadingBar::default();
    for _ in 0..5000 {
        bar.update(1.0, true);
        assert!(bar.width <= TOTAL_BAR_WIDTH + 0.001);
    }
}

#[test]
fn start_is_gated_on_loading_completing() {
    let mut s = screen();
    s.mark_drawn();
    s.update(0.0);

    // clicking early does nothing, even after the logos
    for _ in 0..400 {
        s.update(1.0);
    }
    assert_eq!(s.click(), TitleAction::None, "loading is not finished yet");

    s.finish_loading();
    assert_eq!(s.click(), TitleAction::Start);
}

#[test]
fn start_button_settles_at_its_rest_position() {
    // the button drops from 650 toward its rest position as the counter drains
    assert_eq!(start_button_y(60), 650);

    // At counter 0 the C++ passes time_start=10, time_end=0, age=0, so
    // PvzpCurveEvaluateClamped sees t == 1.0 and returns position_start (534),
    // not position_end (529). That ordering looks odd but is what
    // TitleScreen.cpp:329 actually computes — the final 5 px jump only lands
    // on the next frame. Pinned here so a later "cleanup" does not silently
    // change the animation.
    assert_eq!(start_button_y(0), BAR_REST_Y + 5);

    // monotonic: a higher counter sits lower on screen
    let mut previous = start_button_y(60);
    for counter in (1..60).rev() {
        let y = start_button_y(counter);
        assert!(y <= previous + 1, "button moved up: {y} vs {previous}");
        previous = y;
    }
}

#[test]
fn button_label_switches_to_click_to_start_when_the_bar_is_full() {
    let mut s = screen();
    s.mark_drawn();
    s.update(0.0);
    s.loader_screen_loaded = true;
    s.finish_loading();

    for _ in 0..2000 {
        s.update(1.0);
    }
    assert!(s.bar.is_full());
    assert_eq!(s.button_label, "[CLICK_TO_START]");
}

#[test]
fn calibration_spreads_the_remaining_bar_over_the_estimated_time() {
    let mut bar = LoadingBar::default();
    bar.calibrate(0.5, 1000);
    // estimated total load time = 1000 / 0.5 = 2000 ms, remaining 1000 ms,
    // so the velocity should fill 314 px in 1000 frames
    assert!(bar.velocity > 0.0);
    assert!(bar.velocity < TOTAL_BAR_WIDTH);
    assert_eq!(bar.start_progress, 0.5);

    // a zero-progress sample uses the 3000 ms guess
    let mut cold = LoadingBar::default();
    cold.calibrate(0.0, 10);
    assert!((cold.velocity - TOTAL_BAR_WIDTH / 3000.0).abs() < 1e-6);
}

#[test]
fn calibration_clamps_the_start_progress_below_ninety_percent() {
    // ref: TitleScreen.cpp:317 — std::min(aCurrentProgress, 0.9f)
    let mut bar = LoadingBar::default();
    bar.calibrate(0.99, 5000);
    assert_eq!(bar.start_progress, 0.9);
}
