//! The `Widget` trait and its container.
//!
//! Behaviour preserved from `Sexy::Widget` / `Sexy::WidgetContainer`:
//! - each widget owns a rect **relative to its parent**,
//! - hit testing walks children front-to-back (last added is frontmost,
//!   matching `AddWidget` appending to the end of the C++ list),
//! - an event is offered front-to-back until one widget returns `Consumed`,
//! - update and draw run back-to-front so a parent paints under its children.
//!
//! Deliberately dropped from the C++ model: parent/manager back-pointers,
//! `mUpdateIterator` mutation guards, dirty-rectangle coalescing, and the
//! tab-order linked list. None of them change what the player sees, and all of
//! them invite the aliasing bugs the rewrite exists to avoid.

use pvz_core::enums::{SeedType, ZombieType};
use pvz_core::rect::Rect;

use crate::event::{Outcome, UiEvent};

/// Draw target handed to widgets. The renderer supplies the real one; tests
/// can pass a recording implementation.
///
/// The three image hooks mirror the C++ `Graphics` calls the screens actually
/// make: `DrawImage`, `DrawImageCel` and `DrawImage` with a source rect.
pub trait Canvas {
    /// Fill `rect` (already in absolute coordinates) with `color` (0xAARRGGBB).
    fn fill_rect(&mut self, rect: Rect, color: u32);
    /// Draw `text` with its baseline starting at (`x`, `y`).
    fn draw_text(&mut self, text: &str, x: i32, y: i32, color: u32);
    /// Measure `text` in pixels for the canvas' current font.
    fn text_width(&self, text: &str) -> i32;

    /// Draw a whole image with its top-left corner at (`x`, `y`).
    /// // ref: Graphics::DrawImage
    fn draw_image(&mut self, _image: &str, _x: i32, _y: i32) {}

    /// Draw a whole image tinted and faded.
    /// // ref: Graphics::SetColorizeImages + SetColor + DrawImage
    fn draw_image_tinted(&mut self, image: &str, x: i32, y: i32, _tint: [f32; 3], _alpha: f32) {
        self.draw_image(image, x, y);
    }

    /// Draw a whole image with the additive blend mode.
    /// // ref: Graphics::SetDrawMode(DRAWMODE_ADDITIVE) + DrawImage
    fn draw_image_additive(&mut self, image: &str, x: i32, y: i32) {
        self.draw_image(image, x, y);
    }

    /// Draw a whole image with additive blending, colorized and faded.
    /// // ref: Graphics::SetDrawMode(DRAWMODE_ADDITIVE) + SetColorizeImages +
    /// SetColor + DrawImage (AlmanacDialog's hover highlight, 375-381 / 423-431)
    fn draw_image_additive_tinted(
        &mut self,
        image: &str,
        x: i32,
        y: i32,
        _tint: [f32; 3],
        _alpha: f32,
    ) {
        self.draw_image_additive(image, x, y);
    }

    /// Draw one cel of a sprite sheet.
    /// // ref: Graphics::DrawImageCel
    fn draw_image_cel(&mut self, _image: &str, _x: i32, _y: i32, _cel: i32) {}

    /// Draw one cel of a sprite sheet, clipped to `clip` (absolute pixels).
    /// `tint` multiplies the cel's colour (the recharge shade passes a darker
    /// tint than the base, so its progress is visible).
    /// // ref: Graphics::ClipRect + DrawImageCel
    fn draw_image_cel_clipped(
        &mut self,
        _image: &str,
        _x: i32,
        _y: i32,
        _cel: i32,
        _clip: Rect,
        _tint: [f32; 3],
    ) {}

    /// Draw a sub-rectangle of an image.
    /// // ref: Graphics::DrawImage(image, x, y, srcRect)
    fn draw_image_rect(&mut self, _image: &str, _x: i32, _y: i32, _src: Rect) {}

    /// Set (or clear) the clip rectangle for every later draw on this canvas.
    ///
    /// Coordinates are absolute canvas pixels, matching the C++
    /// `Graphics::ClipRect` / `ClearClipRect` state. The canvas that honours it
    /// clips every quad it paints, including the reanimation portraits the
    /// plain draw calls cannot express.
    /// // ref: Graphics::ClipRect / Graphics::ClearClipRect
    fn set_clip_rect(&mut self, _clip: Option<Rect>) {}

