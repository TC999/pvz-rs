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

pub use gpu::Renderer;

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
}

impl Sprite {
    pub fn new(id: impl Into<String>, width: u32, height: u32) -> Self {
        Self {
            id: id.into(),
            width,
            height,
            rows: 1,
            cols: 1,
        }
    }

    /// ref: the ImageRes rows/cols attributes (ResourceManager.cpp)
    pub fn with_grid(mut self, rows: u32, cols: u32) -> Self {
        self.rows = rows.max(1);
        self.cols = cols.max(1);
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
///
/// The C++ `DrawTrack` maps `(±half_w, 0)` / `(±half_w, -h)` through the track
/// matrix (Reanimator.cpp:646-826); `pivot` is the cel centre-bottom.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Quad {
    /// BL, BR, TR, TL in canvas pixels.
    pub corners: [(f32, f32); 4],
    pub uv: CelUv,
}

/// Build the quad a draw command describes.
///
/// ref: DrawTrack's per-quad transform -- the four cel corners are
/// `(-half_w, 0)`, `(half_w, 0)`, `(half_w, -h)`, `(-half_w, -h)` around the
/// track pivot, then mapped through the composed matrix.
pub fn quad_from_matrix(matrix: &Matrix3, cel: (f32, f32), uv: CelUv) -> Quad {
    let (w, h) = cel;
    let half_w = w * 0.5;
    let local = [(-half_w, 0.0), (half_w, 0.0), (half_w, -h), (-half_w, -h)];
    let mut corners = [(0.0f32, 0.0f32); 4];
    for (index, (x, y)) in local.iter().enumerate() {
        let (tx, ty) = matrix.apply(*x, *y);
        corners[index] = (tx, ty);
    }
    Quad { corners, uv }
}

/// One batched quad: the sprite it samples, the quad, the blend state and the
/// alpha the fragment shader multiplies in.
#[derive(Debug, Clone, PartialEq)]
pub struct BatchedQuad {
    pub sprite: u32,
    pub quad: Quad,
    pub alpha: f32,
    pub draw_mode: DrawMode,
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

// =====================================================================
// Batching
// =====================================================================

/// A render list: the quads in draw order, grouped into batches that share a
/// texture (so the renderer can bind once per batch).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RenderList {
    pub sprites: Vec<Sprite>,
    pub batches: Vec<Batch>,
}

/// One texture's worth of quads. Draw order is preserved inside the batch and
/// between batches.
#[derive(Debug, Clone, PartialEq)]
pub struct Batch {
    /// Index into [`RenderList::sprites`].
    pub sprite: u32,
    /// The blend state of this batch. The C++ can mix per-triangle modes
    /// (`DrawTrianglesTexMixed`), so a batch is cut whenever the mode changes.
    pub draw_mode: DrawMode,
    pub quads: Vec<(Quad, f32)>,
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
        match self.batches.last_mut() {
            Some(batch) if batch.sprite == sprite && batch.draw_mode == draw_mode => {
                batch.quads.push((quad, alpha));
            }
            _ => self.batches.push(Batch {
                sprite,
                draw_mode,
                quads: vec![(quad, alpha)],
            }),
        }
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
/// Graphics transform stack; the port keeps the same canvas and lets the
/// surface scale it to the window.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Canvas {
    /// The canvas size the game draws in (800x600, unaffected by the window).
    pub width: f32,
    pub height: f32,
    /// The surface size the canvas is stretched onto.
    pub surface_width: f32,
    pub surface_height: f32,
}

impl Canvas {
    pub const GAME_WIDTH: f32 = 800.0;
    pub const GAME_HEIGHT: f32 = 600.0;

    pub fn new(surface_width: u32, surface_height: u32) -> Self {
        Self {
            width: Self::GAME_WIDTH,
            height: Self::GAME_HEIGHT,
            surface_width: surface_width.max(1) as f32,
            surface_height: surface_height.max(1) as f32,
        }
    }

    /// Canvas pixels -> NDC.
    pub fn to_ndc(&self, x: f32, y: f32) -> [f32; 2] {
        let scale_x = self.surface_width / self.width;
        let scale_y = self.surface_height / self.height;
        let px = x * scale_x;
        let py = y * scale_y;
        [
            px / self.surface_width * 2.0 - 1.0,
            1.0 - py / self.surface_height * 2.0,
        ]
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
    draw_mode: DrawMode,
) -> usize {
    let mut drawn = 0;
    for command in commands {
        let Some(image_id) = &command.image else {
            continue;
        };
        let Some(sprite_index) = sprite_of(image_id) else {
            continue;
        };
        let sprite = &list.sprites[sprite_index as usize];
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
        list.push(sprite_index, quad, command.alpha, draw_mode);
        drawn += 1;
    }
    drawn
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
        // identity: the four corners sit around the origin, bottom-left first
        assert_eq!(quad.corners[0], (-50.0, 0.0));
        assert_eq!(quad.corners[1], (50.0, 0.0));
        assert_eq!(quad.corners[2], (50.0, -50.0));
        assert_eq!(quad.corners[3], (-50.0, -50.0));

        // a translation shifts every corner
        let moved = quad_from_matrix(&Matrix3::translation(10.0, 20.0), (100.0, 50.0), uv);
        assert_eq!(moved.corners[0], (-40.0, 20.0));
        assert_eq!(moved.corners[2], (60.0, -30.0));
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
    fn the_canvas_maps_the_game_rect_to_the_full_surface() {
        let canvas = Canvas::new(1600, 1200);
        // top-left canvas pixel -> NDC top-left
        assert_eq!(canvas.to_ndc(0.0, 0.0), [-1.0, 1.0]);
        // bottom-right -> NDC bottom-right
        assert_eq!(canvas.to_ndc(800.0, 600.0), [1.0, -1.0]);
        // the centre is the origin
        let centre = canvas.to_ndc(400.0, 300.0);
        assert!(centre[0].abs() < 1e-6 && centre[1].abs() < 1e-6);
    }

    #[test]
    fn the_canvas_handles_a_non_16_10_surface() {
        let canvas = Canvas::new(1000, 500);
        // the projection stretches, it does not letterbox (the C++ does the same)
        assert_eq!(canvas.to_ndc(0.0, 0.0), [-1.0, 1.0]);
        assert_eq!(canvas.to_ndc(800.0, 600.0), [1.0, -1.0]);
    }

    fn command(
        image: Option<&str>,
        frame: i32,
        matrix: Matrix3,
        alpha: f32,
    ) -> pvz_reanim::DrawCommand {
        pvz_reanim::DrawCommand {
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

        let quad = list.batches[0].quads[0].0;
        // BL corner is 32px left of centre and on the centre line
        let (x, y) = quad.corners[0];
        assert!((x - (368.0f32 / 800.0 * 2.0 - 1.0)).abs() < 1e-6);
        assert!((y - (1.0 - 300.0f32 / 600.0 * 2.0)).abs() < 1e-6);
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
}
