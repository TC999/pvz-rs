// SPDX-License-Identifier: LGPL-3.0-or-later
//! `particles/*.xml` -- the particle emitter definitions.
//!
//! Clean-room translation of the data half of `src/PvzpLib/PvzpParticle.{h,cpp}`:
//!
//! - `PvzpEmitterDefinition` (PvzpParticle.h:120-172) and its defaults
//!   (`PvzpEmitterDefinitionConstructor`, Definition.cpp:187-203, plus the
//!   `FloatTrackSetDefault` pass, PvzpParticle.cpp:159-195),
//! - `PvzpParticleDefinition` (175-180) -- one file is a list of `<Emitter>`s,
//! - `FloatParameterTrack` / `FloatParameterTrackNode` (Definition.h:85-101),
//!   the track-string grammar and its evaluation (Definition.cpp:869-1020,
//!   Definition.h:198-234).
//!
//! A file may hold several emitters: `ScreenFlash.xml` holds one, `Award.xml`
//! holds a dozen. The loader re-derives what the C++ reflection loader does for
//! the particle maps, without the reflection layer or its compiled-cache byte
//! format.

use pvz_core::curve::curve_evaluate;
use pvz_core::enums::PvzpCurves;

use crate::xml::Element;

/// `MAX_PARTICLE_FIELDS` (PvzpParticle.h) -- the cap on stacked fields.
pub const MAX_PARTICLE_FIELDS: usize = 4;

/// `EmitterType` (ConstEnums.h:371-378)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum EmitterType {
    Circle = 0,
    #[default]
    Box = 1,
    BoxPath = 2,
    CirclePath = 3,
    CircleEvenSpacing = 4,
}

impl EmitterType {
    /// ref: gEmitterTypeSymbols (Definition.cpp:64-67)
    fn from_name(name: &str) -> Option<Self> {
        match name.to_ascii_lowercase().as_str() {
            "circle" => Some(EmitterType::Circle),
            "box" => Some(EmitterType::Box),
            "boxpath" => Some(EmitterType::BoxPath),
            "circlepath" => Some(EmitterType::CirclePath),
            "circleevenspacing" => Some(EmitterType::CircleEvenSpacing),
            _ => None,
        }
    }
}

/// `ParticleFieldType` (PvzpParticle.h:59-74)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(i32)]
pub enum ParticleFieldType {
    #[default]
    Invalid = 0,
    Friction = 1,
    Acceleration = 2,
    Attractor = 3,
    MaxVelocity = 4,
    Velocity = 5,
    Position = 6,
    SystemPosition = 7,
    GroundConstraint = 8,
    Shake = 9,
    Circle = 10,
    Away = 11,
}

impl ParticleFieldType {
    /// ref: gParticleTypeSymbols (Definition.cpp:68-72)
    fn from_name(name: &str) -> Option<Self> {
        match name.to_ascii_lowercase().as_str() {
            "friction" => Some(ParticleFieldType::Friction),
            "acceleration" => Some(ParticleFieldType::Acceleration),
            "attractor" => Some(ParticleFieldType::Attractor),
            "maxvelocity" => Some(ParticleFieldType::MaxVelocity),
            "velocity" => Some(ParticleFieldType::Velocity),
            "position" => Some(ParticleFieldType::Position),
            "systemposition" => Some(ParticleFieldType::SystemPosition),
            "groundconstraint" => Some(ParticleFieldType::GroundConstraint),
            "shake" => Some(ParticleFieldType::Shake),
            "circle" => Some(ParticleFieldType::Circle),
            "away" => Some(ParticleFieldType::Away),
            _ => None,
        }
    }
}

/// `ParticleFlags` (PvzpParticle.h:43-57) as the bit the XML sets.
///
/// ref: gParticleFlagSymbols (Definition.cpp:59-63) -- note the table's values
/// are the *bit index*, so `ParticleLoops` is bit 4 and `SystemLoops` bit 3.
pub mod particle_flag {
    pub const RANDOM_LAUNCH_SPIN: u32 = 1 << 0;
    pub const ALIGN_LAUNCH_SPIN: u32 = 1 << 1;
    pub const ALIGN_TO_PIXELS: u32 = 1 << 2;
    pub const SYSTEM_LOOPS: u32 = 1 << 3;
    pub const PARTICLE_LOOPS: u32 = 1 << 4;
    pub const PARTICLES_DONT_FOLLOW: u32 = 1 << 5;
    pub const RANDOM_START_TIME: u32 = 1 << 6;
    pub const DIE_IF_OVERLOADED: u32 = 1 << 7;
    pub const ADDITIVE: u32 = 1 << 8;
    pub const FULLSCREEN: u32 = 1 << 9;
    pub const SOFTWARE_ONLY: u32 = 1 << 10;
    pub const HARDWARE_ONLY: u32 = 1 << 11;
}

