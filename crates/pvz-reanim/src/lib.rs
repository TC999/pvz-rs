//! PvZ-Portable Rust rewrite — `pvz-reanim`.
//!
//! Headless reanimation runtime: frame timing, track transform interpolation
//! and matrix composition, emitting a draw-command stream instead of touching
//! the GPU. // ref: src/PvzpLib/Reanimator.cpp

pub use pvz_asset::reanim::{ReanimDefinition, ReanimTrack, ReanimTransform};

/// Playback loop mode. // ref: enum ReanimLoopType (ConstEnums.h:966)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReanimLoopType {
    Loop = 0,
    LoopFullLastFrame = 1,
    PlayOnce = 2,
    PlayOnceAndHold = 3,
    PlayOnceFullLastFrame = 4,
    PlayOnceFullLastFrameAndHold = 5,
}

/// Seconds advanced per logic update. // ref: SECONDS_PER_UPDATE
pub const SECONDS_PER_UPDATE: f32 = 0.01;

/// Render groups. // ref: RENDER_GROUP_* (Reanimator.h)
pub const RENDER_GROUP_HIDDEN: i32 = -1;
pub const RENDER_GROUP_NORMAL: i32 = 0;
pub const RENDER_GROUP_MAX: i32 = 17;

/// Current playback position within a loop. // ref: class ReanimatorFrameTime
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FrameTime {
    /// Fraction elapsed between the two integer frames.
    pub fraction: f32,
    pub frame_before: i32,
    pub frame_after: i32,
}

/// Per-track mutable playback state. // ref: class ReanimatorTrackInstance
#[derive(Debug, Clone)]
pub struct TrackInstance {
    pub blend_counter: i32,
    pub blend_time: i32,
    pub blend_transform: ReanimTransform,
    pub shake_x: f32,
    pub shake_y: f32,
    pub render_group: i32,
    pub truncate_disappearing_frames: bool,
}

impl Default for TrackInstance {
    // ref: ReanimatorTrackInstance::ReanimatorTrackInstance()
    fn default() -> Self {
        Self {
            blend_counter: 0,
            blend_time: 0,
            blend_transform: ReanimTransform::default(),
            shake_x: 0.0,
            shake_y: 0.0,
            render_group: RENDER_GROUP_NORMAL,
            truncate_disappearing_frames: true,
        }
    }
}

/// A playing reanimation instance (headless).
/// // ref: class Reanimation (subset of fields used by M1)
#[derive(Debug, Clone)]
pub struct Reanimation {
    /// Shared definition (frame data). Owned by the caller/registry.
    pub definition: ReanimDefinition,
    /// Position 0..1 within the current loop.
    pub anim_time: f32,
    /// Frames per second scaling of playback.
    pub anim_rate: f32,
    pub loop_type: ReanimLoopType,
    pub dead: bool,
    pub frame_start: i32,
    pub frame_count: i32,
    pub loop_count: i32,
    pub last_frame_time: f32,
    pub track_instances: Vec<TrackInstance>,
    /// Overlay transform applied on top of every track (identity = none).
    pub overlay_matrix: Matrix3,
}

/// 3x3 row-major matrix. // ref: SexyMatrix3 layout (m00..m22)
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Matrix3 {
    pub m00: f32, pub m01: f32, pub m02: f32,
    pub m10: f32, pub m11: f32, pub m12: f32,
    pub m20: f32, pub m21: f32, pub m22: f32,
}

impl Default for Matrix3 {
    fn default() -> Self {
        Self::identity()
    }
}

impl Matrix3 {
    pub fn identity() -> Self {
        Self {
            m00: 1.0, m01: 0.0, m02: 0.0,
            m10: 0.0, m11: 1.0, m12: 0.0,
            m20: 0.0, m21: 0.0, m22: 1.0,
        }
    }

