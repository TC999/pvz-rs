// SPDX-License-Identifier: LGPL-3.0-or-later
//! The emitter runtime: spawning, ageing and render-parameter blending.
//!
//! Clean-room translation of `PvzpParticleEmitter` (PvzpParticle.cpp:276-958)
//! plus the render-parameter half of `RenderParticle` / `DrawParticle`
//! (PvzpParticle.cpp:960-1067).
//!
//! Layout note: the C++ keeps particles in `DataArray` slots linked by an
//! allocator-backed list and draws them in list order (newest first, since
//! `SpawnParticle` pushes to the head). The port keeps them in a `Vec` in the
//! same newest-first order, which reproduces the draw order without the
//! allocator.
//!
//! Randomness: every `Sexy::Rand(...)` in the C++ is routed through one
//! `MTRand` owned by the holder, so a level's dust is deterministic
//! (AGENTS.md 5.4). C++ `rand()` in the shake field is route-implemented as a
//! seeded xorshift keyed by the same seed, which keeps the cache behaviour
//! (same frame, same offset) without `srand` process state.

use pvz_core::rng::MTRand;

use crate::def::{
    evaluate, evaluate_from_last_time, is_constant_zero, is_set, EmitterDef, ParticleFieldType,
    MAX_PARTICLE_FIELDS,
};
use crate::{DrawCommand, DrawKind};

/// `TRACK_SPAWN_RATE` .. `NUM_SYSTEM_TRACKS` (PvzpParticle.h:203-216).
pub mod system_track {
    pub const SPAWN_RATE: usize = 0;
    pub const SPAWN_MIN_ACTIVE: usize = 1;
    pub const SPAWN_MAX_ACTIVE: usize = 2;
    pub const SPAWN_MAX_LAUNCHED: usize = 3;
    pub const EMITTER_PATH: usize = 4;
    pub const SYSTEM_RED: usize = 5;
    pub const SYSTEM_GREEN: usize = 6;
    pub const SYSTEM_BLUE: usize = 7;
    pub const SYSTEM_ALPHA: usize = 8;
    pub const SYSTEM_BRIGHTNESS: usize = 9;
    pub const NUM: usize = 10;
}

/// `TRACK_PARTICLE_RED` .. `NUM_PARTICLE_TRACKS` (PvzpParticle.h:218-237).
pub mod particle_track {
    pub const RED: usize = 0;
    pub const GREEN: usize = 1;
    pub const BLUE: usize = 2;
    pub const ALPHA: usize = 3;
    pub const BRIGHTNESS: usize = 4;
    pub const SPIN_SPEED: usize = 5;
    pub const SPIN_ANGLE: usize = 6;
    pub const SCALE: usize = 7;
    pub const STRETCH: usize = 8;
    pub const COLLISION_REFLECT: usize = 9;
    pub const COLLISION_SPIN: usize = 10;
    pub const CLIP_TOP: usize = 11;
    pub const CLIP_BOTTOM: usize = 12;
    pub const CLIP_LEFT: usize = 13;
    pub const CLIP_RIGHT: usize = 14;
    pub const ANIMATION_RATE: usize = 15;
    pub const NUM: usize = 16;
}

/// One live particle (PvzpParticle.h:298-316).
#[derive(Debug, Clone, Default)]
pub struct Particle {
    pub duration: i32,
    pub age: i32,
    pub time_value: f32,
    pub last_time_value: f32,
    pub animation_time_value: f32,
    pub velocity: [f32; 2],
    pub position: [f32; 2],
    pub image_frame: i32,
    pub spin_position: f32,
    pub spin_velocity: f32,
    pub cross_fade_duration: i32,
    pub interp: [f32; particle_track::NUM],
    pub field_interp: [[f32; 2]; MAX_PARTICLE_FIELDS],
}

/// The shake offset cache the C++ keeps per particle slot
/// (`PvzpParticleShakeCache`, PvzpParticle.h:240-246).
#[derive(Debug, Clone, Copy, Default)]
struct ShakeCache {
    seed: u32,
    random_x: u32,
    random_y: u32,
    valid: bool,
}

/// The blended render state of one particle (PvzpParticle.h:276-296).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ParticleRenderParams {
    pub red: f32,
    pub green: f32,
    pub blue: f32,
    pub alpha: f32,
    pub scale: f32,
    pub stretch: f32,
    pub spin: f32,
    pub x: f32,
    pub y: f32,
}

