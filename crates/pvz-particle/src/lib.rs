// SPDX-License-Identifier: LGPL-3.0-or-later
//! `PvzpParticle` -- the data-driven particle system.
//!
//! Clean-room translation of `src/PvzpLib/PvzpParticle.{h,cpp}`:
//!
//! 1. [`def`] -- the `particles/*.xml` design data: emitters, float parameter
//!    tracks and field lists (`PvzpEmitterDefinition`), plus the track-string
//!    grammar and its evaluation,
//! 2. [`emitter`] -- spawning, ageing and render-parameter blending
//!    (`PvzpParticleEmitter`),
//! 3. [`holder`] -- the app's live systems and the `ParticleEffect` file table
//!    (`PvzpParticleHolder`, `gLawnParticleArray`).
//!
//! The draw half emits plain [`DrawCommand`]s, so the GPU layer never needs to
//! know what a particle is -- the same split the reanimation crate uses.
//!
//! Randomness is deterministic: each system's generator is seeded from its
//! centre, effect and emitter index, so replaying the same level gives the same
//! dust (AGENTS.md 5.4).

pub mod def;
pub mod emitter;
pub mod holder;
pub mod xml;

pub use def::{
    evaluate as track_evaluate, evaluate_from_last_time as track_evaluate_from_last_time,
    is_constant_zero, is_set as track_is_set, EmitterDef, EmitterType, FloatTrack,
    ParticleDefinition, ParticleFieldDef, ParticleFieldType, TrackNode, MAX_PARTICLE_FIELDS,
};
pub use emitter::{Particle, ParticleEmitter, ParticleRenderParams};
pub use holder::{
    parse_effects, ParticleEffect, ParticleHolder, ParticleSnapshot, ParticleSystem, EFFECT_FILES,
};

/// The pak path a [`ParticleEffect`] plays, as a `'static` id the draw layer can
/// resolve. `None` for an effect the table does not know.
pub fn effect_path(effect: ParticleEffect) -> Option<&'static str> {
    holder::effect_file(effect)
}

/// Intern a sprite id so a parsed definition can carry it as `&'static str`.
///
/// The image names come from the XML and end up in every [`DrawCommand`]; the
/// C++ hands out `Image*` pointers instead, which are equally stable. The
/// table is keyed by name, so parsing the same file twice reuses one string
/// instead of leaking another copy.
pub fn intern(name: &str) -> &'static str {
    use std::collections::HashSet;
    use std::sync::{Mutex, OnceLock};
    static TABLE: OnceLock<Mutex<HashSet<&'static str>>> = OnceLock::new();
    let table = TABLE.get_or_init(|| Mutex::new(HashSet::new()));
    let mut table = table.lock().unwrap_or_else(|poison| poison.into_inner());
    if let Some(existing) = table.get(name) {
        return existing;
    }
    let leaked: &'static str = Box::leak(name.to_string().into_boxed_str());
    table.insert(leaked);
    leaked
}

/// One instruction the draw layer replays. `x`/`y` are in board space (`x`
/// already carries the `g->mTransX` offset the C++ adds at draw time).
///
/// // ref: `RenderParticle` (PvzpParticle.cpp:960-1037) -- an image cel under a
/// scale/rotate matrix, or a screen-filling rect.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DrawCommand {
    pub kind: DrawKind,
    /// the image the definition names (a pak sprite id); empty for the
    /// full-screen fill
    pub image: &'static str,
    /// source cel index
    pub cel: i32,
    pub x: f32,
    pub y: f32,
    pub scale_x: f32,
    pub scale_y: f32,
    pub rotation: f32,
    /// 0..1
    pub alpha: f32,
    /// 0..1 per channel
    pub tint: [f32; 3],
    pub additive: bool,
    /// the `[clipLeft, clipTop, clipRight, clipBottom]` ratios, scaled by 1000
    /// so the command stays `Copy` without float equality issues
    pub clip: [i32; 4],
}

impl Default for DrawCommand {
    fn default() -> Self {
        Self {
            kind: DrawKind::ImageCel,
            image: "",
            cel: 0,
            x: 0.0,
            y: 0.0,
            scale_x: 1.0,
            scale_y: 1.0,
            rotation: 0.0,
            alpha: 1.0,
            tint: [1.0, 1.0, 1.0],
            additive: false,
            clip: [0; 4],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DrawKind {
    /// ref: 1022-1033 -- one cel of the definition's image under the transform
    ImageCel,
    /// ref: 1012-1021 -- `FillRect(0, 0, BOARD_WIDTH, BOARD_HEIGHT)`
    FullScreen,
}

/// Everything that can go wrong loading a particle definition.
#[derive(Debug, thiserror::Error)]
pub enum ParticleError {
    #[error("XML error: {0}")]
    Xml(#[from] quick_xml::Error),
    #[error("cannot parse float track `{0}`")]
    BadTrack(String),
    #[error("unknown symbol `{0}`")]
    UnknownSymbol(String),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_screen_flash_resolves_to_its_pak_path() {
        assert_eq!(
            effect_path(ParticleEffect::ParticleScreenFlash),
            Some("particles/ScreenFlash.xml")
        );
        // a named emitter in the shipped file is reachable for CrossFade
        let def = def::parse_definition(SCRATCH).unwrap();
        assert!(def.emitter("ScreenFlash").is_some());
    }

    const SCRATCH: &str = include_str!("../tests/fixtures/particles/ScreenFlash.xml");
}
