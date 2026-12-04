//! Pixel-space image filters.
//!
//! Clean-room translation of `src/PvzpLib/FilterEffect.cpp`: the C++ derives a
//! filtered **copy** of an image on first use (`FilterEffectGetImage`) and
//! caches it in `gFilterMap`, so the source texture is never modified. The
//! port keeps the same shape: callers hand in decoded RGBA8 bytes and get the
//! filtered variant back; caching lives with the texture owner (the app's
//! asset store), not here.
//!
//! Colours are processed exactly like the C++: RGB -> HSL, scale luminance and
//! saturation, back to RGB, keeping the original alpha byte untouched.

/// Which filter to apply to an image. // ref: enum FilterEffect (FilterEffect.h:36-43)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilterEffect {
    None = -1,
    WashedOut = 0,
    LessWashedOut = 1,
    White = 2,
}

impl FilterEffect {
    /// ref: FilterEffectDoWashedOut / DoLessWashedOut / DoWhite
    /// (FilterEffect.cpp:130-146) -- the (luminance, saturation) pair per
    /// effect; `None` has no parameters.
    fn lum_sat(self) -> Option<(f32, f32)> {
        match self {
            // ref: 132 -- FilterEffectDoLumSat(theImage, 1.8f, 0.2f)
            Self::WashedOut => Some((1.8, 0.2)),
            // ref: 137 -- FilterEffectDoLumSat(theImage, 1.2f, 0.3f)
            Self::LessWashedOut => Some((1.2, 0.3)),
            Self::White | Self::None => None,
        }
    }
}

/// RGB -> HSL, ref: RGB_to_HSL (FilterEffect.cpp:29-58).
fn rgb_to_hsl(r: f32, g: f32, b: f32) -> (f32, f32, f32) {
    let maxval = r.max(g).max(b);
    let minval = r.min(g).min(b);
    let l = (minval + maxval) / 2.0;
    if l <= 0.0 {
        return (0.0, 0.0, l);
    }
    let delta = maxval - minval;
    if delta <= 0.0 {
        return (0.0, 0.0, l);
    }
    let s = delta
        / if l <= 0.5 {
            minval + maxval
        } else {
            2.0 - minval - maxval
        };
    let r2 = (maxval - r) / delta;
    let g2 = (maxval - g) / delta;
    let b2 = (maxval - b) / delta;
    let h = if maxval == r {
        if g == minval {
            5.0 + b2
        } else {
            1.0 - g2
        }
    } else if maxval == g {
        if b == minval {
            1.0 + r2
        } else {
            3.0 - b2
        }
    } else if r == minval {
        3.0 + g2
    } else {
        5.0 - r2
    } / 6.0;
    (h, s, l)
}

/// HSL -> RGB, ref: HSL_to_RGB (FilterEffect.cpp:60-88).
fn hsl_to_rgb(h: f32, sl: f32, l: f32) -> (f32, f32, f32) {
    let v = if l <= 0.5 {
        l * (1.0 + sl)
    } else {
        l + sl - l * sl
    };
    if v <= 0.0 {
        return (0.0, 0.0, 0.0);
    }
    let y = 2.0 * l - v;
    let sv = (v - y) / v;
    let h6 = h * 6.0;
    let sextant = (h6 as i32).clamp(0, 5);
    let vsf = v * sv * (h6 - sextant as f32);
    let x = y + vsf;
    let z = v - vsf;
    match sextant {
        0 => (v, x, y),
        1 => (z, v, y),
        2 => (y, v, x),
        3 => (y, z, v),
        4 => (x, y, v),
        _ => (v, y, z),
    }
}

/// Return the filtered copy of `rgba` (RGBA8, `width` x `height`).
///
/// `None` returns the input unchanged -- the C++ `FilterEffectGetImage`
/// asserts a valid filter, so callers never ask for it in the first place.
pub fn apply_filter(rgba: &[u8], width: u32, height: u32, effect: FilterEffect) -> Vec<u8> {
    let mut out = rgba.to_vec();
    match effect {
        // ref: FilterEffectDoWhite (140-146) -- `*ptr++ |= 0x00FFFFFF`: every
        // RGB component saturates to white, alpha stays as-is.
        FilterEffect::White => {
            for px in out.as_chunks_mut::<4>().0 {
                px[0] = 0xFF;
                px[1] = 0xFF;
                px[2] = 0xFF;
            }
        }
        FilterEffect::None => {}
        FilterEffect::WashedOut | FilterEffect::LessWashedOut => {
            let (lum, sat) = effect.lum_sat().unwrap_or((1.0, 1.0));
            for px in out.as_chunks_mut::<4>().0 {
                let a = px[3];
                let r = px[2] as f32 / 255.0;
                let g = px[1] as f32 / 255.0;
                let b = px[0] as f32 / 255.0;
                let (h, s, l) = rgb_to_hsl(r, g, b);
                let (r2, g2, b2) = hsl_to_rgb(h, s * sat, l * lum);
                // ref: 124 -- the components clamp on write-back; the source
                // stores BGRA in memory order, so index 2 is red, 0 blue.
                px[2] = (r2 * 255.0).clamp(0.0, 255.0) as i32 as u8;
                px[1] = (g2 * 255.0).clamp(0.0, 255.0) as i32 as u8;
                px[0] = (b2 * 255.0).clamp(0.0, 255.0) as i32 as u8;
                px[3] = a;
            }
        }
    }
    let _ = (width, height);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn white_saturates_rgb_and_keeps_alpha() {
        // ref: FilterEffectDoWhite -- |= 0x00FFFFFF keeps the alpha byte
        let rgba = [10, 20, 30, 128];
        let out = apply_filter(&rgba, 1, 1, FilterEffect::White);
        assert_eq!(out, [255, 255, 255, 128]);
    }

    #[test]
    fn none_is_identity() {
        let rgba = [1, 2, 3, 4];
        assert_eq!(apply_filter(&rgba, 1, 1, FilterEffect::None), rgba);
    }

    #[test]
    fn washed_out_brightens_and_desaturates() {
        // pure red: l = 0.5, s = 1.0 -> l*1.8 = 0.9, s*0.2 = 0.2. The HSL round
        // trip gives v = l + sl - l*sl = 0.92, so red lands on 234 -- the C++
        // filter scales luminance, it does not clamp to white.
        let red = [0, 0, 255, 255];
        let out = apply_filter(&red, 1, 1, FilterEffect::WashedOut);
        assert_eq!(out[2], 234, "red luminance 0.5 -> 0.9 gives 0.92 * 255");
        assert_eq!(out[3], 255, "alpha untouched");

        // mid grey: saturation 0, so only luminance scales: 0.5 * 1.8 = 0.9
        let grey = [128, 128, 128, 255];
        let out = apply_filter(&grey, 1, 1, FilterEffect::WashedOut);
        assert!(
            (out[0] as i32 - 230).abs() <= 2,
            "grey 128 -> ~230, got {}",
            out[0]
        );
    }

    #[test]
    fn hsl_round_trips_primary_colours() {
        for (r, g, b) in [
            (1.0f32, 0.0, 0.0),
            (0.0, 1.0, 0.0),
            (0.0, 0.0, 1.0),
            (0.5, 0.5, 0.5),
        ] {
            let (h, s, l) = rgb_to_hsl(r, g, b);
            let (r2, g2, b2) = hsl_to_rgb(h, s, l);
            assert!((r - r2).abs() < 1e-5 && (g - g2).abs() < 1e-5 && (b - b2).abs() < 1e-5);
        }
    }
}
