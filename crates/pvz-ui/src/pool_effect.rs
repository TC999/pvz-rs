// SPDX-License-Identifier: LGPL-3.0-or-later
//! The animated pool water: a clean-room translation of
//! `src/Lawn/System/PoolEffect.cpp` (PoolEffectInitialize, BilinearLookupFixedPoint,
//! UpdateWaterEffect, PoolEffectDraw).
//!
//! The backdrop image ships with a blank pool hole (or a flat placeholder); the
//! C++ paints the real water over it: a 15x5 vertex mesh whose UVs and vertices
//! ripple, drawn three times (water base, shading, caustics). The base and
//! shading layers sample static textures; the caustic layer samples a 128x64
//! texture regenerated from a 256x256 grayscale table every drawn frame.
//!
//! This module is pure geometry and pixel math -- no GPU. The app turns
//! [PoolFrame] into render batches and uploads [PoolEffect::caustic_rgba].

use std::f64::consts::PI;

/// ref: CAUSTIC_IMAGE_WIDTH (PoolEffect.cpp:32)
pub const CAUSTIC_WIDTH: usize = 128;
/// ref: CAUSTIC_IMAGE_HEIGHT (PoolEffect.cpp:33)
pub const CAUSTIC_HEIGHT: usize = 64;
/// The source grayscale table is hard-coded 256x256 (PoolEffect.cpp:55-66).
pub const CAUSTIC_SOURCE_SIDE: usize = 256;
/// ref: POOL_PHASE_PERIOD (PoolEffect.cpp:153)
pub const POOL_PHASE_PERIOD: u32 = 316_800;
/// The vertex grid the C++ builds (150 triangles, 15x5 cells).
pub const POOL_COLUMNS: usize = 15;
pub const POOL_ROWS: usize = 5;

/// The image ids the C++ pool effect draws with.
pub const IMAGE_POOL: &str = "IMAGE_POOL";
pub const IMAGE_POOL_BASE: &str = "IMAGE_POOL_BASE";
pub const IMAGE_POOL_BASE_NIGHT: &str = "IMAGE_POOL_BASE_NIGHT";
pub const IMAGE_POOL_SHADING: &str = "IMAGE_POOL_SHADING";
pub const IMAGE_POOL_SHADING_NIGHT: &str = "IMAGE_POOL_SHADING_NIGHT";
pub const IMAGE_POOL_CAUSTIC_EFFECT: &str = "IMAGE_POOL_CAUSTIC_EFFECT";
/// The per-frame generated caustic texture (not a manifest resource).
pub const IMAGE_POOL_CAUSTIC_DYNAMIC: &str = "IMAGE_POOL_CAUSTIC_DYNAMIC";

/// ref: PoolEffect.cpp:223-224 -- the caustic mesh area, in canvas pixels.
pub const CAUSTIC_ORIGIN_X: f32 = 45.0;
pub const CAUSTIC_ORIGIN_Y: f32 = 288.0;
pub const CAUSTIC_AREA_WIDTH: f32 = 704.0;
pub const CAUSTIC_CELL_HEIGHT: f32 = 30.0;

/// ref: PoolEffect.cpp:249-250 -- the base/shading mesh origin (its cell size
/// comes from IMAGE_POOL's own width/height).
pub const POOL_ORIGIN_X: f32 = 35.0;
pub const POOL_ORIGIN_Y: f32 = 279.0;

/// One cell of a pool layer, in canvas-pixel corners (BL, BR, TR, TL -- the
/// same corner order as `pvz_render::Quad`), its per-corner UV and alpha.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PoolQuad {
    pub corners: [(f32, f32); 4],
    pub uv: [[f32; 2]; 4],
    pub alpha: [f32; 4],
}

/// The three meshes one PoolEffectDraw call produces.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PoolFrame {
    pub base: Vec<PoolQuad>,
    pub shading: Vec<PoolQuad>,
    pub caustic: Vec<PoolQuad>,
}

/// The app-wide pool effect state (C++ `LawnApp::mPoolEffect`).
#[derive(Debug, Clone)]
pub struct PoolEffect {
    /// ref: PoolEffect::mPoolCounter -- advanced by the board's Update.
    pub counter: u32,
    /// The 256x256 grayscale table taken from IMAGE_POOL_CAUSTIC_EFFECT.
    caustic_source: Vec<u8>,
    /// Whether set_caustic_source has run; the app only needs the (large)
    /// source copy once per session.
    source_ready: bool,
    /// The 128x64 RGBA caustic texture the GPU samples (ref: mCausticImage).
    pub caustic_rgba: Vec<u8>,
}