    /// The pixel size of one cel of a sprite sheet.
    /// // ref: Image::GetCelWidth / GetCelHeight -- the loaded image's own
    /// size divided by its resource grid. `None` when the image is not
    /// resolved yet, so a caller that needs the size can fall back.
    fn image_cel_size(&self, _image: &str) -> Option<(i32, i32)> {
        None
    }

    /// Draw a whole image stretched into a destination rectangle.
    ///
    /// // ref: `Graphics::DrawImage(image, x, y, w, h)` -- the C++ form with
    /// four coordinates *stretches* the whole image. `draw_image_rect` above is
    /// the different `DrawImage(image, x, y, srcRect)` form, which takes a
    /// source sub-rectangle; using one for the other smears the image's edge
    /// pixels across the destination (the award note's backdrop did exactly
    /// that).
    fn draw_image_scaled(&mut self, image: &str, x: i32, y: i32, _w: i32, _h: i32) {
        self.draw_image(image, x, y);
    }

    /// The tinted form of draw_image_scaled.
    /// // ref: Graphics::SetColorizeImages + DrawImage(image, x, y, w, h)
    fn draw_image_scaled_tinted(
        &mut self,
        image: &str,
        x: i32,
        y: i32,
        _w: i32,
        _h: i32,
        tint: [f32; 3],
        alpha: f32,
    ) {
        self.draw_image_tinted(image, x, y, tint, alpha);
    }

    /// Draw a whole image rotated and scaled around its centre at (`x`, `y`).
    ///
    /// `rotation` is in radians, negative clockwise, matching the C++ call
    /// sites which pass a negative angle; `scale` multiplies both axes.
    /// // ref: PvzpBltMatrix over a PvzpScaleRotateTransformMatrix
    /// (PvzpCommon.cpp:617-628, 670-703) -- the blit translates the image by
    /// half its size first, so the rotation pivots on the sprite's centre.
    fn draw_image_rotated(&mut self, _image: &str, _x: f32, _y: f32, _rotation: f32, _scale: f32) {}

    /// Draw one cel of a sprite sheet scaled about its top-left corner.
    /// // ref: PvzpDrawImageCelScaledF (PvzpCommon.cpp) -- DrawImageCel with
    /// the Graphics scale applied to the destination size
    fn draw_image_cel_scaled(
        &mut self,
        _image: &str,
        _x: f32,
        _y: f32,
        _cel: i32,
        _scale_x: f32,
        _scale_y: f32,
        _tint: [f32; 3],
    ) {
    }

    /// Draw one cel centred on (`cx`, `cy`) and scaled about that centre.
    ///
    /// // ref: PvzpDrawImageCelCenterScaledF (PvzpCommon.cpp) -- the coin draw
    /// centres its art on the board position, so a reward packet / trophy /
    /// shovel hangs from the point the player clicks.
    fn draw_image_cel_centered(
        &mut self,
        _image: &str,
        _cx: f32,
        _cy: f32,
        _cel: i32,
        _scale: f32,
    ) {
    }

    /// Draw one plant's seed portrait at the packet's placement.
    ///
    /// // ref: SeedPacket.cpp:277-283 -- every plant that is *not* one of the
    /// oversized ones goes through `Plant::DrawSeedType`, which paints the
    /// plant's reanimation at the caller's scale. The C++ does that through
    /// `ReanimatorCache::DrawCachedPlant` (a pre-rendered sprite); the port has
    /// no cache, so the hook takes the seed and the placement and the renderer
    /// draws the live reanimation. Without it the packet fell back to cel 0 of
    /// `IMAGE_PACKET_PLANTS` -- the potato mine -- for every seed.
    fn draw_seed_portrait(
        &mut self,
        _seed: SeedType,
        _x: f32,
        _y: f32,
        _scale: f32,
        _tint: [f32; 3],
    ) {
    }

    /// Draw one plant's seed portrait clipped to `clip` (absolute pixels).
    ///
    /// // ref: SeedPacket.cpp:558-561 -- the recharge shade redraws the portrait
    /// inside the same ClipRect as the card background, so only the part under
    /// the shade darkens. A canvas without clipping support falls back to the
    /// unclipped portrait.
    fn draw_seed_portrait_clipped(
        &mut self,
        seed: SeedType,
        x: f32,
        y: f32,
        scale: f32,
        tint: [f32; 3],
        _clip: Rect,
    ) {
        self.draw_seed_portrait(seed, x, y, scale, tint);
    }

