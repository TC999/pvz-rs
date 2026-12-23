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
/// ref: RENDER_GROUP_SHIELD (Zombie.cpp:50) -- the held shield / newspaper
pub const RENDER_GROUP_SHIELD: i32 = 1;
/// ref: RENDER_GROUP_OVER_SHIELD (Zombie.cpp:52) -- the arms holding it
pub const RENDER_GROUP_OVER_SHIELD: i32 = 3;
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
    /// Replacement image id for this track. // ref: mImageOverride
    pub image_override: Option<String>,
    /// Per-track colour multiply, RGBA in 0..1. // ref: mTrackColor (Color::White)
    pub track_color: [f32; 4],
    /// Draw without honouring any clip rect. // ref: mIgnoreClipRect
    pub ignore_clip_rect: bool,
    /// `true` leaves the reanimation's colour override out. // ref: mIgnoreColorOverride
    pub ignore_color_override: bool,
    /// `true` skips the extra additive pass for this track. // ref: mIgnoreExtraAdditiveColor
    pub ignore_extra_additive_color: bool,
}

impl Default for TrackInstance {
    // ref: ReanimatorTrackInstance::ReanimatorTrackInstance() (Reanimator.cpp:292-307)
    fn default() -> Self {
        Self {
            blend_counter: 0,
            blend_time: 0,
            blend_transform: ReanimTransform::default(),
            shake_x: 0.0,
            shake_y: 0.0,
            render_group: RENDER_GROUP_NORMAL,
            truncate_disappearing_frames: true,
            image_override: None,
            track_color: [1.0, 1.0, 1.0, 1.0], // ref: 304 -- mTrackColor = Color::White
            ignore_clip_rect: false,
            ignore_color_override: false,
            ignore_extra_additive_color: false,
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
    /// Base-pose frame: -1 = the current animation start, -2 = none.
    /// // ref: mFrameBasePose (NO_BASE_POSE = -2)
    pub frame_base_pose: i32,
    /// Whole-reanimation colour multiply, RGBA in 0..1. // ref: mColorOverride
    pub color_override: [f32; 4],
    /// Additive second pass colour. // ref: mExtraAdditiveColor
    pub extra_additive_color: [f32; 4],
    /// Draw the additive second pass. // ref: mEnableExtraAdditiveDraw
    pub enable_extra_additive_draw: bool,
    /// Overlay second pass colour (drawn over a white version of the image).
    /// // ref: mExtraOverlayColor
    pub extra_overlay_color: [f32; 4],
    /// Draw the overlay second pass. // ref: mEnableExtraOverlayDraw
    pub enable_extra_overlay_draw: bool,
    /// Pixel filter applied to every track image. // ref: mFilterEffect
    pub filter_effect: pvz_asset::filter::FilterEffect,
    /// The layer the current animation was started from.
    ///
    /// The C++ has no such field — it re-plays whatever `PlayReanim` names. The
    /// port keeps it so a caller can ask "is this animation already running?"
    /// and avoid restarting it every frame.
    pub current_layer: Option<String>,
}

/// 3x3 row-major matrix. // ref: SexyMatrix3 layout (m00..m22)
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Matrix3 {
    pub m00: f32,
    pub m01: f32,
    pub m02: f32,
    pub m10: f32,
    pub m11: f32,
    pub m12: f32,
    pub m20: f32,
    pub m21: f32,
    pub m22: f32,
}

impl Default for Matrix3 {
    fn default() -> Self {
        Self::identity()
    }
}

impl Matrix3 {
    pub fn identity() -> Self {
        Self {
            m00: 1.0,
            m01: 0.0,
            m02: 0.0,
            m10: 0.0,
            m11: 1.0,
            m12: 0.0,
            m20: 0.0,
            m21: 0.0,
            m22: 1.0,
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

    /// The full 3x3 inverse. // ref: SexyMatrix3Inverse (PvzpCommon.cpp:921-944)
    pub fn inverse(&self) -> Matrix3 {
        let det = (self.m22 * self.m11 - self.m21 * self.m12) * self.m00
            - (self.m22 * self.m10 - self.m20 * self.m12) * self.m01
            + (self.m21 * self.m10 - self.m20 * self.m11) * self.m02;
        let inv_det = 1.0 / det;
        Matrix3 {
            m00: (self.m22 * self.m11 - self.m21 * self.m12) * inv_det,
            m01: (self.m02 * self.m21 - self.m22 * self.m01) * inv_det,
            m02: (self.m12 * self.m01 - self.m02 * self.m11) * inv_det,
            m10: (self.m20 * self.m12 - self.m22 * self.m10) * inv_det,
            m11: (self.m00 * self.m22 - self.m02 * self.m20) * inv_det,
            m12: (self.m02 * self.m10 - self.m12 * self.m00) * inv_det,
            m20: (self.m21 * self.m10 - self.m20 * self.m11) * inv_det,
            m21: (self.m20 * self.m01 - self.m21 * self.m00) * inv_det,
            m22: (self.m00 * self.m11 - self.m10 * self.m01) * inv_det,
        }
    }
}

// ref: FloatLerp (PvzpCommon.h:177)
fn float_lerp(start: f32, end: f32, factor: f32) -> f32 {
    start + factor * (end - start)
}

// ref: FloatRoundToInt (PvzpCommon.h:178) — C-style round half away from zero
pub fn float_round_to_int(v: f32) -> i32 {
    if v > 0.0 {
        (v + 0.5) as i32
    } else {
        (v - 0.5) as i32
    }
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
            // ref: Reanimation::Reanimation() (Reanimator.cpp:309-333)
            frame_base_pose: -1,
            color_override: [1.0, 1.0, 1.0, 1.0],
            extra_additive_color: [1.0, 1.0, 1.0, 1.0],
            enable_extra_additive_draw: false,
            extra_overlay_color: [1.0, 1.0, 1.0, 1.0],
            enable_extra_overlay_draw: false,
            filter_effect: pvz_asset::filter::FilterEffect::None,
            current_layer: None,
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
        let frame_count = if full_last {
            self.frame_count
        } else {
            self.frame_count - 1
        };
        let anim_position = self.frame_start as f32 + self.anim_time * frame_count as f32;
        let anim_frame_before = anim_position.floor();
        let fraction = anim_position - anim_frame_before;
        let mut before = float_round_to_int(anim_frame_before);
        if before >= self.frame_start + self.frame_count - 1 {
            before = self.frame_start + self.frame_count - 1;
            let after = before;
            return FrameTime {
                fraction,
                frame_before: before,
                frame_after: after,
            };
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

    /// The matrix of a track's base-pose frame.
    ///
    /// An identity matrix when the reanimation has no base pose, or a matrix
    /// built from the transform at the base-pose frame.
    /// // ref: GetTrackBasePoseMatrix (Reanimator.cpp:996-1009)
    pub fn get_track_base_pose_matrix(&self, track_index: usize) -> Matrix3 {
        if self.frame_base_pose == -2 {
            return Matrix3::identity();
        }
        let base_pos = if self.frame_base_pose == -1 {
            self.frame_start
        } else {
            self.frame_base_pose
        };
        // clamp to the last frame: the C++ indexes mTransforms directly and the
        // callers only ever pass valid frames, the hand-built frame time here
        // stays defensive
        let last = (self.frame_start + self.frame_count - 1).max(0);
        let base_pos = base_pos.clamp(0, last);
        let ft = FrameTime {
            fraction: 0.0,
            frame_before: base_pos,
            frame_after: base_pos.min(last),
        };
        let transform = self.transform_at_time(track_index, &ft);
        Self::matrix_from_transform(&transform)
    }

    /// The track's transform matrix relative to its base pose, with the
    /// reanimation overlay applied. This is the matrix an attachment text or
    /// particle uses to move with a sliding track.
    /// // ref: GetAttachmentOverlayMatrix (Reanimator.cpp:1021-1034)
    pub fn attachment_overlay_matrix(&self, track_index: usize) -> Matrix3 {
        let ft = self.frame_time();
        let t = self.current_transform(track_index, &ft);
        let transform_matrix = Self::matrix_from_transform(&t);
        // apply the overlay matrix on top // ref: 1027
        // The C++ writes `SexyMatrix3Multiply(aTransformMatrix, mOverlayMatrix,
        // aTransformMatrix)`, i.e. result = mOverlayMatrix × transform, the
        // same left-to-right order `draw_commands` uses (overlay × track).
        // Getting it backwards only shows up once the track scales or rotates:
        // a plain stem swing is a translation, which commutes.
        let with_overlay = Matrix3::multiply(&self.overlay_matrix, &transform_matrix);
        let base_pose = self.get_track_base_pose_matrix(track_index);
        // the transform relative to the base pose: M * M_basepose^-1 // ref: 1033
        Matrix3::multiply(&with_overlay, &base_pose.inverse())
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
                ReanimLoopType::PlayOnceAndHold | ReanimLoopType::PlayOnceFullLastFrameAndHold => {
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
                ReanimLoopType::PlayOnceAndHold | ReanimLoopType::PlayOnceFullLastFrameAndHold => {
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
        for (j, t) in track
            .transforms
            .iter()
            .enumerate()
            .skip(frame_start as usize)
        {
            if t.frame >= 0.0 {
                frame_count = j as i32 - frame_start + 1;
            }
        }
        (frame_start, frame_count)
    }

    /// ref: SetFramesForLayer (Reanimator.cpp:1061-1069)
    pub fn set_frames_for_layer(&mut self, track_name: &str) {
        self.current_layer = Some(track_name.to_string());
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

    /// The layer the current animation was started from, if any.
    pub fn current_layer(&self) -> Option<&str> {
        self.current_layer.as_deref()
    }

    /// ref: PlayReanim (Reanimator.cpp:1308-1318)
    pub fn play_reanim(
        &mut self,
        track_name: &str,
        loop_type: ReanimLoopType,
        blend_time: i32,
        anim_rate: f32,
    ) {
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

    /// Show only one track, hiding every other. // ref: ShowOnlyTrack (1260-1266)
    pub fn show_only_track(&mut self, name: &str) {
        for (idx, track) in self.definition.tracks.iter().enumerate() {
            self.track_instances[idx].render_group = if track.name.eq_ignore_ascii_case(name) {
                RENDER_GROUP_NORMAL
            } else {
                RENDER_GROUP_HIDDEN
            };
        }
    }

    /// Put one track in a render group, leaving the rest alone.
    /// // ref: AssignRenderGroupToTrack (1268-1276) — only the first exact match
    pub fn assign_render_group_to_track(&mut self, name: &str, group: i32) {
        for (idx, track) in self.definition.tracks.iter().enumerate() {
            if track.name.eq_ignore_ascii_case(name) {
                self.track_instances[idx].render_group = group;
                return;
            }
        }
    }

    /// Replace one track's image, or clear the replacement with `None`.
    ///
    /// // ref: Reanimation::SetImageOverride (Reanimator.cpp:1264-1272) -- the
    /// callers are the damage paths (`TakeHelmDamage` 7744, `AnimateNuts` 3125,
    /// the selector's pressed sign) and `nullptr` restores the art the track
    /// itself names.
    pub fn set_image_override(&mut self, name: &str, image: Option<&str>) {
        if let Some(index) = self.find_track_index(name) {
            if let Some(instance) = self.track_instances.get_mut(index) {
                instance.image_override = image.map(str::to_string);
            }
        }
    }

    /// Read back a track's image override. // ref: GetImageOverride
    pub fn image_override(&self, name: &str) -> Option<&str> {
        let index = self.find_track_index(name)?;
        self.track_instances
            .get(index)?
            .image_override
            .as_deref()
    }

    /// Put every track whose name starts with `prefix` in a render group.
    /// // ref: AssignRenderGroupToPrefix (1278-1286)
    pub fn assign_render_group_to_prefix(&mut self, prefix: &str, group: i32) {
        for (idx, track) in self.definition.tracks.iter().enumerate() {
            // ref: 1284 -- the name must be at least as long as the prefix
            if track.name.len() >= prefix.len()
                && track.name[..prefix.len()].eq_ignore_ascii_case(prefix)
            {
                self.track_instances[idx].render_group = group;
            }
        }
    }

    pub fn track_exists(&self, name: &str) -> bool {
        self.find_track_index(name).is_some()
    }

    /// The render group a track currently sits in.
    /// // ref: `ReanimatorTrackInstance::mRenderGroup` (Reanimator.h) -- the C++
    /// // reads it back when a caller needs to know whether a part is showing.
    pub fn track_render_group(&self, track_index: usize) -> i32 {
        self.track_instances
            .get(track_index)
            .map(|inst| inst.render_group)
            .unwrap_or(RENDER_GROUP_HIDDEN)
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

/// The blend mode of one draw pass. // ref: Graphics::DRAWMODE_* (GLInterface)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DrawPass {
    Normal,
    Additive,
}

/// ref: ColorComponentMultiply (PvzpCommon.cpp:989-992) -- `a * b / 255` on
/// the 0..255 scale, i.e. a plain product on 0..1.
fn component_multiply(a: f32, b: f32) -> f32 {
    (a * b).clamp(0.0, 1.0)
}

/// ref: ColorsMultiply (PvzpCommon.cpp:994-1002).
#[allow(clippy::too_many_arguments)] // mirrors ColorsMultiply's eight components
fn multiply_colors(
    ar: f32,
    ag: f32,
    ab: f32,
    aa: f32,
    br: f32,
    bg: f32,
    bb: f32,
    ba: f32,
) -> [f32; 4] {
    [
        component_multiply(ar, br),
        component_multiply(ag, bg),
        component_multiply(ab, bb),
        component_multiply(aa, ba),
    ]
}

/// Skew blend ignoring the second value when more than 180 degrees apart.
/// ref: the while loops at Reanimator.cpp:533-543
fn blend_skew(a: f32, mut b: f32, factor: f32) -> f32 {
    #[allow(clippy::if_same_then_else)] // the C++ writes the two arms out
    if b > a + 180.0 {
        b = a;
    } else if b < a - 180.0 {
        b = a;
    }
    float_lerp(a, b, factor)
}

/// One draw instruction emitted by the frame walker.
///
/// The C++ `DrawTrack` composes the track colour
/// (`ColorsMultiply(track_color, color_override)`), then blits the image once
/// normally, once additively (`mEnableExtraAdditiveDraw`) and once over a
/// white version of the image (`mEnableExtraOverlayDraw`). Each of those
/// passes is one command with its own `draw_mode` / `tint`.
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
    /// RGB tint the image is multiplied by (the composed track colour).
    pub tint: [f32; 3],
    /// The blend mode of this pass. // ref: g->mDrawMode / DRAWMODE_ADDITIVE
    pub draw_mode: DrawPass,
    /// `true` draws the image recoloured white first (overlay pass source).
    /// // ref: FilterEffectGetImage(aImage, FILTER_EFFECT_WHITE)
    pub whiten: bool,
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

            // the fullscreen track draws a screen-sized filled rectangle with
            // no image at all. The C++ reaches that branch when the frame has
            // neither image nor text and the track is named "fullscreen"
            // (frame -1 means "no image") // ref: DrawTrack 747-752 / 818-824
            let is_fullscreen = t.image.is_none()
                && image_frame < 0
                && track.name.eq_ignore_ascii_case("fullscreen");

            if image_frame < 0 && !is_fullscreen {
                continue; // no image to draw
            }
            if t.alpha <= 0.0 && !is_fullscreen {
                continue;
            }

            // pivot = half cel size of the current image; cel size is resolved
            // at raster time by the renderer, so the command records the raw
            // track matrix and the renderer pre-multiplies the pivot.
            let track_matrix = Self::matrix_from_transform(&t);
            let mut matrix = Matrix3::multiply(&self.overlay_matrix, &track_matrix);
            // ref: DrawTrack (Reanimator.cpp:761) -- `SexyMatrix3Translation`
            // adds the track shake to the composed translation, after the
            // overlay and the track transform have been multiplied in.
            matrix.m02 += inst.shake_x;
            matrix.m12 += inst.shake_y;

            // ref: 655-659 -- aColor = track_color * color_override (unless the
            // track ignores the override)
            let (tr, tg, tb, ta) = (
                inst.track_color[0],
                inst.track_color[1],
                inst.track_color[2],
                inst.track_color[3],
            );
            let (or_, og, ob, oa) = (
                self.color_override[0],
                self.color_override[1],
                self.color_override[2],
                self.color_override[3],
            );
            let color = if inst.ignore_color_override {
                [tr, tg, tb, ta]
            } else {
                multiply_colors(tr, tg, tb, ta, or_, og, ob, oa)
            };
            // ref: 664 -- aImageAlpha = clamp(round(alpha * color.a) * 255)
            let image_alpha = (t.alpha * color[3]).clamp(0.0, 1.0);
            if image_alpha <= 0.0 && !is_fullscreen {
                continue;
            }
            let tint = [color[0], color[1], color[2]];

            // the image override replaces the transform image // ref: 705-709/715-718
            let image = inst.image_override.clone().or_else(|| t.image.clone());

            if is_fullscreen {
                // ref: 818-824 -- FillRect with the composed colour
                out.push(DrawCommand {
                    track_index: idx,
                    track_name: track.name.clone(),
                    render_group,
                    image: None,
                    image_frame: -1,
                    matrix,
                    alpha: image_alpha,
                    tint,
                    draw_mode: DrawPass::Normal,
                    whiten: false,
                });
                continue;
            }

            // normal pass
            out.push(DrawCommand {
                track_index: idx,
                track_name: track.name.clone(),
                render_group,
                image: image.clone(),
                image_frame,
                matrix,
                alpha: image_alpha,
                tint,
                draw_mode: DrawPass::Normal,
                whiten: false,
            });
            // ref: 772-775 / 797-799 -- additive second pass, unless this track
            // ignores it
            if self.enable_extra_additive_draw && !inst.ignore_extra_additive_color {
                let (er, eg, eb, ea) = (
                    self.extra_additive_color[0],
                    self.extra_additive_color[1],
                    self.extra_additive_color[2],
                    self.extra_additive_color[3],
                );
                // ref: 675 -- alpha *= image alpha (component multiply)
                let pass_alpha = component_multiply(ea, image_alpha);
                out.push(DrawCommand {
                    track_index: idx,
                    track_name: track.name.clone(),
                    render_group,
                    image: image.clone(),
                    image_frame,
                    matrix,
                    alpha: pass_alpha,
                    tint: [er, eg, eb],
                    draw_mode: DrawPass::Additive,
                    whiten: false,
                });
            }
            // ref: 776-780 / 801-805 -- overlay second pass: the white version
            // of the image multiplied by the overlay colour
            if self.enable_extra_overlay_draw {
                let (vr, vg, vb, va) = (
                    self.extra_overlay_color[0],
                    self.extra_overlay_color[1],
                    self.extra_overlay_color[2],
                    self.extra_overlay_color[3],
                );
                let pass_alpha = component_multiply(va, image_alpha);
                out.push(DrawCommand {
                    track_index: idx,
                    track_name: track.name.clone(),
                    render_group,
                    image,
                    image_frame,
                    matrix,
                    alpha: pass_alpha,
                    tint: [vr, vg, vb],
                    draw_mode: DrawPass::Normal,
                    whiten: true,
                });
            }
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

    /// ref: AssignRenderGroupToTrack / AssignRenderGroupToPrefix / ShowOnlyTrack
    /// (Reanimator.cpp:1260-1286) — the selector splits its backdrop into two
    /// groups so the clouds can paint between them.
    #[test]
    fn render_group_assignment_matches_the_cpp() {
        const TWO_TRACKS: &str = "<fps>12</fps>
<track><name>SelectorScreen_BG</name>
<t><x>0</x><y>0</y><f>0</f><i>IMG_BG</i></t>
</track>
<track><name>SelectorScreen_BG_Right</name>
<t><x>0</x><y>0</y><f>0</f><i>IMG_RIGHT</i></t>
</track>
<track><name>flower1</name>
<t><x>0</x><y>0</y><f>0</f><i>IMG_FLOWER</i></t>
</track>";
        let def = parse_reanim(TWO_TRACKS).unwrap();
        let mut r = Reanimation::new(def);
        r.frame_start = 0;
        r.frame_count = 1;
        r.anim_time = 0.0;

        // everything starts in the normal group
        assert!(r
            .track_instances
            .iter()
            .all(|t| t.render_group == RENDER_GROUP_NORMAL));
        assert_eq!(r.draw_commands(1).len(), 0);

        // ref: 1268-1276 -- only the first exact match moves, so
        // "SelectorScreen_BG_Right" must stay in group 0
        r.assign_render_group_to_track("SelectorScreen_BG", 1);
        let g0 = r.draw_commands(RENDER_GROUP_NORMAL);
        let g1 = r.draw_commands(1);
        assert_eq!(g1.len(), 1, "only the exact BG track moves");
        assert_eq!(g1[0].image.as_deref(), Some("IMG_BG"));
        assert_eq!(g0.len(), 2, "BG_Right and flower1 stay in the normal group");

        // ref: 1278-1286 -- the prefix form matches every track that starts
        // with the prefix, case-insensitively
        r.assign_render_group_to_prefix("flower", RENDER_GROUP_HIDDEN);
        let g0 = r.draw_commands(RENDER_GROUP_NORMAL);
        assert_eq!(g0.len(), 1, "the flower is hidden");
        assert_eq!(g0[0].image.as_deref(), Some("IMG_RIGHT"));

        // ShowOnlyTrack hides everything but one track // ref: 1260-1266
        let mut r2 = Reanimation::new(parse_reanim(TWO_TRACKS).unwrap());
        r2.frame_start = 0;
        r2.frame_count = 1;
        r2.anim_time = 0.0;
        r2.show_only_track("flower1");
        let cmds = r2.draw_commands(RENDER_GROUP_NORMAL);
        assert_eq!(cmds.len(), 1);
        assert_eq!(cmds[0].image.as_deref(), Some("IMG_FLOWER"));
    }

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
        let t = ReanimTransform {
            trans_x: 5.0,
            trans_y: 7.0,
            ..Default::default()
        };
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
        let t2 = ReanimTransform {
            scale_x: 1.0,
            scale_y: 1.0,
            skew_x: 0.0,
            skew_y: 90.0,
            trans_x: 0.0,
            trans_y: 0.0,
            ..Default::default()
        };
        let m2 = Reanimation::matrix_from_transform(&t2);
        let (x, y) = m2.apply(0.0, 1.0);
        assert!(
            (x + 1.0).abs() < 1e-5 && y.abs() < 1e-5,
            "got ({}, {})",
            x,
            y
        );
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

    #[test]
    fn extra_additive_and_overlay_passes_follow_the_draw_flags() {
        let def = parse_reanim(SAMPLE).unwrap();
        let mut r = Reanimation::new(def);
        r.frame_count = 3;
        r.anim_time = 0.0;
        // ref: Plant.cpp:2688 / Zombie.cpp:5761 -- the flags ride on the
        // reanimation, the colours default to white
        r.enable_extra_additive_draw = true;
        r.enable_extra_overlay_draw = true;
        r.extra_additive_color = [1.0, 0.5, 0.0, 0.8];
        r.extra_overlay_color = [0.2, 0.4, 0.6, 0.9];
        let cmds = r.draw_commands(RENDER_GROUP_NORMAL);
        assert_eq!(cmds.len(), 3, "normal + additive + overlay");
        assert_eq!(cmds[0].draw_mode, DrawPass::Normal);
        assert!(!cmds[0].whiten);
        assert_eq!(cmds[1].draw_mode, DrawPass::Additive);
        assert_eq!(cmds[1].tint, [1.0, 0.5, 0.0]);
        assert!(
            (cmds[1].alpha - 0.8).abs() < 1e-5,
            "additive alpha = extra alpha * image alpha"
        );
        assert_eq!(cmds[2].draw_mode, DrawPass::Normal);
        assert!(
            cmds[2].whiten,
            "the overlay pass samples the whitened image"
        );
        assert_eq!(cmds[2].tint, [0.2, 0.4, 0.6]);

        // the track can opt out of the additive pass only // ref: 772
        r.track_instances[0].ignore_extra_additive_color = true;
        let cmds2 = r.draw_commands(RENDER_GROUP_NORMAL);
        assert_eq!(cmds2.len(), 2, "additive skipped, overlay kept");
        assert!(cmds2.iter().all(|c| c.draw_mode != DrawPass::Additive));
    }

    #[test]
    fn color_override_multiplies_the_track_color() {
        let def = parse_reanim(SAMPLE).unwrap();
        let mut r = Reanimation::new(def);
        r.frame_count = 3;
        r.anim_time = 0.0;
        // ref: 655-659 -- aColor = track_color * color_override
        r.color_override = [1.0, 0.0, 0.5, 0.5];
        r.track_instances[0].track_color = [0.5, 1.0, 0.5, 1.0];
        let cmds = r.draw_commands(RENDER_GROUP_NORMAL);
        assert_eq!(cmds[0].tint, [0.5, 0.0, 0.25]);
        assert!(
            (cmds[0].alpha - 0.5).abs() < 1e-5,
            "image alpha = transform alpha * colour alpha"
        );

        // ignore_color_override keeps the track colour // ref: 656
        r.track_instances[0].ignore_color_override = true;
        let cmds2 = r.draw_commands(RENDER_GROUP_NORMAL);
        assert_eq!(cmds2[0].tint, [0.5, 1.0, 0.5]);
        assert!((cmds2[0].alpha - 1.0).abs() < 1e-5);
    }

    #[test]
    fn image_override_replaces_the_transform_image() {
        let def = parse_reanim(SAMPLE).unwrap();
        let mut r = Reanimation::new(def);
        r.frame_count = 3;
        r.anim_time = 0.0;
        // ref: 705-709/715-718 -- mImageOverride wins over the transform image
        r.track_instances[0].image_override = Some("IMG_OVERRIDE".to_string());
        let cmds = r.draw_commands(RENDER_GROUP_NORMAL);
        assert_eq!(cmds[0].image.as_deref(), Some("IMG_OVERRIDE"));
    }

    #[test]
    fn attachment_overlay_carries_the_track_motion_from_its_base_pose() {
        // ref: GetAttachmentOverlayMatrix (Reanimator.cpp:1021-1034) -- the
        // matrix an attachment rides on is `mOverlayMatrix × track × base⁻¹`,
        // in that order. The pea shooter's head is attached to the body's
        // `anim_stem` this way, which is what makes it swing with the stem
        // instead of hanging in mid-air.
        const STEM: &str = "<fps>12</fps>
<track><name>anim_stem</name>
<t><x>0</x><y>0</y><sx>1</sx><sy>1</sy><f>0</f><i>IMG_STEM</i></t>
<t><x>0</x><y>50</y><sx>1.5</sx><sy>1.5</sy><f>0</f><i>IMG_STEM</i></t>
</track>";
        let def = parse_reanim(STEM).unwrap();
        let mut r = Reanimation::new(def);
        r.frame_start = 0;
        r.frame_count = 2;
        r.anim_time = 0.0;
        // the base pose is frame 0 (the idle pose the head was attached in)
        r.frame_base_pose = 0;
        // the plant sits at (220, 30): the same placement draw_commands uses
        r.overlay_matrix = Matrix3::translation(220.0, 30.0);

        // on the base pose the attachment is exactly the reanimation placement
        let (x, y) = r.attachment_overlay_matrix(0).apply(0.0, 0.0);
        assert!((x - 220.0).abs() < 1e-4 && (y - 30.0).abs() < 1e-4, "{x},{y}");

        // on the swung frame the stem has slid 50 px down, so the attachment
        // lands at (220, 30 + 50): the overlay is applied *after* the track.
        // Composing them the other way round would scale the plant placement
        // itself (x = 1.5 * 220 = 330, y = 50 + 1.5 * 30 = 95), which is how
        // this used to be written.
        r.anim_time = 1.0;
        let (x, y) = r.attachment_overlay_matrix(0).apply(0.0, 0.0);
        assert!((x - 220.0).abs() < 1e-4, "x = {x}");
        assert!((y - 80.0).abs() < 1e-4, "y = {y}");
    }

    #[test]
    fn the_fullscreen_track_draws_a_solid_fill() {
        // ref: DrawTrack 749-752 -- a track named "fullscreen" with no image
        // fills the screen instead of being skipped
        const S: &str = "<track><name>fullscreen</name>
<t><x>0</x><y>0</y><sx>1</sx><sy>1</sy><f>-1</f><a>1</a></t>
</track>";
        let def = parse_reanim(S).unwrap();
        let mut r = Reanimation::new(def);
        r.frame_count = 1;
        r.anim_time = 0.0;
        let cmds = r.draw_commands(RENDER_GROUP_NORMAL);
        assert_eq!(cmds.len(), 1);
        assert_eq!(cmds[0].image, None);
        assert_eq!(cmds[0].image_frame, -1);
        // tint defaults to the composed white colour
        assert_eq!(cmds[0].tint, [1.0, 1.0, 1.0]);
    }
}