    /// result = a * b (row-major, transform composition a-then-b applied to
    /// column vectors as in the C++ SexyMatrix3Multiply(out, a, b)).
    pub fn multiply(a: &Matrix3, b: &Matrix3) -> Matrix3 {
        Matrix3 {
            m00: a.m00 * b.m00 + a.m01 * b.m10 + a.m02 * b.m20,
            m01: a.m00 * b.m01 + a.m01 * b.m11 + a.m02 * b.m21,
            m02: a.m00 * b.m02 + a.m01 * b.m12 + a.m02 * b.m22,
            m10: a.m10 * b.m00 + a.m11 * b.m10 + a.m12 * b.m20,
            m11: a.m10 * b.m01 + a.m11 * b.m11 + a.m12 * b.m21,
            m12: a.m10 * b.m02 + a.m11 * b.m12 + a.m12 * b.m22,
            m20: a.m20 * b.m00 + a.m21 * b.m10 + a.m22 * b.m20,
            m21: a.m20 * b.m01 + a.m21 * b.m11 + a.m22 * b.m21,
            m22: a.m20 * b.m02 + a.m21 * b.m12 + a.m22 * b.m22,
        }
    }

    pub fn translation(x: f32, y: f32) -> Matrix3 {
        let mut m = Self::identity();
        m.m02 = x;
        m.m12 = y;
        m
    }

    /// Transform a 2D point (x, y, 1) with this matrix.
    pub fn apply(&self, x: f32, y: f32) -> (f32, f32) {
        (
            self.m00 * x + self.m01 * y + self.m02,
            self.m10 * x + self.m11 * y + self.m12,
        )
    }
}

// ref: FloatLerp (PvzpCommon.h:177)
fn float_lerp(start: f32, end: f32, factor: f32) -> f32 {
    start + factor * (end - start)
}

// ref: FloatRoundToInt (PvzpCommon.h:178) — C-style round half away from zero
pub fn float_round_to_int(v: f32) -> i32 {
    if v > 0.0 { (v + 0.5) as i32 } else { (v - 0.5) as i32 }
}

impl Reanimation {
    /// Build from a parsed definition. // ref: ReanimationInitialize
    pub fn new(definition: ReanimDefinition) -> Self {
        let frame_count = definition
            .tracks
            .first()
            .map(|t| t.transforms.len() as i32)
            .unwrap_or(0);
        let anim_rate = definition.fps;
        let track_instances = vec![TrackInstance::default(); definition.tracks.len()];
        Self {
            definition,
            anim_time: 0.0,
            anim_rate,
            loop_type: ReanimLoopType::Loop,
            dead: false,
            frame_start: 0,
            frame_count,
            loop_count: 0,
            last_frame_time: -1.0,
            track_instances,
            overlay_matrix: Matrix3::identity(),
        }
    }

    /// ref: GetFrameTime (Reanimator.cpp:904-925)
    pub fn frame_time(&self) -> FrameTime {
        let full_last = matches!(
            self.loop_type,
            ReanimLoopType::PlayOnceFullLastFrame
                | ReanimLoopType::LoopFullLastFrame
                | ReanimLoopType::PlayOnceFullLastFrameAndHold
        );
        let frame_count = if full_last { self.frame_count } else { self.frame_count - 1 };
        let anim_position = self.frame_start as f32 + self.anim_time * frame_count as f32;
        let anim_frame_before = anim_position.floor();
        let fraction = anim_position - anim_frame_before;
        let mut before = float_round_to_int(anim_frame_before);
        if before >= self.frame_start + self.frame_count - 1 {
            before = self.frame_start + self.frame_count - 1;
            let after = before;
            return FrameTime { fraction, frame_before: before, frame_after: after };
        }
        FrameTime {
            fraction,
            frame_before: before,
            frame_after: before + 1,
        }
    }

    /// Interpolated transform of a track at the given loop position.
    /// // ref: GetTransformAtTime (Reanimator.cpp:571-594)
    pub fn transform_at_time(&self, track_index: usize, ft: &FrameTime) -> ReanimTransform {
        let track = &self.definition.tracks[track_index];
        let before = &track.transforms[ft.frame_before as usize];
        let after = &track.transforms[ft.frame_after as usize];

        let mut out = ReanimTransform {
            trans_x: float_lerp(before.trans_x, after.trans_x, ft.fraction),
            trans_y: float_lerp(before.trans_y, after.trans_y, ft.fraction),
            skew_x: float_lerp(before.skew_x, after.skew_x, ft.fraction),
            skew_y: float_lerp(before.skew_y, after.skew_y, ft.fraction),
            scale_x: float_lerp(before.scale_x, after.scale_x, ft.fraction),
            scale_y: float_lerp(before.scale_y, after.scale_y, ft.fraction),
            alpha: float_lerp(before.alpha, after.alpha, ft.fraction),
            image: before.image.clone(),
            font: before.font.clone(),
            text: before.text.clone(),
            frame: before.frame,
        };

        // cut the transition to a blank frame when the track truncates
        // disappearing frames // ref: lines 590-593
        if before.frame != -1.0
            && after.frame == -1.0
            && ft.fraction > 0.0
            && self.track_instances[track_index].truncate_disappearing_frames
        {
            out.frame = -1.0;
        }
        out
    }