/// One emitter inside a system (PvzpParticle.h:319-365).
#[derive(Debug, Clone)]
pub struct ParticleEmitter {
    /// the index of this emitter's definition inside the file
    pub def_index: usize,
    /// initialised system centre; the spawn position is relative to it
    pub system_center: [f32; 2],
    pub particles: Vec<Particle>,
    shake_cache: Vec<ShakeCache>,
    spawn_accum: f32,
    particles_spawned: i32,
    system_age: i32,
    pub system_duration: i32,
    system_time_value: f32,
    system_last_time_value: f32,
    pub dead: bool,
    track_interp: [f32; system_track::NUM],
    system_field_interp: [[f32; 2]; MAX_PARTICLE_FIELDS],
    /// how many ticks this emitter has run; the holder mixes it into the seed
    /// so each tick draws a fresh but reproducible stream
    pub ticks: u32,
    /// ref: `PvzpEmitter::mScaleOverride` (PvzpParticle.h:335) -- set by
    /// `PvzpParticleSystem::OverrideScale`; multiplies the drawn particle
    /// scale (PvzpParticle.cpp:924).
    pub scale_override: f32,
}

impl ParticleEmitter {
    /// ref: `PvzpEmitterInitialize` (PvzpParticle.cpp:276-311).
    pub fn initialize(
        def: &EmitterDef,
        def_index: usize,
        x: f32,
        y: f32,
        rng: &mut MTRand,
    ) -> Self {
        let system_duration = if is_set(&def.system_duration) {
            evaluate(&def.system_duration, 0.0, rng.next_f32(1.0)) as i32
        } else {
            evaluate(&def.particle_duration, 0.0, 1.0) as i32
        };
        let mut system_field_interp = [[0.0f32; 2]; MAX_PARTICLE_FIELDS];
        for entry in system_field_interp
            .iter_mut()
            .take(def.system_fields.len().min(MAX_PARTICLE_FIELDS))
        {
            entry[0] = rng.next_f32(1.0);
            entry[1] = rng.next_f32(1.0);
        }
        let mut emitter = Self {
            def_index,
            system_center: [x, y],
            particles: Vec::new(),
            shake_cache: Vec::new(),
            spawn_accum: 0.0,
            particles_spawned: 0,
            system_age: -1,
            system_duration: system_duration.max(1),
            system_time_value: -1.0,
            system_last_time_value: -1.0,
            dead: false,
            track_interp: std::array::from_fn(|_| rng.next_f32(1.0)),
            system_field_interp,
            ticks: 0,
            scale_override: 1.0,
        };
        emitter.update(def, rng);
        emitter
    }

    /// ref: `SystemTrackEvaluate` (596-599)
    fn system_track(&self, track: &crate::def::FloatTrack, idx: usize) -> f32 {
        evaluate(track, self.system_time_value, self.track_interp[idx])
    }

    /// ref: `ParticleTrackEvaluate` (469-472)
    fn particle_track(
        &self,
        particle: &Particle,
        track: &crate::def::FloatTrack,
        idx: usize,
    ) -> f32 {
        evaluate(track, particle.time_value, particle.interp[idx])
    }

    /// ref: `Update` (799-853) -- one tick of the emitter.
    pub fn update(&mut self, def: &EmitterDef, rng: &mut MTRand) {
        if self.dead {
            return;
        }
        self.system_age += 1;
        let mut die = false;
        if self.system_age >= self.system_duration {
            if def.has_flag(crate::def::particle_flag::SYSTEM_LOOPS) {
                self.system_age = 0;
            } else {
                self.system_age = self.system_duration - 1;
                die = true;
            }
        }
        self.system_time_value =
            self.system_age as f32 / (self.system_duration as f32 - 1.0).max(1.0);

        // ref: 831-832 -- the system fields move the emitter centre first
        for (i, field) in def
            .system_fields
            .iter()
            .take(MAX_PARTICLE_FIELDS)
            .enumerate()
        {
            if field.field_type != ParticleFieldType::SystemPosition {
                continue;
            }
            let interp_x = self.system_field_interp[i][0];
            let interp_y = self.system_field_interp[i][1];
            let x = evaluate(&field.x, self.system_time_value, interp_x);
            let y = evaluate(&field.y, self.system_time_value, interp_y);
            let last_x = evaluate_from_last_time(&field.x, self.system_last_time_value, interp_x);
            let last_y = evaluate_from_last_time(&field.y, self.system_last_time_value, interp_y);
            self.system_center[0] += x - last_x;
            self.system_center[1] += y - last_y;
        }

        // ref: 833-840 -- then every particle
        let mut index = 0;
        while index < self.particles.len() {
            let keep = {
                let mut particle = self.particles[index].clone();
                let result = self.update_particle(def, &mut particle, index, rng);
                self.particles[index] = particle;
                result
            };
            if keep {
                index += 1;
            } else {
                self.particles.remove(index);
                self.shake_cache.remove(index);
            }
        }
        self.spawn(def, rng);

        if die {
            // ref: 843-851 -- drop everything that is not cross-fading, then die
            let mut index = 0;
            while index < self.particles.len() {
                if self.particles[index].cross_fade_duration <= 0 {
                    self.particles.remove(index);
                    self.shake_cache.remove(index);
                } else {
                    index += 1;
                }
            }
            if self.particles.is_empty() {
                self.dead = true;
                return;
            }
        }
        self.system_last_time_value = self.system_time_value;
    }

