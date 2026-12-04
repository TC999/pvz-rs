//! Animation curve evaluation.
//!
//! Clean-room translation of `PvzpCurve*` from
//! `src/PvzpLib/PvzpCommon.{h,cpp}` (lines 240-374) plus the inline
//! `PvzpCurveEvaluate` (PvzpCommon.h:117-138).

use crate::enums::PvzpCurves;

// ref: PvzpCurveQuad
pub fn curve_quad(t: f32) -> f32 {
    t * t
}

// ref: PvzpCurveInvQuad
pub fn curve_inv_quad(t: f32) -> f32 {
    2.0 * t - t * t
}

// ref: PvzpCurveS
pub fn curve_s(t: f32) -> f32 {
    3.0 * t * t - 2.0 * t * t * t
}

// ref: PvzpCurveInvQuadS
pub fn curve_inv_quad_s(t: f32) -> f32 {
    if t <= 0.5 {
        curve_inv_quad(t * 2.0) * 0.5
    } else {
        curve_quad((t - 0.5) * 2.0) * 0.5 + 0.5
    }
}

// ref: PvzpCurveBounce
pub fn curve_bounce(t: f32) -> f32 {
    1.0 - (2.0 * t - 1.0).abs()
}

// ref: PvzpCurveQuadS
pub fn curve_quad_s(t: f32) -> f32 {
    if t <= 0.5 {
        curve_quad(t * 2.0) * 0.5
    } else {
        curve_inv_quad((t - 0.5) * 2.0) * 0.5 + 0.5
    }
}

// ref: PvzpCurveCubic
pub fn curve_cubic(t: f32) -> f32 {
    t * t * t
}

// ref: PvzpCurveInvCubic
pub fn curve_inv_cubic(t: f32) -> f32 {
    (t - 1.0) * (t - 1.0) * (t - 1.0) + 1.0
}

// ref: PvzpCurveCubicS
pub fn curve_cubic_s(t: f32) -> f32 {
    if t <= 0.5 {
        curve_cubic(t * 2.0) * 0.5
    } else {
        curve_inv_cubic((t - 0.5) * 2.0) * 0.5 + 0.5
    }
}

// ref: PvzpCurvePoly
pub fn curve_poly(t: f32, poly: f32) -> f32 {
    t.powf(poly)
}

// ref: PvzpCurveInvPoly
pub fn curve_inv_poly(t: f32, poly: f32) -> f32 {
    (t - 1.0).powf(poly) + 1.0
}

// ref: PvzpCurvePolyS
pub fn curve_poly_s(t: f32, poly: f32) -> f32 {
    if t <= 0.5 {
        curve_poly(t * 2.0, poly) * 0.5
    } else {
        curve_inv_poly((t - 0.5) * 2.0, poly) * 0.5 + 0.5
    }
}

// ref: PvzpCurveCircle
pub fn curve_circle(t: f32) -> f32 {
    1.0 - (1.0 - t * t).sqrt()
}

// ref: PvzpCurveInvCircle
pub fn curve_inv_circle(t: f32) -> f32 {
    1.0 - (1.0 - (1.0 - t) * (1.0 - t)).sqrt()
}

// ref: PvzpCurveEvaluate (PvzpCommon.h:117-138)
pub fn curve_evaluate(t: f32, position_start: f32, position_end: f32, curve: PvzpCurves) -> f32 {
    let warped: f32 = match curve {
        PvzpCurves::CurveConstant => 0.0,
        PvzpCurves::CurveLinear => t,
        PvzpCurves::CurveEaseIn => curve_quad(t),
        PvzpCurves::CurveEaseOut => curve_inv_quad(t),
        PvzpCurves::CurveEaseInOut => curve_s(curve_s(t)),
        PvzpCurves::CurveEaseInOutWeak => curve_s(t),
        PvzpCurves::CurveFastInOut => curve_inv_quad_s(curve_inv_quad_s(t)),
        PvzpCurves::CurveFastInOutWeak => curve_inv_quad_s(t),
        PvzpCurves::CurveBounce => curve_bounce(t),
        PvzpCurves::CurveBounceFastMiddle => curve_quad(curve_bounce(t)),
        PvzpCurves::CurveBounceSlowMiddle => curve_inv_quad(curve_bounce(t)),
        PvzpCurves::CurveSinWave => (2.0 * std::f64::consts::PI * t as f64).sin() as f32,
        PvzpCurves::CurveEaseSinWave => {
            (2.0 * std::f64::consts::PI * curve_s(t) as f64).sin() as f32
        }
        // ref: default: PVZP_ASSERT(false) — treat as constant in release
        _ => 0.0,
    };
    (position_end - position_start) * warped + position_start
}

