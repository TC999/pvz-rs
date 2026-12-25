// SPDX-License-Identifier: LGPL-3.0-or-later
//! The particle holder: the live systems and the `ParticleEffect` file table.
//!
//! Clean-room translation of `PvzpParticleHolder` and `PvzpParticleSystem`
//! (PvzpParticle.h:251-274, 367-396; PvzpParticle.cpp:234-323, 737-752,
//! 1069-1088, 1245-1298), plus the `gLawnParticleArray` file table
//! (PvzpParticle.cpp:37-144).

use pvz_core::rng::MTRand;

pub use crate::def::ParticleDefinition;

/// `ParticleEffect` is the core enum; the holder only maps it to the file each
/// effect plays. `PARTICLE_NONE` is -1 and has no file.
pub use pvz_core::enums::ParticleEffect;

/// `NUM_PARTICLES` (ConstEnums.h) -- the number of real effects.
pub const NUM_PARTICLES: usize = ParticleEffect::NUM_PARTICLES as usize;

/// ref: `gLawnParticleArray` (PvzpParticle.cpp:37-144) -- the file each effect
/// plays, in enum order (`PARTICLE_MELONSPLASH` first).
pub const EFFECT_FILES: &[&str] = &[
    "particles/MelonImpact.xml",
    "particles/WinterMelonImpact.xml",
    "particles/FumeCloud.xml",
    "particles/PopcornSplash.xml",
    "particles/Powie.xml",
    "particles/JackExplode.xml",
    "particles/ZombieHead.xml",
    "particles/ZombieArm.xml",
    "particles/ZombieTrafficCone.xml",
    "particles/ZombiePail.xml",
    "particles/ZombieHelmet.xml",
    "particles/ZombieFlag.xml",
    "particles/ZombieDoor.xml",
    "particles/ZombieNewspaper.xml",
    "particles/ZombieHeadLight.xml",
    "particles/Pow.xml",
    "particles/ZombiePogo.xml",
    "particles/ZombieNewspaperHead.xml",
    "particles/ZombieBalloonHead.xml",
    "particles/SodRoll.xml",
    "particles/GraveStoneRise.xml",
    "particles/Planting.xml",
    "particles/PlantingPool.xml",
    "particles/ZombieRise.xml",
    "particles/GraveBuster.xml",
    "particles/GraveBusterDie.xml",
    "particles/PoolSplash.xml",
    "particles/IceSparkle.xml",
    "particles/SeedPacket.xml",
    "particles/TallNutBlock.xml",
    "particles/Doom.xml",
    "particles/DiggerRise.xml",
    "particles/DiggerTunnel.xml",
    "particles/DancerRise.xml",
    "particles/PoolSparkly.xml",
    "particles/WallnutEatSmall.xml",
    "particles/WallnutEatLarge.xml",
    "particles/PeaSplat.xml",
    "particles/ButterSplat.xml",
    "particles/CabbageSplat.xml",
    "particles/PuffSplat.xml",
    "particles/StarSplat.xml",
    "particles/IceTrap.xml",
    "particles/SnowPeaSplat.xml",
    "particles/SnowPeaPuff.xml",
    "particles/SnowPeaTrail.xml",
    "particles/LanternShine.xml",
    "particles/Award.xml",
    "particles/PotatoMine.xml",
    "particles/PotatoMineRise.xml",
    "particles/PuffShroomTrail.xml",
    "particles/PuffShroomMuzzle.xml",
    "particles/SeedPacketFlash.xml",
    "particles/WhackAZombieRise.xml",
    "particles/ZombieLadder.xml",
    "particles/UmbrellaReflect.xml",
    "particles/SeedPacketPick.xml",
    "particles/IceTrapZombie.xml",
    "particles/IceTrapRelease.xml",
    "particles/ZamboniSmoke.xml",
    "particles/GloomCloud.xml",
    "particles/ZombiePogoHead.xml",
    "particles/ZamboniTire.xml",
    "particles/ZamboniExplosion.xml",
    "particles/ZamboniExplosion2.xml",
    "particles/CatapultExplosion.xml",
    "particles/MowerCloud.xml",
    "particles/BossIceBallTrail.xml",
    "particles/BlastMark.xml",
    "particles/CoinPickupArrow.xml",
    "particles/PresentPickup.xml",
    "particles/ImitaterMorph.xml",
    "particles/MoweredZombieHead.xml",
    "particles/MoweredZombieArm.xml",
    "particles/ZombieHeadPool.xml",
    "particles/Zombie_boss_fireball.xml",
    "particles/FireballDeath.xml",
    "particles/IceballDeath.xml",
    "particles/Iceball_Trail.xml",
    "particles/Fireball_Trail.xml",
    "particles/BossExplosion.xml",
    "particles/ScreenFlash.xml",
    "particles/TrophySparkle.xml",
    "particles/PortalCircle.xml",
    "particles/PortalSquare.xml",
    "particles/PottedPlantGlow.xml",
    "particles/PottedWaterPlantGlow.xml",
    "particles/PottedZenGlow.xml",
    "particles/MindControl.xml",
    "particles/VaseShatter.xml",
    "particles/VaseShatterLeaf.xml",
    "particles/VaseShatterZombie.xml",
    "particles/AwardPickupArrow.xml",
    "particles/Zombie_seaweed.xml",
    "particles/ZombieMustache.xml",
    "particles/ZombieFutureGlasses.xml",
    "particles/Pinata.xml",
    "particles/Dust_Squash.xml",
    "particles/Dust_Foot.xml",
    "particles/Daisy.xml",
    "particles/Credits_Strobe.xml",
    "particles/Credits_RaysWipe.xml",
    "particles/Credits_ZombieHeadWipe.xml",
    "particles/Starburst.xml",
    "particles/Credits_fog.xml",
    "particles/UpsellArrow.xml",
];