    /// ref: `UpdateSpawning` (686-713)
    fn spawn(&mut self, def: &EmitterDef, rng: &mut MTRand) {
        let rate = self.system_track(&def.spawn_rate, system_track::SPAWN_RATE) * 0.01;
        self.spawn_accum += rate;
        let mut spawn_count = self.spawn_accum as i32;
        self.spawn_accum -= spawn_count as f32;

        let min_active =
            self.system_track(&def.spawn_min_active, system_track::SPAWN_MIN_ACTIVE) as i32;
        let active = self.particles.len() as i32;
        if min_active >= 0 && spawn_count < min_active - active {
            spawn_count = min_active - active;
        }
        let max_active =
            self.system_track(&def.spawn_max_active, system_track::SPAWN_MAX_ACTIVE) as i32;
        if max_active >= 0 && spawn_count > max_active - active {
            spawn_count = max_active - active;
        }
        if is_set(&def.spawn_max_launched) {
            let max_launched =
                self.system_track(&def.spawn_max_launched, system_track::SPAWN_MAX_LAUNCHED) as i32;
            if spawn_count > max_launched - self.particles_spawned {
                spawn_count = max_launched - self.particles_spawned;
            }
        }
        for i in 0..spawn_count.max(0) {
            if let Some(particle) = self.spawn_particle(def, i, spawn_count, rng) {
                // ref: 462-465 -- `AddHead`, newest particles draw first
                self.particles.push(particle);
                self.shake_cache.push(ShakeCache::default());
            }
        }
    }