// ref: PvzpCurveEvaluateClamped (PvzpCommon.cpp:336-360)
pub fn curve_evaluate_clamped(
    t: f32,
    position_start: f32,
    position_end: f32,
    curve: PvzpCurves,
) -> f32 {
    if t <= 0.0 {
        return position_start;
    }
    if t >= 1.0 {
        return match curve {
            PvzpCurves::CurveBounce
            | PvzpCurves::CurveBounceFastMiddle
            | PvzpCurves::CurveBounceSlowMiddle
            | PvzpCurves::CurveSinWave
            | PvzpCurves::CurveEaseSinWave => position_start,
            _ => position_end,
        };
    }
    curve_evaluate(t, position_start, position_end, curve)
}

// ref: PvzpAnimateCurveFloat (PvzpCommon.cpp:368-374)
pub fn animate_curve_f32(
    time_start: i32,
    time_end: i32,
    time_age: i32,
    position_start: f32,
    position_end: f32,
    curve: PvzpCurves,
) -> f32 {
    let warped = (time_age - time_start) as f32 / (time_end - time_start) as f32;
    curve_evaluate_clamped(warped, position_start, position_end, curve)
}

// ref: PvzpAnimateCurveFloatTime
pub fn animate_curve_f32_time(
    time_start: f32,
    time_end: f32,
    time_age: f32,
    position_start: f32,
    position_end: f32,
    curve: PvzpCurves,
) -> f32 {
    let warped = (time_age - time_start) / (time_end - time_start);
    curve_evaluate_clamped(warped, position_start, position_end, curve)
}

// ref: PvzpAnimateCurve (PvzpCommon.cpp:376+)
pub fn animate_curve(
    time_start: i32,
    time_end: i32,
    time_age: i32,
    position_start: i32,
    position_end: i32,
    curve: PvzpCurves,
) -> i32 {
    let warped = (time_age - time_start) as f32 / (time_end - time_start) as f32;
    curve_evaluate_clamped(warped, position_start as f32, position_end as f32, curve) as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn endpoints_hold_for_monotone_curves() {
        for curve in [
            PvzpCurves::CurveLinear,
            PvzpCurves::CurveEaseIn,
            PvzpCurves::CurveEaseOut,
            PvzpCurves::CurveEaseInOut,
            PvzpCurves::CurveEaseInOutWeak,
            PvzpCurves::CurveFastInOut,
            PvzpCurves::CurveFastInOutWeak,
        ] {
            assert!((curve_evaluate_clamped(0.0, 0.0, 1.0, curve) - 0.0).abs() < 1e-5);
            assert!((curve_evaluate_clamped(1.0, 0.0, 1.0, curve) - 1.0).abs() < 1e-5);
            assert!((curve_evaluate_clamped(-0.5, 0.0, 1.0, curve) - 0.0).abs() < 1e-5);
        }
    }

    #[test]
    fn bounce_curves_return_to_start_at_end() {
        // ref: the clamped special-case
        for curve in [
            PvzpCurves::CurveBounce,
            PvzpCurves::CurveBounceFastMiddle,
            PvzpCurves::CurveBounceSlowMiddle,
            PvzpCurves::CurveSinWave,
            PvzpCurves::CurveEaseSinWave,
        ] {
            assert!((curve_evaluate_clamped(1.0, 0.0, 1.0, curve) - 0.0).abs() < 1e-5);
        }
    }

    #[test]
    fn animate_curve_rolling_in_matches_lawnmower_span() {
        // LawnMower::Update uses (0, 100, counter, -160, -21, EASE_IN_OUT)
        let start = animate_curve_f32(0, 100, 0, -160.0, -21.0, PvzpCurves::CurveEaseInOut);
        let end = animate_curve_f32(0, 100, 100, -160.0, -21.0, PvzpCurves::CurveEaseInOut);
        let mid = animate_curve_f32(0, 100, 50, -160.0, -21.0, PvzpCurves::CurveEaseInOut);
        assert!((start - (-160.0)).abs() < 1e-3);
        assert!((end - (-21.0)).abs() < 1e-3);
        // symmetric curve: midpoint is the average
        assert!((mid - (-160.0 + -21.0) / 2.0).abs() < 1e-3);
    }

    #[test]
    fn chomp_slowdown_curve_peaks_midway() {
        // BOUNCE_SLOW_MIDDLE dips to the end value mid-window and returns to
        // the start at both ends (bounce shape)
        let at_start = animate_curve_f32(50, 0, 50, 3.33, 1.0, PvzpCurves::CurveBounceSlowMiddle);
        let mid = animate_curve_f32(50, 0, 25, 3.33, 1.0, PvzpCurves::CurveBounceSlowMiddle);
        let at_end = animate_curve_f32(50, 0, 0, 3.33, 1.0, PvzpCurves::CurveBounceSlowMiddle);
        assert!((at_start - 3.33).abs() < 1e-4, "start = start value");
        assert!((mid - 1.0).abs() < 1e-4, "middle hits the end value");
        assert!((at_end - 3.33).abs() < 1e-4, "end back at start value");
        // a quarter in, the value has left the start (bounce progression)
        let early = animate_curve_f32(50, 0, 45, 3.33, 1.0, PvzpCurves::CurveBounceSlowMiddle);
        assert!(early < 3.33 && early > 1.0);
    }
}
