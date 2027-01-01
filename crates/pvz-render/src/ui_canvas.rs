//! The `pvz-ui` canvas backed by `pvz-render` draw lists.
//!
//! `pvz-ui` speaks in resource ids and canvas pixels; `pvz-render` speaks in
//! sprite indices, normalised device coordinates and texture UVs. This module is
//! the only place that bridges the two, so neither crate has to know about the
//! other (AGENTS.md 3: `ui -> {core, asset}`, never `ui -> render`).
//!
//! Bitmap text goes through the same path: a glyph is a source rectangle of the
//! font's image, exactly like `ImageFont::DrawStringEx` turns it into a
//! `DrawImage(image, x, y, srcRect)` call (ImageFont.cpp:1500-1604).

use pvz_asset::font::ImageFontDef;
use pvz_core::enums::{SeedType, ZombieType};
use pvz_core::rect::Rect;
use pvz_ui::widget::Canvas;

use crate::{push_image, push_image_cel, push_image_rect, Canvas as Projection, RenderList};

/// Resolves a resource id to a registered sprite index.
pub type SpriteLookup<'a> = &'a dyn Fn(&str) -> Option<u32>;

/// Resolves a plant's seed portrait: (seed, x, y, scale) -> draw commands.
pub type PortraitHook<'a> =
    &'a dyn Fn(SeedType, f32, f32, f32) -> Option<Vec<pvz_reanim::DrawCommand>>;
/// Resolves the almanac's showcase plant: (seed, x, y) -> draw commands.
pub type PlantShowcaseHook<'a> =
    &'a dyn Fn(SeedType, f32, f32) -> Option<Vec<pvz_reanim::DrawCommand>>;
/// Resolves the almanac's showcase zombie: (type, x, y, offset, shadow).
pub type ZombieShowcaseHook<'a> =
    &'a dyn Fn(ZombieType, f32, f32, (f32, f32), bool) -> Option<Vec<pvz_reanim::DrawCommand>>;
/// Resolves one almanac zombie thumbnail: (type, x, y, tint, alpha).
pub type ZombieThumbnailHook<'a> =
    &'a dyn Fn(ZombieType, i32, i32, [f32; 3], f32) -> Option<Vec<pvz_reanim::DrawCommand>>;

/// Everything the canvas needs to turn a widget draw into quads.
pub struct RenderCanvas<'a> {
    pub list: &'a mut RenderList,
    pub canvas: Projection,
    pub sprite_of: SpriteLookup<'a>,
    /// id -> (image width, image height) for the images already decoded
    pub sizes: &'a dyn Fn(&str) -> Option<(u32, u32)>,
    /// font name -> parsed bitmap font
    pub fonts: &'a dyn Fn(&str) -> Option<&'a ImageFontDef>,
    /// the font `draw_text` uses right now
    pub font: Option<String>,
    /// Resolves a plant's seed portrait: (seed, x, y, scale) -> draw commands.
    ///
    /// // ref: `Plant::DrawSeedType` (Plant.cpp:4099-4180) -- the packet portrait
    /// is the plant's own reanimation. The renderer cannot load reanimations
    /// (that is the app's asset store), so the app installs this hook.
    pub portrait: Option<PortraitHook<'a>>,
    /// Resolves the almanac's showcase plant (seed, x, y) -> draw commands.
    /// // ref: AlmanacDialog::DrawPlants -> `mPlant->Draw()`
    pub plant_showcase: Option<PlantShowcaseHook<'a>>,
    /// Resolves the almanac's showcase zombie (type, x, y, offset, shadow) ->
    /// draw commands. // ref: AlmanacDialog::DrawZombies 438-458
    pub zombie_showcase: Option<ZombieShowcaseHook<'a>>,
    /// Resolves one almanac zombie thumbnail -> draw commands.
    /// // ref: ReanimatorCache::DrawCachedZombie
    pub zombie_thumbnail: Option<ZombieThumbnailHook<'a>>,
    /// an optional clip rectangle in canvas pixels (absolute)
    pub clip: Option<Rect>,
    /// the colour of the last `fill_rect`, kept for glyph tinting parity
    pub last_color: u32,
}

