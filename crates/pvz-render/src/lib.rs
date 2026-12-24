//! PvZ-Portable Rust rewrite — `pvz-render`
//!
//! The renderer split in two, mirroring `pvz-audio`'s decision layer:
//!
//! 1. **pure geometry and state** -- [`DrawMode`], [`Sprite`], [`quad_from_matrix`],
//!    [`Batch`] and [`RenderList`]. This half turns a reanimation's
//!    [`pvz_reanim::DrawCommand`] stream into triangle batches, resolves sprite
//!    cels, and decides the blend state. It never touches wgpu, so it is fully
//!    testable without a GPU (AGENTS.md 3).
//! 2. **the GPU half** -- [`Renderer`], which owns the device/queue/pipeline and
//!    consumes a [`RenderList`]. The app creates it once the window exists.
//!
//! The C++ software rasterizer (`SWTri`, 48 functions selected by texture/alpha/
//! modulate/global-alpha/blend flags) is **not** translated (AGENTS.md 4). Its
//! behaviours collapse to GPU state:
//!
//! * `DRAWMODE_NORMAL` -> `(SrcAlpha, OneMinusSrcAlpha)`,
//! * any other draw mode -> `(SrcAlpha, One)` (additive),
//!
//! ref: GLInterface::SetDrawMode (graphics/GLInterface.cpp:1191-1197), which is
//! the pair of states the SWTri variants exist to emulate.

pub mod gpu;
pub mod ui_canvas;

pub use gpu::Renderer;
pub use ui_canvas::RenderCanvas;

use pvz_core::rect::Rect;
use pvz_reanim::Matrix3;

// =====================================================================
// Draw mode (the blend state)
// =====================================================================

/// The blend states the game uses. // ref: Graphics::DRAWMODE_* (Graphics.h)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DrawMode {
    /// ref: DRAWMODE_NORMAL -- straight alpha compositing
    #[default]
    Normal,
    /// ref: DRAWMODE_ADDITIVE -- `SrcAlpha, One`, so overlapping sprites brighten
    Additive,
}

impl DrawMode {
    /// The wgpu colour blend factors as `(src, dst)`, both for colour and alpha.
    /// // ref: GLInterface.cpp:1194 / 1196
    pub fn blend_factors(self) -> ((BlendFactor, BlendFactor), (BlendFactor, BlendFactor)) {
        match self {
            DrawMode::Normal => (
                (BlendFactor::SrcAlpha, BlendFactor::OneMinusSrcAlpha),
                (BlendFactor::One, BlendFactor::OneMinusSrcAlpha),
            ),
            DrawMode::Additive => (
                (BlendFactor::SrcAlpha, BlendFactor::One),
                (BlendFactor::One, BlendFactor::One),
            ),
        }
    }
}

/// A blend factor, kept as a plain enum so this crate has no wgpu dependency in
/// its testable half.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlendFactor {
    Zero,
    One,
    SrcAlpha,
    OneMinusSrcAlpha,
}

// =====================================================================
// Sprites and cels
// =====================================================================

/// One texture plus its sprite-sheet layout.
/// // ref: ImageRes mRows/mCols (ResourceManager)
#[derive(Debug, Clone, PartialEq)]
pub struct Sprite {
    /// The resource id the draw command names, e.g. `IMAGE_REANIM_HEAD`.
    pub id: String,
    /// Full texture size in pixels.
    pub width: u32,
    pub height: u32,
    /// Sprite-sheet grid. A cel is one cell of this grid.
    pub rows: u32,
    pub cols: u32,
    /// ref: RenderImageFlag_Repeat -- the caustic texture samples past 1.0 and
    /// repeats; every other shipped texture clamps its edge.
    pub repeat: bool,
}

impl Sprite {
    pub fn new(id: impl Into<String>, width: u32, height: u32) -> Self {
        Self {
            id: id.into(),
            width,
            height,
            rows: 1,
            cols: 1,
            repeat: false,
        }
    }

    /// ref: the ImageRes rows/cols attributes (ResourceManager.cpp)
    pub fn with_grid(mut self, rows: u32, cols: u32) -> Self {
        self.rows = rows.max(1);
        self.cols = cols.max(1);
        self
    }

    /// Sample the texture with wrap-around addressing.
    pub fn with_repeat(mut self, repeat: bool) -> Self {
        self.repeat = repeat;
        self
    }

    /// The pixel size of one cel.
    pub fn cel_size(&self) -> (f32, f32) {
        (
            self.width as f32 / self.cols as f32,
            self.height as f32 / self.rows as f32,
        )
    }

    /// ref: the cel index -> (column, row) walk used by DrawTrack. The frame
    /// counts across each row first, so `frame % cols` is the column and
    /// `frame / cols` the row.
    pub fn cel_uv(&self, frame: i32) -> Option<CelUv> {
        let total = (self.rows * self.cols) as i32;
        if frame < 0 || frame >= total {
            return None;
        }
        let cols = self.cols as i32;
        let col = frame % cols;
        let row = frame / cols;
        let (cel_w, cel_h) = self.cel_size();
        let u0 = (col as f32 * cel_w) / self.width as f32;
        let v0 = (row as f32 * cel_h) / self.height as f32;
        let u1 = ((col + 1) as f32 * cel_w) / self.width as f32;
        let v1 = ((row + 1) as f32 * cel_h) / self.height as f32;
        Some(CelUv { u0, v0, u1, v1 })
    }
}

/// Normalised UV rectangle of one cel.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CelUv {
    pub u0: f32,
    pub v0: f32,
    pub u1: f32,
    pub v1: f32,
}

// =====================================================================
// Quad geometry
// =====================================================================

/// A quad in canvas pixels: four corners plus the UV rect to sample.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Quad {
    /// BL, BR, TR, TL in canvas pixels.
    pub corners: [(f32, f32); 4],
    pub uv: CelUv,
}

/// Build the quad a draw command describes.
///
/// ref: DrawTrack's per-quad transform (Reanimator.cpp:720-761) composed with
/// `TextureData::BltTransformed`'s `center` handling (GLInterface.cpp:993-998,
/// 1019-1027). The C++ builds `overlay * track * translate(celW/2, celH/2)` and
/// then blits the cel with its local origin at `(-w/2, -h/2)`; the two half-cel
/// shifts cancel, so a track's transform maps the cel's **top-left corner** to
/// the track position. Getting this wrong shifts every reanimation by half a
/// cel, which is very visible on the selector backdrop.
pub fn quad_from_matrix(matrix: &Matrix3, cel: (f32, f32), uv: CelUv) -> Quad {
    let (w, h) = cel;
    // y grows downwards: (0, 0) is the cel's top-left, (w, h) its bottom-right
    let local = [(0.0, h), (w, h), (w, 0.0), (0.0, 0.0)];
    let mut corners = [(0.0f32, 0.0f32); 4];
    for (index, (x, y)) in local.iter().enumerate() {
        let (tx, ty) = matrix.apply(*x, *y);
        corners[index] = (tx, ty);
    }
    Quad { corners, uv }
}

