//! Basic widgets: a plain panel and a push button.
//!
//! These are rewrites of `Sexy::Widget` (a bare container) and
//! `Sexy::ButtonWidget`. Only the behaviour the M5 screens actually consume is
//! modelled: rect, visibility, press/hover state and a click callback.

use pvz_core::rect::Rect;

use crate::event::{MouseButton, Outcome, UiEvent};
use crate::widget::{rect_contains, Canvas, Widget};

/// A leaf widget that paints a filled rectangle — the C++ `Widget` with a
/// background colour. Panels, backdrops and click-catchers all use it.
#[derive(Debug, Clone)]
pub struct Panel {
    pub bounds: Rect,
    pub color: u32,
    pub visible: bool,
    /// swallow clicks inside the rect (a modal backdrop)
    pub modal: bool,
}

impl Panel {
    pub fn new(bounds: Rect, color: u32) -> Self {
        Self {
            bounds,
            color,
            visible: true,
            modal: false,
        }
    }

    pub fn modal(mut self) -> Self {
        self.modal = true;
        self
    }
}

impl Widget for Panel {
    fn bounds(&self) -> Rect {
        self.bounds
    }

    fn set_bounds(&mut self, rect: Rect) {
        self.bounds = rect;
    }

    fn visible(&self) -> bool {
        self.visible
    }

    fn is_modal(&self) -> bool {
        self.modal
    }

    fn draw(&self, canvas: &mut dyn Canvas, origin: (i32, i32)) {
        canvas.fill_rect(
            Rect::new(origin.0, origin.1, self.bounds.width, self.bounds.height),
            self.color,
        );
    }

    fn on_event(&mut self, event: &UiEvent) -> Outcome {
        if self.modal {
            if let Some((x, y)) = event.position() {
                if rect_contains(Rect::new(0, 0, self.bounds.width, self.bounds.height), x, y) {
                    return Outcome::Consumed;
                }
            }
        }
        Outcome::Ignored
    }
}

/// A clickable button. // ref: Sexy::ButtonWidget
#[derive(Debug, Clone)]
pub struct Button {
    pub bounds: Rect,
    pub label: String,
    pub visible: bool,
    pub enabled: bool,
    /// held down right now (drives the pressed visual)
    pub is_down: bool,
    /// pointer is over the button
    pub is_over: bool,
    pub color: u32,
    pub text_color: u32,
    /// `Some(id)` makes the click reportable to the owning screen
    pub id: Option<i32>,
    /// set for exactly one frame after a completed click
    pub clicked: bool,
}

impl Button {
    pub fn new(bounds: Rect, label: impl Into<String>, id: Option<i32>) -> Self {
        Self {
            bounds,
            label: label.into(),
            visible: true,
            enabled: true,
            is_down: false,
            is_over: false,
            color: 0xFF_44_66_88,
            text_color: 0xFF_FF_FF_FF,
            id,
            clicked: false,
        }
    }

    /// Clear the one-frame click flag; called once per frame by the screen.
    pub fn clear_click(&mut self) {
        self.clicked = false;
    }

    fn hit(&self, event: &UiEvent) -> bool {
        match event.position() {
            Some((x, y)) => {
                rect_contains(Rect::new(0, 0, self.bounds.width, self.bounds.height), x, y)
            }
            None => false,
        }
    }
}

impl Widget for Button {
    fn bounds(&self) -> Rect {
        self.bounds
    }

    fn set_bounds(&mut self, rect: Rect) {
        self.bounds = rect;
    }

    fn visible(&self) -> bool {
        self.visible
    }

    fn draw(&self, canvas: &mut dyn Canvas, origin: (i32, i32)) {
        let color = if !self.enabled {
            // dim a disabled button the way the C++ greys its image
            0xFF_33_33_33
        } else if self.is_down {
            0xFF_2E_4C_66
        } else if self.is_over {
            0xFF_55_77_99
        } else {
            self.color
        };
        canvas.fill_rect(
            Rect::new(origin.0, origin.1, self.bounds.width, self.bounds.height),
            color,
        );

        // centre the label
        let text_width = canvas.text_width(&self.label);
        let x = origin.0 + (self.bounds.width - text_width) / 2;
        let y = origin.1 + self.bounds.height / 2;
        let text_color = if self.enabled {
            self.text_color
        } else {
            0xFF_88_88_88
        };
        canvas.draw_text(&self.label, x, y, text_color);
    }

    fn on_event(&mut self, event: &UiEvent) -> Outcome {
        if !self.enabled || !self.visible {
            return Outcome::Ignored;
        }
        match event {
            UiEvent::MouseMove { x: _, y: _ } => {
                let was_over = self.is_over;
                self.is_over = self.hit(event);
                if self.is_over || was_over {
                    Outcome::Consumed
                } else {
                    Outcome::Ignored
                }
            }
            UiEvent::MouseDown {
                button: MouseButton::Left,
                ..
            } => {
                if self.hit(event) {
                    self.is_down = true;
                    Outcome::Consumed
                } else {
                    Outcome::Ignored
                }
            }
            UiEvent::MouseUp {
                button: MouseButton::Left,
                ..
            } => {
                // a click only counts when press and release are both inside
                let was_down = self.is_down;
                self.is_down = false;
                if was_down && self.hit(event) {
                    self.clicked = true;
                    Outcome::Consumed
                } else {
                    Outcome::Ignored
                }
            }
            _ => Outcome::Ignored,
        }
    }
}