/// The file an effect plays. `None` for `PARTICLE_NONE`.
pub fn effect_file(effect: ParticleEffect) -> Option<&'static str> {
    let index = effect as i32;
    if index < 0 {
        return None;
    }
    EFFECT_FILES.get(index as usize).copied()
}

/// The seed the per-level particle stream starts from.
///
/// The C++ draws from the app's global `Sexy::Rand`; the port gives every
/// system a generator seeded from its centre, its effect and the emitter index,
/// so replaying the same level produces the same dust (AGENTS.md 5.4). `salt`
/// lets a caller (board tick, intro film) keep separate streams.
pub const DETERMINISTIC_SYSTEM_SALT: u32 = 0x9e37_79b9;

/// One system: the emitters of one file, living together.
/// // ref: `PvzpParticleSystem` (PvzpParticle.h:367-396)
#[derive(Debug, Clone)]
pub struct ParticleSystem {
    /// ref: `ParticleSystemID` -- a stable handle. The C++ hands these out and
    /// lets a caller kill one by id (`mApp->RemoveParticle(id)`), which the
    /// tutorial arrow relies on; the port's index into `systems` shifts when
    /// another system retires, so the id is kept separately.
    pub id: u32,
    pub effect: ParticleEffect,
    pub definition: ParticleDefinition,
    pub emitters: Vec<crate::emitter::ParticleEmitter>,
    pub dead: bool,
    /// ref: `PvzpParticleSystem::mDontUpdate` -- frozen systems keep their
    /// particles but do not advance (the pool sparkly particles stop while
    /// the pool is frozen by an Ice-shroom, Plant.cpp:4213-4217, and during
    /// the zombies-won cut scene, Board.cpp:1222-1236).
    pub dont_update: bool,
    pub render_order: i32,
    pub x: f32,
    pub y: f32,
    /// ref: `PvzpParticleSystem::OverrideImage(nullptr, image)` -- every
    /// particle of this system draws with this image instead of its
    /// definition's own (the snorkel / dolphin rider dropped heads).
    pub image_override: Option<&'static str>,
}

impl ParticleSystem {
    pub fn particle_count(&self) -> usize {
        self.emitters.iter().map(|e| e.particles.len()).sum()
    }
}

/// What one system reported for the draw pass.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ParticleSnapshot {
    pub render_order: i32,
    pub commands: Vec<crate::DrawCommand>,
}

/// The app-side holder (PvzpParticle.h:251-274).
#[derive(Debug, Clone, Default)]
pub struct ParticleHolder {
    systems: Vec<ParticleSystem>,
    /// ref: the id counter behind `ParticleSystemID`; 0 is the null handle
    next_id: u32,
}

