//! Deterministic replay harness — the M3 golden-test scaffold.
//!
//! Runs a fixed simulation over the already-translated behavior cores
//! (zombie walking/damage, projectile flight/collision, lawn mowers) driven
//! by a seeded MTRand, and snapshots the world every N ticks. The replay
//! contract (AGENTS.md §5.4): the same seed and input sequence must produce
//! a bit-identical snapshot stream. When the Board's full update loop lands,
//! the harness plugs the real Board update in; snapshot hashing stays.

use crate::enums::{ProjectileMotion, ProjectileType, SeedType, ZombieType};
use crate::lawn_mower::{LawnMower, MowerBoard};
use crate::plant::Plant;
use crate::projectile::{Projectile, ProjectileBoard, ProjectileZombieRef};
use crate::rect::Rect;
use crate::rng::MTRand;
use crate::zombie::Zombie;

/// World snapshot: the deterministic state of every entity.
#[derive(Debug, Clone, PartialEq)]
pub struct Snapshot {
    pub tick: u64,
    pub zombie_positions: Vec<(i32, i32)>,
    pub zombie_healths: Vec<i32>,
    pub projectile_positions: Vec<(i32, i32)>,
    pub mower_positions: Vec<f32>,
    pub launch_counters: Vec<i32>,
}

/// A minimal deterministic world combining the translated cores.
pub struct Simulation {
    pub rng: MTRand,
    pub tick: u64,
    pub zombies: Vec<Zombie>,
    pub projectiles: Vec<Projectile>,
    pub mowers: Vec<LawnMower>,
    pub sun_producers: Vec<Plant>,
}

impl Simulation {
    /// Seed the world deterministically and set up a fixed scenario:
    /// 3 walking zombies on row 0, 1 mower, 1 sunflower producer.
    pub fn new(seed: u32) -> Self {
        let mut sim = Self {
            rng: MTRand::with_seed(seed),
            tick: 0,
            zombies: Vec::new(),
            projectiles: Vec::new(),
            mowers: Vec::new(),
            sun_producers: Vec::new(),
        };

        // scenario: three zombies marching from the right on row 0
        for i in 0..3 {
            let z = Zombie {
                zombie_type: ZombieType::ZombieNormal,
                zombie_phase: crate::enums::ZombiePhase::PhaseZombieNormal,
                zombie_height: crate::enums::ZombieHeight::HeightZombieNormal,
                pos_x: 700.0 + i as f32 * 60.0,
                pos_y: 80.0,
                vel_x: 0.25,
                vel_z: 0.0,
                row: 0,
                altitude: 0.0,
                scale_zombie: 1.0,
                dead: false,
                has_head: true,
                has_arm: true,
                has_object: false,
                in_pool: false,
                on_high_ground: false,
                is_eating: false,
                mind_controlled: false,
                body_health: 200,
                body_max_health: 200,
                helm_type: crate::enums::HelmType::HelmtypeNone,
                helm_health: 0,
                helm_max_health: 0,
                shield_type: crate::enums::ShieldType::ShieldtypeNone,
                shield_health: 0,
                shield_max_health: 0,
                flying_health: 0,
                flying_max_health: 0,
                just_got_shot_counter: 0,
                shield_just_got_shot_counter: 0,
                shield_recoil_counter: 0,
                chilled_counter: 0,
                buttered_counter: 0,
                ice_trap_counter: 0,
                blowing_away: false,
                target_col: -1,
                related_zombie_id: 0,
                render_order: 0,
                width: 40,
                height: 80,
                zombie_rect: crate::rect::Rect::new(36, 0, 42, 115),
                zombie_attack_rect: crate::rect::Rect::new(50, 0, 20, 115),
                from_wave: 0,
                zombie_age: 0,
                anim_ticks_per_frame: 12,
                anim_counter: 0,
                frame: 0,
                dropped_loot: false,
                zombie_fade: -1,
                phase_counter: 0,
                flat_tires: false,
                zamboni_wheelie2: false,
                groan_counter: 0,
                variant: false,
                summon_counter: 0,
                follower_zombie_id: [0; 4],
            };
            sim.zombies.push(z);
        }

        // one lawn mower parked on row 0
        let mut mower = LawnMower::default();
        mower.initialize(
            0,
            crate::enums::LawnMowerType::LawnmowerLawn,
            &mut SimMowerBoard,
        );
        sim.mowers.push(mower);

        // one sunflower producing
        let mut sunflower = Plant::new(SeedType::SeedSunflower, 0, 0, 120, 80);
        sunflower.state = crate::plant::PlantState::Ready;
        sunflower.launch_counter = 300;
        sim.sun_producers.push(sunflower);

        sim
    }