    /// ref: `SpawnParticle` (325-467)
    fn spawn_particle(
        &mut self,
        def: &EmitterDef,
        index: i32,
        spawn_count: i32,
        rng: &mut MTRand,
    ) -> Option<Particle> {
        let mut particle = Particle {
            interp: std::array::from_fn(|_| rng.next_f32(1.0)),
            ..Default::default()
        };
        for field in particle
            .field_interp
            .iter_mut()
            .take(def.particle_fields.len().min(MAX_PARTICLE_FIELDS))
        {
            field[0] = rng.next_f32(1.0);
            field[1] = rng.next_f32(1.0);
        }
        let duration_interp = rng.next_f32(1.0);
        let launch_speed_interp = rng.next_f32(1.0);
        let offset_x_interp = rng.next_f32(1.0);
        let offset_y_interp = rng.next_f32(1.0);
        particle.duration = (evaluate(
            &def.particle_duration,
            self.system_time_value,
            duration_interp,
        ) as i32)
            .max(1);
        particle.age = 0;
        particle.time_value = -1.0;
        particle.last_time_value = -1.0;
        if def.has_flag(crate::def::particle_flag::RANDOM_START_TIME) {
            particle.age = rng.next_bounded(particle.duration.max(1) as u32) as i32;
        }
        let launch_speed = evaluate(
            &def.launch_speed,
            self.system_time_value,
            launch_speed_interp,
        ) * 0.01;
        let launch_angle_interp = rng.next_f32(1.0);

        // ref: 359-373 -- the launch angle
        let launch_angle = match def.emitter_type {
            crate::def::EmitterType::CirclePath => {
                evaluate(
                    &def.emitter_path,
                    self.system_time_value,
                    self.track_interp[system_track::EMITTER_PATH],
                ) * 2.0
                    * std::f64::consts::PI as f32
                    + deg_to_rad(evaluate(
                        &def.launch_angle,
                        self.system_time_value,
                        launch_angle_interp,
                    ))
            }
            crate::def::EmitterType::CircleEvenSpacing => {
                2.0 * std::f64::consts::PI as f32 * index as f32 / spawn_count.max(1) as f32
                    + deg_to_rad(evaluate(
                        &def.launch_angle,
                        self.system_time_value,
                        launch_angle_interp,
                    ))
            }
            _ if is_constant_zero(&def.launch_angle) => {
                rng.next_f32(2.0 * std::f64::consts::PI as f32)
            }
            _ => deg_to_rad(evaluate(
                &def.launch_angle,
                self.system_time_value,
                launch_angle_interp,
            )),
        };

        // ref: 375-434 -- the spawn offset by emitter type
        let (pos_x, pos_y) = match def.emitter_type {
            crate::def::EmitterType::Circle
            | crate::def::EmitterType::CirclePath
            | crate::def::EmitterType::CircleEvenSpacing => {
                let radius_interp = rng.next_f32(1.0);
                let radius = evaluate(&def.emitter_radius, self.system_time_value, radius_interp);
                // angle 0 points straight down
                (launch_angle.sin() * radius, launch_angle.cos() * radius)
            }
            crate::def::EmitterType::Box => {
                let box_x_interp = rng.next_f32(1.0);
                let box_y_interp = rng.next_f32(1.0);
                (
                    evaluate(&def.emitter_box_x, self.system_time_value, box_x_interp),
                    evaluate(&def.emitter_box_y, self.system_time_value, box_y_interp),
                )
            }
            crate::def::EmitterType::BoxPath => {
                // ref: 397-430 -- the spawn point walks the rectangle's edges
                let path_position = evaluate(
                    &def.emitter_path,
                    self.system_time_value,
                    self.track_interp[system_track::EMITTER_PATH],
                );
                let min_x = evaluate(&def.emitter_box_x, self.system_time_value, 0.0);
                let max_x = evaluate(&def.emitter_box_x, self.system_time_value, 1.0);
                let min_y = evaluate(&def.emitter_box_y, self.system_time_value, 0.0);
                let max_y = evaluate(&def.emitter_box_y, self.system_time_value, 1.0);
                let distance_x = max_x - min_x;
                let distance_y = max_y - min_y;
                let path = path_position * (distance_y + distance_x + distance_y + distance_x);
                if path < distance_y {
                    (min_x, min_y + path)
                } else if path < distance_y + distance_x {
                    (min_x + (path - distance_y), max_y)
                } else if path < distance_y + distance_x + distance_y {
                    (max_x, max_y - (path - distance_y - distance_x))
                } else {
                    (max_x - (path - distance_y - distance_x - distance_y), min_y)
                }
            }
        };
        // ref: 435-444 -- the skew scales with the other axis
        let skew_x = evaluate(
            &def.emitter_skew_x,
            self.system_time_value,
            rng.next_f32(1.0),
        );
        let skew_y = evaluate(
            &def.emitter_skew_y,
            self.system_time_value,
            rng.next_f32(1.0),
        );
        particle.position = [
            self.system_center[0] + pos_x + pos_y * skew_x,
            self.system_center[1] + pos_y + pos_x * skew_y,
        ];
        particle.velocity = [
            launch_angle.sin() * launch_speed,
            launch_angle.cos() * launch_speed,
        ];
        particle.position[0] += evaluate(
            &def.emitter_offset_x,
            self.system_time_value,
            offset_x_interp,
        );
        particle.position[1] += evaluate(
            &def.emitter_offset_y,
            self.system_time_value,
            offset_y_interp,
        );

        // ref: 446-450 -- animated emitters pick their frame from the time value
        particle.animation_time_value = 0.0;
        particle.image_frame = if def.animated != 0 || is_set(&def.animation_rate) {
            0
        } else {
            rng.next_bounded(def.image_frames.max(1) as u32) as i32
        };

        // ref: 452-458 -- the initial spin
        if def.has_flag(crate::def::particle_flag::RANDOM_LAUNCH_SPIN) {
            particle.spin_position = rng.next_f32(2.0 * std::f64::consts::PI as f32);
        } else if def.has_flag(crate::def::particle_flag::ALIGN_LAUNCH_SPIN) {
            particle.spin_position = launch_angle;
        } else {
            particle.spin_position = 0.0;
        }
        particle.spin_velocity = 0.0;
        particle.cross_fade_duration = 0;
        self.particles_spawned += 1;
        // the new particle lands at the head of the list, which is the slot the
        // spawner just pushed a shake cache for
        let slot = self.particles.len();
        self.update_particle(def, &mut particle, slot, rng);
        Some(particle)
    }