    /// Transform including any in-progress blend.
    /// // ref: GetCurrentTransform (Reanimator.cpp:553-569)
    pub fn current_transform(&self, track_index: usize, ft: &FrameTime) -> ReanimTransform {
        let mut t = self.transform_at_time(track_index, ft);
        let inst = &self.track_instances[track_index];
        if float_round_to_int(t.frame) >= 0 && inst.blend_counter > 0 {
            let factor = inst.blend_counter as f32 / inst.blend_time as f32;
            t = blend_transform(&t, &t, &inst.blend_transform, factor);
        }
        t
    }

    /// ref: MatrixFromTransform (Reanimator.cpp:596-610)
    pub fn matrix_from_transform(t: &ReanimTransform) -> Matrix3 {
        let skew_x = -t.skew_x.to_radians();
        let skew_y = -t.skew_y.to_radians();
        Matrix3 {
            m00: skew_x.cos() * t.scale_x,
            m10: -skew_x.sin() * t.scale_x,
            m20: 0.0,
            m01: skew_y.sin() * t.scale_y,
            m11: skew_y.cos() * t.scale_y,
            m21: 0.0,
            m02: t.trans_x,
            m12: t.trans_y,
            m22: 1.0,
        }
    }

    /// Advance playback by one logic update.
    /// // ref: Reanimation::Update (Reanimator.cpp:423-497)
    pub fn update(&mut self) {
        if self.frame_count == 0 || self.dead {
            return;
        }
        self.last_frame_time = self.anim_time;
        self.anim_time += SECONDS_PER_UPDATE * self.anim_rate / self.frame_count as f32;

        if self.anim_rate > 0.0 {
            match self.loop_type {
                ReanimLoopType::Loop | ReanimLoopType::LoopFullLastFrame => {
                    while self.anim_time >= 1.0 {
                        self.loop_count += 1;
                        self.anim_time -= 1.0;
                    }
                }
                ReanimLoopType::PlayOnce | ReanimLoopType::PlayOnceFullLastFrame => {
                    if self.anim_time >= 1.0 {
                        self.loop_count = 1;
                        self.anim_time = 1.0;
                        self.dead = true;
                    }
                }
                ReanimLoopType::PlayOnceAndHold
                | ReanimLoopType::PlayOnceFullLastFrameAndHold => {
                    if self.anim_time >= 1.0 {
                        self.loop_count = 1;
                        self.anim_time = 1.0;
                    }
                }
            }
        } else {
            match self.loop_type {
                ReanimLoopType::Loop | ReanimLoopType::LoopFullLastFrame => {
                    while self.anim_time < 0.0 {
                        self.loop_count += 1;
                        self.anim_time += 1.0;
                    }
                }
                ReanimLoopType::PlayOnce | ReanimLoopType::PlayOnceFullLastFrame => {
                    if self.anim_time < 0.0 {
                        self.loop_count = 1;
                        self.anim_time = 0.0;
                        self.dead = true;
                    }
                }
                ReanimLoopType::PlayOnceAndHold
                | ReanimLoopType::PlayOnceFullLastFrameAndHold => {
                    if self.anim_time < 0.0 {
                        self.loop_count = 1;
                        self.anim_time = 0.0;
                    }
                }
            }
        }
    }

    /// Frame span of the named track: start..=last non-blank frame.
    /// // ref: GetFramesForLayer (Reanimator.cpp:1036-1059)
    pub fn frames_for_layer(&self, track_name: &str) -> (i32, i32) {
        if self.definition.tracks.is_empty() {
            return (0, 0);
        }
        let Some(idx) = self.find_track_index(track_name) else {
            return (0, 1);
        };
        let track = &self.definition.tracks[idx];
        let mut frame_start = 0;
        let mut frame_count = 1;
        for (i, t) in track.transforms.iter().enumerate() {
            if t.frame >= 0.0 {
                frame_start = i as i32;
                break;
            }
        }
        for (j, t) in track.transforms.iter().enumerate().skip(frame_start as usize) {
            if t.frame >= 0.0 {
                frame_count = j as i32 - frame_start + 1;
            }
        }
        (frame_start, frame_count)
    }