/// ref: gParticleFlagSymbols -- the element name and the bit it sets.
pub const FLAG_SYMBOLS: [(&str, u32); 12] = [
    ("RandomLaunchSpin", particle_flag::RANDOM_LAUNCH_SPIN),
    ("AlignLaunchSpin", particle_flag::ALIGN_LAUNCH_SPIN),
    ("AlignToPixel", particle_flag::ALIGN_TO_PIXELS),
    ("ParticleLoops", particle_flag::PARTICLE_LOOPS),
    ("SystemLoops", particle_flag::SYSTEM_LOOPS),
    ("ParticlesDontFollow", particle_flag::PARTICLES_DONT_FOLLOW),
    ("RandomStartTime", particle_flag::RANDOM_START_TIME),
    ("DieIfOverloaded", particle_flag::DIE_IF_OVERLOADED),
    ("Additive", particle_flag::ADDITIVE),
    ("FullScreen", particle_flag::FULLSCREEN),
    ("SoftwareOnly", particle_flag::SOFTWARE_ONLY),
    ("HardwareOnly", particle_flag::HARDWARE_ONLY),
];

/// One float-track node (Definition.h:85-93).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TrackNode {
    /// start time of the stage, in 0..1; `-1` means "not stated yet"
    pub time: f32,
    pub low_value: f32,
    pub high_value: f32,
    /// easing toward the next node
    pub curve: PvzpCurves,
    /// probability distribution between low and high inside this stage
    pub distribution: PvzpCurves,
}

impl Default for TrackNode {
    /// A fresh node: no stated time (`-1`), both curves linear, values zero --
    /// ref: `FloatParameterTrackNode aTrackNode = FloatParameterTrackNode();`
    /// (Definition.cpp:884) after the zeroed allocation.
    fn default() -> Self {
        Self {
            time: -1.0,
            low_value: 0.0,
            high_value: 0.0,
            curve: PvzpCurves::CurveLinear,
            distribution: PvzpCurves::CurveLinear,
        }
    }
}

/// A float parameter track. A track whose first node is constant counts as
/// "not set" (Definition.h:198-201); an empty one evaluates to `0.0`.
pub type FloatTrack = Vec<TrackNode>;

/// One `<Field>` / `<SystemField>` (PvzpParticle.h:104-110).
#[derive(Debug, Clone, PartialEq)]
pub struct ParticleFieldDef {
    pub field_type: ParticleFieldType,
    pub x: FloatTrack,
    pub y: FloatTrack,
}

/// One `<Emitter>` (PvzpParticle.h:120-172).
#[derive(Debug, Clone, PartialEq)]
pub struct EmitterDef {
    pub image: Option<String>,
    /// The same id as [`Self::image`], interned as a `'static` str when the
    /// file is parsed: a draw command carries the sprite id, and a leaked-once
    /// per definition image id keeps the command `Copy` without a per-frame
    /// allocation. Interning happens once per parsed file.
    pub image_id: Option<&'static str>,
    pub image_col: i32,
    pub image_row: i32,
    pub image_frames: i32,
    pub animated: i32,
    pub particle_flags: u32,
    pub emitter_type: EmitterType,
    pub name: String,
    pub on_duration: String,
    pub system_duration: FloatTrack,
    pub cross_fade_duration: FloatTrack,
    pub spawn_rate: FloatTrack,
    pub spawn_min_active: FloatTrack,
    pub spawn_max_active: FloatTrack,
    pub spawn_max_launched: FloatTrack,
    pub emitter_radius: FloatTrack,
    pub emitter_offset_x: FloatTrack,
    pub emitter_offset_y: FloatTrack,
    pub emitter_box_x: FloatTrack,
    pub emitter_box_y: FloatTrack,
    pub emitter_skew_x: FloatTrack,
    pub emitter_skew_y: FloatTrack,
    pub emitter_path: FloatTrack,
    pub particle_duration: FloatTrack,
    pub launch_speed: FloatTrack,
    pub launch_angle: FloatTrack,
    pub system_red: FloatTrack,
    pub system_green: FloatTrack,
    pub system_blue: FloatTrack,
    pub system_alpha: FloatTrack,
    pub system_brightness: FloatTrack,
    pub particle_fields: Vec<ParticleFieldDef>,
    pub system_fields: Vec<ParticleFieldDef>,
    pub particle_red: FloatTrack,
    pub particle_green: FloatTrack,
    pub particle_blue: FloatTrack,
    pub particle_alpha: FloatTrack,
    pub particle_brightness: FloatTrack,
    pub particle_spin_angle: FloatTrack,
    pub particle_spin_speed: FloatTrack,
    pub particle_scale: FloatTrack,
    pub particle_stretch: FloatTrack,
    pub collision_reflect: FloatTrack,
    pub collision_spin: FloatTrack,
    pub clip_top: FloatTrack,
    pub clip_bottom: FloatTrack,
    pub clip_left: FloatTrack,
    pub clip_right: FloatTrack,
    pub animation_rate: FloatTrack,
}