impl ParticleHolder {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn systems(&self) -> &[ParticleSystem] {
        &self.systems
    }

    pub fn is_empty(&self) -> bool {
        self.systems.is_empty()
    }

    pub fn particle_count(&self) -> usize {
        self.systems.iter().map(|s| s.particle_count()).sum()
    }

    /// ref: `IsOverLoaded` (1270-1273)
    pub fn is_overloaded(&self) -> bool {
        self.particle_count() >= 2048
    }

    /// ref: `AllocParticleSystemFromDef` (1275-1293) -- spawns one emitter per
    /// definition that is not a cross-fade target.
    pub fn add_system(
        &mut self,
        effect: ParticleEffect,
        definition: ParticleDefinition,
        x: f32,
        y: f32,
        render_order: i32,
        salt: u32,
    ) -> Option<u32> {
        // ref: 1252-1254 -- the C++ sizes all three arrays at 1024
        const MAX_PARTICLE_SYSTEMS: usize = 1024;
        const MAX_EMITTERS: usize = 1024;
        if self.systems.len() >= MAX_PARTICLE_SYSTEMS {
            return None;
        }
        let overloaded = self.is_overloaded();
        let mut emitters = Vec::new();
        for (index, def) in definition.emitters.iter().enumerate() {
            if emitters.len() >= MAX_EMITTERS {
                break;
            }
            // ref: 262-267 -- a cross-fading def is only reached through
            // CrossFade, and a DIE_IF_OVERLOADED one is skipped when the holder
            // is full
            if crate::track_is_set(&def.cross_fade_duration) {
                continue;
            }
            if def.has_flag(crate::def::particle_flag::DIE_IF_OVERLOADED) && overloaded {
                continue;
            }
            let mut rng = MTRand::with_seed(seed_for(x, y, effect, index, salt));
            emitters.push(crate::emitter::ParticleEmitter::initialize(
                def, index, x, y, &mut rng,
            ));
        }
        // ref: `AllocParticleSystemFromDef` hands the caller a ParticleSystemID
        self.next_id = self.next_id.wrapping_add(1);
        if self.next_id == 0 {
            self.next_id = 1;
        }
        let id = self.next_id;
        self.systems.push(ParticleSystem {
            id,
            effect,
            definition,
            emitters,
            dead: false,
            dont_update: false,
            render_order,
            x,
            y,
            image_override: None,
        });
        Some(id)
    }

    /// ref: `PvzpParticleHolder::RemoveParticle` (`LawnApp::RemoveParticle`) --
    /// kill one system by the id spawn returned.
    pub fn die_by_id(&mut self, id: u32) -> bool {
        if id == 0 {
            return false;
        }
        let Some(system) = self.systems.iter_mut().find(|system| system.id == id) else {
            return false;
        };
        system.dead = true;
        self.systems.retain(|system| !system.dead);
        true
    }

    /// Set one system's `DontUpdate` flag.
    /// // ref: `mApp->ParticleTryToGet(id)->mDontUpdate = ...`
    pub fn set_dont_update(&mut self, id: u32, flag: bool) -> bool {
        let Some(system) = self.systems.iter_mut().find(|system| system.id == id) else {
            return false;
        };
        system.dont_update = flag;
        true
    }

    /// ref: `PvzpParticleSystem::OverrideScale` (PvzpParticle.cpp:1154-1161) --
    /// the zombie's `OverrideParticleScale` passes a null emitter name, which
    /// writes `mScaleOverride` on every emitter of the system.
    pub fn override_scale(&mut self, id: u32, scale: f32) -> bool {
        let Some(system) = self.systems.iter_mut().find(|system| system.id == id) else {
            return false;
        };
        for emitter in system.emitters.iter_mut() {
            emitter.scale_override = scale;
        }
        true
    }

    /// ref: `PvzpParticleSystem::OverrideImage` (PvzpParticle.cpp) -- a null
    /// particle name covers every emitter; the system draws `image` for all of
    /// its particles from now on.
    pub fn override_image(&mut self, id: u32, image: &'static str) -> bool {
        let Some(system) = self.systems.iter_mut().find(|system| system.id == id) else {
            return false;
        };
        system.image_override = Some(image);
        true
    }