impl<'a> RenderCanvas<'a> {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        list: &'a mut RenderList,
        canvas: Projection,
        sprite_of: SpriteLookup<'a>,
        sizes: &'a dyn Fn(&str) -> Option<(u32, u32)>,
        fonts: &'a dyn Fn(&str) -> Option<&'a ImageFontDef>,
    ) -> Self {
        // every RenderCanvas starts unclipped, like a fresh Graphics copy
        list.clip = None;
        Self {
            list,
            canvas,
            sprite_of,
            sizes,
            fonts,
            font: None,
            portrait: None,
            plant_showcase: None,
            zombie_showcase: None,
            zombie_thumbnail: None,
            clip: None,
            last_color: 0xFFFF_FFFF,
        }
    }

    /// Push one image quad, honouring the active clip.
    /// The current font's first layer, if a font is set and known.
    fn font_layer(&self) -> Option<&pvz_asset::font::FontLayer> {
        let font_name = self.font.as_ref()?;
        (self.fonts)(font_name)?.layers.first()
    }

    /// One whole image stretched into (`x`, `y`, `w`, `h`), tinted.
    // ref: Graphics::DrawImage(image, x, y, w, h)
    #[allow(clippy::too_many_arguments)]
    fn stretched_quad(
        &mut self,
        image: &str,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        tint: [f32; 3],
        alpha: f32,
    ) {
        let Some(sprite) = (self.sprite_of)(image) else {
            return;
        };
        let Some((width, height)) = (self.sizes)(image) else {
            return;
        };
        if w <= 0 || h <= 0 || width == 0 || height == 0 {
            return;
        }
        let dest = [
            (x as f32, y as f32),
            (x as f32 + w as f32, y as f32 + h as f32),
        ];
        let src = [(0.0, 0.0), (width as f32, height as f32)];
        let quad = crate::quad_from_rects(dest, src, (width, height));
        let quad = crate::Quad {
            corners: quad.corners.map(|(cx, cy)| {
                let ndc = self.canvas.to_ndc(cx, cy);
                (ndc[0], ndc[1])
            }),
            uv: quad.uv,
        };
        self.list
            .push_tinted(sprite, quad, alpha, tint, crate::DrawMode::Normal);
    }

    fn image_quad(
        &mut self,
        id: &str,
        x: i32,
        y: i32,
        source: Option<Rect>,
        tint: [f32; 3],
        alpha: f32,
    ) {
        let Some(sprite) = (self.sprite_of)(id) else {
            return;
        };
        let (left, top) = (x as f32, y as f32);
        let (width, height) = match source {
            Some(src) => (src.width as f32, src.height as f32),
            None => match (self.sizes)(id) {
                Some((w, h)) => (w as f32, h as f32),
                None => return,
            },
        };
        // clip in canvas pixels: shrink the destination and the source together
        let (left, top, width, height, source) = match self.clip {
            Some(clip) => {
                let x0 = (left.max(clip.x as f32)).min(left + width);
                let y0 = (top.max(clip.y as f32)).min(top + height);
                let x1 = (left + width).min((clip.x + clip.width) as f32);
                let y1 = (top + height).min((clip.y + clip.height) as f32);
                if x1 <= x0 || y1 <= y0 {
                    return;
                }
                let src = source.unwrap_or(Rect::new(0, 0, width as i32, height as i32));
                let dx = x0 - left;
                let dy = y0 - top;
                (
                    x0,
                    y0,
                    x1 - x0,
                    y1 - y0,
                    Some(Rect::new(
                        src.x + dx as i32,
                        src.y + dy as i32,
                        (x1 - x0) as i32,
                        (y1 - y0) as i32,
                    )),
                )
            }
            None => (left, top, width, height, source),
        };
        let _ = (width, height);
        match source {
            Some(src) => push_image_rect(
                self.list,
                sprite,
                &self.canvas,
                left,
                top,
                [src.x, src.y, src.width, src.height],
                tint,
                alpha,
            ),
            None => push_image(self.list, sprite, &self.canvas, left, top, tint, alpha),
        }
    }

    /// Push a reanimation command list as quads. `tint` multiplies the
    /// command's own tint and `alpha` its alpha (the silhouette colorize of
    /// the almanac thumbnail feeds black at 40/255).
    fn push_reanim_commands(
        &mut self,
        commands: &[pvz_reanim::DrawCommand],
        tint: [f32; 3],
        alpha: f32,
    ) {
        for command in commands {
            let Some(image_id) = &command.image else {
                continue;
            };
            let Some(sprite_index) = (self.sprite_of)(image_id) else {
                continue;
            };
            let Some(sprite) = self.list.sprites.get(sprite_index as usize) else {
                continue;
            };
            let Some(uv) = sprite.cel_uv(command.image_frame) else {
                continue;
            };
            let cel = sprite.cel_size();
            let quad = crate::quad_from_matrix(&command.matrix, cel, uv);
            let quad = crate::Quad {
                corners: quad.corners.map(|(cx, cy)| {
                    let ndc = self.canvas.to_ndc(cx, cy);
                    (ndc[0], ndc[1])
                }),
                uv: quad.uv,
            };
            // the packet tint multiplies the reanimation's own colour
            let colour = [
                command.tint[0] * tint[0],
                command.tint[1] * tint[1],
                command.tint[2] * tint[2],
            ];
            self.list.push_tinted(
                sprite_index,
                quad,
                command.alpha * alpha,
                colour,
                crate::DrawMode::Normal,
            );
        }
    }
}