impl EmitterDef {
    /// `<Name>` for a nameless emitter: the C++ leaves it empty, and the name
    /// is the only way `CrossFade` finds a sibling emitter.
    pub fn has_flag(&self, bit: u32) -> bool {
        self.particle_flags & bit != 0
    }
}

impl Default for EmitterDef {
    /// ref: `PvzpEmitterDefinitionConstructor` (Definition.cpp:187-203) and the
    /// `FloatTrackSetDefault` pass that follows the file load
    /// (PvzpParticle.cpp:159-195).
    fn default() -> Self {
        fn constant(v: f32) -> FloatTrack {
            if v == 0.0 {
                Vec::new()
            } else {
                vec![TrackNode {
                    time: 0.0,
                    low_value: v,
                    high_value: v,
                    curve: PvzpCurves::CurveConstant,
                    distribution: PvzpCurves::CurveLinear,
                }]
            }
        }
        Self {
            image: None,
            image_id: None,
            image_col: 0,
            image_row: 0,
            image_frames: 1,
            animated: 0,
            particle_flags: 0,
            emitter_type: EmitterType::Box,
            name: String::new(),
            on_duration: String::new(),
            system_duration: constant(0.0),
            cross_fade_duration: constant(0.0),
            spawn_rate: constant(0.0),
            spawn_min_active: constant(-1.0),
            spawn_max_active: constant(-1.0),
            spawn_max_launched: constant(-1.0),
            emitter_radius: constant(0.0),
            emitter_offset_x: constant(0.0),
            emitter_offset_y: constant(0.0),
            emitter_box_x: constant(0.0),
            emitter_box_y: constant(0.0),
            emitter_skew_x: constant(0.0),
            emitter_skew_y: constant(0.0),
            emitter_path: constant(0.0),
            particle_duration: constant(100.0),
            launch_speed: constant(0.0),
            launch_angle: constant(0.0),
            system_red: constant(1.0),
            system_green: constant(1.0),
            system_blue: constant(1.0),
            system_alpha: constant(1.0),
            system_brightness: constant(1.0),
            particle_fields: Vec::new(),
            system_fields: Vec::new(),
            particle_red: constant(1.0),
            particle_green: constant(1.0),
            particle_blue: constant(1.0),
            particle_alpha: constant(1.0),
            particle_brightness: constant(1.0),
            particle_spin_angle: constant(0.0),
            particle_spin_speed: constant(0.0),
            particle_scale: constant(1.0),
            particle_stretch: constant(1.0),
            collision_reflect: constant(0.0),
            collision_spin: constant(0.0),
            clip_top: constant(0.0),
            clip_bottom: constant(0.0),
            clip_left: constant(0.0),
            clip_right: constant(0.0),
            animation_rate: constant(0.0),
        }
    }
}

/// A whole file: one or more emitters (PvzpParticle.h:175-180).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ParticleDefinition {
    pub emitters: Vec<EmitterDef>,
}

impl ParticleDefinition {
    /// A multi-emitter file looks its emitters up by `<Name>`.
    pub fn emitter(&self, name: &str) -> Option<&EmitterDef> {
        self.emitters.iter().find(|e| e.name == name)
    }
}

/// ref: `FloatTrackIsSet` (Definition.h:198-201)
pub fn is_set(track: &FloatTrack) -> bool {
    !track.is_empty() && track[0].curve != PvzpCurves::CurveConstant
}

/// ref: `FloatTrackIsConstantZero` (Definition.cpp:1337-1340)
pub fn is_constant_zero(track: &FloatTrack) -> bool {
    track.is_empty()
        || (track.len() == 1 && track[0].low_value == 0.0 && track[0].high_value == 0.0)
}

/// ref: `FloatTrackEvaluate` (Definition.h:205-229).
///
/// `interp` picks the point inside each node's `[low, high]` window; the curve
/// between two nodes carries the time fraction across.
pub fn evaluate(track: &FloatTrack, time_value: f32, interp: f32) -> f32 {
    if track.is_empty() {
        return 0.0;
    }
    if time_value < track[0].time {
        let n = &track[0];
        return curve_evaluate(interp, n.low_value, n.high_value, n.distribution);
    }
    for i in 1..track.len() {
        let next = &track[i];
        if time_value <= next.time {
            let cur = &track[i - 1];
            let span = next.time - cur.time;
            let fraction = if span == 0.0 {
                0.0
            } else {
                (time_value - cur.time) / span
            };
            let left = curve_evaluate(interp, cur.low_value, cur.high_value, cur.distribution);
            let right = curve_evaluate(interp, next.low_value, next.high_value, next.distribution);
            return curve_evaluate(fraction, left, right, cur.curve);
        }
    }
    let last = &track[track.len() - 1];
    curve_evaluate(interp, last.low_value, last.high_value, last.distribution)
}