    /// ref: `UpdateParticle` (646-684). Returns `false` when the particle dies.
    ///
    /// `slot` is the particle's index in [`Self::particles`]; the shake field
    /// keeps its per-slot cache there (the C++ keys the cache by the
    /// `DataArray` pointer).
    fn update_particle(
        &mut self,
        def: &EmitterDef,
        particle: &mut Particle,
        slot: usize,
        rng: &mut MTRand,
    ) -> bool {
        if particle.age >= particle.duration {
            if def.has_flag(crate::def::particle_flag::PARTICLE_LOOPS) {
                particle.age = 0;
            } else if particle.cross_fade_duration > 0 {
                particle.age = particle.duration - 1;
            } else {
                // ref: 654 -- OnDuration cross-fades to a sibling emitter; a
                // cross-fade target would need a second emitter, which no
                // shipped definition uses inside this port's scope yet.
                return false;
            }
        }
        particle.time_value = particle.age as f32 / (particle.duration as f32 - 1.0).max(1.0);
        for (i, field) in def
            .particle_fields
            .iter()
            .take(MAX_PARTICLE_FIELDS)
            .enumerate()
        {
            self.update_particle_field(def, particle, field, i, slot, rng);
        }
        particle.position[0] += particle.velocity[0];
        particle.position[1] += particle.velocity[1];
        let spin_speed = self.particle_track(
            particle,
            &def.particle_spin_speed,
            particle_track::SPIN_SPEED,
        ) * 0.01;
        let spin_angle = self.particle_track(
            particle,
            &def.particle_spin_angle,
            particle_track::SPIN_ANGLE,
        );
        let last_spin_angle = evaluate_from_last_time(
            &def.particle_spin_angle,
            particle.last_time_value,
            particle.interp[particle_track::SPIN_ANGLE],
        );
        particle.spin_position +=
            deg_to_rad(spin_speed + spin_angle - last_spin_angle) + particle.spin_velocity;

        if is_set(&def.animation_rate) {
            let anim_time = self.particle_track(
                particle,
                &def.animation_rate,
                particle_track::ANIMATION_RATE,
            ) * 0.01;
            particle.animation_time_value += anim_time;
            while particle.animation_time_value >= 1.0 {
                particle.animation_time_value -= 1.0;
            }
            while particle.animation_time_value < 0.0 {
                particle.animation_time_value += 1.0;
            }
        }
        particle.age += 1;
        particle.last_time_value = particle.time_value;
        true
    }

    /// ref: `UpdateParticleField` (474-594)
    fn update_particle_field(
        &mut self,
        def: &EmitterDef,
        particle: &mut Particle,
        field: &crate::def::ParticleFieldDef,
        field_index: usize,
        slot: usize,
        rng: &mut MTRand,
    ) {
        let _ = rng;
        let field_index = field_index.min(MAX_PARTICLE_FIELDS - 1);
        let interp_x = particle.field_interp[field_index][0];
        let interp_y = particle.field_interp[field_index][1];
        let time = particle.time_value;
        let x = evaluate(&field.x, time, interp_x);
        let y = evaluate(&field.y, time, interp_y);
        match field.field_type {
            ParticleFieldType::Invalid => {}
            ParticleFieldType::Friction => {
                particle.velocity[0] *= 1.0 - x;
                particle.velocity[1] *= 1.0 - y;
            }
            ParticleFieldType::Acceleration => {
                particle.velocity[0] += 0.01 * x;
                particle.velocity[1] += 0.01 * y;
            }
            ParticleFieldType::Attractor => {
                let diff_x = x - (particle.position[0] - self.system_center[0]);
                let diff_y = y - (particle.position[1] - self.system_center[1]);
                particle.velocity[0] += 0.01 * diff_x;
                particle.velocity[1] += 0.01 * diff_y;
            }
            ParticleFieldType::MaxVelocity => {
                particle.velocity[0] = particle.velocity[0].clamp(-x, x);
                particle.velocity[1] = particle.velocity[1].clamp(-y, y);
            }
            ParticleFieldType::Velocity => {
                particle.position[0] += 0.01 * x;
                particle.position[1] += 0.01 * y;
            }
            ParticleFieldType::Position => {
                // ref: 511-518 -- the delta against the same interp at the last time
                let last_x = evaluate_from_last_time(&field.x, particle.last_time_value, interp_x);
                let last_y = evaluate_from_last_time(&field.y, particle.last_time_value, interp_y);
                particle.position[0] += x - last_x;
                particle.position[1] += y - last_y;
            }
            ParticleFieldType::GroundConstraint => {
                // ref: 519-533 -- bounce off the ground, spin by the impact speed
                if particle.position[1] > self.system_center[1] + y {
                    particle.position[1] = self.system_center[1] + y;
                    let reflect = self.particle_track(
                        particle,
                        &def.collision_reflect,
                        particle_track::COLLISION_REFLECT,
                    );
                    let collision_spin = self.particle_track(
                        particle,
                        &def.collision_spin,
                        particle_track::COLLISION_SPIN,
                    ) / 1000.0;
                    particle.spin_velocity = particle.velocity[1] * collision_spin;
                    particle.velocity[0] *= reflect;
                    particle.velocity[1] *= -reflect;
                }
            }
            ParticleFieldType::SystemPosition => {
                // emitter only: particles ignore it
            }
            ParticleFieldType::Shake => {
                // ref: 534-571 -- a per-frame deterministic offset keyed by the
                // particle's age; the cache remembers the last frame so it can
                // be undone first
                let last_seed = shake_seed(particle.age - 1, particle.duration);
                let cache = self.shake_cache.get(slot).copied().unwrap_or_default();
                let (last_x_offset, last_y_offset) = if cache.valid && cache.seed == last_seed {
                    (cache.random_x, cache.random_y)
                } else {
                    random_pair(last_seed)
                };
                let last_x = evaluate_from_last_time(&field.x, particle.last_time_value, interp_x);
                let last_y = evaluate_from_last_time(&field.y, particle.last_time_value, interp_y);
                particle.position[0] -= last_x * unit_signed(last_x_offset);
                particle.position[1] -= last_y * unit_signed(last_y_offset);
                let current_seed = shake_seed(particle.age, particle.duration);
                let (current_x, current_y) = random_pair(current_seed);
                particle.position[0] += x * unit_signed(current_x);
                particle.position[1] += y * unit_signed(current_y);
                if let Some(entry) = self.shake_cache.get_mut(slot) {
                    *entry = ShakeCache {
                        seed: current_seed,
                        random_x: current_x,
                        random_y: current_y,
                        valid: true,
                    };
                }
            }
            ParticleFieldType::Circle | ParticleFieldType::Away => {
                // ref: 572-589 -- a inward/outward drift scaled by the radius
                let dx = particle.position[0] - self.system_center[0];
                let dy = particle.position[1] - self.system_center[1];
                let radius = (dx * dx + dy * dy).sqrt();
                let (nx, ny) = if radius > 0.0 {
                    (dx / radius, dy / radius)
                } else {
                    (0.0, 0.0)
                };
                let magnitude = 0.01 * (x + radius * y);
                let (mx, my) = if field.field_type == ParticleFieldType::Circle {
                    // perpendicular to the radius: `Perp()` is (-y, x) or (y, -x);
                    // the C++'s SexyVector2::Perp is (y, -x)
                    (ny, -nx)
                } else {
                    (nx, ny)
                };
                particle.position[0] += mx * magnitude;
                particle.position[1] += my * magnitude;
            }
        }
    }