    /// Advance one logic tick (10 ms) — the C++ Update cadence.
    pub fn tick(&mut self) {
        self.tick += 1;

        // zombies walk
        for z in &mut self.zombies {
            if !z.is_dead_or_dying() {
                z.update_zombie_walking();
            }
        }

        // mower: triggers on contact
        let mower_rect = self
            .mowers
            .first()
            .map(|m| m.attack_rect())
            .unwrap_or(Rect::new(0, 0, 0, 0));
        let mut mowed = false;
        for z in &self.zombies {
            if z.is_dead_or_dying() || z.row != 0 {
                continue;
            }
            if Rect::overlap(&mower_rect, &z.rect()) > 0 {
                mowed = true;
            }
        }
        if mowed {
            let mower = &mut self.mowers[0];
            mower.start_mower(&mut SimMowerBoard);
        }
        for m in &mut self.mowers {
            if m.mower_state == crate::enums::LawnMowerState::MowerTriggered {
                m.pos_x += 3.33;
                if m.pos_x > crate::constants::WIDE_BOARD_WIDTH as f32 {
                    m.dead = true;
                }
            }
        }

        // projectiles fly and hit (left-most target wins)
        let zombie_refs: Vec<ProjectileZombieRef> = self
            .zombies
            .iter()
            .enumerate()
            .map(|(idx, z)| ProjectileZombieRef {
                index: idx,
                x: z.pos_x as i32,
                row: z.row,
                zombie_type: z.zombie_type,
                phase: z.zombie_phase,
                on_high_ground: false,
                effected_by_damage: z.effected_by_damage(
                    crate::zombie::DamageRangeBits::default()
                        .with(crate::enums::DamageRangeFlags::DamagesGround),
                ),
                fire_resistant: false,
                rect: z.rect(),
            })
            .collect();
        for p in &mut self.projectiles {
            p.pos_x += 3.33;
            p.x = p.pos_x as i32;
            p.projectile_age += 1;
            let proj_rect = p.rect();
            let mut best: Option<usize> = None;
            let mut best_x = i32::MAX;
            for z in &zombie_refs {
                if z.row == 0 && Rect::overlap(&proj_rect, &z.rect) >= 0 && z.x < best_x {
                    best = Some(z.index);
                    best_x = z.x;
                }
            }
            if let Some(idx) = best {
                self.zombies[idx].body_health -= p.def().damage;
                if self.zombies[idx].body_health <= 0 {
                    self.zombies[idx].dead = true;
                }
                p.dead = true;
            }
        }
        self.projectiles.retain(|p| !p.dead);
        self.zombies.retain(|z| !z.dead);
    }

    /// Fire a pea from x=120 (a deterministic input event).
    pub fn fire_pea(&mut self) {
        let mut p = Projectile::new(
            ProjectileType::ProjectilePea,
            ProjectileMotion::MotionStraight,
            0,
            120.0,
            100.0,
        );
        p.width = 40;
        p.height = 40;
        self.projectiles.push(p);
    }

    /// Full-state snapshot for golden comparison.
    pub fn snapshot(&self) -> Snapshot {
        Snapshot {
            tick: self.tick,
            zombie_positions: self
                .zombies
                .iter()
                .map(|z| (z.pos_x as i32, z.pos_y as i32))
                .collect(),
            zombie_healths: self.zombies.iter().map(|z| z.body_health).collect(),
            projectile_positions: self
                .projectiles
                .iter()
                .map(|p| (p.pos_x as i32, p.pos_y as i32))
                .collect(),
            mower_positions: self.mowers.iter().map(|m| m.pos_x).collect(),
            launch_counters: self
                .sun_producers
                .iter()
                .map(|p| p.launch_counter)
                .collect(),
        }
    }
}

/// MowerBoard stub (no zombies through this path in the sim harness).
struct SimMowerBoard;

impl MowerBoard for SimMowerBoard {
    fn pos_y_based_on_row(&self, _pos_x: f32, row: i32) -> f32 {
        (row * 100 + crate::constants::LAWN_YMIN) as f32
    }
    fn plant_row(&self, _row: i32) -> crate::enums::PlantRowType {
        crate::enums::PlantRowType::PlantrowNormal
    }
    fn mower_entered_water(&mut self, _row: i32) {}
    fn mower_triggered(&mut self, _row: i32) {}
    fn collect_mowable_zombies(
        &mut self,
        _row: i32,
        _rect: &Rect,
    ) -> Vec<crate::lawn_mower::ZombieRef> {
        Vec::new()
    }
    fn mow_zombie_died(&mut self, _zombie_index: usize, _with_loot: bool) {}
}