/// ref: `FloatTrackEvaluateFromLastTime` (Definition.h:231-234) -- a negative
/// last-time value (the particle's first frame) evaluates as time 0.
pub fn evaluate_from_last_time(track: &FloatTrack, time_value: f32, interp: f32) -> f32 {
    if time_value < 0.0 {
        0.0
    } else {
        evaluate(track, time_value, interp)
    }
}

// =====================================================================
// The track-string grammar (Definition.cpp:869-1020)
// =====================================================================

/// ref: gDefTrackEaseSymbols -- walked in table order with a prefix match, so
/// the longer spellings come first (`EaseInOut` before `EaseIn`).
const EASE_SYMBOLS: [(&str, PvzpCurves); 12] = [
    ("EaseInOutWeak", PvzpCurves::CurveEaseInOutWeak),
    ("FastInOutWeak", PvzpCurves::CurveFastInOutWeak),
    ("EaseInOut", PvzpCurves::CurveEaseInOut),
    ("FastInOut", PvzpCurves::CurveFastInOut),
    ("EaseIn", PvzpCurves::CurveEaseIn),
    ("EaseOut", PvzpCurves::CurveEaseOut),
    ("EaseSinWave", PvzpCurves::CurveEaseSinWave),
    ("BounceFastMiddle", PvzpCurves::CurveBounceFastMiddle),
    ("BounceSlowMiddle", PvzpCurves::CurveBounceSlowMiddle),
    ("Bounce", PvzpCurves::CurveBounce),
    ("SinWave", PvzpCurves::CurveSinWave),
    ("Linear", PvzpCurves::CurveLinear),
];

/// ref: `DefinitionReadFloatTrackField` (Definition.cpp:869-1020).
///
/// The grammar, node by node:
///
/// ```text
///   [.5 2] [2.5 4.5],40 [5 10]     three nodes, the second starts at 0.40
///   .5 1,50                        two nodes, no ranges, only a time
///   .4 EaseIn 10,10                .4 with an EaseIn distribution to 10 at 0.10
/// ```
///
/// A `[low EaseXxx high]` node's ease is its **distribution**; a plain
/// `low EaseXxx high` node's ease is its **curve**. Nodes start at time `-1`;
/// the second pass spreads the unstated times evenly between the stated ones
/// and ends the last run at `1.0`.
pub fn parse_track(text: &str) -> Result<FloatTrack, crate::ParticleError> {
    let bad = || crate::ParticleError::BadTrack(text.to_string());
    let tokens = tokenize(text);
    let mut nodes: Vec<TrackNode> = Vec::new();
    let mut index = 0usize;
    while index < tokens.len() {
        let mut node = TrackNode {
            time: -1.0,
            curve: PvzpCurves::CurveLinear,
            distribution: PvzpCurves::CurveLinear,
            ..Default::default()
        };
        match &tokens[index] {
            Token::Range { .. } => {
                if let Token::Range {
                    low,
                    distribution,
                    high,
                } = &tokens[index]
                {
                    node.low_value = *low;
                    node.high_value = high.unwrap_or(*low);
                    node.distribution = *distribution;
                }
                index += 1;
                // ref: 930-935 -- a `,time` may follow the closing bracket
                if let Some(Token::Time(time)) = tokens.get(index) {
                    node.time = *time;
                    index += 1;
                }
            }
            Token::Value(value) => {
                node.low_value = *value;
                node.high_value = *value;
                index += 1;
                // ref: 947-952 -- an optional `,time`
                if let Some(Token::Time(time)) = tokens.get(index) {
                    node.time = *time;
                    index += 1;
                }
                // ref: 955-966 -- an easing names the curve and swallows the
                // value that follows it (`low EaseIn high`)
                if let Some(Token::Ease(curve)) = tokens.get(index) {
                    node.curve = *curve;
                    index += 1;
                    if let Some(Token::Value(high)) = tokens.get(index) {
                        node.high_value = *high;
                        index += 1;
                    }
                    // a range expression may follow the curve instead
                }
            }
            Token::Time(time) => {
                // a stray time attaches to the previous node
                if let Some(last) = nodes.last_mut() {
                    last.time = *time;
                }
                index += 1;
                continue;
            }
            Token::Ease(curve) => {
                // a bare easing applies to the previous node's transition
                if let Some(last) = nodes.last_mut() {
                    last.curve = *curve;
                }
                index += 1;
                continue;
            }
        }
        nodes.push(node);
    }
    if nodes.is_empty() {
        return Err(bad());
    }
    // ref: 971-972 -- the C++ pushes the node it collected one last time, which
    // leaves a duplicate whose start time the spread pass later sets to 1.0:
    // that duplicate is the value the track holds past its last stated node.
    nodes.push(*nodes.last().expect("checked non-empty"));
    spread_times(&mut nodes);
    Ok(nodes)
}