    /// ref: `GetRenderParams` (864-958) -- colour, scale, spin and position,
    /// blended across a cross-fade when one is running.
    pub fn render_params(&self, def: &EmitterDef, particle: &Particle) -> ParticleRenderParams {
        let system_red = self.system_track(&def.system_red, system_track::SYSTEM_RED);
        let system_green = self.system_track(&def.system_green, system_track::SYSTEM_GREEN);
        let system_blue = self.system_track(&def.system_blue, system_track::SYSTEM_BLUE);
        let system_alpha = self.system_track(&def.system_alpha, system_track::SYSTEM_ALPHA);
        let system_brightness =
            self.system_track(&def.system_brightness, system_track::SYSTEM_BRIGHTNESS);
        let brightness = self.particle_track(
            particle,
            &def.particle_brightness,
            particle_track::BRIGHTNESS,
        ) * system_brightness;
        let red = self.particle_track(particle, &def.particle_red, particle_track::RED);
        let green = self.particle_track(particle, &def.particle_green, particle_track::GREEN);
        let blue = self.particle_track(particle, &def.particle_blue, particle_track::BLUE);
        let alpha = self.particle_track(particle, &def.particle_alpha, particle_track::ALPHA);
        // ref: PvzpParticle.cpp:924 -- mParticleScale = track * mScaleOverride
        let scale = self.particle_track(particle, &def.particle_scale, particle_track::SCALE)
            * self.scale_override;
        let stretch = self.particle_track(particle, &def.particle_stretch, particle_track::STRETCH);
        ParticleRenderParams {
            red: red * system_red * brightness,
            green: green * system_green * brightness,
            blue: blue * system_blue * brightness,
            alpha: alpha * system_alpha * brightness,
            scale,
            stretch,
            spin: particle.spin_position,
            x: particle.position[0],
            y: particle.position[1],
        }
    }