    /// ref: SetFramesForLayer (Reanimator.cpp:1061-1069)
    pub fn set_frames_for_layer(&mut self, track_name: &str) {
        if self.anim_rate >= 0.0 {
            self.anim_time = 0.0;
        } else {
            self.anim_time = 0.999_999_9;
        }
        self.last_frame_time = -1.0;
        let (s, c) = self.frames_for_layer(track_name);
        self.frame_start = s;
        self.frame_count = c;
    }

    /// ref: PlayReanim (Reanimator.cpp:1308-1318)
    pub fn play_reanim(&mut self, track_name: &str, loop_type: ReanimLoopType, blend_time: i32, anim_rate: f32) {
        if blend_time > 0 {
            self.start_blend(blend_time);
        }
        if anim_rate != 0.0 {
            self.anim_rate = anim_rate;
        }
        self.loop_type = loop_type;
        self.loop_count = 0;
        self.set_frames_for_layer(track_name);
    }

    /// ref: StartBlend (Reanimator.cpp:1079+)
    pub fn start_blend(&mut self, blend_time: i32) {
        if self.frame_count == 0 {
            return;
        }
        // record the current pose as the blend source for every visible track
        let ft = self.frame_time();
        let mut poses = Vec::with_capacity(self.track_instances.len());
        for idx in 0..self.track_instances.len() {
            poses.push(self.current_transform(idx, &ft));
        }
        for (inst, pose) in self.track_instances.iter_mut().zip(poses) {
            if float_round_to_int(pose.frame) >= 0 {
                inst.blend_transform = pose;
                inst.blend_counter = blend_time;
                inst.blend_time = blend_time;
            }
        }
    }

    /// Decrement blend counters. Call once per update after `update()`.
    /// // ref: StartBlend update path (blend counter decrement)
    pub fn update_blend(&mut self) {
        for inst in &mut self.track_instances {
            if inst.blend_counter > 0 {
                inst.blend_counter -= 1;
            }
        }
    }

    /// Case-insensitive track lookup. // ref: FindTrackIndex
    pub fn find_track_index(&self, name: &str) -> Option<usize> {
        self.definition
            .tracks
            .iter()
            .position(|t| t.name.eq_ignore_ascii_case(name))
    }

    pub fn track_exists(&self, name: &str) -> bool {
        self.find_track_index(name).is_some()
    }

    /// Visible-frame check for a track at the current time.
    /// ref: DrawTrack early-outs (frame < 0 or alpha <= 0)
    pub fn track_visible(&self, track_index: usize, ft: &FrameTime) -> bool {
        let t = self.current_transform(track_index, ft);
        float_round_to_int(t.frame) >= 0 && t.alpha > 0.0
    }
}

/// Blend two transforms. // ref: BlendTransform (Reanimator.cpp:525-551)
pub fn blend_transform(
    result: &ReanimTransform,
    t1: &ReanimTransform,
    t2: &ReanimTransform,
    factor: f32,
) -> ReanimTransform {
    let out = ReanimTransform {
        trans_x: float_lerp(t1.trans_x, t2.trans_x, factor),
        trans_y: float_lerp(t1.trans_y, t2.trans_y, factor),
        scale_x: float_lerp(t1.scale_x, t2.scale_x, factor),
        scale_y: float_lerp(t1.scale_y, t2.scale_y, factor),
        alpha: float_lerp(t1.alpha, t2.alpha, factor),
        skew_x: blend_skew(t1.skew_x, t2.skew_x, factor),
        skew_y: blend_skew(t1.skew_y, t2.skew_y, factor),
        frame: t1.frame,
        font: t1.font.clone(),
        text: t1.text.clone(),
        image: t1.image.clone(),
    };
    let _ = result; // C++ writes into theResult; callers use the return value
    out
}

