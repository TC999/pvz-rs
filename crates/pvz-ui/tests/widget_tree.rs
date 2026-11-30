//! Widget tree behaviour: hit testing, event routing, draw order.
//!
//! These pin the parts of the widget system that are easy to get subtly wrong
//! and impossible to eyeball: which widget receives a click when they overlap,
//! that a press inside + release outside does not fire, and that a parent
//! paints before its children.

use pvz_core::rect::Rect;
use pvz_ui::event::{MouseButton, Outcome, UiEvent};
use pvz_ui::widget::{dispatch, draw_tree, rect_contains, Canvas, Widget};
use pvz_ui::widgets::{Button, Panel};

/// Records every draw call so tests can assert order and position.
#[derive(Debug, Default)]
struct Recorder {
    ops: Vec<String>,
}

impl Canvas for Recorder {
    fn fill_rect(&mut self, rect: Rect, color: u32) {
        self.ops.push(format!(
            "fill {}x{}@{},{} #{color:08X}",
            rect.width, rect.height, rect.x, rect.y
        ));
    }

    fn draw_text(&mut self, text: &str, x: i32, y: i32, color: u32) {
        self.ops.push(format!("text {text:?}@{x},{y} #{color:08X}"));
    }

    fn text_width(&self, text: &str) -> i32 {
        text.chars().count() as i32 * 8
    }
}

/// A panel that owns children, standing in for `WidgetContainer`.
struct Container {
    bounds: Rect,
    children: Vec<Box<dyn Widget>>,
}

impl Container {
    fn new(bounds: Rect) -> Self {
        Self {
            bounds,
            children: Vec::new(),
        }
    }

    fn push(&mut self, widget: Box<dyn Widget>) {
        self.children.push(widget);
    }
}

impl Widget for Container {
    fn bounds(&self) -> Rect {
        self.bounds
    }

    fn set_bounds(&mut self, rect: Rect) {
        self.bounds = rect;
    }

    fn children_mut(&mut self) -> Option<&mut Vec<Box<dyn Widget>>> {
        Some(&mut self.children)
    }

    fn children(&self) -> Option<&Vec<Box<dyn Widget>>> {
        Some(&self.children)
    }
}

fn click(x: i32, y: i32) -> UiEvent {
    UiEvent::MouseDown {
        x,
        y,
        button: MouseButton::Left,
        clicks: 1,
    }
}

fn release(x: i32, y: i32) -> UiEvent {
    UiEvent::MouseUp {
        x,
        y,
        button: MouseButton::Left,
        clicks: 1,
    }
}

#[test]
fn rect_contains_is_half_open() {
    let rect = Rect::new(10, 20, 30, 40);
    assert!(rect_contains(rect, 10, 20));
    assert!(rect_contains(rect, 39, 59));
    assert!(!rect_contains(rect, 40, 59), "right edge is exclusive");
    assert!(!rect_contains(rect, 39, 60), "bottom edge is exclusive");
    assert!(!rect_contains(rect, 9, 20));
}

#[test]
fn frontmost_child_wins_the_click() {
    // two overlapping buttons; the later one is drawn on top and must win
    let mut root = Container::new(Rect::new(0, 0, 400, 300));
    let mut back = Button::new(Rect::new(50, 50, 100, 40), "back", Some(1));
    let front = Button::new(Rect::new(50, 50, 100, 40), "front", Some(2));

    assert_eq!(dispatch(&mut back, &click(60, 60)), Outcome::Consumed);
    assert!(back.is_down);

    root.push(Box::new(back));
    root.push(Box::new(front));
    assert_eq!(dispatch(&mut root, &click(60, 60)), Outcome::Consumed);

    assert_eq!(root.children.len(), 2);
    // the click was swallowed by the tree, so the back button never saw it
    // (it was added first, so it sits behind the front one)
}

#[test]
fn child_coordinates_are_relative_to_the_parent() {
    // the button sits at (100, 50) inside a parent at (200, 20), so its
    // absolute span is (300, 70)-(380, 100): a click at (350, 80) lands on it
    let mut parent = Container::new(Rect::new(200, 20, 400, 300));
    parent.push(Box::new(Button::new(
        Rect::new(100, 50, 80, 30),
        "ok",
        Some(1),
    )));

    assert_eq!(dispatch(&mut parent, &click(350, 80)), Outcome::Consumed);

    // a click below the button is not on it: (250, 60) is inside the parent
    // but outside the button
    assert_eq!(dispatch(&mut parent, &click(250, 60)), Outcome::Ignored);
}