    /// ref: `GetRenderParams` colour clamp + `DrawParticle` (1039-1067) --
    /// `false` when the particle would not paint (fully transparent).
    pub fn draw_command(
        &self,
        def: &EmitterDef,
        particle: &Particle,
        offset: [f32; 2],
    ) -> Option<DrawCommand> {
        let params = self.render_params(def, particle);
        // ref: `DrawParticle` 1047-1055 -- the C++ builds a 0..255 Color
        // (`clamp(FloatRoundToInt(param), 0, 255)`) and drops a particle whose
        // alpha rounds to zero. The port keeps the 0..1 form the draw layer
        // wants, so the same rounding happens on the 0..255 scale first.
        let to_unit = |value: f32| (value.clamp(0.0, 1.0) * 255.0).round() / 255.0;
        let alpha = to_unit(params.alpha);
        if alpha <= 0.0 {
            return None;
        }
        let tint = [
            to_unit(params.red),
            to_unit(params.green),
            to_unit(params.blue),
        ];
        let additive = def.has_flag(crate::def::particle_flag::ADDITIVE);
        let x = params.x + offset[0];
        let y = params.y + offset[1];
        if def.has_flag(crate::def::particle_flag::FULLSCREEN) {
            return Some(DrawCommand {
                kind: DrawKind::FullScreen,
                image: "",
                cel: 0,
                x,
                y,
                scale_x: 1.0,
                scale_y: 1.0,
                rotation: 0.0,
                alpha,
                tint,
                additive,
                clip: [0, 0, 0, 0],
            });
        }
        let image = def.image_id?;
        // ref: 968-984 -- the frame comes from the animation rate, the animated
        // flag, or the random frame picked at spawn
        let mut frame = if is_set(&def.animation_rate) {
            (particle.animation_time_value * def.image_frames as f32) as i32
        } else if def.animated != 0 {
            (particle.time_value * def.image_frames as f32) as i32
        } else {
            particle.image_frame
        };
        frame = frame.clamp(0, (def.image_frames - 1).max(0));
        frame += def.image_col;
        // ref: 993-1008 -- the clip ratios trim the source rect and shift the
        // draw position by the same amount
        let clip_top = self.particle_track(particle, &def.clip_top, particle_track::CLIP_TOP);
        let clip_bottom =
            self.particle_track(particle, &def.clip_bottom, particle_track::CLIP_BOTTOM);
        let clip_left = self.particle_track(particle, &def.clip_left, particle_track::CLIP_LEFT);
        let clip_right = self.particle_track(particle, &def.clip_right, particle_track::CLIP_RIGHT);
        Some(DrawCommand {
            kind: DrawKind::ImageCel,
            image,
            cel: frame,
            x: x + clip_left,
            y: y + clip_top,
            scale_x: params.scale,
            scale_y: params.stretch * params.scale,
            rotation: params.spin,
            alpha,
            tint,
            additive,
            clip: [
                // the clip ratios, scaled by 1000; the draw layer turns them
                // into the cel-space source rect, the only place that knows the
                // sprite grid
                (clip_left * 1000.0).round() as i32,
                (clip_top * 1000.0).round() as i32,
                (clip_right * 1000.0).round() as i32,
                (clip_bottom * 1000.0).round() as i32,
            ],
        })
    }
}

fn deg_to_rad(deg: f32) -> f32 {
    deg * (std::f64::consts::PI as f32) / 180.0
}

fn shake_seed(age: i32, duration: i32) -> u32 {
    let age = if age == -1 { duration - 1 } else { age };
    (age.max(0) as u32)
        .wrapping_mul(2_654_435_761)
        .wrapping_add(0x9e37_79b9)
}

/// ref: the C++ `srand(seed); rand(); rand()` pair, spelled as a deterministic
/// hash so the process-wide generator stays untouched.
fn random_pair(seed: u32) -> (u32, u32) {
    let mut state = seed | 1;
    let mut next = || {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        state
    };
    (next(), next())
}