/// Skew blend ignoring the second value when more than 180 degrees apart.
/// ref: the while loops at Reanimator.cpp:533-543
fn blend_skew(a: f32, mut b: f32, factor: f32) -> f32 {
    if b > a + 180.0 {
        b = a;
    } else if b < a - 180.0 {
        b = a;
    }
    float_lerp(a, b, factor)
}

/// One draw instruction emitted by the frame walker.
#[derive(Debug, Clone, PartialEq)]
pub struct DrawCommand {
    pub track_index: usize,
    pub track_name: String,
    pub render_group: i32,
    /// Image resource id from the transform (e.g. IMAGE_REANIM_HEAD).
    pub image: Option<String>,
    /// Sprite cel index (round of transform frame).
    pub image_frame: i32,
    /// Composed matrix: overlay * track * pivot.
    pub matrix: Matrix3,
    pub alpha: f32,
}

impl Reanimation {
    /// Walk all visible tracks for a render group and emit draw commands.
    /// This is the headless equivalent of DrawRenderGroup/DrawTrack, up to
    /// but not including rasterization.
    /// // ref: DrawRenderGroup (Reanimator.cpp:927-951), DrawTrack (646-826)
    pub fn draw_commands(&self, render_group: i32) -> Vec<DrawCommand> {
        let mut out = Vec::new();
        if self.dead || self.definition.tracks.is_empty() {
            return out;
        }
        let ft = self.frame_time();
        for (idx, track) in self.definition.tracks.iter().enumerate() {
            let inst = &self.track_instances[idx];
            if inst.render_group != render_group {
                continue;
            }
            let t = self.current_transform(idx, &ft);
            let image_frame = float_round_to_int(t.frame);
            if image_frame < 0 {
                continue; // no image to draw
            }
            if t.alpha <= 0.0 {
                continue;
            }
            // pivot = half cel size of the current image; cel size is resolved
            // at raster time by the renderer, so the command records the raw
            // track matrix and the renderer pre-multiplies the pivot.
            let track_matrix = Self::matrix_from_transform(&t);
            let matrix = Matrix3::multiply(&self.overlay_matrix, &track_matrix);
            out.push(DrawCommand {
                track_index: idx,
                track_name: track.name.clone(),
                render_group,
                image: t.image.clone(),
                image_frame,
                matrix,
                alpha: t.alpha,
            });
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pvz_asset::reanim::parse_reanim;

    const SAMPLE: &str = "<fps>12</fps>
<track><name>body</name>
<t><x>0</x><y>0</y><sx>1</sx><sy>1</sy><f>0</f><a>1</a><i>IMG_A</i></t>
<t><x>10</x><y>0</y><f>1</f></t>
<t><x>20</x><y>0</y><f>-1</f></t>
</track>";

    #[test]
    fn frame_time_basic() {
        let def = parse_reanim(SAMPLE).unwrap();
        let mut r = Reanimation::new(def);
        // 3 frames, LOOP mode → frame_count - 1 span
        r.frame_start = 0;
        r.frame_count = 3;
        r.anim_time = 0.0;
        let ft = r.frame_time();
        assert_eq!((ft.frame_before, ft.frame_after, ft.fraction), (0, 1, 0.0));

        r.anim_time = 0.5;
        // position = 0 + 0.5 * (3-1) = 1.0 → exactly on frame 1
        let ft = r.frame_time();
        assert_eq!((ft.frame_before, ft.frame_after), (1, 2));
        assert!((ft.fraction - 0.0).abs() < 1e-6);

        r.anim_time = 1.0;
        let ft = r.frame_time();
        // clamped to the last frame
        assert_eq!((ft.frame_before, ft.frame_after), (2, 2));
    }

    #[test]
    fn interpolation_between_frames() {
        let def = parse_reanim(SAMPLE).unwrap();
        let mut r = Reanimation::new(def);
        r.frame_count = 3;
        r.anim_time = 0.25;
        // position = 0.25 * 2 = 0.5 → halfway between frames 0 and 1
        let ft = r.frame_time();
        let t = r.transform_at_time(0, &ft);
        assert!((t.trans_x - 5.0).abs() < 1e-5);
        // frame is NOT interpolated: it takes the before-frame value
        assert!((t.frame - 0.0).abs() < 1e-5);
    }

    #[test]
    fn truncate_disappearing_frame() {
        let def = parse_reanim(SAMPLE).unwrap();
        let mut r = Reanimation::new(def);
        r.frame_count = 3;
        r.anim_time = 0.75; // between frame 1 (f=1) and frame 2 (f=-1)
        let ft = r.frame_time();
        let t = r.transform_at_time(0, &ft);
        // truncate_disappearing_frames = true → cut to blank
        assert_eq!(t.frame, -1.0);

        // with truncation off the interpolated frame passes through
        let def2 = parse_reanim(SAMPLE).unwrap();
        let mut r2 = Reanimation::new(def2);
        r2.frame_count = 3;
        r2.track_instances[0].truncate_disappearing_frames = false;
        r2.anim_time = 0.75;
        let ft2 = r2.frame_time();
        let t2 = r2.transform_at_time(0, &ft2);
        // frame is the before-frame value (1.0), not interpolated with (-1)
        assert!((t2.frame - 1.0).abs() < 1e-5);
    }

    #[test]
    fn matrix_from_transform_identity_and_rotation() {
        let t = ReanimTransform { trans_x: 5.0, trans_y: 7.0, ..Default::default() };
        // note: Default leaves placeholder values; fill them explicitly
        let t = ReanimTransform {
            scale_x: 1.0,
            scale_y: 1.0,
            skew_x: 0.0,
            skew_y: 0.0,
            ..t
        };
        let m = Reanimation::matrix_from_transform(&t);
        assert_eq!(m.apply(0.0, 0.0), (5.0, 7.0));
        assert_eq!(m.apply(1.0, 0.0), (6.0, 7.0));

        // skew_y = 90° rotates +x into +y
        // skew_y = 90 rotates the +y basis axis (C++ uses -DEG_TO_RAD)
        let t2 = ReanimTransform { scale_x: 1.0, scale_y: 1.0, skew_x: 0.0, skew_y: 90.0, trans_x: 0.0, trans_y: 0.0, ..Default::default() };
        let m2 = Reanimation::matrix_from_transform(&t2);
        let (x, y) = m2.apply(0.0, 1.0);
        assert!((x + 1.0).abs() < 1e-5 && y.abs() < 1e-5, "got ({}, {})", x, y);
    }

    #[test]
    fn update_loops_and_dies() {
        let def = parse_reanim(SAMPLE).unwrap();
        let mut r = Reanimation::new(def);
        r.frame_count = 3;
        r.loop_type = ReanimLoopType::PlayOnce;
        // each update advances 0.01 * 12 / 3 = 0.04
        for _ in 0..24 {
            r.update();
        }
        // 24 * 0.04 = 0.96 < 1 → not dead yet
        assert!(!r.dead);
        r.update();
        assert!(r.dead);
        assert_eq!(r.anim_time, 1.0);

        let def2 = parse_reanim(SAMPLE).unwrap();
        let mut r2 = Reanimation::new(def2);
        r2.frame_count = 3;
        r2.loop_type = ReanimLoopType::Loop;
        for _ in 0..100 {
            r2.update();
        }
        assert!(!r2.dead);
        assert!(r2.loop_count >= 1);
    }

    #[test]
    fn frames_for_layer_skips_blank_head() {
        const S: &str = "<track><name>layer</name>
<t><f>-1</f></t>
<t><f>0</f><x>1</x></t>
<t><f>1</f><x>2</x></t>
<t><f>-1</f></t>
</track>";
        let def = parse_reanim(S).unwrap();
        let r = Reanimation::new(def);
        let (start, count) = r.frames_for_layer("layer");
        assert_eq!((start, count), (1, 2));
    }

    #[test]
    fn draw_commands_skip_blank_tracks() {
        let def = parse_reanim(SAMPLE).unwrap();
        let mut r = Reanimation::new(def);
        r.frame_count = 3;
        r.anim_time = 0.0;
        let cmds = r.draw_commands(RENDER_GROUP_NORMAL);
        assert_eq!(cmds.len(), 1);
        assert_eq!(cmds[0].image.as_deref(), Some("IMG_A"));
        assert_eq!(cmds[0].image_frame, 0);

        r.anim_time = 1.0; // frame 2 is blank
        let cmds2 = r.draw_commands(RENDER_GROUP_NORMAL);
        assert!(cmds2.is_empty());
    }
}