/// One batched quad: the quad, the alpha and the RGB tint the fragment shader
/// multiplies in.
///
/// The C++ reaches the same place with `Graphics::SetColor` + `SetColorizeImages`
/// before a `DrawImage`; here the tint rides on the vertex so one batch can mix
/// a white sprite and a dimmed one.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BatchedQuad {
    pub quad: Quad,
    /// Global alpha, 0..=1. // ref: Color::mAlpha in the draw colour
    pub alpha: f32,
    /// RGB multiply, 0..=1 per channel (white = no tint).
    pub tint: [f32; 3],
    /// 0 = sample the texture; 1 = sample its whitened variant
    /// (RGB = white, alpha kept). // ref: FilterEffectGetImage(...,
    /// FILTER_EFFECT_WHITE), Reanimator.cpp:779/803 -- the overlay pass draws a
    /// white copy of the image so the tint fully replaces the sprite colour.
    pub whiten: f32,
    /// Per-corner UV / alpha / triangle split overrides.
    ///
    /// Most draws are an affine rectangle blit, where the quad's own UV rect
    /// and the shared alpha are exact. The pool water mesh is the exception:
    /// the C++ feeds 6 vertices per cell with their own UVs, per-vertex alpha
    /// and a fixed TL-BR diagonal (`DrawTrianglesTex`, PoolEffect.cpp:210-279),
    /// so the batch needs a way to carry that without changing [Quad].
    pub corners: Option<CornerData>,
}

/// Per-corner overrides for a [BatchedQuad].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CornerData {
    /// UV for the four corners in [Quad::corners] order (BL, BR, TR, TL).
    pub uv: [[f32; 2]; 4],
    /// Alpha for the same corners; multiplied by [BatchedQuad::alpha].
    pub alpha: [f32; 4],
    /// Two triangles as corner indices (each 0..=3).
    pub triangles: [[u8; 3]; 2],
}

/// The corner order [quad_triangles] walks: BL, BR, TR, BL, TR, TL.
pub const QUAD_TRIANGLE_CORNERS: [usize; 6] = [0, 1, 2, 0, 2, 3];

impl BatchedQuad {
    /// An untinted quad.
    pub fn new(quad: Quad, alpha: f32) -> Self {
        Self {
            quad,
            alpha,
            tint: [1.0, 1.0, 1.0],
            whiten: 0.0,
            corners: None,
        }
    }

    /// The six vertices this quad expands into, with the per-corner overrides
    /// applied. The default path is exactly [quad_triangles] with the shared
    /// alpha; a corner override supplies its own UV, alpha and triangle split.
    pub fn vertices(&self) -> [(Vertex, f32); 6] {
        let mut out = [(Vertex { pos: [0.0, 0.0], uv: [0.0, 0.0] }, self.alpha); 6];
        match self.corners {
            Some(corners) => {
                let mut slot = 0;
                for triangle in corners.triangles {
                    for index in triangle {
                        let corner = index as usize;
                        let pos = self.quad.corners[corner.min(3)];
                        out[slot] = (
                            Vertex {
                                pos: [pos.0, pos.1],
                                uv: corners.uv[corner.min(3)],
                            },
                            self.alpha * corners.alpha[corner.min(3)],
                        );
                        slot += 1;
                    }
                }
            }
            None => {
                let default = quad_triangles(&self.quad);
                for (slot, vertex) in default.iter().enumerate() {
                    out[slot] = (*vertex, self.alpha);
                }
            }
        }
        out
    }
}

/// The vertices one quad turns into: two triangles, six vertices.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vertex {
    pub pos: [f32; 2],
    pub uv: [f32; 2],
}

/// Triangulate a quad (BL, BR, TR, TL) into two triangles: 0,1,2 and 0,2,3.
pub fn quad_triangles(quad: &Quad) -> [Vertex; 6] {
    let uv = [
        (quad.uv.u0, quad.uv.v1),
        (quad.uv.u1, quad.uv.v1),
        (quad.uv.u1, quad.uv.v0),
        (quad.uv.u0, quad.uv.v0),
    ];
    let order = [0usize, 1, 2, 0, 2, 3];
    let mut out = [Vertex {
        pos: [0.0, 0.0],
        uv: [0.0, 0.0],
    }; 6];
    for (slot, index) in order.iter().enumerate() {
        out[slot] = Vertex {
            pos: [quad.corners[*index].0, quad.corners[*index].1],
            uv: [uv[*index].0, uv[*index].1],
        };
    }
    out
}

/// The quad a source-pixel rectangle maps onto a destination rectangle.
///
/// This is the plain blit the C++ `Graphics::DrawImage(image, x, y, srcRect)`
/// does: the destination rect is in canvas pixels, the source rect in the
/// texture's own pixels. Both are converted to the normalised form the rest of
/// this module speaks.
pub fn quad_from_rects(dest: [(f32, f32); 2], src: [(f32, f32); 2], texture: (u32, u32)) -> Quad {
    let ((left, top), (right, bottom)) = (dest[0], dest[1]);
    let ((u0, v0), (u1, v1)) = (src[0], src[1]);
    let (width, height) = (texture.0.max(1) as f32, texture.1.max(1) as f32);
    Quad {
        corners: [(left, bottom), (right, bottom), (right, top), (left, top)],
        uv: CelUv {
            u0: u0 / width,
            v0: v0 / height,
            u1: u1 / width,
            v1: v1 / height,
        },
    }
}

// =====================================================================
// Batching
// =====================================================================

/// A render list: the quads in draw order, grouped into batches that share a
/// texture (so the renderer can bind once per batch).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RenderList {
    pub sprites: Vec<Sprite>,
    pub batches: Vec<Batch>,
    /// Sprite indices whose pixel data changed this frame and must be
    /// re-uploaded even when the GPU already holds an older copy (the pool
    /// caustic texture is regenerated every drawn frame).
    pub refresh_sprites: Vec<u32>,
    /// The inset 4:3 viewport the frame targets, in surface pixels
    /// (x, y, w, h).
    ///
    /// The GPU pass clamps viewport and scissor to it, so nothing paints into
    /// the letterbox border. None spans the whole surface (offline tests).
    pub viewport: Option<[f32; 4]>,
    /// Clip rectangle applied to quads appended while it is set, in canvas
    /// pixels (0..800 x 0..600). Each quad snapshots it into its batch's
    /// `clip`, so a clip change starts a new batch. // ref: Graphics::mClipRect
    pub clip: Option<Rect>,
}

/// One texture's worth of quads. Draw order is preserved inside the batch and
/// between batches.
#[derive(Debug, Clone, PartialEq)]
pub struct Batch {
    /// Index into [`RenderList::sprites`], or `None` for a solid-colour batch.
    ///
    /// ref: `Graphics::FillRect` -- the C++ fills a rectangle without sampling a
    /// texture. Modelling that as its own batch keeps a flat fill independent of
    /// whatever image happens to be registered (the `IMAGE_BLANK` placeholder
    /// ships as a fully transparent alpha mask, so sampling it would draw
    /// nothing).
    pub sprite: Option<u32>,
    /// The blend state of this batch. The C++ can mix per-triangle modes
    /// (`DrawTrianglesTexMixed`), so a batch is cut whenever the mode changes.
    pub draw_mode: DrawMode,
    pub quads: Vec<BatchedQuad>,
    /// The canvas-pixel clip this batch was pushed under (None = unclipped).
    /// The GPU pass turns it into a scissor rect; `Batch::clip` must match for
    /// two quads to share a batch.
    pub clip: Option<Rect>,
}