    /// The id of the system currently at `index`, if any.
    pub fn system_id_at(&self, index: usize) -> Option<u32> {
        self.systems.get(index).map(|system| system.id)
    }

    /// One tick of every system. // ref: `PvzpParticleSystem::Update` (737-752)
    ///
    /// Determinism note: the C++ shares one process-wide generator, so an
    /// emitter's values depend on what ran before it. The port re-derives each
    /// emitter's stream from its own seed plus a per-emitter tick counter, which
    /// keeps a replay identical without threading a global generator through
    /// every caller.
    pub fn update(&mut self) {
        for system in self.systems.iter_mut() {
            if system.dead || system.dont_update {
                continue;
            }
            let x = system.x;
            let y = system.y;
            let effect = system.effect;
            let mut alive = false;
            for (index, emitter) in system.emitters.iter_mut().enumerate() {
                let Some(def) = system.definition.emitters.get(emitter.def_index) else {
                    continue;
                };
                let salt = DETERMINISTIC_SYSTEM_SALT ^ emitter.ticks.wrapping_mul(2_654_435_761);
                let mut rng = MTRand::with_seed(seed_for(x, y, effect, index, salt));
                emitter.ticks += 1;
                emitter.update(def, &mut rng);
                if (crate::track_is_set(&def.cross_fade_duration) && !emitter.particles.is_empty())
                    || !emitter.dead
                {
                    alive = true;
                }
            }
            if !alive {
                system.dead = true;
            }
        }
        self.systems.retain(|system| !system.dead);
    }

    /// ref: `PvzpParticleSystem::SystemMove` (1088-1096)
    pub fn move_system(&mut self, index: usize, dx: f32, dy: f32) {
        let Some(system) = self.systems.get_mut(index) else {
            return;
        };
        system.x += dx;
        system.y += dy;
        for emitter in system.emitters.iter_mut() {
            emitter.system_center[0] += dx;
            emitter.system_center[1] += dy;
        }
    }

    /// Whether a system with this id is still alive.
    pub fn has_system(&self, id: u32) -> bool {
        self.systems.iter().any(|system| system.id == id)
    }

    /// Move one system to an absolute position, like the C++
    /// `PvzpParticleSystem::SystemMove(theX, theY)` (PvzpParticle.cpp:1088-1114):
    /// the emitter centres and every live particle shift by the delta, unless
    /// the emitter is flagged `ParticlesDontFollow`.
    pub fn move_system_to(&mut self, id: u32, x: f32, y: f32) -> bool {
        let Some(system) = self.systems.iter_mut().find(|system| system.id == id) else {
            return false;
        };
        // read the flags first so the emitters borrow stays simple
        let dont_follow: Vec<bool> = system
            .emitters
            .iter()
            .map(|emitter| {
                system
                    .definition
                    .emitters
                    .get(emitter.def_index)
                    .map(|def| {
                        def.has_flag(crate::def::particle_flag::PARTICLES_DONT_FOLLOW)
                    })
                    .unwrap_or(false)
            })
            .collect();
        for (emitter, dont_follow) in system.emitters.iter_mut().zip(dont_follow) {
            let dx = x - emitter.system_center[0];
            let dy = y - emitter.system_center[1];
            if dx.abs() < 1e-4 && dy.abs() < 1e-4 {
                continue;
            }
            emitter.system_center = [x, y];
            if !dont_follow {
                for particle in emitter.particles.iter_mut() {
                    particle.position[0] += dx;
                    particle.position[1] += dy;
                }
            }
        }
        true
    }

    /// ref: `ParticleSystemDie` (313-323)
    pub fn die(&mut self, index: usize) {
        if let Some(system) = self.systems.get_mut(index) {
            system.dead = true;
        }
        self.systems.retain(|system| !system.dead);
    }

