//! TitleScreen state machine: logo sequence, loading bar physics, start gating.
//!
//! The C++ reads progress from a loading thread, which makes it hard to test.
//! This port takes progress as a parameter, so every branch below is
//! deterministic.

use pvz_core::rect::Rect;
use pvz_ui::title::{
    start_button_y, LoadingBar, TitleAction, TitleScreen, TitleState, BAR_REST_Y,
    LOADBAR_DIRT_SHIPPED, TOTAL_BAR_WIDTH,
};
use pvz_ui::widget::Canvas;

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

// ---------------------------------------------------------------------------
// The start label sits in the middle of the dirt strip
// ---------------------------------------------------------------------------

/// A canvas that measures text at a fixed advance and records draw calls, so
/// the title screen can be laid out without the pak.
#[derive(Debug, Default)]
struct BarRecorder {
    ops: Vec<(String, i32, i32)>,
}

impl Canvas for BarRecorder {
    fn fill_rect(&mut self, _rect: Rect, _color: u32) {}

    fn draw_text(&mut self, text: &str, x: i32, y: i32, _color: u32) {
        self.ops.push((text.to_string(), x, y));
    }

    fn text_width(&self, text: &str) -> i32 {
        text.chars().count() as i32 * 8
    }

    fn font_ascent(&self) -> i32 {
        19
    }

    fn font_line_height(&self) -> i32 {
        23
    }
}

/// Drive the screen to the state where the bar and its label are on screen.
fn screen_with_bar() -> TitleScreen {
    let mut s = TitleScreen::new(Rect::new(0, 0, 800, 600), false);
    s.mark_drawn();
    s.loader_screen_loaded = true;
    for _ in 0..400 {
        s.update(0.3);
    }
    s
}

/// The label is centred on the dirt strip, not pinned near the button's corner.
///
/// The port used to draw it at `button.x + 8`, `button.y + 10`, which put it in
/// the top-left corner of the bar and let it run over the grass. The C++
/// (`HyperlinkWidget::Draw`, HyperlinkWidget.cpp:51-52) centres the label, and
/// the strip the player sees is the dirt image -- 321 px wide and starting one
/// pixel below the button rect -- so the label is centred on that.
#[test]
fn start_label_is_centred_on_the_dirt_strip() {
    let s = screen_with_bar();
    assert!(s.button_visible, "the label is up by now");

    let (dirt_w, dirt_h) = s.dirt_size();
    // ref: TitleScreen.cpp:180 -- the dirt is drawn at (aGrassX, aGrassY + 18),
    // i.e. one pixel below the button rect
    let dirt_x = s.button.x;
    let dirt_y = s.button.y + 1;

    let label = s.button_label.clone();
    let text_width = label.chars().count() as i32 * 8;
    let ascent = 19;
    let (x, baseline) = s.label_position(text_width, ascent, 23);

    // horizontally: the text's midpoint is the strip's midpoint
    let text_centre = x + text_width / 2;
    let strip_centre = dirt_x + dirt_w / 2;
    assert!(
        (text_centre - strip_centre).abs() <= 1,
        "label centre {text_centre} should sit on the dirt centre {strip_centre}"
    );

    // vertically: the glyph ink band (baseline - ascent .. baseline + 4) is
    // centred on the strip
    let ink_centre = (baseline - ascent + baseline + 4) / 2;
    let strip_mid = dirt_y + dirt_h / 2;
    assert!(
        (ink_centre - strip_mid).abs() <= 2,
        "label ink centre {ink_centre} should sit on the dirt centre {strip_mid}"
    );
}

/// The drawn label really lands where `label_position` says.
#[test]
fn draw_puts_the_label_at_the_computed_centre() {
    let s = screen_with_bar();
    let mut canvas = BarRecorder::default();
    s.draw(&mut canvas, (0, 0));

    let (text, x, y) = canvas
        .ops
        .iter()
        .find(|(t, _, _)| t == &s.button_label)
        .expect("the label is drawn");

    let expected_width = text.chars().count() as i32 * 8;
    let (ex, ey) = s.label_position(expected_width, 19, 23);
    assert_eq!((*x, *y), (ex, ey), "draw uses label_position");
}

/// The strip is centred in the screen: the port centres on the dirt image, so
/// the label moves with the bar and stays put when the bar drops.
#[test]
fn the_label_follows_the_dropping_bar() {
    let mut s = TitleScreen::new(Rect::new(0, 0, 800, 600), false);
    s.mark_drawn();
    s.loader_screen_loaded = true;
    for _ in 0..400 {
        s.update(0.3);
    }
    let (_, early_y) = s.label_position(88, 19, 23);
    // let the button finish its drop
    for _ in 0..200 {
        s.update(1.0);
    }
    let (_, late_y) = s.label_position(88, 19, 23);
    assert!(
        late_y <= early_y,
        "the label rides the bar up as it settles: {late_y} vs {early_y}"
    );
    // and it stays horizontally centred either way
    let (dirt_w, _) = s.dirt_size();
    let (x, _) = s.label_position(88, 19, 23);
    assert_eq!(x + 44, s.button.x + dirt_w / 2);
}

/// `set_image_sizes` records the real dirt size, and a missing measurement
/// falls back to the shipped art rather than collapsing to zero.
#[test]
fn dirt_size_uses_the_measured_image_or_the_shipped_default() {
    let mut s = TitleScreen::new(Rect::new(0, 0, 800, 600), false);
    assert_eq!(s.dirt_size(), LOADBAR_DIRT_SHIPPED);

    s.set_image_sizes((1, 1), (1, 1), (1, 1), (333, 61), (314, 33), (73, 71));
    assert_eq!(s.dirt_size(), (333, 61));

    // an unresolved image reports (0, 0); keep the last good measurement
    // rather than collapsing the label to the origin
    s.set_image_sizes((1, 1), (1, 1), (1, 1), (0, 0), (314, 33), (73, 71));
    assert_eq!(s.dirt_size(), (333, 61));

    // ...and a fresh screen with no measurement at all uses the shipped art
    let mut fresh = TitleScreen::new(Rect::new(0, 0, 800, 600), false);
    fresh.set_image_sizes((1, 1), (1, 1), (1, 1), (0, 0), (0, 0), (0, 0));
    assert_eq!(fresh.dirt_size(), LOADBAR_DIRT_SHIPPED);
}