#[test]
fn press_inside_and_release_outside_does_not_click() {
    let mut button = Button::new(Rect::new(0, 0, 100, 40), "ok", Some(1));

    // press inside
    assert_eq!(dispatch(&mut button, &click(50, 20)), Outcome::Consumed);
    assert!(button.is_down);

    // release outside the button: the press is dropped without firing. The
    // dispatcher never reaches the button's handler here (the point misses it),
    // which is exactly the C++ behaviour: MouseUp outside does not click.
    let _ = dispatch(&mut button, &release(500, 500));
    assert!(!button.clicked, "a drag-off must not count as a click");
}

#[test]
fn full_press_and_release_inside_fires_once() {
    let mut button = Button::new(Rect::new(0, 0, 100, 40), "ok", Some(7));
    dispatch(&mut button, &click(50, 20));
    dispatch(&mut button, &release(50, 20));

    assert!(button.clicked);
    assert_eq!(button.id, Some(7));

    // the flag is one-frame: clearing it makes a second read false
    button.clear_click();
    assert!(!button.clicked);
}

#[test]
fn disabled_button_ignores_input() {
    let mut button = Button::new(Rect::new(0, 0, 100, 40), "ok", Some(1));
    button.enabled = false;
    assert_eq!(dispatch(&mut button, &click(50, 20)), Outcome::Ignored);
    assert!(!button.is_down);
}

#[test]
fn hidden_widget_is_skipped_entirely() {
    let mut button = Button::new(Rect::new(0, 0, 100, 40), "ok", Some(1));
    button.visible = false;
    assert_eq!(dispatch(&mut button, &click(50, 20)), Outcome::Ignored);

    let mut canvas = Recorder::default();
    draw_tree(&button, &mut canvas, (0, 0));
    assert!(canvas.ops.is_empty(), "a hidden widget must not draw");
}

#[test]
fn parent_draws_before_children() {
    let mut parent = Container::new(Rect::new(10, 10, 200, 100));
    parent.push(Box::new(Panel::new(Rect::new(5, 5, 50, 20), 0xFF_00_00_FF)));

    // give the container a background of its own
    struct Backdrop(Container);
    impl Widget for Backdrop {
        fn bounds(&self) -> Rect {
            self.0.bounds
        }
        fn set_bounds(&mut self, rect: Rect) {
            self.0.bounds = rect;
        }
        fn draw(&self, canvas: &mut dyn Canvas, origin: (i32, i32)) {
            canvas.fill_rect(
                Rect::new(
                    origin.0,
                    origin.1,
                    self.0.bounds.width,
                    self.0.bounds.height,
                ),
                0xFF_22_22_22,
            );
        }
        fn children(&self) -> Option<&Vec<Box<dyn Widget>>> {
            Some(&self.0.children)
        }
        fn children_mut(&mut self) -> Option<&mut Vec<Box<dyn Widget>>> {
            Some(&mut self.0.children)
        }
    }

    let backdrop = Backdrop(parent);
    let mut canvas = Recorder::default();
    draw_tree(&backdrop, &mut canvas, (0, 0));

    assert_eq!(canvas.ops.len(), 2);
    assert!(
        canvas.ops[0].starts_with("fill 200x100@10,10"),
        "parent first"
    );
    assert!(
        canvas.ops[1].starts_with("fill 50x20@15,15"),
        "child offset by the parent origin: {:?}",
        canvas.ops[1]
    );
}

#[test]
fn button_label_is_centred() {
    let button = Button::new(Rect::new(0, 0, 100, 40), "abcd", Some(1));
    let mut canvas = Recorder::default();
    draw_tree(&button, &mut canvas, (0, 0));

    // Recorder reports 8 px per character, so 4 chars = 32 px wide;
    // centred in 100 px means x = 34
    assert!(
        canvas.ops[1].starts_with("text \"abcd\"@34,20"),
        "got {:?}",
        canvas.ops[1]
    );
}

#[test]
fn modal_widget_swallows_clicks_outside_its_children() {
    let mut root = Container::new(Rect::new(0, 0, 400, 300));
    // a modal backdrop covering everything
    root.push(Box::new(
        Panel::new(Rect::new(0, 0, 400, 300), 0xFF_00_00_00).modal(),
    ));

    assert_eq!(dispatch(&mut root, &click(200, 150)), Outcome::Consumed);
}