impl Default for PoolEffect {
    fn default() -> Self {
        Self::new()
    }
}

impl PoolEffect {
    pub fn new() -> Self {
        Self {
            counter: 0,
            caustic_source: vec![0; CAUSTIC_SOURCE_SIDE * CAUSTIC_SOURCE_SIDE],
            source_ready: false,
            // ref: 52 -- memset(mBits, 0xFF, ...): opaque white before the
            // first UpdateWaterEffect fills the alpha byte
            caustic_rgba: vec![0xFF; CAUSTIC_WIDTH * CAUSTIC_HEIGHT * 4],
        }
    }

    /// ref: PoolEffect::PoolEffectUpdate (282-285)
    pub fn advance(&mut self) {
        self.counter = self.counter.wrapping_add(1);
    }

    /// ref: PoolEffectInitialize (55-66) -- keep the grayscale table.
    ///
    /// The C++ casts the 256x256 image bits to a byte array and takes the low
    /// byte of every 32-bit pixel (the blue channel of the BGRA memory word).
    /// The shipped image is grayscale, so reading the blue channel of the RGBA
    /// decode is the same value.
    pub fn set_caustic_source(&mut self, rgba: &[u8], width: u32, height: u32) -> bool {
        if width as usize != CAUSTIC_SOURCE_SIDE || height as usize != CAUSTIC_SOURCE_SIDE {
            return false;
        }
        if rgba.len() < CAUSTIC_SOURCE_SIDE * CAUSTIC_SOURCE_SIDE * 4 {
            return false;
        }
        for index in 0..CAUSTIC_SOURCE_SIDE * CAUSTIC_SOURCE_SIDE {
            self.caustic_source[index] = rgba[index * 4 + 2];
        }
        self.source_ready = true;
        true
    }

    /// Whether the grayscale caustic table has been loaded.
    pub fn caustic_source_ready(&self) -> bool {
        self.source_ready
    }

    /// ref: BilinearLookupFixedPoint (69-87)
    fn bilinear_lookup_fixed_point(&self, u: u32, v: u32) -> u32 {
        let time_u = u & 0xFFFF_0000;
        let time_v = v & 0xFFFF_0000;
        let factor_u1 = ((u.wrapping_sub(time_u) & 0x0000_FFFE) + 1) as u32;
        let factor_v1 = ((v.wrapping_sub(time_v) & 0x0000_FFFE) + 1) as u32;
        let factor_u0 = 65536 - factor_u1;
        let factor_v0 = 65536 - factor_v1;
        let index_u0 = ((time_u >> 16) % 256) as usize;
        let index_u1 = (((time_u >> 16) + 1) % 256) as usize;
        let index_v0 = ((time_v >> 16) % 256) as usize;
        let index_v1 = (((time_v >> 16) + 1) % 256) as usize;
        let g = &self.caustic_source;
        let term = |fu: u32, fv: u32, gray: u8| -> u32 {
            (((fu * fv) / 65_536) * gray as u32) / 65_536
        };
        term(factor_u0, factor_v1, g[index_v1 * 256 + index_u0])
            + term(factor_u1, factor_v1, g[index_v1 * 256 + index_u1])
            + term(factor_u0, factor_v0, g[index_v0 * 256 + index_u0])
            + term(factor_u1, factor_v0, g[index_v0 * 256 + index_u1])
    }