/// One piece of the track grammar (Definition.cpp:869-1020).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Token {
    /// a bare number: `low` (and `high` when an easing split it from a second one)
    Value(f32),
    /// `[low]`, `[low high]` or `[low EaseXxx high]`
    Range {
        low: f32,
        distribution: PvzpCurves,
        high: Option<f32>,
    },
    /// `,40` -- the node's start time, already divided by 100
    Time(f32),
    /// an easing symbol: its meaning depends on where it sits
    Ease(PvzpCurves),
}

/// Split a track string into its grammar tokens.
///
/// The C++ reads the same string byte by byte with `sscanf`/`strncmp`; the
/// token split is the readable form of that walk. Spaces separate tokens,
/// `[`/`]` open and close a range, and a comma introduces a time.
pub fn tokenize(text: &str) -> Vec<Token> {
    let chars: Vec<char> = text.chars().collect();
    let mut tokens = Vec::new();
    let mut idx = 0usize;
    while idx < chars.len() {
        let c = chars[idx];
        if c.is_whitespace() {
            idx += 1;
            continue;
        }
        if c == ']' {
            idx += 1;
            continue;
        }
        if c == ',' {
            idx += 1;
            while idx < chars.len() && chars[idx].is_whitespace() {
                idx += 1;
            }
            if let Some(value) = parse_number(&chars, &mut idx) {
                tokens.push(Token::Time(value * 0.01));
            }
            continue;
        }
        if c == '[' {
            idx += 1;
            while idx < chars.len() && chars[idx].is_whitespace() {
                idx += 1;
            }
            let Some(low) = parse_number(&chars, &mut idx) else {
                idx += 1;
                continue;
            };
            let mut distribution = PvzpCurves::CurveLinear;
            let mut high = None;
            loop {
                while idx < chars.len() && chars[idx].is_whitespace() {
                    idx += 1;
                }
                if idx >= chars.len() || chars[idx] == ']' {
                    break;
                }
                if let Some((name, curve)) = EASE_SYMBOLS
                    .iter()
                    .find(|(name, _)| starts_with(&chars, idx, name))
                {
                    distribution = *curve;
                    idx += name.chars().count();
                    continue;
                }
                match parse_number(&chars, &mut idx) {
                    Some(value) => high = Some(value),
                    None => break,
                }
            }
            if idx < chars.len() && chars[idx] == ']' {
                idx += 1;
            }
            tokens.push(Token::Range {
                low,
                distribution,
                high,
            });
            continue;
        }
        if let Some((name, curve)) = EASE_SYMBOLS
            .iter()
            .find(|(name, _)| starts_with(&chars, idx, name))
        {
            idx += name.chars().count();
            tokens.push(Token::Ease(*curve));
            continue;
        }
        match parse_number(&chars, &mut idx) {
            Some(mut value) => {
                // ref: 938-943 -- `sscanf` stops on the byte after the number;
                // a space there starts the node separator, and the value after
                // it is this node's HIGH end with a linear distribution. Without
                // this, `ParticleAlpha>.5 0` became two nodes instead of one
                // `.5 .. 0` span.
                let mut probe = idx;
                while probe < chars.len() && chars[probe].is_whitespace() {
                    probe += 1;
                }
                let mut distribution = PvzpCurves::CurveLinear;
                let mut high = None;
                if probe > idx && probe < chars.len() {
                    if let Some((name, curve)) = EASE_SYMBOLS
                        .iter()
                        .find(|(name, _)| starts_with(&chars, probe, name))
                    {
                        // `low EaseXxx high` -- the ease is the distribution of
                        // this node, not a curve to the next one
                        let mut after = probe + name.chars().count();
                        while after < chars.len() && chars[after].is_whitespace() {
                            after += 1;
                        }
                        if let Some(next) = parse_number(&chars, &mut after) {
                            distribution = *curve;
                            high = Some(next);
                            idx = after;
                        }
                    } else if let Some(next) = parse_number(&chars, &mut probe) {
                        high = Some(next);
                        idx = probe;
                    }
                }
                if let Some(high) = high {
                    tokens.push(Token::Range {
                        low: value,
                        distribution,
                        high: Some(high),
                    });
                } else {
                    tokens.push(Token::Value(value));
                }
                let _ = &mut value;
            }
            None => idx += 1,
        }
    }
    tokens
}
/// ref: 974-1002 -- place the unstated times evenly between the stated ones.
///
/// Each run of nodes without a time is spread from the previous stated time
/// (or 0) to the next stated one (or 1.0); the last stated node keeps its time.
fn spread_times(nodes: &mut [TrackNode]) {
    let count = nodes.len();
    if count == 0 {
        return;
    }
    let mut base = 0usize;
    let mut low = 0.0f32;
    loop {
        let mut found = count;
        let mut high = 1.0f32;
        for (i, node) in nodes.iter().enumerate().skip(base) {
            if node.time >= 0.0 {
                found = i;
                high = node.time;
                break;
            }
        }
        let end = if found == count {
            // ref: 988-989 -- the run ends at 1.0 and its last node is the value
            // held afterwards
            count - 1
        } else {
            found.saturating_sub(1)
        };
        for (i, node) in nodes
            .iter_mut()
            .enumerate()
            .take(end.min(count - 1) + 1)
            .skip(base)
        {
            let interp = if end > base {
                (i - base) as f32 / (end - base) as f32
            } else if base == 0 {
                0.0
            } else {
                1.0
            };
            node.time = high * interp + low * (1.0 - interp);
        }
        if found == count {
            break;
        }
        // ref: 1000 -- the next run starts after the stated node
        base = found + 1;
        low = high;
        if base >= count {
            break;
        }
    }
}