    /// ref: `PvzpParticleSystem::Draw` (1069-1073) -- every emitter in order,
    /// newest particle first; the snapshots come back in render order.
    pub fn snapshots(&self) -> Vec<ParticleSnapshot> {
        let mut out = Vec::new();
        for system in &self.systems {
            if system.dead {
                continue;
            }
            let mut commands = Vec::new();
            for emitter in &system.emitters {
                let Some(def) = system.definition.emitters.get(emitter.def_index) else {
                    continue;
                };
                for particle in &emitter.particles {
                    // ref: 1041-1043 -- a cross-fade source is not drawn
                    if particle.cross_fade_duration > 0 {
                        continue;
                    }
                    if let Some(mut command) = emitter.draw_command(def, particle, [0.0, 0.0]) {
                        // ref: PvzpParticleSystem::OverrideImage -- swap the art
                        // of every image cel the system draws
                        if command.kind == crate::DrawKind::ImageCel {
                            if let Some(image) = system.image_override {
                                command.image = image;
                            }
                        }
                        commands.push(command);
                    }
                }
            }
            out.push(ParticleSnapshot {
                render_order: system.render_order,
                commands,
            });
        }
        out.sort_by_key(|snapshot| snapshot.render_order);
        out
    }
}

fn seed_for(x: f32, y: f32, effect: ParticleEffect, emitter: usize, salt: u32) -> u32 {
    x.to_bits()
        .wrapping_mul(1_664_525)
        .wrapping_add(y.to_bits().wrapping_mul(1_013_904_223))
        .wrapping_add((effect as i32 as u32).wrapping_mul(2_246_822_519))
        .wrapping_add((emitter as u32).wrapping_mul(32_648_129))
        .wrapping_add(salt)
}