    /// Draw the almanac's live showcase plant at (`x`, `y`) in canvas pixels.
    ///
    /// // ref: `AlmanacDialog::DrawIndex/DrawPlants` -> `mPlant->Draw()`. The
    /// C++ keeps a live `Plant` entity per page; the port lets the renderer's
    /// reanimation pass paint it, so the UI only says which seed and where.
    fn draw_plant_showcase(&mut self, _seed: SeedType, _x: f32, _y: f32) {}

    /// Draw the almanac's live showcase zombie at (`x`, `y`), nudged by
    /// `offset`; `shadow` mirrors the C++ `DrawShadow` gate.
    ///
    /// // ref: `AlmanacDialog::DrawZombies` 438-458 -> `mZombie->Draw()`.
    fn draw_zombie_showcase(
        &mut self,
        _zombie: ZombieType,
        _x: f32,
        _y: f32,
        _offset: (f32, f32),
        _shadow: bool,
    ) {
    }

    /// Draw one almanac thumbnail of a zombie.
    ///
    /// // ref: `ReanimatorCache::DrawCachedZombie` (ReanimationLawn.cpp:410-417)
    /// through the `aZombieGraphics` transform of `AlmanacDialog::DrawZombies`
    /// (385-420): the thumbnail is the zombie's idle pose at half size inside a
    /// clipped 72x72 window, optionally colorized black for the silhouette.
    fn draw_zombie_thumbnail(
        &mut self,
        _zombie: ZombieType,
        _x: i32,
        _y: i32,
        _clip: Rect,
        _tint: [f32; 3],
        _alpha: f32,
    ) {
    }

    /// Set the font later `draw_text` calls use. `None` = the canvas default.
    /// // ref: Graphics::SetFont
    fn set_font(&mut self, _font: Option<&str>) {}

    /// The current font's ascent: the distance from the top of a text box to
    /// the first baseline.
    ///
    /// `draw_text` takes a *baseline* y, but the wrapped-text helpers take the
    /// box's *top*; `WriteWordWrapped` bridges the two with
    /// `aYOffset = ascent - ascentPadding` (Graphics.cpp:1206).
    /// // ref: Font::GetAscent
    fn font_ascent(&self) -> i32 {
        0
    }

    /// The current font's ascent padding: how much of the ascent is blank space
    /// above the average uppercase glyph.
    /// // ref: Font::GetAscentPadding
    fn font_ascent_padding(&self) -> i32 {
        0
    }

    /// The distance between two wrapped lines.
    /// // ref: Font::GetLineSpacing -- `mHeight + mLineSpacingOffset`, where
    /// `mHeight` is the layer's default height
    fn font_line_height(&self) -> i32 {
        (self.font_ascent() + 4).max(12)
    }

    /// The baseline offset a wrapped-text box adds to its top.
    /// // ref: Graphics.cpp:1206 -- `ascent - ascentPadding`
    fn wrapped_text_offset(&self) -> i32 {
        self.font_ascent() - self.font_ascent_padding()
    }
}

/// A node in the widget tree.
///
/// Every hook has a default that does nothing, so a concrete widget overrides
/// only what it needs — the same ergonomics the C++ gets from empty virtuals.
pub trait Widget {
    /// Rect relative to the parent. // ref: Widget::mX/mY/mWidth/mHeight
    fn bounds(&self) -> Rect;
    fn set_bounds(&mut self, rect: Rect);

    /// `false` hides the widget and removes it from hit testing.
    fn visible(&self) -> bool {
        true
    }

    /// `true` blocks events from reaching widgets behind this one even when
    /// the point misses it (modal dialogs).
    fn is_modal(&self) -> bool {
        false
    }

    /// Draw this widget (no children). `origin` is this widget's absolute
    /// top-left, so children can be offset from it.
    fn draw(&self, _canvas: &mut dyn Canvas, _origin: (i32, i32)) {}

    /// Handle an event whose position is already relative to this widget.
    fn on_event(&mut self, _event: &UiEvent) -> Outcome {
        Outcome::Ignored
    }

    /// Advance one frame.
    fn update(&mut self) {}

    /// Children, in back-to-front order.
    fn children_mut(&mut self) -> Option<&mut Vec<Box<dyn Widget>>> {
        None
    }

    fn children(&self) -> Option<&Vec<Box<dyn Widget>>> {
        None
    }
}