impl RenderList {
    pub fn new() -> Self {
        Self::default()
    }

    /// Register a sprite and return its index.
    pub fn add_sprite(&mut self, sprite: Sprite) -> u32 {
        let index = self.sprites.len() as u32;
        self.sprites.push(sprite);
        index
    }

    /// Append a quad, merging it into the previous batch when the texture and
    /// the draw mode match.
    pub fn push(&mut self, sprite: u32, quad: Quad, alpha: f32, draw_mode: DrawMode) {
        self.push_tinted(sprite, quad, alpha, [1.0, 1.0, 1.0], draw_mode);
    }

    /// Append a tinted quad.
    ///
    /// ref: `Graphics::DrawImage` with `SetColorizeImages(true)` -- the sprite is
    /// multiplied by the draw colour's RGB (TitleScreen's logo fades use it).
    pub fn push_tinted(
        &mut self,
        sprite: u32,
        quad: Quad,
        alpha: f32,
        tint: [f32; 3],
        draw_mode: DrawMode,
    ) {
        self.push_batched(Some(sprite), quad, alpha, tint, draw_mode, 0.0, None);
    }

    /// Append a quad that samples the whitened variant of its texture.
    ///
    /// The C++ overlay draw pass multiplies a `FILTER_EFFECT_WHITE` copy of
    /// the image (RGB saturated, alpha kept) with the overlay colour, which
    /// collapses to a flat fill of the overlay colour inside the sprite's
    /// silhouette. The shader mixes the sample toward white per vertex.
    pub fn push_white_tinted(
        &mut self,
        sprite: u32,
        quad: Quad,
        alpha: f32,
        tint: [f32; 3],
        draw_mode: DrawMode,
    ) {
        self.push_batched(Some(sprite), quad, alpha, tint, draw_mode, 1.0, None);
    }

    /// Append a solid-colour quad, the way `Graphics::FillRect` draws.
    ///
    /// A fill samples no texture at all, so it gets its own batch kind instead of
    /// borrowing the `IMAGE_BLANK` placeholder -- that image ships as a fully
    /// transparent alpha mask, and sampling it would paint nothing.
    pub fn push_solid(&mut self, quad: Quad, alpha: f32, tint: [f32; 3]) {
        self.push_batched(None, quad, alpha, tint, DrawMode::Normal, 0.0, None);
    }

    /// Append a quad with per-corner UV/alpha and triangle split.
    ///
    /// // ref: Graphics::DrawTrianglesTex (PoolEffect.cpp:262-279) -- the pool
    /// water mesh is a 15x5 grid whose corners carry individually animated UVs
    /// and a per-vertex shade.
    pub fn push_corners(
        &mut self,
        sprite: u32,
        quad: Quad,
        corners: CornerData,
        tint: [f32; 3],
        draw_mode: DrawMode,
    ) {
        self.push_batched(Some(sprite), quad, 1.0, tint, draw_mode, 0.0, Some(corners));
    }

    /// Mark a sprite's pixels as changed this frame.
    pub fn refresh_sprite(&mut self, sprite: u32) {
        if !self.refresh_sprites.contains(&sprite) {
            self.refresh_sprites.push(sprite);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn push_batched(
        &mut self,
        sprite: Option<u32>,
        quad: Quad,
        alpha: f32,
        tint: [f32; 3],
        draw_mode: DrawMode,
        whiten: f32,
        corners: Option<CornerData>,
    ) {
        let batched = BatchedQuad {
            quad,
            alpha,
            tint,
            whiten,
            corners,
        };
        let clip = self.clip;
        match self.batches.last_mut() {
            Some(batch)
                if batch.sprite == sprite && batch.draw_mode == draw_mode && batch.clip == clip =>
            {
                batch.quads.push(batched);
            }
            _ => self.batches.push(Batch {
                sprite,
                draw_mode,
                quads: vec![batched],
                clip,
            }),
        }
    }

    /// The sprite a batch samples, or `None` for a solid-colour batch.
    pub fn batch_sprite(&self, batch: &Batch) -> Option<&Sprite> {
        batch.sprite.map(|index| &self.sprites[index as usize])
    }

    pub fn quad_count(&self) -> usize {
        self.batches.iter().map(|batch| batch.quads.len()).sum()
    }

    pub fn is_empty(&self) -> bool {
        self.batches.is_empty()
    }
}

// =====================================================================
// Canvas projection
// =====================================================================

/// Canvas projection: board pixels to normalised device coordinates.
///
/// ref: the C++ draws through the board's 800x600 virtual canvas and the
/// Graphics transform stack; the port keeps the same canvas and presents it
/// through an inset 4:3 viewport. The picture keeps the 4:3 ratio at every
/// window size: a wide surface grows left/right bars, a taller one grows
/// top/bottom bars, and the projection never stretches (the stretch the old
/// surface mapping produced distorted the lawn).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Canvas {
    /// The canvas size the game draws in (800x600, unaffected by the window).
    pub width: f32,
    pub height: f32,
    /// The surface size the canvas is presented onto.
    pub surface_width: f32,
    pub surface_height: f32,
    /// The inset 4:3 viewport on the surface, in surface pixels. The GPU pass
    /// targets it and everything outside it is the letterbox border.
    pub viewport_x: f32,
    pub viewport_y: f32,
    pub viewport_width: f32,
    pub viewport_height: f32,
}

impl Canvas {
    pub const GAME_WIDTH: f32 = 800.0;
    pub const GAME_HEIGHT: f32 = 600.0;
    /// The picture aspect ratio the game must always keep.
    pub const GAME_ASPECT: f32 = 4.0 / 3.0;

    /// A canvas spanning the whole surface: the viewport is the surface
    /// itself. Offline tooling (the PNG snapshot) uses this; the window
    /// presents through [Canvas::fit_4_3].
    pub fn new(surface_width: u32, surface_height: u32) -> Self {
        let surface_width = surface_width.max(1) as f32;
        let surface_height = surface_height.max(1) as f32;
        Self {
            width: Self::GAME_WIDTH,
            height: Self::GAME_HEIGHT,
            surface_width,
            surface_height,
            viewport_x: 0.0,
            viewport_y: 0.0,
            viewport_width: surface_width,
            viewport_height: surface_height,
        }
    }