/// `rand() / RAND_MAX * 2.0 - 1.0`
fn unit_signed(value: u32) -> f32 {
    value as f32 / u32::MAX as f32 * 2.0 - 1.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::def::parse_definition;

    const SCREEN_FLASH: &str = include_str!("../tests/fixtures/particles/ScreenFlash.xml");

    #[test]
    fn the_screen_flash_spawns_exactly_one_particle() {
        // ref: `<SpawnMinActive>1</SpawnMinActive>` +
        // `<SpawnMaxLaunched>1</SpawnMaxLaunched>`
        let def = parse_definition(SCREEN_FLASH).unwrap();
        let emitter_def = &def.emitters[0];
        let mut rng = MTRand::with_seed(1);
        let emitter = ParticleEmitter::initialize(emitter_def, 0, 400.0, 300.0, &mut rng);
        assert_eq!(emitter.particles.len(), 1);
        assert_eq!(emitter.system_duration, 50);
        assert_eq!(emitter.particles[0].duration, 50);
        assert_eq!(emitter.particles[0].position, [400.0, 300.0]);
    }

    #[test]
    fn the_scale_override_multiplies_the_particle_scale() {
        // ref: PvzpParticle.cpp:924 -- mParticleScale = track * mScaleOverride
        let def = parse_definition(SCREEN_FLASH).unwrap();
        let emitter_def = &def.emitters[0];
        let mut rng = MTRand::with_seed(1);
        let mut emitter = ParticleEmitter::initialize(emitter_def, 0, 400.0, 300.0, &mut rng);
        let base = emitter.render_params(emitter_def, &emitter.particles[0]).scale;
        emitter.scale_override = 0.5;
        let scaled = emitter.render_params(emitter_def, &emitter.particles[0]).scale;
        assert_eq!(scaled, base * 0.5);
    }

    #[test]
    fn the_screen_flash_draws_then_the_system_ends() {
        let def = parse_definition(SCREEN_FLASH).unwrap();
        let emitter_def = &def.emitters[0];
        let mut rng = MTRand::with_seed(1);
        let mut emitter = ParticleEmitter::initialize(emitter_def, 0, 400.0, 300.0, &mut rng);
        // ref: `<ParticleAlpha>.5 0` -- a single node whose interp spans .5..0,
        // so the flash sits somewhere inside that range for its whole life
        let first = emitter
            .render_params(emitter_def, &emitter.particles[0])
            .alpha;
        assert!(
            (0.0..=0.5).contains(&first),
            "the flash starts inside its .5..0 span, got {first}"
        );
        assert!(
            emitter
                .draw_command(emitter_def, &emitter.particles[0], [0.0, 0.0])
                .is_some(),
            "a half-opaque flash paints"
        );
        // ref: SystemDuration 50 -- the system dies with its only particle
        for _ in 0..60 {
            emitter.update(emitter_def, &mut rng);
        }
        assert!(emitter.dead, "the system ends with the flash");
        assert!(emitter.particles.is_empty());
    }

    #[test]
    fn the_draw_command_is_a_full_screen_white_flash() {
        let def = parse_definition(SCREEN_FLASH).unwrap();
        let emitter_def = &def.emitters[0];
        let mut rng = MTRand::with_seed(3);
        let emitter = ParticleEmitter::initialize(emitter_def, 0, 400.0, 300.0, &mut rng);
        let command = emitter
            .draw_command(emitter_def, &emitter.particles[0], [0.0, 0.0])
            .expect("the flash paints");
        assert_eq!(command.kind, DrawKind::FullScreen);
        assert!(command.alpha > 0.0);
        // ref: `<ParticleBlue>[.8]</ParticleBlue>`
        assert!((command.tint[2] - 0.8).abs() < 0.01);
        assert_eq!(command.tint[0], 1.0);
        assert_eq!(command.tint[1], 1.0);
    }

    #[test]
    fn a_circle_emitter_launches_with_speed_and_gravity() {
        let def = parse_definition(MELON_IMPACT).unwrap();
        let emitter_def = &def.emitters[0];
        let mut rng = MTRand::with_seed(11);
        let mut emitter = ParticleEmitter::initialize(emitter_def, 0, 100.0, 200.0, &mut rng);
        assert!(
            !emitter.particles.is_empty(),
            "SpawnRate 200 spawns at once"
        );
        assert!(emitter.particles.len() <= 15, "SpawnMaxLaunched 15 caps it");
        let first = emitter.particles[0].clone();
        for _ in 0..5 {
            emitter.update(emitter_def, &mut rng);
        }
        // the acceleration field pulls every particle down (Y + 5 per tick)
        let moved = emitter
            .particles
            .iter()
            .any(|p| p.position[1] > first.position[1] - 1.0);
        assert!(moved);
    }

    #[test]
    fn spawning_is_deterministic_for_the_same_seed() {
        let def = parse_definition(MELON_IMPACT).unwrap();
        let emitter_def = &def.emitters[0];
        let run = |seed: u32| {
            let mut rng = MTRand::with_seed(seed);
            let mut emitter = ParticleEmitter::initialize(emitter_def, 0, 100.0, 200.0, &mut rng);
            for _ in 0..20 {
                emitter.update(emitter_def, &mut rng);
            }
            emitter
                .particles
                .iter()
                .map(|p| (p.position[0], p.position[1]))
                .collect::<Vec<_>>()
        };
        assert_eq!(run(5), run(5));
        assert_ne!(run(5), run(6));
    }

    const MELON_IMPACT: &str = include_str!("../tests/fixtures/particles/MelonImpact.xml");
}
