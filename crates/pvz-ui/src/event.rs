//! Widget infrastructure for the Rust port.
//!
//! AGENTS.md §6 says the UI is **rewritten, not translated**: the C++
//! `Widget`/`WidgetContainer` hierarchy leans on raw parent/manager pointers,
//! intrusive iteration guards (`mUpdateIterator` / `mUpdateIteratorModified`)
//! and mutable-global draw state. None of that survives a clean Rust port, so
//! this module keeps the *observable behaviour* — a tree of positioned,
//! z-ordered widgets that receive input topmost-first and update/draw in tree
//! order — while expressing ownership with `Vec<Box<dyn Widget>>`.
//!
//! Kept from the C++ because callers depend on it:
//! - coordinates are integers in the original pixel space (Rect is i32),
//! - a widget's rect is relative to its parent, and hit testing walks the tree,
//! - children are drawn in z-order, front-to-back for input.

/// Which mouse button a click came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MouseButton {
    #[default]
    Left,
    Right,
    Middle,
}

/// One input event, already translated from the windowing layer.
///
/// The C++ spells these as separate virtuals (`MouseDown(x, y, clickCount)`,
/// `KeyChar`, ...) with several overloads; a single enum keeps the trait small
/// and makes event order explicit.
#[derive(Debug, Clone, PartialEq)]
pub enum UiEvent {
    MouseMove {
        x: i32,
        y: i32,
    },
    MouseDown {
        x: i32,
        y: i32,
        button: MouseButton,
        clicks: i32,
    },
    MouseUp {
        x: i32,
        y: i32,
        button: MouseButton,
        clicks: i32,
    },
    MouseDrag {
        x: i32,
        y: i32,
    },
    MouseWheel {
        delta: i32,
    },
    KeyDown {
        key: u32,
    },
    KeyUp {
        key: u32,
    },
    KeyChar {
        ch: char,
    },
    Text {
        text: String,
    },
}

impl UiEvent {
    /// Mouse position, when the event carries one.
    pub fn position(&self) -> Option<(i32, i32)> {
        match self {
            UiEvent::MouseMove { x, y }
            | UiEvent::MouseDown { x, y, .. }
            | UiEvent::MouseUp { x, y, .. }
            | UiEvent::MouseDrag { x, y } => Some((*x, *y)),
            _ => None,
        }
    }
}

/// What a widget wants the tree to do with an event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// handled; do not offer it to widgets further back
    Consumed,
    /// not my business; keep looking
    Ignored,
}