    /// A canvas letterboxed into an inset 4:3 viewport centred on the
    /// surface. The viewport is integral (the GPU scissor works in whole
    /// pixels) and always inside the surface.
    pub fn fit_4_3(surface_width: u32, surface_height: u32) -> Self {
        let surface_width = surface_width.max(1) as f32;
        let surface_height = surface_height.max(1) as f32;
        let (vx, vy, vw, vh) = if surface_width / surface_height > Self::GAME_ASPECT {
            let vw = surface_height * Self::GAME_ASPECT;
            ((surface_width - vw) * 0.5, 0.0, vw, surface_height)
        } else {
            let vh = surface_width / Self::GAME_ASPECT;
            (0.0, (surface_height - vh) * 0.5, surface_width, vh)
        };
        let vx = vx.floor();
        let vy = vy.floor();
        let vw = vw.round().min(surface_width - vx).max(1.0);
        let vh = vh.round().min(surface_height - vy).max(1.0);
        Self {
            width: Self::GAME_WIDTH,
            height: Self::GAME_HEIGHT,
            surface_width,
            surface_height,
            viewport_x: vx,
            viewport_y: vy,
            viewport_width: vw,
            viewport_height: vh,
        }
    }

    /// Canvas pixels -> NDC. NDC spans exactly the 4:3 viewport: the GPU pass
    /// maps it onto the viewport rectangle, so this stays a pure canvas
    /// mapping independent of the surface.
    pub fn to_ndc(&self, x: f32, y: f32) -> [f32; 2] {
        [x / self.width * 2.0 - 1.0, 1.0 - y / self.height * 2.0]
    }