/// `sscanf("%f%n")` -- reads one float at `idx` and advances past it.
///
/// The C++ format starts with `%f`, whose leading-whitespace skip only happens
/// when the caller reached the call after a separator; the grammar here calls it
/// exactly where the C++ does, so the space itself is left to the caller.
fn parse_number(chars: &[char], idx: &mut usize) -> Option<f32> {
    let start = *idx;
    let mut end = start;
    let mut seen_digit = false;
    while end < chars.len() {
        let c = chars[end];
        let sign_or_dot_first = (c == '.' || c == '-' || c == '+') && end == start;
        let exponent = (c == 'e' || c == 'E') && seen_digit;
        if c.is_ascii_digit() {
            seen_digit = true;
            end += 1;
        } else if sign_or_dot_first || exponent {
            end += 1;
        } else {
            break;
        }
    }
    if !seen_digit {
        return None;
    }
    let text: String = chars[start..end].iter().collect();
    match text.parse::<f32>() {
        Ok(value) => {
            *idx = end;
            Some(value)
        }
        Err(_) => None,
    }
}

fn starts_with(chars: &[char], idx: usize, name: &str) -> bool {
    let name: Vec<char> = name.chars().collect();
    idx + name.len() <= chars.len() && chars[idx..idx + name.len()] == name[..]
}

// =====================================================================
// The XML -> definition walk
// =====================================================================

/// Parse one `particles/<name>.xml` body.
///
/// ref: `DefinitionLoadMap` over `gParticleDefMap` (Definition.cpp:136-140) --
/// the top level is a list of `<Emitter>` elements and nothing else matters.
pub fn parse_definition(xml: &str) -> Result<ParticleDefinition, crate::ParticleError> {
    let doc = crate::xml::parse(xml)?;
    let mut definition = ParticleDefinition::default();
    // the document root is either an <Emitter> itself or a wrapper holding the
    // file's emitters (`Award.xml` ships a dozen side by side)
    if doc.name.eq_ignore_ascii_case("Emitter") {
        definition.emitters.push(parse_emitter(&doc)?);
    }
    for element in &doc.children {
        if element.name.eq_ignore_ascii_case("Emitter") {
            definition.emitters.push(parse_emitter(element)?);
        }
    }
    Ok(definition)
}

fn text_of<'a>(element: &'a Element, name: &str) -> Option<&'a str> {
    element
        .children
        .iter()
        .find(|c| c.name.eq_ignore_ascii_case(name))
        .map(|c| c.text.trim())
}

fn track_field(
    element: &Element,
    name: &str,
    out: &mut FloatTrack,
) -> Result<(), crate::ParticleError> {
    if let Some(text) = text_of(element, name) {
        *out = parse_track(text)?;
    }
    Ok(())
}

fn int_field(element: &Element, name: &str, out: &mut i32) -> Result<(), crate::ParticleError> {
    if let Some(text) = text_of(element, name) {
        *out = text.parse::<f32>().unwrap_or(0.0) as i32;
    }
    Ok(())
}

fn field_list(
    element: &Element,
    name: &str,
) -> Result<Vec<ParticleFieldDef>, crate::ParticleError> {
    let mut out = Vec::new();
    for field in &element.children {
        if !field.name.eq_ignore_ascii_case(name) {
            continue;
        }
        let mut def = ParticleFieldDef {
            field_type: ParticleFieldType::Invalid,
            x: Vec::new(),
            y: Vec::new(),
        };
        if let Some(kind) = text_of(field, "FieldType") {
            def.field_type = ParticleFieldType::from_name(kind)
                .ok_or_else(|| crate::ParticleError::UnknownSymbol(kind.to_string()))?;
        }
        track_field(field, "X", &mut def.x)?;
        track_field(field, "Y", &mut def.y)?;
        out.push(def);
    }
    Ok(out)
}