fn offset_point(event: &UiEvent, dx: i32, dy: i32) -> UiEvent {
    match event {
        UiEvent::MouseMove { x, y } => UiEvent::MouseMove {
            x: x - dx,
            y: y - dy,
        },
        UiEvent::MouseDown {
            x,
            y,
            button,
            clicks,
        } => UiEvent::MouseDown {
            x: x - dx,
            y: y - dy,
            button: *button,
            clicks: *clicks,
        },
        UiEvent::MouseUp {
            x,
            y,
            button,
            clicks,
        } => UiEvent::MouseUp {
            x: x - dx,
            y: y - dy,
            button: *button,
            clicks: *clicks,
        },
        UiEvent::MouseDrag { x, y } => UiEvent::MouseDrag {
            x: x - dx,
            y: y - dy,
        },
        other => other.clone(),
    }
}

/// `true` when `(x, y)` lies inside `rect` (half-open, like the C++ `Contains`).
pub fn rect_contains(rect: Rect, x: i32, y: i32) -> bool {
    x >= rect.x && y >= rect.y && x < rect.x + rect.width && y < rect.y + rect.height
}

/// Offer `event` (absolute coordinates) to the tree rooted at `widget`.
///
/// Children are tried front-to-back before the widget itself, which is what
/// makes a button on top of a panel receive the click.
/// // ref: WidgetContainer::GetWidgetAtHelper + WidgetManager dispatch
///
/// `event` is in **absolute screen coordinates**. This function converts to
/// each widget's own space as it descends, so callers always pass absolute
/// positions — the same thing the C++ `WidgetManager` does before walking the
/// tree it owns.
pub fn dispatch(root: &mut dyn Widget, event: &UiEvent) -> Outcome {
    // The root's own rect is in screen space, so its origin is its position —
    // the same convention the C++ uses for a top-level WidgetContainer.
    let bounds = root.bounds();
    dispatch_in(root, event, (bounds.x, bounds.y))
}

/// `origin` is the absolute position of `widget`'s top-left corner.
fn dispatch_in(widget: &mut dyn Widget, event: &UiEvent, origin: (i32, i32)) -> Outcome {
    if !widget.visible() {
        return Outcome::Ignored;
    }
    let bounds = widget.bounds();
    // `origin` already includes this widget's own offset, so subtracting it
    // yields coordinates in this widget's frame. Children are positioned in
    // that same frame, which is what the hit test below relies on.
    // offset_point subtracts (dx, dy), so pass the origin itself
    let local = offset_point(event, origin.0, origin.1);

    // children first, front to back; a child is hit when the point is inside
    // its rect, expressed in this widget's frame
    if let Some(children) = widget.children_mut() {
        for child in children.iter_mut().rev() {
            if !child.visible() {
                continue;
            }
            let child_bounds = child.bounds();
            let hit = match local.position() {
                Some((x, y)) => rect_contains(child_bounds, x, y),
                // keyboard / wheel travel to every child in turn
                None => true,
            };
            if !hit && !child.is_modal() {
                continue;
            }
            let child_origin = (origin.0 + child_bounds.x, origin.1 + child_bounds.y);
            if dispatch_in(child.as_mut(), event, child_origin) == Outcome::Consumed {
                return Outcome::Consumed;
            }
        }
    }

    let inside = match local.position() {
        Some((x, y)) => rect_contains(Rect::new(0, 0, bounds.width, bounds.height), x, y),
        // a positioned event that misses this widget, or a key event with no
        // position: only offer it to widgets that own the point
        None => true,
    };
    if inside {
        return widget.on_event(&local);
    }
    Outcome::Ignored
}

/// Update the tree depth-first, parents first.
pub fn update_tree(widget: &mut dyn Widget) {
    widget.update();
    if let Some(children) = widget.children_mut() {
        for child in children.iter_mut() {
            update_tree(child.as_mut());
        }
    }
}

/// Draw the tree depth-first, parents before children (children paint on top).
pub fn draw_tree(widget: &dyn Widget, canvas: &mut dyn Canvas, parent_origin: (i32, i32)) {
    if !widget.visible() {
        return;
    }
    let bounds = widget.bounds();
    let origin = (parent_origin.0 + bounds.x, parent_origin.1 + bounds.y);
    widget.draw(canvas, origin);
    if let Some(children) = widget.children() {
        for child in children.iter() {
            draw_tree(child.as_ref(), canvas, origin);
        }
    }
}