    /// Surface pixels (a mouse position) -> canvas pixels, clamped to the
    /// canvas rect: points in the letterbox bars clamp to the picture edge.
    pub fn surface_to_canvas(&self, x: f32, y: f32) -> (f32, f32) {
        let scale_x = self.viewport_width / self.width;
        let scale_y = self.viewport_height / self.height;
        let cx = (x - self.viewport_x) / scale_x;
        let cy = (y - self.viewport_y) / scale_y;
        (cx.clamp(0.0, self.width), cy.clamp(0.0, self.height))
    }
}

// =====================================================================
// Reanimation -> render list
// =====================================================================

/// Turn a reanimation's draw commands into a [`RenderList`].
///
/// `sprite_of` maps a command's image id to a registered sprite index. A
/// command whose image is unknown is skipped: the app decodes textures lazily,
/// so the first frames legitimately have holes.
pub fn build_reanim_list(
    list: &mut RenderList,
    commands: &[pvz_reanim::DrawCommand],
    sprite_of: &dyn Fn(&str) -> Option<u32>,
    canvas: &Canvas,
    _default_mode: DrawMode,
) -> usize {
    // the `_default_mode` parameter stays for call-site compatibility; the
    // pass mode now rides on each command (the C++ DrawTrack switches modes per
    // blit, not per reanimation).
    let _ = _default_mode;
    let mut drawn = 0;
    for command in commands {
        // the fullscreen track draws a screen-filling rectangle with the
        // composed colour and no image // ref: DrawTrack 818-824
        if command.image.is_none() {
            if command.image_frame == -1 && command.track_name.eq_ignore_ascii_case("fullscreen") {
                let quad = quad_from_rects(
                    [(0.0, 0.0), (canvas.width, canvas.height)],
                    [(0.0, 0.0), (1.0, 1.0)],
                    (1, 1),
                );
                let quad = Quad {
                    corners: quad.corners.map(|(x, y)| {
                        let ndc = canvas.to_ndc(x, y);
                        (ndc[0], ndc[1])
                    }),
                    uv: quad.uv,
                };
                list.push_solid(quad, command.alpha, command.tint);
                drawn += 1;
            }
            continue;
        }
        let Some(image_id) = &command.image else {
            continue;
        };
        let Some(sprite_index) = sprite_of(image_id) else {
            continue;
        };
        // the sprite table is a snapshot taken before the scene drew, so an id
        // registered *during* the draw (a lazily loaded reanimation) has no
        // entry in it. Skipping is the same "the first frame may have holes"
        // rule the app already lives by, and it keeps one late registration
        // from panicking the whole frame.
        let Some(sprite) = list.sprites.get(sprite_index as usize) else {
            continue;
        };
        let Some(uv) = sprite.cel_uv(command.image_frame) else {
            continue;
        };
        let cel = sprite.cel_size();
        let quad = quad_from_matrix(&command.matrix, cel, uv);
        let quad = Quad {
            corners: quad.corners.map(|(x, y)| {
                let ndc = canvas.to_ndc(x, y);
                (ndc[0], ndc[1])
            }),
            uv: quad.uv,
        };
        // ref: DrawTrack 772-805 -- the additive/overlay passes carry their own
        // mode; the overlay pass samples the whitened copy of the image, the
        // shader does that per-vertex so no second texture is needed
        let draw_mode = match command.draw_mode {
            pvz_reanim::DrawPass::Normal => DrawMode::Normal,
            pvz_reanim::DrawPass::Additive => DrawMode::Additive,
        };
        if command.whiten {
            list.push_white_tinted(sprite_index, quad, command.alpha, command.tint, draw_mode);
        } else {
            list.push_tinted(sprite_index, quad, command.alpha, command.tint, draw_mode);
        }
        drawn += 1;
    }
    drawn
}

// =====================================================================
// Static images and glyphs -> render list
// =====================================================================

/// Append one whole texture at a canvas position, the way DrawImage does.
///
/// The destination is in canvas pixels and is projected with the same
/// [Canvas::to_ndc] the reanimation path uses, so a scene backdrop and a
/// reanimation line up.
pub fn push_image(
    list: &mut RenderList,
    sprite: u32,
    canvas: &Canvas,
    x: f32,
    y: f32,
    tint: [f32; 3],
    alpha: f32,
) {
    let (width, height) = {
        let s = &list.sprites[sprite as usize];
        (s.width as f32, s.height as f32)
    };
    let dest = [(x, y), (x + width, y + height)];
    let quad = quad_from_rects(
        dest,
        [(0.0, 0.0), (width, height)],
        (width as u32, height as u32),
    );
    push_canvas_quad(list, sprite, quad, canvas, tint, alpha);
}

/// Append one cel of a sprite sheet at a canvas position.
///
/// ref: Graphics::DrawImageCel -- the cel index walks across the sheet
/// (cel % cols, cel / cols) exactly like [Sprite::cel_uv].
#[allow(clippy::too_many_arguments)]
pub fn push_image_cel(
    list: &mut RenderList,
    sprite: u32,
    canvas: &Canvas,
    x: f32,
    y: f32,
    cel: i32,
    tint: [f32; 3],
    alpha: f32,
) {
    let quad = {
        let s = &list.sprites[sprite as usize];
        let Some(uv) = s.cel_uv(cel) else {
            return;
        };
        let (cel_w, cel_h) = s.cel_size();
        let dest = [(x, y), (x + cel_w, y + cel_h)];
        let src = [
            (uv.u0 * s.width as f32, uv.v0 * s.height as f32),
            (uv.u1 * s.width as f32, uv.v1 * s.height as f32),
        ];
        quad_from_rects(dest, src, (s.width, s.height))
    };
    push_canvas_quad(list, sprite, quad, canvas, tint, alpha);
}


/// Append one cel of a sprite sheet scaled, anchored at its **top-left**.
///
/// ref: PvzpDrawImageCelScaledF (PvzpCommon.cpp:736-766) -- the internal
/// `translate(celW/2*scale)` cancels the cel's `-celW/2` local origin, so the
/// cel's top-left stays at `(x, y)` and only the size grows.
#[allow(clippy::too_many_arguments)]
pub fn push_image_cel_scaled(
    list: &mut RenderList,
    sprite: u32,
    canvas: &Canvas,
    x: f32,
    y: f32,
    cel: i32,
    scale_x: f32,
    scale_y: f32,
    tint: [f32; 3],
    alpha: f32,
) {
    let quad = {
        let s = &list.sprites[sprite as usize];
        let Some(uv) = s.cel_uv(cel) else {
            return;
        };
        let (cel_w, cel_h) = s.cel_size();
        let w = cel_w * scale_x;
        let h = cel_h * scale_y;
        let dest = [(x, y), (x + w, y + h)];
        let src = [
            (uv.u0 * s.width as f32, uv.v0 * s.height as f32),
            (uv.u1 * s.width as f32, uv.v1 * s.height as f32),
        ];
        quad_from_rects(dest, src, (s.width, s.height))
    };
    push_canvas_quad(list, sprite, quad, canvas, tint, alpha);
}

/// Append one cel scaled, anchored at the **unscaled centre**.
///
/// ref: PvzpDrawImageCenterScaledF (PvzpCommon.cpp:795-825) -- the cel grows
/// symmetrically around the point that was its centre before scaling.
#[allow(clippy::too_many_arguments)]
pub fn push_image_cel_center_scaled(
    list: &mut RenderList,
    sprite: u32,
    canvas: &Canvas,
    x: f32,
    y: f32,
    cel: i32,
    scale_x: f32,
    scale_y: f32,
    tint: [f32; 3],
    alpha: f32,
) {
    let quad = {
        let s = &list.sprites[sprite as usize];
        let Some(uv) = s.cel_uv(cel) else {
            return;
        };
        let (cel_w, cel_h) = s.cel_size();
        let w = cel_w * scale_x;
        let h = cel_h * scale_y;
        let left = x + cel_w * 0.5 - w * 0.5;
        let top = y + cel_h * 0.5 - h * 0.5;
        let dest = [(left, top), (left + w, top + h)];
        let src = [
            (uv.u0 * s.width as f32, uv.v0 * s.height as f32),
            (uv.u1 * s.width as f32, uv.v1 * s.height as f32),
        ];
        quad_from_rects(dest, src, (s.width, s.height))
    };
    push_canvas_quad(list, sprite, quad, canvas, tint, alpha);
}

/// Append a sub-rectangle of a texture at a canvas position.
///
/// ref: Graphics::DrawImage(image, x, y, srcRect) -- used for bitmap-font
/// glyphs and for clipped backdrops.
#[allow(clippy::too_many_arguments)]
pub fn push_image_rect(
    list: &mut RenderList,
    sprite: u32,
    canvas: &Canvas,
    x: f32,
    y: f32,
    src: [i32; 4],
    tint: [f32; 3],
    alpha: f32,
) {
    if src[2] <= 0 || src[3] <= 0 {
        return;
    }
    let (texture_w, texture_h) = {
        let s = &list.sprites[sprite as usize];
        (s.width, s.height)
    };
    let dest = [(x, y), (x + src[2] as f32, y + src[3] as f32)];
    let src_px = [
        (src[0] as f32, src[1] as f32),
        ((src[0] + src[2]) as f32, (src[1] + src[3]) as f32),
    ];
    let quad = quad_from_rects(dest, src_px, (texture_w, texture_h));
    push_canvas_quad(list, sprite, quad, canvas, tint, alpha);
}

/// Project a canvas-space quad into NDC and append it.
fn push_canvas_quad(
    list: &mut RenderList,
    sprite: u32,
    quad: Quad,
    canvas: &Canvas,
    tint: [f32; 3],
    alpha: f32,
) {
    let quad = Quad {
        corners: quad.corners.map(|(x, y)| {
            let ndc = canvas.to_ndc(x, y);
            (ndc[0], ndc[1])
        }),
        uv: quad.uv,
    };
    list.push_tinted(sprite, quad, alpha, tint, DrawMode::Normal);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plain_sprite() -> Sprite {
        Sprite::new("IMAGE_REANIM_HEAD", 64, 32)
    }

    #[test]
    fn a_single_cel_sprite_covers_the_whole_texture() {
        let sprite = plain_sprite();
        assert_eq!(sprite.cel_size(), (64.0, 32.0));
        let uv = sprite.cel_uv(0).expect("cel 0 exists");
        assert_eq!(
            uv,
            CelUv {
                u0: 0.0,
                v0: 0.0,
                u1: 1.0,
                v1: 1.0
            }
        );
        // a one-cel sheet has no second cel
        assert!(sprite.cel_uv(1).is_none());
    }

    #[test]
    fn cels_walk_across_then_down() {
        // 2 rows x 4 cols on a 400x200 texture -> 100x100 cels
        let sprite = Sprite::new("SHEET", 400, 200).with_grid(2, 4);
        assert_eq!(sprite.cel_size(), (100.0, 100.0));

        let uv0 = sprite.cel_uv(0).unwrap();
        assert_eq!((uv0.u0, uv0.v0), (0.0, 0.0));
        assert_eq!((uv0.u1, uv0.v1), (0.25, 0.5));

        let uv1 = sprite.cel_uv(1).unwrap();
        assert_eq!(uv1.u0, 0.25, "second cel is to the right");
        assert_eq!(uv1.v0, 0.0);

        // frame 4 wraps to the next row
        let uv4 = sprite.cel_uv(4).unwrap();
        assert_eq!((uv4.u0, uv4.v0), (0.0, 0.5));
        assert_eq!((uv4.u1, uv4.v1), (0.25, 1.0));

        // and the sheet is exhausted at 8
        assert!(sprite.cel_uv(7).is_some());
        assert!(sprite.cel_uv(8).is_none());
        assert!(sprite.cel_uv(-1).is_none());
    }

    #[test]
    fn a_quad_maps_the_cel_corners_through_the_matrix() {
        let uv = CelUv {
            u0: 0.0,
            v0: 0.0,
            u1: 1.0,
            v1: 1.0,
        };
        let quad = quad_from_matrix(&Matrix3::identity(), (100.0, 50.0), uv);
        // ref: the cel's top-left lands on the track origin, so identity puts
        // the corners at (0,0)..(w,h) in the canvas' y-down space
        assert_eq!(quad.corners[0], (0.0, 50.0));
        assert_eq!(quad.corners[1], (100.0, 50.0));
        assert_eq!(quad.corners[2], (100.0, 0.0));
        assert_eq!(quad.corners[3], (0.0, 0.0));

        // a translation shifts every corner
        let moved = quad_from_matrix(&Matrix3::translation(10.0, 20.0), (100.0, 50.0), uv);
        assert_eq!(moved.corners[0], (10.0, 70.0));
        assert_eq!(moved.corners[2], (110.0, 20.0));
    }

    #[test]
    fn a_quad_triangulates_into_two_triangles() {
        let uv = CelUv {
            u0: 0.0,
            v0: 0.0,
            u1: 1.0,
            v1: 1.0,
        };
        let quad = quad_from_matrix(&Matrix3::identity(), (10.0, 10.0), uv);
        let verts = quad_triangles(&quad);
        // 0,1,2 then 0,2,3
        assert_eq!(verts[0].pos, [quad.corners[0].0, quad.corners[0].1]);
        assert_eq!(verts[1].pos, [quad.corners[1].0, quad.corners[1].1]);
        assert_eq!(verts[2].pos, [quad.corners[2].0, quad.corners[2].1]);
        assert_eq!(verts[3].pos, [quad.corners[0].0, quad.corners[0].1]);
        assert_eq!(verts[4].pos, [quad.corners[2].0, quad.corners[2].1]);
        assert_eq!(verts[5].pos, [quad.corners[3].0, quad.corners[3].1]);
    }

    #[test]
    fn quad_uvs_map_bottom_left_to_v1() {
        let uv = CelUv {
            u0: 0.25,
            v0: 0.5,
            u1: 0.75,
            v1: 1.0,
        };
        let quad = quad_from_matrix(&Matrix3::identity(), (10.0, 10.0), uv);
        let verts = quad_triangles(&quad);
        // the canvas is y-down, so the bottom-left corner samples v1
        assert_eq!(verts[0].uv, [0.25, 1.0]);
        assert_eq!(verts[2].uv, [0.75, 0.5]);
    }

    #[test]
    fn normal_blend_is_straight_alpha() {
        let ((src, dst), _) = DrawMode::Normal.blend_factors();
        assert_eq!(src, BlendFactor::SrcAlpha);
        assert_eq!(dst, BlendFactor::OneMinusSrcAlpha);
    }

    #[test]
    fn additive_blend_ignores_the_destination_alpha() {
        let ((src, dst), _) = DrawMode::Additive.blend_factors();
        assert_eq!(src, BlendFactor::SrcAlpha);
        assert_eq!(dst, BlendFactor::One, "additive accumulates light");
    }

    #[test]
    fn the_canvas_maps_the_game_rect_to_the_full_ndc_range() {
        let canvas = Canvas::new(1600, 1200);
        // top-left canvas pixel -> NDC top-left
        assert_eq!(canvas.to_ndc(0.0, 0.0), [-1.0, 1.0]);
        // bottom-right -> NDC bottom-right
        assert_eq!(canvas.to_ndc(800.0, 600.0), [1.0, -1.0]);
        // the centre is the origin
        let centre = canvas.to_ndc(400.0, 300.0);
        assert!(centre[0].abs() < 1e-6 && centre[1].abs() < 1e-6);
        // a whole-surface canvas spans the surface itself
        assert_eq!(canvas.viewport_x, 0.0);
        assert_eq!(canvas.viewport_y, 0.0);
        assert_eq!(canvas.viewport_width, 1600.0);
        assert_eq!(canvas.viewport_height, 1200.0);
    }

    #[test]
    fn a_wide_surface_letterboxes_with_side_bars() {
        let canvas = Canvas::fit_4_3(1000, 600);
        // 1000x600 is wider than 4:3: the picture is 800x600 centred
        assert_eq!(canvas.viewport_x, 100.0);
        assert_eq!(canvas.viewport_y, 0.0);
        assert_eq!(canvas.viewport_width, 800.0);
        assert_eq!(canvas.viewport_height, 600.0);
        // the picture keeps the 4:3 ratio
        let ratio = canvas.viewport_width / canvas.viewport_height;
        assert!((ratio - 4.0 / 3.0).abs() < 1e-4, "ratio {ratio}");
    }

    #[test]
    fn a_tall_surface_letterboxes_with_top_and_bottom_bars() {
        let canvas = Canvas::fit_4_3(600, 800);
        // 600x800 is taller than 4:3: the picture is 600x800*4/3... i.e.
        // 600 wide, 450 tall, vertically centred
        assert_eq!(canvas.viewport_x, 0.0);
        assert_eq!(canvas.viewport_y, 175.0);
        assert_eq!(canvas.viewport_width, 600.0);
        assert_eq!(canvas.viewport_height, 450.0);
        let ratio = canvas.viewport_width / canvas.viewport_height;
        assert!((ratio - 4.0 / 3.0).abs() < 1e-4, "ratio {ratio}");
    }

    #[test]
    fn fit_4_3_matches_the_window_size_exactly() {
        let canvas = Canvas::fit_4_3(800, 600);
        assert_eq!(canvas.viewport_x, 0.0);
        assert_eq!(canvas.viewport_y, 0.0);
        assert_eq!(canvas.viewport_width, 800.0);
        assert_eq!(canvas.viewport_height, 600.0);
    }

    #[test]
    fn the_mouse_maps_back_through_the_viewport_and_clamps() {
        let canvas = Canvas::fit_4_3(1000, 600);
        // the viewport origin maps to the canvas origin
        assert_eq!(canvas.surface_to_canvas(100.0, 0.0), (0.0, 0.0));
        // the viewport centre maps to the canvas centre
        assert_eq!(canvas.surface_to_canvas(500.0, 300.0), (400.0, 300.0));
        // points in the bars clamp to the picture edge
        assert_eq!(canvas.surface_to_canvas(50.0, 300.0), (0.0, 300.0));
        assert_eq!(canvas.surface_to_canvas(950.0, 300.0), (800.0, 300.0));
    }

    #[test]
    fn fit_4_3_keeps_the_viewport_inside_the_surface() {
        for (w, h) in [
            (1600u32, 900u32),
            (1366, 768),
            (1920, 1080),
            (1024, 768),
            (640, 480),
        ] {
            let canvas = Canvas::fit_4_3(w, h);
            assert!(canvas.viewport_x >= 0.0 && canvas.viewport_y >= 0.0);
            assert!(
                canvas.viewport_x + canvas.viewport_width <= w as f32,
                "{w}x{h} x-range"
            );
            assert!(
                canvas.viewport_y + canvas.viewport_height <= h as f32,
                "{w}x{h} y-range"
            );
        }
    }

    fn command(
        image: Option<&str>,
        frame: i32,
        matrix: Matrix3,
        alpha: f32,
    ) -> pvz_reanim::DrawCommand {
        pvz_reanim::DrawCommand {
            // test helper: the fields the old signature built
            tint: [1.0, 1.0, 1.0],
            draw_mode: pvz_reanim::DrawPass::Normal,
            whiten: false,
            track_index: 0,
            track_name: "track".to_string(),
            render_group: pvz_reanim::RENDER_GROUP_NORMAL,
            image: image.map(|value| value.to_string()),
            image_frame: frame,
            matrix,
            alpha,
        }
    }

    #[test]
    fn build_reanim_list_skips_unknown_and_imageless_commands() {
        let mut list = RenderList::new();
        let sprite = list.add_sprite(plain_sprite());
        let canvas = Canvas::new(800, 600);

        let commands = vec![
            // no image at all: nothing to draw
            command(None, 0, Matrix3::identity(), 1.0),
            // an image the app has not decoded yet
            command(Some("IMAGE_UNKNOWN"), 0, Matrix3::identity(), 1.0),
            // out-of-range cel for this one-cel sheet
            command(Some("IMAGE_REANIM_HEAD"), 5, Matrix3::identity(), 1.0),
            // fully transparent
            command(Some("IMAGE_REANIM_HEAD"), 0, Matrix3::identity(), 0.0),
        ];
        let drawn = build_reanim_list(
            &mut list,
            &commands,
            &|id| (id == "IMAGE_REANIM_HEAD").then_some(sprite),
            &canvas,
            DrawMode::Normal,
        );
        // the transparent one still becomes a quad: alpha lives in the shader
        assert_eq!(drawn, 1);
        assert_eq!(list.quad_count(), 1);
    }

    #[test]
    fn build_reanim_list_projects_into_ndc() {
        let mut list = RenderList::new();
        list.add_sprite(plain_sprite());
        let canvas = Canvas::new(800, 600);

        // a 64x32 cel at the canvas centre
        let commands = vec![command(
            Some("IMAGE_REANIM_HEAD"),
            0,
            Matrix3::translation(400.0, 300.0),
            1.0,
        )];
        let drawn = build_reanim_list(
            &mut list,
            &commands,
            &|_| Some(0u32),
            &canvas,
            DrawMode::Normal,
        );
        assert_eq!(drawn, 1);

        let quad = list.batches[0].quads[0].quad;
        // the cel's top-left sits on the track position (400, 300)
        let (x, y) = quad.corners[0];
        assert!((x - (400.0f32 / 800.0 * 2.0 - 1.0)).abs() < 1e-6);
        assert!((y - (1.0 - 332.0f32 / 600.0 * 2.0)).abs() < 1e-6);
    }
    #[test]
    fn a_list_merges_consecutive_quads_of_one_sprite() {
        let mut list = RenderList::new();
        let sprite = list.add_sprite(plain_sprite());
        let uv = list.sprites[0].cel_uv(0).unwrap();
        let quad = quad_from_matrix(&Matrix3::identity(), (10.0, 10.0), uv);

        list.push(sprite, quad, 1.0, DrawMode::Normal);
        list.push(sprite, quad, 0.5, DrawMode::Normal);
        assert_eq!(list.batches.len(), 1, "same sprite and mode merge");
        assert_eq!(list.quad_count(), 2);

        // a different sprite starts a new batch
        let other = list.add_sprite(Sprite::new("OTHER", 32, 32));
        list.push(other, quad, 1.0, DrawMode::Normal);
        assert_eq!(list.batches.len(), 2);

        // and switching back does not merge into the first batch
        list.push(sprite, quad, 1.0, DrawMode::Normal);
        assert_eq!(list.batches.len(), 3, "batching only merges forwards");
    }

    #[test]
    fn a_mode_change_starts_a_new_batch() {
        let mut list = RenderList::new();
        let sprite = list.add_sprite(plain_sprite());
        let uv = list.sprites[0].cel_uv(0).unwrap();
        let quad = quad_from_matrix(&Matrix3::identity(), (10.0, 10.0), uv);

        list.push(sprite, quad, 1.0, DrawMode::Normal);
        list.push(sprite, quad, 1.0, DrawMode::Additive);
        assert_eq!(list.batches.len(), 2);
        assert_eq!(list.batches[0].draw_mode, DrawMode::Normal);
        assert_eq!(list.batches[1].draw_mode, DrawMode::Additive);
    }

    #[test]
    fn a_tint_rides_along_with_the_quad() {
        let mut list = RenderList::new();
        let sprite = list.add_sprite(plain_sprite());
        let uv = list.sprites[0].cel_uv(0).unwrap();
        let quad = quad_from_matrix(&Matrix3::identity(), (10.0, 10.0), uv);

        list.push(sprite, quad, 1.0, DrawMode::Normal);
        list.push_tinted(sprite, quad, 1.0, [0.5, 0.25, 1.0], DrawMode::Normal);
        // a tint does not cut a batch: it is a per-vertex attribute
        assert_eq!(list.batches.len(), 1);
        assert_eq!(list.batches[0].quads[0].tint, [1.0, 1.0, 1.0]);
        assert_eq!(list.batches[0].quads[1].tint, [0.5, 0.25, 1.0]);
    }

    #[test]
    fn push_image_covers_the_whole_texture_at_the_requested_position() {
        let mut list = RenderList::new();
        let sprite = list.add_sprite(Sprite::new("IMAGE_BLANK", 800, 600));
        let canvas = Canvas::new(800, 600);

        push_image(&mut list, sprite, &canvas, 0.0, 0.0, [1.0; 3], 1.0);
        assert_eq!(list.quad_count(), 1);
        let quad = list.batches[0].quads[0].quad;
        // the whole canvas, y-down: the canvas bottom edge is NDC y = -1
        assert_eq!(quad.corners[0], (-1.0, -1.0));
        assert_eq!(quad.corners[2], (1.0, 1.0));
        assert_eq!(
            (quad.uv.u0, quad.uv.v0, quad.uv.u1, quad.uv.v1),
            (0.0, 0.0, 1.0, 1.0)
        );
    }

    #[test]
    fn push_image_cel_selects_the_cel_grid() {
        let mut list = RenderList::new();
        // 2 rows x 4 cols on a 400x200 texture -> 100x100 cels
        let sprite = list.add_sprite(Sprite::new("SHEET", 400, 200).with_grid(2, 4));
        let canvas = Canvas::new(800, 600);

        push_image_cel(&mut list, sprite, &canvas, 100.0, 100.0, 5, [1.0; 3], 1.0);
        let quad = list.batches[0].quads[0].quad;
        // cel 5 is column 1, row 1 -> UV (0.25, 0.5)..(0.5, 1.0)
        assert!((quad.uv.u0 - 0.25).abs() < 1e-6);
        assert!((quad.uv.v0 - 0.5).abs() < 1e-6);
        assert!((quad.uv.u1 - 0.5).abs() < 1e-6);
        assert!((quad.uv.v1 - 1.0).abs() < 1e-6);
        // and the destination is one cel in size (100x100 at 100,100)
        let bottom_left = canvas.to_ndc(100.0, 200.0);
        assert_eq!(quad.corners[0], (bottom_left[0], bottom_left[1]));

        // an out-of-range cel draws nothing
        let before = list.quad_count();
        push_image_cel(&mut list, sprite, &canvas, 0.0, 0.0, 8, [1.0; 3], 1.0);
        assert_eq!(list.quad_count(), before);
    }

    #[test]
    fn push_image_rect_maps_a_glyph_sub_rectangle() {
        let mut list = RenderList::new();
        let sprite = list.add_sprite(Sprite::new("FONT", 100, 50));
        let canvas = Canvas::new(800, 600);

        push_image_rect(
            &mut list,
            sprite,
            &canvas,
            10.0,
            20.0,
            [25, 5, 20, 30],
            [1.0; 3],
            1.0,
        );
        let quad = list.batches[0].quads[0].quad;
        assert!((quad.uv.u0 - 0.25).abs() < 1e-6);
        assert!((quad.uv.v0 - 0.1).abs() < 1e-6);
        assert!((quad.uv.u1 - 0.45).abs() < 1e-6);
        assert!((quad.uv.v1 - 0.7).abs() < 1e-6);
        // a zero-sized source rectangle is skipped
        let before = list.quad_count();
        push_image_rect(
            &mut list,
            sprite,
            &canvas,
            0.0,
            0.0,
            [0, 0, 0, 10],
            [1.0; 3],
            1.0,
        );
        assert_eq!(list.quad_count(), before);
    }

    #[test]
    fn a_fullscreen_command_becomes_a_solid_fill() {
        let mut list = RenderList::new();
        let sprite = list.add_sprite(Sprite::new("IMG", 10, 10));
        let canvas = Canvas::new(800, 600);
        // ref: DrawTrack 818-824 -- the fullscreen track fills the canvas with
        // the composed colour and no texture
        let command = pvz_reanim::DrawCommand {
            track_index: 0,
            track_name: "fullscreen".to_string(),
            render_group: 0,
            image: None,
            image_frame: -1,
            matrix: pvz_reanim::Matrix3::identity(),
            alpha: 0.5,
            tint: [0.2, 0.4, 0.6],
            draw_mode: pvz_reanim::DrawPass::Normal,
            whiten: false,
        };
        let sprite_of = |_: &str| Some(sprite);
        let drawn = build_reanim_list(&mut list, &[command], &sprite_of, &canvas, DrawMode::Normal);
        assert_eq!(drawn, 1);
        assert_eq!(list.quad_count(), 1);
        assert_eq!(list.batches[0].sprite, None, "a fill samples no texture");
        assert_eq!(list.batches[0].quads[0].tint, [0.2, 0.4, 0.6]);
        assert!((list.batches[0].quads[0].alpha - 0.5).abs() < 1e-6);
        // the quad covers the whole canvas
        assert_eq!(list.batches[0].quads[0].quad.corners[0], (-1.0, -1.0));
        assert_eq!(list.batches[0].quads[0].quad.corners[2], (1.0, 1.0));
    }

    #[test]
    fn the_overlay_pass_pushes_a_whitened_quad() {
        let mut list = RenderList::new();
        let sprite = list.add_sprite(Sprite::new("IMG", 10, 10));
        let canvas = Canvas::new(800, 600);
        let make = |whiten: bool| pvz_reanim::DrawCommand {
            track_index: 0,
            track_name: "body".to_string(),
            render_group: 0,
            image: Some("IMG".to_string()),
            image_frame: 0,
            matrix: pvz_reanim::Matrix3::translation(100.0, 100.0),
            alpha: 0.7,
            tint: [0.3, 0.6, 0.9],
            draw_mode: pvz_reanim::DrawPass::Normal,
            whiten,
        };
        let sprite_of = |_: &str| Some(sprite);
        let normal = make(false);
        let overlay = make(true);
        let drawn = build_reanim_list(
            &mut list,
            &[normal, overlay],
            &sprite_of,
            &canvas,
            DrawMode::Normal,
        );
        assert_eq!(drawn, 2);
        assert!((list.batches[0].quads[0].whiten - 0.0).abs() < 1e-6);
        assert!((list.batches[0].quads[1].whiten - 1.0).abs() < 1e-6);
    }

    #[test]
    fn the_additive_pass_uses_the_additive_mode() {
        let mut list = RenderList::new();
        let sprite = list.add_sprite(Sprite::new("IMG", 10, 10));
        let canvas = Canvas::new(800, 600);
        let command = pvz_reanim::DrawCommand {
            track_index: 0,
            track_name: "body".to_string(),
            render_group: 0,
            image: Some("IMG".to_string()),
            image_frame: 0,
            matrix: pvz_reanim::Matrix3::translation(100.0, 100.0),
            alpha: 0.7,
            tint: [1.0, 1.0, 1.0],
            draw_mode: pvz_reanim::DrawPass::Additive,
            whiten: false,
        };
        let sprite_of = |_: &str| Some(sprite);
        let drawn = build_reanim_list(&mut list, &[command], &sprite_of, &canvas, DrawMode::Normal);
        assert_eq!(drawn, 1);
        assert_eq!(list.batches[0].draw_mode, DrawMode::Additive);
    }

    #[test]
    fn per_corner_data_overrides_uv_alpha_and_triangle_split() {
        let quad = Quad {
            corners: [(0.0, 10.0), (10.0, 10.0), (10.0, 0.0), (0.0, 0.0)],
            uv: CelUv { u0: 0.0, v0: 0.0, u1: 1.0, v1: 1.0 },
        };
        let batched = BatchedQuad {
            quad,
            alpha: 2.0,
            tint: [1.0, 1.0, 1.0],
            whiten: 0.0,
            corners: Some(CornerData {
                uv: [[0.0, 1.0], [1.0, 1.0], [2.0, 0.0], [0.0, 0.0]],
                alpha: [0.25, 0.5, 0.75, 1.0],
                triangles: [[3, 0, 1], [3, 1, 2]],
            }),
        };
        let vertices = batched.vertices();
        // TL (corner 3), BL (0), BR (1), TL, BR, TR (2)
        assert_eq!(vertices[0].0.pos, [0.0, 0.0]);
        assert_eq!(vertices[0].0.uv, [0.0, 0.0]);
        assert_eq!(vertices[0].1, 2.0);
        assert_eq!(vertices[1].0.pos, [0.0, 10.0]);
        assert_eq!(vertices[1].0.uv, [0.0, 1.0]);
        assert_eq!(vertices[1].1, 0.5);
        assert_eq!(vertices[2].0.pos, [10.0, 10.0]);
        assert_eq!(vertices[2].1, 1.0);
        assert_eq!(vertices[5].0.pos, [10.0, 0.0]);
        assert_eq!(vertices[5].0.uv, [2.0, 0.0]);
        assert_eq!(vertices[5].1, 1.5);
    }

    #[test]
    fn push_corners_and_refresh_sprites_are_recorded() {
        let mut list = RenderList::new();
        let sprite = list.add_sprite(Sprite::new("CAUSTIC", 128, 64).with_repeat(true));
        assert!(list.sprites[sprite as usize].repeat);
        let quad = Quad {
            corners: [(0.0, 1.0), (1.0, 1.0), (1.0, 0.0), (0.0, 0.0)],
            uv: CelUv { u0: 0.0, v0: 0.0, u1: 1.0, v1: 1.0 },
        };
        let corners = CornerData {
            uv: [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]],
            alpha: [1.0, 1.0, 1.0, 1.0],
            triangles: [[0, 1, 2], [0, 2, 3]],
        };
        list.push_corners(sprite, quad, corners, [1.0, 1.0, 1.0], DrawMode::Normal);
        list.refresh_sprite(sprite);
        list.refresh_sprite(sprite);
        assert_eq!(list.batches.len(), 1);
        assert!(list.batches[0].quads[0].corners.is_some());
        assert_eq!(list.refresh_sprites, vec![sprite]);
    }
}