/// ref: `DefinitionLoadMap` walking `gEmitterDefFields` (Definition.cpp:82-134),
/// flags included: the C++ reads a `<RandomLaunchSpin>1</RandomLaunchSpin>` as
/// a flag field by name, so the flags live among the same children.
fn parse_emitter(element: &Element) -> Result<EmitterDef, crate::ParticleError> {
    let mut def = EmitterDef::default();
    if let Some(image) = text_of(element, "Image") {
        def.image = Some(image.to_string());
        // ref: `DefinitionLoadImage` -- the C++ resolves the name to an Image
        // here; the port keeps the sprite id, interned so the draw command can
        // carry it as `&'static str`.
        def.image_id = Some(crate::intern(image));
    }
    int_field(element, "ImageRow", &mut def.image_row)?;
    int_field(element, "ImageCol", &mut def.image_col)?;
    int_field(element, "ImageFrames", &mut def.image_frames)?;
    int_field(element, "Animated", &mut def.animated)?;
    for child in &element.children {
        let Some((_, bit)) = FLAG_SYMBOLS
            .iter()
            .find(|(name, _)| child.name.eq_ignore_ascii_case(name))
        else {
            continue;
        };
        // ref: `DefinitionReadFlagField` -- a float value, zero clears the bit
        let value = child.text.trim().parse::<f32>().unwrap_or(0.0) as i32;
        if value != 0 {
            def.particle_flags |= bit;
        } else {
            def.particle_flags &= !bit;
        }
    }
    if let Some(kind) = text_of(element, "EmitterType") {
        def.emitter_type = EmitterType::from_name(kind)
            .ok_or_else(|| crate::ParticleError::UnknownSymbol(kind.to_string()))?;
    }
    if let Some(name) = text_of(element, "Name") {
        def.name = name.to_string();
    }
    if let Some(on_duration) = text_of(element, "OnDuration") {
        def.on_duration = on_duration.to_string();
    }
    track_field(element, "SystemDuration", &mut def.system_duration)?;
    track_field(element, "CrossFadeDuration", &mut def.cross_fade_duration)?;
    track_field(element, "SpawnRate", &mut def.spawn_rate)?;
    track_field(element, "SpawnMinActive", &mut def.spawn_min_active)?;
    track_field(element, "SpawnMaxActive", &mut def.spawn_max_active)?;
    track_field(element, "SpawnMaxLaunched", &mut def.spawn_max_launched)?;
    track_field(element, "EmitterRadius", &mut def.emitter_radius)?;
    track_field(element, "EmitterOffsetX", &mut def.emitter_offset_x)?;
    track_field(element, "EmitterOffsetY", &mut def.emitter_offset_y)?;
    track_field(element, "EmitterBoxX", &mut def.emitter_box_x)?;
    track_field(element, "EmitterBoxY", &mut def.emitter_box_y)?;
    track_field(element, "EmitterPath", &mut def.emitter_path)?;
    track_field(element, "EmitterSkewX", &mut def.emitter_skew_x)?;
    track_field(element, "EmitterSkewY", &mut def.emitter_skew_y)?;
    track_field(element, "ParticleDuration", &mut def.particle_duration)?;
    track_field(element, "SystemRed", &mut def.system_red)?;
    track_field(element, "SystemGreen", &mut def.system_green)?;
    track_field(element, "SystemBlue", &mut def.system_blue)?;
    track_field(element, "SystemAlpha", &mut def.system_alpha)?;
    track_field(element, "SystemBrightness", &mut def.system_brightness)?;
    track_field(element, "LaunchSpeed", &mut def.launch_speed)?;
    track_field(element, "LaunchAngle", &mut def.launch_angle)?;
    def.particle_fields = field_list(element, "Field")?;
    def.system_fields = field_list(element, "SystemField")?;
    track_field(element, "ParticleRed", &mut def.particle_red)?;
    track_field(element, "ParticleGreen", &mut def.particle_green)?;
    track_field(element, "ParticleBlue", &mut def.particle_blue)?;
    track_field(element, "ParticleAlpha", &mut def.particle_alpha)?;
    track_field(element, "ParticleBrightness", &mut def.particle_brightness)?;
    track_field(element, "ParticleSpinAngle", &mut def.particle_spin_angle)?;
    track_field(element, "ParticleSpinSpeed", &mut def.particle_spin_speed)?;
    track_field(element, "ParticleScale", &mut def.particle_scale)?;
    track_field(element, "ParticleStretch", &mut def.particle_stretch)?;
    track_field(element, "CollisionReflect", &mut def.collision_reflect)?;
    track_field(element, "CollisionSpin", &mut def.collision_spin)?;
    track_field(element, "ClipTop", &mut def.clip_top)?;
    track_field(element, "ClipBottom", &mut def.clip_bottom)?;
    track_field(element, "ClipLeft", &mut def.clip_left)?;
    track_field(element, "ClipRight", &mut def.clip_right)?;
    track_field(element, "AnimationRate", &mut def.animation_rate)?;
    Ok(def)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_single_value_is_a_constant_node() {
        let track = parse_track("1").unwrap();
        assert_eq!(track.len(), 2, "the C++ pushes the last node twice");
        assert_eq!(track[0].low_value, 1.0);
        assert_eq!(track[0].high_value, 1.0);
        assert_eq!(evaluate(&track, 0.0, 0.5), 1.0);
        assert_eq!(evaluate(&track, 1.0, 0.5), 1.0);
    }

    #[test]
    fn two_values_form_one_node_whose_interp_spans_them() {
        // ref: the `<norange>` grammar (Definition.cpp:938-967) -- `.5 0` is a
        // single node: WITH interp 0 it is .5, with interp 1 it is 0, and the
        // track sets the same value for the whole window (which is what
        // `ParticleAlpha>.5 0` means: fade from half to nothing)
        let track = parse_track(".5 0").unwrap();
        assert!((evaluate(&track, 0.0, 0.0) - 0.5).abs() < 1e-6);
        assert!(evaluate(&track, 0.0, 1.0).abs() < 1e-6);
        let mid = evaluate(&track, 0.5, 0.5);
        assert!(
            (mid - 0.25).abs() < 1e-6,
            "the middle of the span, got {mid}"
        );
        // the window holds the same span at its start and its end
        assert_eq!(track[0].time, 0.0);
        assert_eq!(track.last().unwrap().time, 1.0);
        assert_eq!(track[0].high_value, track.last().unwrap().high_value);
    }

    #[test]
    fn a_stated_time_is_the_nodes_start() {
        // ref: `1,80` -- a constant 1 that only starts at 80% of the window
        let track = parse_track("1,80").unwrap();
        // the stated time becomes the start of the node that follows it
        assert!((track[1].time - 0.8).abs() < 1e-6);
        assert!((evaluate(&track, 0.0, 1.0) - 1.0).abs() < 1e-6);
        assert!((evaluate(&track, 0.8, 1.0) - 1.0).abs() < 1e-6);
    }

    #[test]
    fn a_range_spreads_the_interp_between_low_and_high() {
        let track = parse_track("[100 200]").unwrap();
        assert_eq!(track[0].low_value, 100.0);
        assert_eq!(track[0].high_value, 200.0);
        assert!((evaluate(&track, 0.0, 0.0) - 100.0).abs() < 1e-4);
        assert!((evaluate(&track, 0.0, 1.0) - 200.0).abs() < 1e-4);
    }

    #[test]
    fn a_range_ease_names_the_distribution() {
        // ref: `<ParticleScale>.4 EaseIn 10,10</ParticleScale>` -- the ease is
        // the distribution, and a bare `EaseIn` curve stops the track from
        // counting as a constant one
        let track = parse_track(".4 EaseIn 10,10").unwrap();
        assert_eq!(track[0].low_value, 0.4);
        assert_eq!(track[0].high_value, 10.0);
        assert_eq!(track[0].distribution, PvzpCurves::CurveEaseIn);
        assert!((track[1].time - 0.10).abs() < 1e-6);
        assert!(is_set(&track));
    }

    #[test]
    fn an_unset_track_evaluates_to_zero() {
        let def = EmitterDef {
            spawn_rate: Vec::new(),
            ..Default::default()
        };
        assert_eq!(evaluate(&def.spawn_rate, 0.5, 0.5), 0.0);
        assert!(is_constant_zero(&def.spawn_rate));
        assert!(is_constant_zero(&def.launch_angle));
        assert!(is_constant_zero(&def.collision_reflect));
        // the defaults that are not zero are constant tracks and count as unset
        assert!(!is_set(&def.particle_duration));
        assert!(!is_set(&def.particle_scale));
        assert_eq!(evaluate(&def.particle_scale, 0.0, 0.5), 1.0);
    }

    #[test]
    fn later_value_holds_past_the_last_node() {
        // ref: FloatTrackEvaluate's tail arm
        let track = parse_track("[0 10],50 [20 30]").unwrap();
        assert!((evaluate(&track, 0.9, 0.0) - 20.0).abs() < 1e-4);
        assert!((evaluate(&track, 0.9, 1.0) - 30.0).abs() < 1e-4);
    }
}