    /// ref: UpdateWaterEffect (89-132) -- rebuild the 128x64 caustic texture.
    pub fn update_water_effect(&mut self) {
        let time_pool0 = self.counter.wrapping_shl(16);
        let time_pool1 = ((self.counter & 0xFFFF).wrapping_add(1)).wrapping_shl(16);
        let time_pool1_over6 = time_pool1 / 6;
        let time_pool0_over8 = time_pool0 / 8;
        let time_pool0_over10 = time_pool0 / 10;

        let mut index = 0usize;
        for y in 0..CAUSTIC_HEIGHT {
            let time_v1 = ((256 - y) as u32) << 17;
            let time_v0 = (y as u32) << 17;
            for x in 0..CAUSTIC_WIDTH {
                let time_u = (x as u32) << 17;
                let a1 = (self.bilinear_lookup_fixed_point(
                    time_u.wrapping_sub(time_pool1_over6),
                    time_v1.wrapping_add(time_pool0_over8),
                ) & 0xFF) as u8;
                let a0 = (self.bilinear_lookup_fixed_point(
                    time_u.wrapping_add(time_pool0_over10),
                    time_v0,
                ) & 0xFF) as u8;
                let a = (a0 as u32 + a1 as u32) / 2;
                let a = a as u8;
                let alpha: u8 = if a >= 160 {
                    255 - 2 * (a - 160)
                } else if a >= 128 {
                    5 * (a - 128)
                } else {
                    0
                };
                let pixel = &mut self.caustic_rgba[index * 4..index * 4 + 4];
                // ref: 126 -- RGB stays 0xFFFFFF, alpha = alpha / 3
                pixel[0] = 0xFF;
                pixel[1] = 0xFF;
                pixel[2] = 0xFF;
                pixel[3] = alpha / 3;
                index += 1;
            }
        }
    }

    /// ref: PoolEffectDraw (134-280) -- build the three meshes for one frame.
    ///
    /// `pool_width`/`pool_height` are IMAGE_POOL's pixel size (the C++ derives
    /// the base/shading cell size from it). The caustic mesh uses the fixed
    /// 704x150 area.
    pub fn frame(&self, pool_width: f32, pool_height: f32, night: bool) -> PoolFrame {
        let pool_phase = ((self.counter % POOL_PHASE_PERIOD) as f64 * PI) as f32;
        let wave_time1 = pool_phase / 800.0;
        let wave_time2 = pool_phase / 150.0;
        let wave_time3 = pool_phase / 900.0;
        let wave_time4 = pool_phase / 800.0;
        let wave_time5 = pool_phase / 110.0;

        let mut wave_u = [[0.0f32; 6]; 3];
        let mut wave_v = [[0.0f32; 16]; 3];
        for y in 1..5usize {
            let y_phase = ((y as f64 * 3.0 * 2.0 * PI) / 5.0) as f32;
            wave_u[0][y] = (y_phase + wave_time2).sin() * 0.002
                + (y_phase + wave_time1).sin() * 0.005;
            wave_u[1][y] = (y_phase * 0.2 + wave_time2).sin() * 0.015
                + (y_phase * 0.2 + wave_time1).sin() * 0.012;
            wave_u[2][y] = (y_phase + wave_time1 * 1.5).sin() * 0.004
                + (y_phase + wave_time2 * 1.5).sin() * 0.005;
        }
        for x in 1..15usize {
            let x_phase = ((x as f64 * 3.0 * 2.0 * PI) / 15.0) as f32;
            wave_v[0][x] = (x_phase + wave_time5).sin() * 0.01
                + (x_phase + wave_time3).sin() * 0.015
                + (x_phase + wave_time4).sin() * 0.005;
            wave_v[1][x] = (x_phase * 0.2 + wave_time5).sin() * 0.005
                + (x_phase * 0.2 + wave_time3).sin() * 0.015
                + (x_phase * 0.2 + wave_time4).sin() * 0.02;
            wave_v[2][x] = (x_phase * 4.0 + wave_time5 * 2.5).sin() * 0.005
                + (x_phase * 2.0 + wave_time3 * 2.5).sin() * 0.04
                + (x_phase * 3.0 + wave_time4 * 2.5).sin() * 0.02;
        }

        let cell_x = pool_width / POOL_COLUMNS as f32;
        let cell_y = pool_height / POOL_ROWS as f32;
        // ref: 232-243 -- the caustic vertex shade
        let caustic_alpha = |grid_x: usize, grid_y: usize| -> f32 {
            let byte = if grid_x == 0 || grid_x == POOL_COLUMNS || grid_y == 0 {
                0x20u8
            } else if night {
                0x30u8
            } else if grid_x <= 7 {
                0xC0u8
            } else {
                0x80u8
            };
            byte as f32 / 255.0
        };

        // (position, uv, alpha) of one grid vertex on one layer
        let vertex = |layer: usize, grid_x: usize, grid_y: usize| -> ((f32, f32), [f32; 2], f32) {
            let (gx, gy) = (grid_x as f32, grid_y as f32);
            if layer == 2 {
                // ref: 221-243 + 192-193 -- the caustic UV doubles the axis
                // (the texture repeats twice); the offset array already held
                // x/15, then the vertex adds x/15 again.
                let offset_u = gx / 15.0 + wave_u[2][grid_y];
                let offset_v = gy / 5.0 + wave_v[2][grid_x];
                (
                    (
                        gx * (CAUSTIC_AREA_WIDTH / 15.0) + CAUSTIC_ORIGIN_X,
                        gy * CAUSTIC_CELL_HEIGHT + CAUSTIC_ORIGIN_Y,
                    ),
                    [offset_u + gx / 15.0, offset_v + gy / 5.0],
                    caustic_alpha(grid_x, grid_y),
                )
            } else {
                // ref: 188-201 + 245-257
                (
                    (
                        gx * cell_x + POOL_ORIGIN_X,
                        gy * cell_y + POOL_ORIGIN_Y,
                    ),
                    [
                        gx / 15.0 + wave_u[layer][grid_y],
                        gy / 5.0 + wave_v[layer][grid_x],
                    ],
                    1.0,
                )
            }
        };

        let mut base = Vec::with_capacity(POOL_COLUMNS * POOL_ROWS);
        let mut shading = Vec::with_capacity(POOL_COLUMNS * POOL_ROWS);
        let mut caustic = Vec::with_capacity(POOL_COLUMNS * POOL_ROWS);
        for grid_x in 0..POOL_COLUMNS {
            for grid_y in 0..POOL_ROWS {
                for layer in 0..3 {
                    // corners in pvz_render::Quad order: BL, BR, TR, TL
                    let bl = vertex(layer, grid_x, grid_y + 1);
                    let br = vertex(layer, grid_x + 1, grid_y + 1);
                    let tr = vertex(layer, grid_x + 1, grid_y);
                    let tl = vertex(layer, grid_x, grid_y);
                    let quad = PoolQuad {
                        corners: [bl.0, br.0, tr.0, tl.0],
                        uv: [bl.1, br.1, tr.1, tl.1],
                        alpha: [bl.2, br.2, tr.2, tl.2],
                    };
                    match layer {
                        0 => base.push(quad),
                        1 => shading.push(quad),
                        _ => caustic.push(quad),
                    }
                }
            }
        }
        PoolFrame {
            base,
            shading,
            caustic,
        }
    }
}