/// Parse a set of effect files into a lookup keyed by lower-cased path.
///
/// The C++ loads every `gLawnParticleArray` file at startup
/// (`PvzpParticleLoadDefinitions`, 203-222); the port parses the files it needs
/// and keeps a failure soft, so a pak missing one effect still boots.
pub fn parse_effects<'a>(
    files: impl IntoIterator<Item = (&'a str, &'a str)>,
) -> std::collections::HashMap<String, ParticleDefinition> {
    let mut out = std::collections::HashMap::new();
    for (name, body) in files {
        if let Ok(definition) = crate::def::parse_definition(body) {
            out.insert(name.to_ascii_lowercase(), definition);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_effect_table_matches_the_core_enum() {
        assert_eq!(EFFECT_FILES.len(), NUM_PARTICLES);
        assert_eq!(
            effect_file(ParticleEffect::ParticleScreenFlash),
            Some("particles/ScreenFlash.xml")
        );
        assert_eq!(
            effect_file(ParticleEffect::ParticleMelonsplash),
            Some("particles/MelonImpact.xml")
        );
        // ref: PARTICLE_NONE == -1 has no file
        assert_eq!(effect_file(ParticleEffect::ParticleNone), None);
    }

    #[test]
    fn every_effect_file_is_named_and_unique() {
        let mut seen = std::collections::HashSet::new();
        for file in EFFECT_FILES {
            assert!(file.starts_with("particles/"), "{file}");
            assert!(seen.insert(file.to_ascii_lowercase()), "duplicate {file}");
        }
    }

    #[test]
    fn a_system_can_be_killed_by_its_id() {
        // ref: LawnApp::RemoveParticle -- the tutorial arrow is removed while
        // other systems keep running, so the handle must survive a shuffle of
        // the systems vector
        let definition =
            crate::def::parse_definition(SCREEN_FLASH).expect("the shipped flash definition");
        let mut holder = ParticleHolder::new();
        let arrow = holder
            .add_system(
                ParticleEffect::ParticleSeedPacketPick,
                definition.clone(),
                619.0,
                7.0,
                0,
                7,
            )
            .expect("the arrow spawns");
        let dust = holder
            .add_system(
                ParticleEffect::ParticleScreenFlash,
                definition,
                400.0,
                300.0,
                0,
                7,
            )
            .expect("the dust spawns");
        assert_ne!(arrow, dust);
        // retire the first system; the second one's id must still resolve
        assert!(holder.die_by_id(arrow));
        assert!(!holder.die_by_id(arrow), "already gone");
        assert_eq!(holder.systems().len(), 1);
        assert_eq!(holder.system_id_at(0), Some(dust));
    }

    #[test]
    fn override_scale_sets_every_emitter() {
        // ref: PvzpParticle.cpp:1154-1161 -- a null emitter name covers all of them
        let definition =
            crate::def::parse_definition(SCREEN_FLASH).expect("the shipped flash definition");
        let mut holder = ParticleHolder::new();
        let id = holder
            .add_system(
                ParticleEffect::ParticleScreenFlash,
                definition,
                400.0,
                300.0,
                0,
                7,
            )
            .expect("the holder takes the system");
        assert!(holder.override_scale(id, 0.5));
        let system = holder
            .systems()
            .iter()
            .find(|system| system.id == id)
            .expect("the system stays");
        assert!(system
            .emitters
            .iter()
            .all(|emitter| emitter.scale_override == 0.5));
        assert!(!holder.override_scale(0, 0.5), "the null id finds nothing");
    }

    #[test]
    fn override_image_swaps_the_drawn_image() {
        // ref: PvzpParticleSystem::OverrideImage -- the snorkel / dolphin rider
        // dropped heads draw their own head art
        let definition = crate::def::parse_definition(include_str!(
            "../tests/fixtures/particles/MelonImpact.xml"
        ))
        .expect("the melon impact definition");
        let mut holder = ParticleHolder::new();
        let id = holder
            .add_system(
                ParticleEffect::ParticleMelonsplash,
                definition,
                400.0,
                300.0,
                0,
                7,
            )
            .expect("the holder takes the system");
        let first_image = holder
            .snapshots()
            .into_iter()
            .flat_map(|snapshot| snapshot.commands)
            .next()
            .expect("a particle draws")
            .image;
        assert_eq!(first_image, "IMAGE_MELONPULT_PARTICLES");
        assert!(holder.override_image(id, "IMAGE_REANIM_ZOMBIE_SNORKLE_HEAD"));
        let overridden = holder
            .snapshots()
            .into_iter()
            .flat_map(|snapshot| snapshot.commands)
            .next()
            .expect("a particle draws");
        assert_eq!(overridden.image, "IMAGE_REANIM_ZOMBIE_SNORKLE_HEAD");
        assert!(
            !holder.override_image(0, "IMAGE_REANIM_ZOMBIE_SNORKLE_HEAD"),
            "the null id finds nothing"
        );
    }

    #[test]
    fn a_system_spawns_and_then_dies() {
        let definition =
            crate::def::parse_definition(SCREEN_FLASH).expect("the shipped flash definition");
        let mut holder = ParticleHolder::new();
        let index = holder
            .add_system(
                ParticleEffect::ParticleScreenFlash,
                definition,
                400.0,
                300.0,
                0,
                7,
            )
            .expect("the holder takes the system");
        assert_eq!(holder.particle_count(), 1);
        for _ in 0..60 {
            holder.update();
        }
        assert!(holder.is_empty(), "the flash system ends");
        let _ = index;
    }

    #[test]
    fn system_move_to_shifts_centres_and_live_particles() {
        let definition =
            crate::def::parse_definition(SCREEN_FLASH).expect("the shipped flash definition");
        let mut holder = ParticleHolder::new();
        let id = holder
            .add_system(
                ParticleEffect::ParticleScreenFlash,
                definition,
                400.0,
                300.0,
                0,
                7,
            )
            .expect("the holder takes the system");
        let before: Vec<[f32; 2]> = holder
            .systems()
            .iter()
            .flat_map(|system| system.emitters.iter())
            .flat_map(|emitter| emitter.particles.iter())
            .map(|particle| particle.position)
            .collect();
        assert!(!before.is_empty(), "the flash spawns at once");
        assert!(holder.has_system(id));
        assert!(holder.move_system_to(id, 300.0, 250.0));
        let system = holder
            .systems()
            .iter()
            .find(|system| system.id == id)
            .expect("the system is alive");
        for emitter in &system.emitters {
            assert_eq!(emitter.system_center, [300.0, 250.0]);
        }
        let after: Vec<[f32; 2]> = system
            .emitters
            .iter()
            .flat_map(|emitter| emitter.particles.iter())
            .map(|particle| particle.position)
            .collect();
        for (before, after) in before.iter().zip(after.iter()) {
            // moved by (-100, -50) with the emitter centre
            assert!((after[0] - before[0] + 100.0).abs() < 1e-3, "{before:?} -> {after:?}");
            assert!((after[1] - before[1] + 50.0).abs() < 1e-3, "{before:?} -> {after:?}");
        }
        assert!(!holder.move_system_to(id.wrapping_add(100), 0.0, 0.0));
    }
    const SCREEN_FLASH: &str = include_str!("../tests/fixtures/particles/ScreenFlash.xml");
}