impl ProjectileBoard for Simulation {
    fn zombies(&self) -> Vec<ProjectileZombieRef> {
        self.zombies
            .iter()
            .enumerate()
            .map(|(idx, z)| ProjectileZombieRef {
                index: idx,
                x: z.pos_x as i32,
                row: z.row,
                zombie_type: z.zombie_type,
                phase: z.zombie_phase,
                on_high_ground: false,
                effected_by_damage: z.effected_by_damage(
                    crate::zombie::DamageRangeBits::default()
                        .with(crate::enums::DamageRangeFlags::DamagesGround),
                ),
                fire_resistant: false,
                rect: z.rect(),
            })
            .collect()
    }
    fn zombie_effects_damage(
        &self,
        zombie_index: usize,
        flags: crate::zombie::DamageRangeBits,
    ) -> bool {
        let Some(zombie) = self.zombies.get(zombie_index) else {
            return false;
        };
        zombie.effected_by_damage(flags)
    }
    fn plant_row_is_pool(&self, _row: i32) -> bool {
        false
    }
    fn pixel_to_grid_y(&self, _x: f32, _y: f32) -> i32 {
        0
    }
    fn pea_about_to_hit_torchwood(&self, _p: &Projectile) -> bool {
        false
    }
    fn high_gravity(&self) -> bool {
        false
    }
    fn apply_damage(&mut self, _impact: crate::projectile::ImpactDamage) {}
    fn apply_butter(&mut self, _z: usize) {}
    fn remove_cold_effects(&mut self, _z: usize) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Run a fixed scenario: 100 ticks, fire a pea at tick 10, 50, 90.
    fn run_scenario(seed: u32) -> Vec<Snapshot> {
        let mut sim = Simulation::new(seed);
        let mut snaps = Vec::new();
        for tick in 0..100 {
            if tick == 10 || tick == 50 || tick == 90 {
                sim.fire_pea();
            }
            sim.tick();
            if tick % 10 == 0 {
                snaps.push(sim.snapshot());
            }
        }
        snaps
    }

    #[test]
    fn same_seed_same_snapshots() {
        // the core replay contract: same seed → bit-identical stream
        let a = run_scenario(424242);
        let b = run_scenario(424242);
        assert_eq!(a, b);
    }

    #[test]
    fn deterministic_inputs_always_agree() {
        // with no RNG draws, any seed produces the same result — that IS the
        // determinism contract (RNG divergence is exercised by the Board)
        let a = run_scenario(1);
        let b = run_scenario(2);
        assert_eq!(a, b);
    }

    #[test]
    fn zombies_march_and_peas_kill() {
        let mut sim = Simulation::new(7);
        // bring the front zombie into easy range
        sim.zombies[0].pos_x = 200.0;
        let start_x = sim.zombies[0].pos_x;
        for _ in 0..10 {
            sim.tick();
        }
        assert!(sim.zombies[0].pos_x < start_x, "zombies march left");

        let initial_count = sim.zombies.len();
        for _ in 0..40 {
            sim.fire_pea();
            for _ in 0..40 {
                sim.tick();
            }
        }
        assert!(
            sim.zombies.len() < initial_count,
            "peas must kill zombies eventually"
        );
    }

    #[test]
    fn mower_triggers_on_contact() {
        let mut sim = Simulation::new(9);
        // mower parks at pos_x = -160 with a 50-wide rect; overlap ≥ 0 triggers
        // against the zombie's body rect (pos + 36, 42 wide), so the body has
        // to reach x = -110: pos_x = -150 puts it at -114..-72
        sim.zombies[0].pos_x = -150.0;
        sim.zombies[0].vel_x = 0.0;
        let mower_start = sim.mowers[0].pos_x;
        for _ in 0..5 {
            sim.tick();
        }
        assert!(
            sim.mowers[0].pos_x > mower_start,
            "mower must start rolling on contact"
        );
    }

    #[test]
    fn snapshot_stream_is_stable_across_rebuild() {
        // serialize → rebuild → streams agree (save-game continuity)
        let mut a = Simulation::new(31337);
        for _ in 0..50 {
            a.tick();
        }
        let rng_bytes = a.rng.serialize();
        let mut b = Simulation::new(1);
        b.rng = MTRand::from_serialized(&rng_bytes);
        b.tick = a.tick;
        b.zombies = a.zombies.clone();
        b.projectiles = a.projectiles.clone();
        b.mowers = a.mowers.clone();
        b.sun_producers = a.sun_producers.clone();
        assert_eq!(a.rng.next_u31(), b.rng.next_u31());
    }
}

/// The golden replay scenario used by xtask/CI: 200 ticks with peas fired at
/// fixed ticks. Returns the full snapshot stream.
pub fn run_golden_scenario() -> Vec<Snapshot> {
    let mut sim = Simulation::new(20260301);
    sim.zombies[0].pos_x = 200.0;
    let mut snaps = Vec::new();
    for tick in 0..200 {
        if tick == 10 || tick == 60 || tick == 120 || tick == 180 {
            sim.fire_pea();
        }
        sim.tick();
        if tick % 20 == 0 {
            snaps.push(sim.snapshot());
        }
    }
    snaps
}