/// The corner order [PoolFrame] meshes use in `pvz_render::CornerData`:
/// ref: 206-207 + 216-219 -- the C++ triangles are
/// `(TL, BL, BR)` and `(TL, BR, TR)`, i.e. indices 3,0,1 and 3,1,2.
pub const POOL_TRIANGLES: [[u8; 3]; 2] = [[3, 0, 1], [3, 1, 2]];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_frame_has_three_fifteen_by_five_layers() {
        let effect = PoolEffect::new();
        let frame = effect.frame(720.0, 159.0, false);
        assert_eq!(frame.base.len(), 75);
        assert_eq!(frame.shading.len(), 75);
        assert_eq!(frame.caustic.len(), 75);
    }

    #[test]
    fn the_base_layer_uses_image_pool_cell_size_and_origin() {
        let effect = PoolEffect::new();
        let frame = effect.frame(720.0, 159.0, false);
        // the first cell is (0,0): its TL corner sits at the origin and its
        // BL corner one cell down (cell = 720/15 x 159/5)
        let first = frame.base[0];
        assert_eq!(first.corners[3], (35.0, 279.0), "TL corner");
        assert!((first.corners[0].0 - 35.0).abs() < 1e-4);
        assert!((first.corners[0].1 - (279.0 + 159.0 / 5.0)).abs() < 1e-3);
        assert!((first.corners[2].0 - (35.0 + 48.0)).abs() < 1e-4);
    }

    #[test]
    fn the_caustic_layer_uses_its_own_area_and_repeats_twice() {
        let effect = PoolEffect::new();
        let frame = effect.frame(720.0, 159.0, false);
        let first = frame.caustic[0];
        assert_eq!(first.corners[3], (45.0, 288.0), "TL corner");
        assert!((first.corners[0].1 - (288.0 + 30.0)).abs() < 1e-3);
        assert!((first.corners[2].0 - (45.0 + 704.0 / 15.0)).abs() < 1e-3);
        // x=0 boundary has no wave: TL u is 0, BL v is 1/5 + ... (x=0 wave 0)
        assert_eq!(first.uv[3], [0.0, 0.0]);
        assert!((first.uv[0][1] - 0.4).abs() < 1e-4, "v = 2*(1/5) + wave");
        // the last cell's right column: u = 2*(15/15) = 2
        let last = frame.caustic[74];
        assert!((last.uv[1][0] - 2.0).abs() < 1e-4, "right edge repeats at u=2");
    }

    #[test]
    fn the_caustic_shade_follows_the_cpp_day_and_night_colors() {
        let effect = PoolEffect::new();
        let day = effect.frame(720.0, 159.0, false);
        // first cell's TL is a boundary vertex (x=0) -> 0x20
        assert!((day.caustic[0].alpha[3] - 0x20 as f32 / 255.0).abs() < 1e-6);
        // cell x=2..3, y=1..2 is inside: day, x<=7 -> 0xC0; night -> 0x30
        let inside = |frame: &PoolFrame| frame.caustic[2 * POOL_ROWS + 1];
        assert!((inside(&day).alpha[0] - 0xC0 as f32 / 255.0).abs() < 1e-6);
        let night = effect.frame(720.0, 159.0, true);
        assert!((inside(&night).alpha[0] - 0x30 as f32 / 255.0).abs() < 1e-6);
        // x=8..9 is the right half: day -> 0x80
        let right = |frame: &PoolFrame| frame.caustic[8 * POOL_ROWS + 1];
        assert!((right(&day).alpha[0] - 0x80 as f32 / 255.0).abs() < 1e-6);
        // the bottom row y=5 has no special boundary rule in the C++ (only y==0)
        let bottom = |frame: &PoolFrame| frame.caustic[2 * POOL_ROWS + 4];
        assert!((bottom(&day).alpha[0] - 0xC0 as f32 / 255.0).abs() < 1e-6);
    }

    #[test]
    fn the_caustic_source_grabs_the_blue_channel_of_each_pixel() {
        let mut effect = PoolEffect::new();
        let mut rgba = vec![0u8; 256 * 256 * 4];
        for i in 0..256 * 256 {
            rgba[i * 4] = 1;
            rgba[i * 4 + 1] = 2;
            rgba[i * 4 + 2] = (i % 251) as u8;
            rgba[i * 4 + 3] = 255;
        }
        assert!(effect.set_caustic_source(&rgba, 256, 256));
        assert!(!effect.set_caustic_source(&rgba, 128, 256));
        assert_eq!(effect.caustic_source[0], 0);
        assert_eq!(effect.caustic_source[250], 250);
        assert_eq!(effect.caustic_source[251], 0);
    }

    #[test]
    fn a_flat_white_source_never_exceeds_the_caustic_alpha_cap() {
        let mut effect = PoolEffect::new();
        let rgba = vec![0xFFu8; 256 * 256 * 4];
        assert!(effect.set_caustic_source(&rgba, 256, 256));
        effect.update_water_effect();
        for pixel in effect.caustic_rgba.chunks_exact(4) {
            assert_eq!(&pixel[..3], &[0xFF, 0xFF, 0xFF]);
            assert!(pixel[3] <= 85, "alpha is alpha/3 capped at 85");
        }
        // a flat 255 table: a=255 -> alpha = 255-2*(255-160) = 65 -> 21
        // (the fixed-point sum can truncate to 254 first, giving 22)
        assert!(
            (21..=22).contains(&effect.caustic_rgba[3]),
            "got {}",
            effect.caustic_rgba[3]
        );
    }

    #[test]
    fn advancing_changes_the_wave_phase() {
        let mut effect = PoolEffect::new();
        let before = effect.frame(720.0, 159.0, false);
        effect.advance();
        let after = effect.frame(720.0, 159.0, false);
        assert_ne!(before.base, after.base);
        // boundaries stay fixed, so the TL corner of the first cell is identical
        assert_eq!(before.base[0].corners[3], after.base[0].corners[3]);
    }
}