impl Canvas for RenderCanvas<'_> {
    fn fill_rect(&mut self, rect: Rect, color: u32) {
        self.last_color = color;
        // ref: Graphics::FillRect -- a fill samples no texture, so it becomes a
        // solid batch. Borrowing IMAGE_BLANK for the purpose does not work: that
        // image ships as a fully transparent alpha mask.
        let (r, g, b, a) = unpack_argb(color);
        let clip = self
            .clip
            .unwrap_or(Rect::new(i32::MIN / 2, i32::MIN / 2, i32::MAX, i32::MAX));
        let x0 = rect.x.max(clip.x);
        let y0 = rect.y.max(clip.y);
        let x1 = (rect.x + rect.width).min(clip.x + clip.width);
        let y1 = (rect.y + rect.height).min(clip.y + clip.height);
        if x1 <= x0 || y1 <= y0 {
            return;
        }
        let quad = crate::quad_from_rects(
            [(x0 as f32, y0 as f32), (x1 as f32, y1 as f32)],
            [(0.0, 0.0), (1.0, 1.0)],
            (1, 1),
        );
        let quad = crate::Quad {
            corners: quad.corners.map(|(x, y)| {
                let ndc = self.canvas.to_ndc(x, y);
                (ndc[0], ndc[1])
            }),
            uv: quad.uv,
        };
        self.list.push_solid(quad, a, [r, g, b]);
    }

    fn draw_text(&mut self, text: &str, x: i32, y: i32, color: u32) {
        self.last_color = color;
        let Some(font_name) = self.font.clone() else {
            return;
        };
        let Some(font) = (self.fonts)(&font_name) else {
            return;
        };
        if font.layers.is_empty() {
            return;
        }
        let (r, g, b, a) = unpack_argb(color);
        // ref: ImageFont::DrawStringEx (1431-1600) -- every active layer paints
        // its own glyph run, sorted by mBaseOrder (stable, so the file order
        // breaks ties). The shipped HouseofTerror fonts carry an Outline layer
        // plus a Main layer: painting only the first one gave the HUD's level
        // label an outline-only, hollow look. A layer has no colour of its own;
        // its tint is (color * mColorMult / 255) + mColorAdd, clamped.
        let mut layers: Vec<&pvz_asset::font::FontLayer> = font.layers.iter().collect();
        layers.sort_by_key(|layer| layer.base_order);
        for layer in layers {
            let mult = layer.color_mult;
            let add = layer.color_add;
            // (value * 255) * mult / 255 + add, kept in 0..=255 then back to
            // the 0..=1 the quad wants
            let channel = |value: f32, mult: u8, add: u8| -> f32 {
                ((value * 255.0 * mult as f32 / 255.0) + add as f32).min(255.0) / 255.0
            };
            let tint = [
                channel(r, mult[0], add[0]),
                channel(g, mult[1], add[1]),
                channel(b, mult[2], add[2]),
            ];
            let alpha = channel(a, mult[3], add[3]);
            let image = layer.image.clone();
            let mut pen_x = x;
            for ch in text.chars() {
                let Some(data) = layer.chars.get(&ch) else {
                    continue;
                };
                // ref: ImageFont.cpp:1500-1502 -- the glyph origin is
                // (pen + layerOffset.x + charOffset.x,
                //  baseline - ascent + layerOffset.y + charOffset.y).
                // The shipped fonts define no layer offset, so only the
                // character's own offset applies.
                if let Some(rect) = data.image_rect {
                    let glyph_x = pen_x + data.offset[0];
                    let glyph_y = y - layer.ascent + data.offset[1];
                    self.image_quad(
                        &image,
                        glyph_x,
                        glyph_y,
                        Some(Rect::new(rect[0], rect[1], rect[2], rect[3])),
                        tint,
                        alpha,
                    );
                }
                pen_x += data.width;
            }
        }
    }

    fn text_width(&self, text: &str) -> i32 {
        let Some(font_name) = self.font.as_ref() else {
            return text.chars().count() as i32 * 8;
        };
        match (self.fonts)(font_name) {
            Some(font) => font.string_width(text),
            None => text.chars().count() as i32 * 8,
        }
    }

    fn draw_image(&mut self, image: &str, x: i32, y: i32) {
        self.image_quad(image, x, y, None, [1.0, 1.0, 1.0], 1.0);
    }

    fn draw_image_tinted(&mut self, image: &str, x: i32, y: i32, tint: [f32; 3], alpha: f32) {
        self.image_quad(image, x, y, None, tint, alpha);
    }

    /// ref: `Graphics::SetDrawMode(DRAWMODE_ADDITIVE)` + `DrawImage` -- the
    /// button glow brightens what is already on screen instead of replacing it.
    fn draw_image_additive(&mut self, image: &str, x: i32, y: i32) {
        self.draw_image_additive_tinted(image, x, y, [1.0, 1.0, 1.0], 1.0);
    }

    /// ref: DRAWMODE_ADDITIVE + SetColorizeImages + SetColor + DrawImage
    fn draw_image_additive_tinted(
        &mut self,
        image: &str,
        x: i32,
        y: i32,
        tint: [f32; 3],
        alpha: f32,
    ) {
        let Some(sprite) = (self.sprite_of)(image) else {
            return;
        };
        let Some((width, height)) = (self.sizes)(image) else {
            return;
        };
        let dest = [
            (x as f32, y as f32),
            (x as f32 + width as f32, y as f32 + height as f32),
        ];
        let src = [(0.0, 0.0), (width as f32, height as f32)];
        let quad = crate::quad_from_rects(dest, src, (width, height));
        let quad = crate::Quad {
            corners: quad.corners.map(|(cx, cy)| {
                let ndc = self.canvas.to_ndc(cx, cy);
                (ndc[0], ndc[1])
            }),
            uv: quad.uv,
        };
        self.list
            .push_tinted(sprite, quad, alpha, tint, crate::DrawMode::Additive);
    }

    /// ref: Graphics::ClipRect / ClearClipRect -- canvas-pixel clip for all
    /// later draws. The geometry paths shrink their rects and the GPU pass
    /// scissors every quad through `RenderList::clip`, so reanimation
    /// portraits are clipped too.
    fn set_clip_rect(&mut self, clip: Option<Rect>) {
        self.clip = clip;
        self.list.clip = clip;
    }

    fn draw_image_cel(&mut self, image: &str, x: i32, y: i32, cel: i32) {
        let Some(sprite) = (self.sprite_of)(image) else {
            return;
        };
        push_image_cel(
            self.list,
            sprite,
            &self.canvas,
            x as f32,
            y as f32,
            cel,
            [1.0, 1.0, 1.0],
            1.0,
        );
    }

    fn draw_image_cel_clipped(
        &mut self,
        image: &str,
        x: i32,
        y: i32,
        cel: i32,
        clip: Rect,
        tint: [f32; 3],
    ) {
        let Some(sprite) = (self.sprite_of)(image) else {
            return;
        };
        // the clipped cel: take the cel's own size, intersect with the clip
        let Some(sprite_ref) = self.list.sprites.get(sprite as usize) else {
            return;
        };
        let (cel_w, cel_h) = sprite_ref.cel_size();
        if cel_w <= 0.0 || cel_h <= 0.0 {
            return;
        }
        let cols = sprite_ref.cols as i32;
        let col = cel.rem_euclid(cols.max(1));
        let row = cel.div_euclid(cols.max(1));
        let src_x = col as f32 * cel_w;
        let src_y = row as f32 * cel_h;
        // The clip rect is absolute, so intersect it with the cel's own rect
        // **on both axes**: the recharge shade is a height (Sexy::ClipRect with
        // SEED_PACKET_WIDTH x aDarknessHeight, SeedPacket.cpp:552-556). Taking
        // only the width kept the shade at full card height for the whole
        // recharge, so the packet never showed how much cooldown was left.
        let left = (clip.x - x).max(0) as f32;
        let top = (clip.y - y).max(0) as f32;
        let right = ((clip.x + clip.width - x) as f32).min(cel_w);
        let bottom = ((clip.y + clip.height - y) as f32).min(cel_h);
        if right <= left || bottom <= top {
            return;
        }
        push_image_rect(
            self.list,
            sprite,
            &self.canvas,
            x as f32 + left,
            y as f32 + top,
            [
                (src_x + left) as i32,
                (src_y + top) as i32,
                (right - left) as i32,
                (bottom - top) as i32,
            ],
            tint,
            1.0,
        );
    }

    fn draw_image_rect(&mut self, image: &str, x: i32, y: i32, src: Rect) {
        self.image_quad(image, x, y, Some(src), [1.0, 1.0, 1.0], 1.0);
    }

    /// ref: Image::GetCelWidth / GetCelHeight -- the texture size divided by
    /// the grid the resource manifest declares.
    fn image_cel_size(&self, image: &str) -> Option<(i32, i32)> {
        let sprite = (self.sprite_of)(image)?;
        let sprite = self.list.sprites.get(sprite as usize)?;
        let (width, height) = sprite.cel_size();
        // the list's sprite table is a snapshot taken before the draw, so an
        // image decoded on this very frame still reads 0x0; callers must fall
        // back to the shipped grid rather than divide by it
        if width > 0.0 && height > 0.0 {
            Some((width as i32, height as i32))
        } else {
            None
        }
    }

    /// ref: `Graphics::DrawImage(image, x, y, w, h)` -- the whole image
    /// stretched into the destination rectangle.
    fn draw_image_scaled(&mut self, image: &str, x: i32, y: i32, w: i32, h: i32) {
        self.stretched_quad(image, x, y, w, h, [1.0, 1.0, 1.0], 1.0);
    }

    /// The colourized form of the stretched draw.
    // ref: Graphics::SetColorizeImages(true) + DrawImage(image, x, y, w, h)
    fn draw_image_scaled_tinted(
        &mut self,
        image: &str,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        tint: [f32; 3],
        alpha: f32,
    ) {
        self.stretched_quad(image, x, y, w, h, tint, alpha);
    }

    fn draw_image_cel_scaled(
        &mut self,
        image: &str,
        x: f32,
        y: f32,
        cel: i32,
        scale_x: f32,
        scale_y: f32,
        tint: [f32; 3],
    ) {
        let Some(sprite) = (self.sprite_of)(image) else {
            return;
        };
        let s = &self.list.sprites[sprite as usize];
        let Some(uv) = s.cel_uv(cel) else {
            return;
        };
        let (cel_w, cel_h) = s.cel_size();
        let dest = [(x, y), (x + cel_w * scale_x, y + cel_h * scale_y)];
        let src = [
            (uv.u0 * s.width as f32, uv.v0 * s.height as f32),
            (uv.u1 * s.width as f32, uv.v1 * s.height as f32),
        ];
        let quad = crate::quad_from_rects(dest, src, (s.width, s.height));
        let quad = crate::Quad {
            corners: quad.corners.map(|(cx, cy)| {
                let ndc = self.canvas.to_ndc(cx, cy);
                (ndc[0], ndc[1])
            }),
            uv: quad.uv,
        };
        self.list
            .push_tinted(sprite, quad, 1.0, tint, crate::DrawMode::Normal);
    }

    /// ref: PvzpDrawImageCelCenterScaledF -- centred, scaled cel.
    fn draw_image_cel_centered(&mut self, image: &str, cx: f32, cy: f32, cel: i32, scale: f32) {
        let Some(sprite) = (self.sprite_of)(image) else {
            return;
        };
        let s = &self.list.sprites[sprite as usize];
        let Some(uv) = s.cel_uv(cel) else {
            return;
        };
        let (cel_w, cel_h) = s.cel_size();
        let w = cel_w * scale;
        let h = cel_h * scale;
        let dest = [(cx - w * 0.5, cy - h * 0.5), (cx + w * 0.5, cy + h * 0.5)];
        let src = [
            (uv.u0 * s.width as f32, uv.v0 * s.height as f32),
            (uv.u1 * s.width as f32, uv.v1 * s.height as f32),
        ];
        let quad = crate::quad_from_rects(dest, src, (s.width, s.height));
        let quad = crate::Quad {
            corners: quad.corners.map(|(px, py)| {
                let ndc = self.canvas.to_ndc(px, py);
                (ndc[0], ndc[1])
            }),
            uv: quad.uv,
        };
        self.list
            .push_tinted(sprite, quad, 1.0, [1.0, 1.0, 1.0], crate::DrawMode::Normal);
    }

    fn draw_image_rotated(&mut self, image: &str, x: f32, y: f32, rotation: f32, scale: f32) {
        let Some(sprite) = (self.sprite_of)(image) else {
            return;
        };
        // The C++ blits through PvzpScaleRotateTransformMatrix + BltMatrix: the
        // local cel corners start at (-w/2, -h/2), so the rotation pivots on
        // the sprite centre (GLInterface.cpp:993-998 `center`). Build that
        // matrix here and reuse the reanimation path's quad projection.
        // `sin_cos` yields (sin, cos): taking it the other way round built
        // [[sin, cos], [-cos, sin]] instead of the C++'s
        // [[cos, sin], [-sin, cos]], turning every rotated blit a quarter turn
        // off -- the title screen's sod roll sat on its side.
        let (sin, cos) = rotation.sin_cos();
        // ref: PvzpScaleRotateTransformMatrix (PvzpCommon.cpp:617-628) -- the
        // rotation/scale about the origin, positioned at (x, y)
        let rotate = pvz_reanim::Matrix3 {
            m00: cos * scale,
            m10: -sin * scale,
            m20: 0.0,
            m01: sin * scale,
            m11: cos * scale,
            m21: 0.0,
            m02: x,
            m12: y,
            m22: 1.0,
        };
        let sprite_ref = &self.list.sprites[sprite as usize];
        let uv = match sprite_ref.cel_uv(0) {
            Some(uv) => uv,
            None => return,
        };
        let (cel_w, cel_h) = sprite_ref.cel_size();
        // quad_from_matrix walks the cel's corners from (0, 0) to (w, h); the
        // rotated blit pivots on the sprite centre (GLInterface.cpp:993-998),
        // so pre-translate the local corners by (-w/2, -h/2)
        let centre = pvz_reanim::Matrix3::translation(-cel_w / 2.0, -cel_h / 2.0);
        let matrix = pvz_reanim::Matrix3::multiply(&rotate, &centre);
        let quad = crate::quad_from_matrix(&matrix, (cel_w, cel_h), uv);
        let quad = crate::Quad {
            corners: quad.corners.map(|(cx, cy)| {
                let ndc = self.canvas.to_ndc(cx, cy);
                (ndc[0], ndc[1])
            }),
            uv: quad.uv,
        };
        self.list
            .push_tinted(sprite, quad, 1.0, [1.0, 1.0, 1.0], crate::DrawMode::Normal);
    }

    /// Draw one plant's seed portrait from its reanimation.
    ///
    /// // ref: SeedPacket.cpp:277-283 -> Plant::DrawSeedType (4099-4180) ->
    /// `ReanimatorCache::DrawCachedPlant`. The C++ caches a pre-rendered sprite
    /// per (seed, variation); the port draws the live reanimation through the
    /// `portrait` hook the app installs, which keeps the art identical to the
    /// one the plant draws on the lawn.
    fn draw_seed_portrait(&mut self, seed: SeedType, x: f32, y: f32, scale: f32, tint: [f32; 3]) {
        let Some(portrait) = self.portrait else {
            return;
        };
        let Some(commands) = portrait(seed, x, y, scale) else {
            return;
        };
        self.push_reanim_commands(&commands, tint, 1.0);
    }

    /// Draw the almanac's live showcase plant. // ref: mPlant->Draw()
    fn draw_plant_showcase(&mut self, seed: SeedType, x: f32, y: f32) {
        let Some(hook) = self.plant_showcase else {
            return;
        };
        let Some(commands) = hook(seed, x, y) else {
            return;
        };
        self.push_reanim_commands(&commands, [1.0, 1.0, 1.0], 1.0);
    }

    /// Draw the almanac's live showcase zombie. // ref: mZombie->Draw()
    fn draw_zombie_showcase(
        &mut self,
        zombie: ZombieType,
        x: f32,
        y: f32,
        offset: (f32, f32),
        shadow: bool,
    ) {
        let Some(hook) = self.zombie_showcase else {
            return;
        };
        let Some(commands) = hook(zombie, x, y, offset, shadow) else {
            return;
        };
        self.push_reanim_commands(&commands, [1.0, 1.0, 1.0], 1.0);
    }

    /// Draw one almanac zombie thumbnail.
    /// // ref: ReanimatorCache::DrawCachedZombie (ReanimationLawn.cpp:410-417)
    fn draw_zombie_thumbnail(
        &mut self,
        zombie: ZombieType,
        x: i32,
        y: i32,
        clip: Rect,
        tint: [f32; 3],
        alpha: f32,
    ) {
        let Some(hook) = self.zombie_thumbnail else {
            return;
        };
        let Some(commands) = hook(zombie, x, y, tint, alpha) else {
            return;
        };
        // ref: AlmanacDialog.cpp:386 -- the thumbnail is clipped to the 72x72
        // window; batches capture the active clip at push time
        let previous = self.list.clip;
        self.list.clip = Some(match previous {
            Some(active) => intersect_rect(active, clip),
            None => clip,
        });
        // the silhouette/colorize pair multiplies every command's tint
        self.push_reanim_commands(&commands, tint, alpha);
        self.list.clip = previous;
    }

    /// ref: SeedPacket.cpp:558-561 -- the recharge shade redraws the portrait
    /// inside the card clip. Reanimation quads cannot be shrunk geometrically,
    /// so they are pushed under the intersection of the active clip and `clip`
    /// and the GPU pass turns that into a scissor rect.
    fn draw_seed_portrait_clipped(
        &mut self,
        seed: SeedType,
        x: f32,
        y: f32,
        scale: f32,
        tint: [f32; 3],
        clip: Rect,
    ) {
        let previous = self.list.clip;
        self.list.clip = Some(match previous {
            Some(active) => intersect_rect(active, clip),
            None => clip,
        });
        self.draw_seed_portrait(seed, x, y, scale, tint);
        self.list.clip = previous;
    }

    fn set_font(&mut self, font: Option<&str>) {
        self.font = font.map(|name| name.to_string());
    }

    /// ref: Font::GetAscent -- the wrapped-text helpers add this to a box's
    /// top to reach the first baseline (Graphics.cpp:1206).
    fn font_ascent(&self) -> i32 {
        self.font_layer().map(|layer| layer.ascent).unwrap_or(0)
    }

    /// ref: Font::GetAscentPadding
    fn font_ascent_padding(&self) -> i32 {
        self.font_layer()
            .map(|layer| layer.ascent_padding)
            .unwrap_or(0)
    }

    /// ref: Font::GetLineSpacing -- `mHeight + mLineSpacingOffset`
    fn font_line_height(&self) -> i32 {
        self.font_layer()
            .map(|layer| layer.default_height)
            .unwrap_or(12)
    }
}

/// Intersect two canvas-pixel rects (an empty result keeps zero width/height).
fn intersect_rect(a: Rect, b: Rect) -> Rect {
    let x0 = a.x.max(b.x);
    let y0 = a.y.max(b.y);
    let x1 = (a.x + a.width).min(b.x + b.width);
    let y1 = (a.y + a.height).min(b.y + b.height);
    Rect::new(x0, y0, (x1 - x0).max(0), (y1 - y0).max(0))
}

/// Split 0xAARRGGBB into (r, g, b, a) in 0..=1.
pub fn unpack_argb(color: u32) -> (f32, f32, f32, f32) {
    let a = ((color >> 24) & 0xFF) as f32 / 255.0;
    let r = ((color >> 16) & 0xFF) as f32 / 255.0;
    let g = ((color >> 8) & 0xFF) as f32 / 255.0;
    let b = (color & 0xFF) as f32 / 255.0;
    (r, g, b, a)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Sprite;
    use pvz_asset::font::CharData;

    /// A rotated blit with no rotation must sit upright: the 100x40 cel keeps
    /// its corners at (+-50, +-20) around the position it was given. The old
    /// `(cos, sin)` destructuring of `sin_cos()` turned it a quarter turn.
    #[test]
    fn an_unrotated_blit_sits_upright() {
        let mut list = RenderList::new();
        list.add_sprite(Sprite::new("IMAGE_REANIM_SODROLLCAP", 100, 40));
        let canvas = Projection::new(800, 600);
        let sprite_of = |id: &str| (id == "IMAGE_REANIM_SODROLLCAP").then_some(0u32);
        let sizes = |_: &str| Some((100, 40));
        let fonts = |_: &str| None;
        let mut rc = RenderCanvas::new(&mut list, canvas, &sprite_of, &sizes, &fonts);
        rc.draw_image_rotated("IMAGE_REANIM_SODROLLCAP", 200.0, 150.0, 0.0, 1.0);
        assert_eq!(list.quad_count(), 1);
        let quad = list.batches[0].quads[0].quad;
        // corners are BL, BR, TR, TL
        let bl = canvas.to_ndc(150.0, 170.0);
        let tr = canvas.to_ndc(250.0, 130.0);
        assert!((quad.corners[0].0 - bl[0]).abs() < 1e-6, "BL");
        assert!((quad.corners[0].1 - bl[1]).abs() < 1e-6, "BL");
        assert!((quad.corners[2].0 - tr[0]).abs() < 1e-6, "TR");
        assert!((quad.corners[2].1 - tr[1]).abs() < 1e-6, "TR");
    }

    /// +90 degrees is a counter-clockwise turn on this y-down canvas, matching
    /// `PvzpScaleRotateTransformMatrix`: the 100x40 cel becomes 40 wide and 100
    /// tall, and its top-left corner lands at the bottom-left of the centre.
    #[test]
    fn a_positive_rotation_turns_counter_clockwise() {
        let mut list = RenderList::new();
        list.add_sprite(Sprite::new("IMAGE_REANIM_SODROLLCAP", 100, 40));
        let canvas = Projection::new(800, 600);
        let sprite_of = |id: &str| (id == "IMAGE_REANIM_SODROLLCAP").then_some(0u32);
        let sizes = |_: &str| Some((100, 40));
        let fonts = |_: &str| None;
        let mut rc = RenderCanvas::new(&mut list, canvas, &sprite_of, &sizes, &fonts);
        rc.draw_image_rotated(
            "IMAGE_REANIM_SODROLLCAP",
            200.0,
            150.0,
            std::f32::consts::FRAC_PI_2,
            1.0,
        );
        assert_eq!(list.quad_count(), 1);
        let quad = list.batches[0].quads[0].quad;
        // corners are BL, BR, TR, TL; the original top-left ends up at
        // centre + (-20, +50)
        let tl = canvas.to_ndc(180.0, 200.0);
        let br = canvas.to_ndc(220.0, 100.0);
        assert!((quad.corners[3].0 - tl[0]).abs() < 1e-6, "TL");
        assert!((quad.corners[3].1 - tl[1]).abs() < 1e-6, "TL");
        assert!((quad.corners[1].0 - br[0]).abs() < 1e-6, "BR");
        assert!((quad.corners[1].1 - br[1]).abs() < 1e-6, "BR");
    }

    fn font() -> ImageFontDef {
        let mut def = ImageFontDef::default();
        let mut layer = pvz_asset::font::FontLayer {
            name: "Main".into(),
            image: "FONT_IMG".into(),
            ascent: 10,
            ascent_padding: 1,
            ..Default::default()
        };
        layer.chars.insert(
            'A',
            CharData {
                width: 6,
                image_rect: Some([0, 0, 5, 9]),
                offset: [0, 0],
            },
        );
        layer.chars.insert(
            'B',
            CharData {
                width: 7,
                image_rect: Some([5, 0, 6, 9]),
                offset: [1, 2],
            },
        );
        def.layers.push(layer);
        def
    }

    fn setup() -> RenderList {
        let mut list = RenderList::new();
        list.add_sprite(Sprite::new("IMAGE_BLANK", 1, 1));
        list.add_sprite(Sprite::new("IMAGE_TITLESCREEN", 800, 600));
        list.add_sprite(Sprite::new("FONT_IMG", 64, 16));
        list
    }

    #[test]
    fn an_image_draws_one_quad_at_the_requested_place() {
        let mut list = setup();
        let canvas = Projection::new(800, 600);
        let sprite_of = |id: &str| match id {
            "IMAGE_TITLESCREEN" => Some(1u32),
            _ => None,
        };
        let sizes = |id: &str| (id == "IMAGE_TITLESCREEN").then_some((800, 600));
        let fonts = |_: &str| None;
        let mut rc = RenderCanvas::new(&mut list, canvas, &sprite_of, &sizes, &fonts);
        rc.draw_image("IMAGE_TITLESCREEN", 0, 0);
        assert_eq!(list.quad_count(), 1);
        assert_eq!(list.batches[0].sprite, Some(1));
    }

    #[test]
    fn a_fill_rect_becomes_a_solid_batch_with_the_colour() {
        let mut list = setup();
        let canvas = Projection::new(800, 600);
        let sprite_of = |_: &str| None;
        let sizes = |_: &str| None;
        let fonts = |_: &str| None;
        let mut rc = RenderCanvas::new(&mut list, canvas, &sprite_of, &sizes, &fonts);
        rc.fill_rect(Rect::new(10, 20, 100, 50), 0xFF_80_40_20);
        assert_eq!(list.quad_count(), 1);
        // ref: Graphics::FillRect -- no texture is sampled at all
        assert_eq!(list.batches[0].sprite, None, "a fill needs no texture");
        let quad = list.batches[0].quads[0];
        let (r, g, b, a) = unpack_argb(0xFF_80_40_20);
        assert!((quad.alpha - a).abs() < 1e-6);
        assert_eq!(quad.tint, [r, g, b]);
    }

    #[test]
    fn text_draws_one_glyph_quad_per_character_with_its_advance() {
        let mut list = setup();
        let canvas = Projection::new(800, 600);
        let f = font();
        let sprite_of = |id: &str| (id == "FONT_IMG").then_some(2u32);
        let sizes = |_: &str| Some((64, 16));
        let fonts = |name: &str| (name == "FONT_MAIN").then_some(&f);
        let mut rc = RenderCanvas::new(&mut list, canvas, &sprite_of, &sizes, &fonts);
        rc.set_font(Some("FONT_MAIN"));
        assert_eq!(rc.text_width("AB"), 13);
        rc.draw_text("AB", 100, 100, 0xFFFF_FFFF);
        assert_eq!(list.quad_count(), 2, "one quad per glyph");
    }

    #[test]
    fn a_glyph_sits_on_the_baseline_minus_the_ascent() {
        let mut list = setup();
        let canvas = Projection::new(800, 600);
        let f = font();
        let sprite_of = |id: &str| (id == "FONT_IMG").then_some(2u32);
        let sizes = |_: &str| Some((64, 16));
        let fonts = |name: &str| (name == "FONT_MAIN").then_some(&f);
        let mut rc = RenderCanvas::new(&mut list, canvas, &sprite_of, &sizes, &fonts);
        rc.set_font(Some("FONT_MAIN"));
        // 'A' has a 5x9 rect at (0,0) and no offset; ascent is 10
        rc.draw_text("A", 40, 100, 0xFFFF_FFFF);
        let quad = list.batches[0].quads[0].quad;
        // top-left of the glyph is (40, 100 - 10) in canvas pixels
        let top_left = canvas.to_ndc(40.0, 90.0);
        assert!((quad.corners[3].0 - top_left[0]).abs() < 1e-6);
        assert!((quad.corners[3].1 - top_left[1]).abs() < 1e-6);
        // and it is 5x9 pixels (corners are BL, BR, TR, TL)
        let bottom_right = canvas.to_ndc(45.0, 99.0);
        assert!((quad.corners[1].0 - bottom_right[0]).abs() < 1e-6);
        assert!((quad.corners[1].1 - bottom_right[1]).abs() < 1e-6);
    }

    #[test]
    fn a_clipped_draw_shrinks_the_destination_and_the_source() {
        let mut list = setup();
        let canvas = Projection::new(800, 600);
        let sprite_of = |id: &str| (id == "IMAGE_TITLESCREEN").then_some(1u32);
        let sizes = |_: &str| Some((800, 600));
        let fonts = |_: &str| None;
        let mut rc = RenderCanvas::new(&mut list, canvas, &sprite_of, &sizes, &fonts);
        rc.clip = Some(Rect::new(100, 0, 200, 600));
        rc.draw_image("IMAGE_TITLESCREEN", 0, 0);
        assert_eq!(list.quad_count(), 1);
        let uv = list.batches[0].quads[0].quad.uv;
        // the left 100 px are clipped away, so u starts at 100/800
        assert!((uv.u0 - 0.125).abs() < 1e-6);
        assert!((uv.u1 - 0.375).abs() < 1e-6);
    }

    /// The clip's height has to shrink the quad too, not only its width.
    // ref: SeedPacket.cpp:550-562 -- the recharge shade is a height
    #[test]
    fn a_clipped_cel_honours_the_clip_height() {
        let mut list = RenderList::new();
        list.add_sprite(Sprite::new("IMAGE_SEEDS", 50, 630).with_grid(9, 1));
        let canvas = Projection::new(800, 600);
        let sprite_of = |id: &str| (id == "IMAGE_SEEDS").then_some(0u32);
        let sizes = |_: &str| Some((50, 630));
        let fonts = |_: &str| None;
        let mut rc = RenderCanvas::new(&mut list, canvas, &sprite_of, &sizes, &fonts);
        // a 20 px band over the top of the card at (10, 20)
        rc.draw_image_cel_clipped(
            "IMAGE_SEEDS",
            10,
            20,
            2,
            Rect::new(10, 20, 50, 20),
            [0.25, 0.25, 0.25],
        );
        assert_eq!(list.quad_count(), 1);
        let quad = list.batches[0].quads[0].quad;
        // corners are BL, BR, TR, TL; the band stops 20 px below the card top
        let bottom = canvas.to_ndc(10.0, 40.0);
        let top = canvas.to_ndc(60.0, 20.0);
        assert!((quad.corners[0].1 - bottom[1]).abs() < 1e-6, "BL");
        assert!((quad.corners[2].1 - top[1]).abs() < 1e-6, "TR");
        // cel 2 starts 140 px down the 630 px strip; the band samples its top 20
        assert!((quad.uv.v0 - 140.0 / 630.0).abs() < 1e-6);
        assert!((quad.uv.v1 - 160.0 / 630.0).abs() < 1e-6);
    }

    #[test]
    fn a_fully_clipped_draw_produces_nothing() {
        let mut list = setup();
        let canvas = Projection::new(800, 600);
        let sprite_of = |id: &str| (id == "IMAGE_TITLESCREEN").then_some(1u32);
        let sizes = |_: &str| Some((800, 600));
        let fonts = |_: &str| None;
        let mut rc = RenderCanvas::new(&mut list, canvas, &sprite_of, &sizes, &fonts);
        rc.clip = Some(Rect::new(2000, 2000, 10, 10));
        rc.draw_image("IMAGE_TITLESCREEN", 0, 0);
        assert_eq!(list.quad_count(), 0);
    }

    /// `set_clip_rect` tags the quads pushed under it and splits the batch when
    /// the clip changes, so the GPU can scissor each group exactly.
    #[test]
    fn set_clip_rect_tags_quads_and_splits_batches() {
        let mut list = setup();
        let canvas = Projection::new(800, 600);
        let sprite_of = |id: &str| (id == "IMAGE_TITLESCREEN").then_some(1u32);
        let sizes = |_: &str| Some((800, 600));
        let fonts = |_: &str| None;
        let mut rc = RenderCanvas::new(&mut list, canvas, &sprite_of, &sizes, &fonts);
        let clip = Rect::new(0, 0, 100, 100);
        rc.set_clip_rect(Some(clip));
        rc.draw_image("IMAGE_TITLESCREEN", 0, 0);
        rc.set_clip_rect(None);
        rc.draw_image("IMAGE_TITLESCREEN", 0, 0);
        assert_eq!(list.batches.len(), 2, "a clip change starts a new batch");
        assert_eq!(list.batches[0].clip, Some(clip));
        assert_eq!(list.batches[1].clip, None);
    }
}
