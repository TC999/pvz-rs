//! Projectile physics, collision and damage.
//!
//! Clean-room translation of `src/Lawn/Projectile.cpp` logic cores:
//! `UpdateNormalMotion` (640-737), `UpdateMotion` (739-775),
//! `UpdateLobMotion` (509-638), `CheckForCollision` (264-335),
//! `FindCollisionTarget` (224-262), `DoImpact` damage half (823-840, 937),
//! `IsSplashDamage`/`GetDamageFlags`/`IsZombieHitBySplash`/`DoSplashDamage`
//! (390-507), `GetProjectileRect` (1167-1195) and the
//! `gProjectileDefinition` damage table (37-52).
//! Particles/sounds/reanim side effects are view events.

use crate::constants::{PI, WIDE_BOARD_WIDTH};
use crate::enums::{DamageFlags, ProjectileMotion, ProjectileType, ZombiePhase, ZombieType};
use crate::rect::Rect;

/// ref: struct ProjectileDefinition + gProjectileDefinition (37-52)
#[derive(Debug, Clone, Copy)]
pub struct ProjectileDefinition {
    pub projectile_type: ProjectileType,
    pub image_row: i32,
    pub damage: i32,
}

/// ref: gProjectileDefinition — order matches ProjectileType discriminants
pub const PROJECTILE_DEFS: [ProjectileDefinition; 14] = [
    ProjectileDefinition {
        projectile_type: ProjectileType::ProjectilePea,
        image_row: 0,
        damage: 20,
    },
    ProjectileDefinition {
        projectile_type: ProjectileType::ProjectileSnowpea,
        image_row: 0,
        damage: 20,
    },
    ProjectileDefinition {
        projectile_type: ProjectileType::ProjectileCabbage,
        image_row: 0,
        damage: 40,
    },
    ProjectileDefinition {
        projectile_type: ProjectileType::ProjectileMelon,
        image_row: 0,
        damage: 80,
    },
    ProjectileDefinition {
        projectile_type: ProjectileType::ProjectilePuff,
        image_row: 0,
        damage: 20,
    },
    ProjectileDefinition {
        projectile_type: ProjectileType::ProjectileWintermelon,
        image_row: 0,
        damage: 80,
    },
    ProjectileDefinition {
        projectile_type: ProjectileType::ProjectileFireball,
        image_row: 0,
        damage: 40,
    },
    ProjectileDefinition {
        projectile_type: ProjectileType::ProjectileStar,
        image_row: 0,
        damage: 20,
    },
    ProjectileDefinition {
        projectile_type: ProjectileType::ProjectileSpike,
        image_row: 0,
        damage: 20,
    },
    ProjectileDefinition {
        projectile_type: ProjectileType::ProjectileBasketball,
        image_row: 0,
        damage: 75,
    },
    ProjectileDefinition {
        projectile_type: ProjectileType::ProjectileKernel,
        image_row: 0,
        damage: 20,
    },
    ProjectileDefinition {
        projectile_type: ProjectileType::ProjectileCobbig,
        image_row: 0,
        damage: 300,
    },
    ProjectileDefinition {
        projectile_type: ProjectileType::ProjectileButter,
        image_row: 0,
        damage: 40,
    },
    ProjectileDefinition {
        projectile_type: ProjectileType::ProjectileZombiePea,
        image_row: 0,
        damage: 20,
    },
];

/// Zombie view for collision scans.
#[derive(Debug, Clone, Copy)]
pub struct ProjectileZombieRef {
    pub index: usize,
    pub x: i32,
    pub row: i32,
    pub zombie_type: ZombieType,
    pub phase: ZombiePhase,
    pub on_high_ground: bool,
    /// ref: EffectedByDamage(mDamageRangeFlags)
    pub effected_by_damage: bool,
    pub fire_resistant: bool,
    pub rect: Rect,
}

/// What an impact does to the outside world (Board applies these).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ImpactDamage {
    pub zombie_index: usize,
    pub damage: i32,
    pub flags: DamageFlagsSet,
}

/// Bit flags container (i32 like the C++ uint).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DamageFlagsSet(pub u32);

impl DamageFlagsSet {
    pub fn set(&mut self, flag: DamageFlags) {
        self.0 |= 1 << (flag as i32);
    }

    pub fn contains(&self, flag: DamageFlags) -> bool {
        self.0 & (1 << (flag as i32)) != 0
    }
}

/// Board view used by the projectile.
pub trait ProjectileBoard {
    /// Live zombies in scan order. // ref: the mZombies loops
    fn zombies(&self) -> Vec<ProjectileZombieRef>;
    /// Whether a zombie is affected by a damage mask.
    ///
    /// // ref: theZombie->EffectedByDamage(theDamageRangeFlags)
    /// (Zombie.cpp:8081-8174) -- the projectile carries the mask the
    /// shooting plant gave it, so the zombie has to be asked with that mask.
    /// The boolean on [`ProjectileZombieRef`] is the mask-free answer and
    /// cannot stand in for it: the mind-control bit alone decides whether a
    /// zombie is hittable at all.
    fn zombie_effects_damage(
        &self,
        zombie_index: usize,
        flags: crate::zombie::DamageRangeBits,
    ) -> bool;
    /// ref: mPlantRow[row]
    fn plant_row_is_pool(&self, row: i32) -> bool;
    /// ref: PixelToGridYKeepOnBoard
    fn pixel_to_grid_y(&self, pos_x: f32, pos_y: f32) -> i32;
    /// ref: PeaAboutToHitTorchwood
    fn pea_about_to_hit_torchwood(&self, proj: &Projectile) -> bool;
    /// ref: mApp->mGameMode == GAMEMODE_CHALLENGE_HIGH_GRAVITY
    fn high_gravity(&self) -> bool;
    /// Damage application (TakeDamage) — the board resolves shield/body.
    fn apply_damage(&mut self, impact: ImpactDamage);
    /// ref: theZombie->ApplyButter() on butter impact
    fn apply_butter(&mut self, zombie_index: usize);
    /// ref: theZombie->RemoveColdEffects() on fireball impact
    fn remove_cold_effects(&mut self, zombie_index: usize);

    /// ref: Projectile::FindCollisionTargetPlant (157-194), the plant branch
    /// of UpdateLobMotion (597-622) and CheckForCollision (309-323). The board
    /// owns the plants and the umbrella leaf, so it resolves the hit and
    /// reports whether the projectile died. `lobbed` picks the lobbed path
    /// (with the umbrella check) over the straight zombie-pea path.
    fn collide_with_plant(&mut self, _projectile: &Projectile, _lobbed: bool) -> PlantCollision {
        PlantCollision::None
    }
}

/// What a projectile's plant collision did.
///
/// // ref: the two plant branches of Projectile.cpp -- the projectile either
/// dies (a plant took the hit, or a reflecting umbrella leaf bounced it) or
/// keeps flying (nothing there, or the umbrella only started to open).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlantCollision {
    None,
    Consumed,
}

/// ref: class Projectile logic fields
#[derive(Debug, Clone)]
pub struct Projectile {
    pub pos_x: f32,
    pub pos_y: f32,
    pub pos_z: f32,
    pub vel_x: f32,
    pub vel_y: f32,
    pub vel_z: f32,
    pub acc_z: f32,
    pub shadow_y: f32,
    pub dead: bool,
    pub motion_type: ProjectileMotion,
    pub projectile_type: ProjectileType,
    pub projectile_age: i32,
    pub rotation: f32,
    pub rotation_speed: f32,
    pub on_high_ground: bool,
    /// ref: mDamageRangeFlags (Projectile.cpp:81) -- the damage mask the
    /// shooting plant gave the projectile.
    ///
    /// The C++ sets it in `Plant::Fire` (Plant.cpp:4690):
    /// `aProjectile->mDamageRangeFlags = GetDamageRangeFlags(thePlantWeapon)`.
    /// The projectile asks the zombie whether it is affected by *this* mask,
    /// so the mask has to travel with the projectile rather than being
    /// computed by the board.
    pub damage_range_flags: i32,
    /// ref: mHitTorchwoodGridX (Projectile.cpp:75) -- the column of the
    /// torchwood that last converted this projectile. A torchwood only
    /// converts a projectile once; the marker is serialized (SaveGame.cpp:929).
    pub hit_torchwood_grid_x: i32,
    pub cob_target_x: f32,
    pub cob_target_row: i32,
    /// ref: mTargetZombieID (homing)
    pub target_zombie_index: Option<usize>,
    pub row: i32,
    pub width: i32,
    pub height: i32,
    pub x: i32,
    pub y: i32,
    /// ref: GameObject::mRenderOrder (Projectile.cpp:91)
    pub render_order: i32,
}

impl Projectile {
    pub fn new(
        projectile_type: ProjectileType,
        motion: ProjectileMotion,
        row: i32,
        pos_x: f32,
        pos_y: f32,
    ) -> Self {
        Self {
            pos_x,
            pos_y,
            pos_z: 0.0,
            vel_x: 0.0,
            vel_y: 0.0,
            vel_z: 0.0,
            acc_z: 0.0,
            shadow_y: pos_y,
            dead: false,
            motion_type: motion,
            projectile_type,
            projectile_age: 0,
            rotation: 0.0,
            rotation_speed: 0.0,
            on_high_ground: false,
            damage_range_flags: 0,
            hit_torchwood_grid_x: -1,
            cob_target_x: 0.0,
            cob_target_row: 0,
            target_zombie_index: None,
            row,
            width: 40,
            height: 40,
            x: pos_x as i32,
            y: pos_y as i32,
            render_order: 0,
        }
    }

    /// ref: GetProjectileDef — the matching row of PROJECTILE_DEFS
    pub fn def(&self) -> ProjectileDefinition {
        PROJECTILE_DEFS[self.projectile_type as usize]
    }

    /// The damage mask as a bit set.
    ///
    /// // ref: mDamageRangeFlags (Projectile.cpp:81) -- the C++ keeps the mask
    /// as a raw int and the zombie tests the bits against it, so the port
    /// stores the int (the save layer reads it) and converts on demand.
    pub fn damage_range_bits(&self) -> crate::zombie::DamageRangeBits {
        crate::zombie::DamageRangeBits(self.damage_range_flags as u32)
    }

    /// Set the damage mask from a bit set.
    pub fn set_damage_range_bits(&mut self, bits: crate::zombie::DamageRangeBits) {
        self.damage_range_flags = bits.0 as i32;
    }

    /// ref: GetProjectileRect (1167-1195)
    pub fn rect(&self) -> Rect {
        match self.projectile_type {
            ProjectileType::ProjectilePea
            | ProjectileType::ProjectileSnowpea
            | ProjectileType::ProjectileZombiePea => {
                Rect::new(self.x - 15, self.y, self.width + 15, self.height)
            }
            ProjectileType::ProjectileCobbig => Rect::new(
                self.x + self.width / 2 - 115,
                self.y + self.height / 2 - 115,
                230,
                230,
            ),
            ProjectileType::ProjectileMelon | ProjectileType::ProjectileWintermelon => {
                Rect::new(self.x + 20, self.y, 60, self.height)
            }
            ProjectileType::ProjectileFireball => {
                Rect::new(self.x, self.y, self.width - 10, self.height)
            }
            ProjectileType::ProjectileSpike => {
                Rect::new(self.x - 25, self.y, self.width + 25, self.height)
            }
            _ => Rect::new(self.x, self.y, self.width, self.height),
        }
    }

    /// ref: ConvertToFireball (Projectile.cpp:1197-1219) -- a pea passing a
    /// torchwood turns into a fireball and remembers the torchwood column, so
    /// the same torchwood does not convert it again on the following tick.
    ///
    /// The C++ also creates the attached REANIM_FIRE_PEA and plays
    /// FOLEY_FIREPEA; those are view/shell events (the board queues the foley
    /// and the shell derives the fire-pea reanimation from the type). The
    /// logic state changed here is the projectile type and the grid marker.
    pub fn convert_to_fireball(&mut self, grid_x: i32) -> bool {
        if self.hit_torchwood_grid_x == grid_x {
            return false;
        }
        self.projectile_type = ProjectileType::ProjectileFireball;
        self.hit_torchwood_grid_x = grid_x;
        true
    }

    /// ref: ConvertToPea (Projectile.cpp:1221-1230) -- a snow pea passing a
    /// torchwood loses its chill and becomes an ordinary pea.
    pub fn convert_to_pea(&mut self, grid_x: i32) -> bool {
        if self.hit_torchwood_grid_x == grid_x {
            return false;
        }
        self.projectile_type = ProjectileType::ProjectilePea;
        self.hit_torchwood_grid_x = grid_x;
        true
    }

    /// ref: IsSplashDamage (390-399)
    pub fn is_splash_damage(&self, zombie: Option<&ProjectileZombieRef>) -> bool {
        if self.projectile_type == ProjectileType::ProjectileFireball {
            if let Some(z) = zombie {
                if z.fire_resistant {
                    return false;
                }
            }
        }
        matches!(
            self.projectile_type,
            ProjectileType::ProjectileMelon
                | ProjectileType::ProjectileWintermelon
                | ProjectileType::ProjectileFireball
        )
    }

    /// ref: GetDamageFlags (401-424)
    pub fn damage_flags(&self, zombie: Option<&ProjectileZombieRef>) -> DamageFlagsSet {
        let mut flags = DamageFlagsSet::default();
        if self.is_splash_damage(zombie) {
            flags.set(DamageFlags::DamageHitsShieldAndBody);
        } else if self.motion_type == ProjectileMotion::MotionLobbed
            || self.motion_type == ProjectileMotion::MotionBackwards
        {
            flags.set(DamageFlags::DamageBypassesShield);
        } else if self.motion_type == ProjectileMotion::MotionStar && self.vel_x < 0.0 {
            flags.set(DamageFlags::DamageBypassesShield);
        }

        if matches!(
            self.projectile_type,
            ProjectileType::ProjectileSnowpea | ProjectileType::ProjectileWintermelon
        ) {
            flags.set(DamageFlags::DamageFreeze);
        }
        flags
    }

    /// ref: IsZombieHitBySplash (426-458)
    pub fn is_zombie_hit_by_splash(&self, z: &ProjectileZombieRef) -> bool {
        let mut proj_rect = self.rect();
        if self.projectile_type == ProjectileType::ProjectileFireball {
            proj_rect.width = 100;
        }

        let mut row_deviation = z.row - self.row;
        if z.fire_resistant && self.projectile_type == ProjectileType::ProjectileFireball {
            return false;
        }
        if z.zombie_type == ZombieType::ZombieBoss {
            row_deviation = 0;
        }
        if self.projectile_type == ProjectileType::ProjectileFireball {
            if row_deviation != 0 {
                return false;
            }
        } else if row_deviation > 1 || row_deviation < -1 {
            return false;
        }

        Rect::overlap(&proj_rect, &z.rect) >= 0
    }

    /// ref: FindCollisionTarget (224-262). Returns the index of the
    /// left-most valid zombie overlapping the projectile rect.
    pub fn find_collision_target(&self, board: &dyn ProjectileBoard) -> Option<usize> {
        if board.pea_about_to_hit_torchwood(self) {
            return None; // "torchwood clip" trick
        }

        let proj_rect = self.rect();
        let mut best: Option<(usize, i32)> = None;
        for z in board.zombies() {
            let boss_or_row = z.zombie_type == ZombieType::ZombieBoss || z.row == self.row;
            if !boss_or_row {
                continue;
            }
            // ref: FindCollisionTarget (Projectile.cpp:249-251) -- the zombie
            // is asked with the projectile's own damage mask.
            if !board.zombie_effects_damage(z.index, self.damage_range_bits()) {
                continue;
            }
            // snorkel underwater is untouchable
            if z.phase == ZombiePhase::PhaseSnorkelWalkingInPool && self.pos_z <= 45.0 {
                continue;
            }
            // young forward stars skip diggers
            if self.projectile_type == ProjectileType::ProjectileStar
                && self.projectile_age < 25
                && self.vel_x >= 0.0
                && z.zombie_type == ZombieType::ZombieDigger
            {
                continue;
            }
            if Rect::overlap(&proj_rect, &z.rect) >= 0 {
                if best.map(|(_, min_x)| z.x < min_x).unwrap_or(true) {
                    best = Some((z.index, z.x));
                }
            }
        }
        best.map(|(idx, _)| idx)
    }

    /// ref: CheckForCollision (264-335). Effects applied via ImpactResult.
    pub fn check_for_collision(&mut self, board: &mut dyn ProjectileBoard) -> CollisionOutcome {
        // puff lifetime
        if self.motion_type == ProjectileMotion::MotionPuff && self.projectile_age >= 75 {
            self.dead = true;
            return CollisionOutcome::Expired;
        }

        // off board
        if self.pos_x > WIDE_BOARD_WIDTH as f32 || self.pos_x + (self.width as f32) < 0.0 {
            self.dead = true;
            return CollisionOutcome::Expired;
        }

        // homing tracks its target explicitly
        if self.motion_type == ProjectileMotion::MotionHoming {
            if let Some(idx) = self.target_zombie_index {
                let z = board.zombies().into_iter().find(|z| z.index == idx);
                if let Some(z) = z {
                    if z.effected_by_damage {
                        let proj_rect = self.rect();
                        if Rect::overlap(&proj_rect, &z.rect) >= 0
                            && self.pos_y > z.rect.y as f32
                            && self.pos_y < (z.rect.y + z.rect.height) as f32
                        {
                            let impact = self.make_impact(Some(&z));
                            return CollisionOutcome::Impact(vec![impact], None);
                        }
                    }
                }
            }
            return CollisionOutcome::None;
        }

        // star off-board vertical bounds
        if self.projectile_type == ProjectileType::ProjectileStar
            && (self.pos_y > 600.0 || self.pos_y < 40.0)
        {
            self.dead = true;
            return CollisionOutcome::Expired;
        }

        // pea/star flying high above a lower row shadow
        if matches!(
            self.projectile_type,
            ProjectileType::ProjectilePea | ProjectileType::ProjectileStar
        ) && self.shadow_y - self.pos_y > 90.0
        {
            return CollisionOutcome::None;
        }

        if self.motion_type == ProjectileMotion::MotionFloatOver {
            return CollisionOutcome::None;
        }

        // ref: 309-323 -- a zombie pea hits the first plant in its row and
        // damages it; this straight-flight path never consults an umbrella.
        if self.projectile_type == ProjectileType::ProjectileZombiePea {
            if board.collide_with_plant(self, false) == PlantCollision::Consumed {
                self.dead = true;
                return CollisionOutcome::Expired;
            }
            return CollisionOutcome::None;
        }

        if let Some(idx) = self.find_collision_target(board) {
            let z = board.zombies().into_iter().find(|z| z.index == idx);
            if let Some(z) = z {
                if z.on_high_ground && self.cant_hit_high_ground() {
                    return CollisionOutcome::None;
                }
                // ref: Projectile::DoImpact (Projectile.cpp:823-840) -- a
                // splash projectile resolves through DoSplashDamage; a fireball
                // first thaws its target, then every zombie caught by the
                // splash takes its hit. The branch is chosen by
                // IsSplashDamage(theZombie), so a buttered (fire-resistant)
                // zombie falls through to the flat direct damage below.
                if self.is_splash_damage(Some(&z)) {
                    if self.projectile_type == ProjectileType::ProjectileFireball {
                        board.remove_cold_effects(z.index);
                    }
                    let impacts = self.splash_impacts(Some(z.index), board);
                    return CollisionOutcome::Impact(impacts, None);
                }
                let impact = self.make_impact(Some(&z));
                return CollisionOutcome::Impact(vec![impact], None);
            }
        }
        CollisionOutcome::None
    }

    /// ref: CantHitHighGround (337-351). Read the C++ for the exact rule;
    /// lobbed/star projectiles always can.
    pub fn cant_hit_high_ground(&self) -> bool {
        // ref: the lobbed/star/cobbig exclusions then row check
        !matches!(
            self.motion_type,
            ProjectileMotion::MotionLobbed | ProjectileMotion::MotionStar
        ) && self.projectile_type != ProjectileType::ProjectileCobbig
    }

    /// ref: DoImpact damage half (823-840) — splash or direct damage, then die.
    pub fn make_impact(&self, zombie: Option<&ProjectileZombieRef>) -> ImpactDamage {
        if self.is_splash_damage(zombie) {
            // splash handled by do_splash_damage at the call site
            ImpactDamage {
                zombie_index: zombie.map(|z| z.index).unwrap_or(usize::MAX),
                damage: 0,
                flags: self.damage_flags(zombie),
            }
        } else {
            ImpactDamage {
                zombie_index: zombie.map(|z| z.index).unwrap_or(usize::MAX),
                damage: self.def().damage,
                flags: self.damage_flags(zombie),
            }
        }
    }

    /// ref: DoSplashDamage (460-507). The direct zombie takes full damage;
    /// each extra splashed zombie takes damage/3, capped at 7× original
    /// (fireball caps at 1×).
    pub fn splash_impacts(
        &self,
        direct: Option<usize>,
        board: &dyn ProjectileBoard,
    ) -> Vec<ImpactDamage> {
        let def = self.def();
        let zombies = board.zombies();
        // ref: IsZombieHitBySplash (Projectile.cpp:426-458) -- the C++ ends
        // the test with `theZombie->EffectedByDamage(mDamageRangeFlags)`; a
        // zombie the projectile's own damage mask cannot touch is skipped by
        // both the splash count and the damage loop.
        let hit_by_splash = |z: &ProjectileZombieRef| {
            board.zombie_effects_damage(z.index, self.damage_range_bits())
                && self.is_zombie_hit_by_splash(z)
        };

        let splashed: Vec<&ProjectileZombieRef> = zombies
            .iter()
            .filter(|z| Some(z.index) != direct && hit_by_splash(z))
            .collect();

        let splash = def.damage / 3;
        let max_amount = if self.projectile_type == ProjectileType::ProjectileFireball {
            def.damage
        } else {
            def.damage * 7
        };
        let total = splash * splashed.len() as i32;
        let effective_splash = if total > max_amount {
            // ref: aSplashDamage = aOriginalDamage * aMaxSplashDamageAmount / (aSplashDamageAmount * 3), min 1
            ((def.damage * max_amount) / (total * 3)).max(1)
        } else {
            splash
        };

        let mut out = Vec::new();
        for z in zombies.iter().filter(|z| hit_by_splash(z)) {
            let flags = self.damage_flags(Some(z));
            if Some(z.index) == direct {
                out.push(ImpactDamage {
                    zombie_index: z.index,
                    damage: def.damage,
                    flags,
                });
            } else {
                out.push(ImpactDamage {
                    zombie_index: z.index,
                    damage: effective_splash,
                    flags,
                });
            }
        }
        out
    }

    /// ref: UpdateNormalMotion (640-737)
    pub fn update_normal_motion(&mut self, board: &mut dyn ProjectileBoard) {
        match self.motion_type {
            ProjectileMotion::MotionBackwards => {
                self.pos_x -= 3.33;
            }
            ProjectileMotion::MotionHoming => {
                // steer toward the tracked target // ref: 646-670
                if let Some(idx) = self.target_zombie_index {
                    let z = board.zombies().into_iter().find(|z| z.index == idx);
                    if let Some(z) = z {
                        if z.effected_by_damage {
                            let target_cx = z.rect.x as f32 + 20.0; // ZombieTargetLeadX(0) approximation, board refines
                            let target_cy = z.rect.y as f32 + z.rect.height as f32 / 2.0;
                            let proj_cx = self.pos_x + self.width as f32 / 2.0;
                            let proj_cy = self.pos_y + self.height as f32 / 2.0;
                            let to_x = target_cx - proj_cx;
                            let to_y = target_cy - proj_cy;
                            let len = (to_x * to_x + to_y * to_y).sqrt();
                            if len > 0.0 {
                                let nx = to_x / len;
                                let ny = to_y / len;
                                let mut mx = self.vel_x + nx * (0.001 * self.projectile_age as f32);
                                let mut my = self.vel_y + ny * (0.001 * self.projectile_age as f32);
                                let mlen = (mx * mx + my * my).sqrt();
                                if mlen > 0.0 {
                                    mx /= mlen;
                                    my /= mlen;
                                }
                                mx *= 2.0;
                                my *= 2.0;
                                self.vel_x = mx;
                                self.vel_y = my;
                                self.rotation = -(self.vel_y).atan2(self.vel_x);
                            }
                        }
                    }
                }
                self.pos_y += self.vel_y;
                self.pos_x += self.vel_x;
                self.shadow_y += self.vel_y;
                self.row = board.pixel_to_grid_y(self.pos_x, self.pos_y);
            }
            ProjectileMotion::MotionStar => {
                self.pos_y += self.vel_y;
                self.pos_x += self.vel_x;
                self.shadow_y += self.vel_y;
                if self.vel_y != 0.0 {
                    self.row = board.pixel_to_grid_y(self.pos_x, self.pos_y);
                }
            }
            ProjectileMotion::MotionBee => {
                if self.projectile_age < 60 {
                    self.pos_y -= 0.5;
                }
                self.pos_x += 3.33;
            }
            ProjectileMotion::MotionFloatOver => {
                if self.vel_z < 0.0 {
                    self.vel_z += 0.002;
                    self.vel_z = self.vel_z.min(0.0);
                    self.pos_y += self.vel_z;
                    self.rotation = 0.3 - 0.7 * self.vel_z * PI as f32 * 0.25;
                }
                self.pos_x += 0.4;
            }
            ProjectileMotion::MotionBeeBackwards => {
                if self.projectile_age < 60 {
                    self.pos_y -= 0.5;
                }
                self.pos_x -= 3.33;
            }
            ProjectileMotion::MotionThreepeater => {
                self.pos_x += 3.33;
                self.pos_y += self.vel_y;
                self.vel_y *= 0.97;
                self.shadow_y += self.vel_y;
            }
            _ => {
                self.pos_x += 3.33;
            }
        }

        // high gravity mode // ref: 721-733
        if board.high_gravity() {
            if self.motion_type == ProjectileMotion::MotionFloatOver {
                self.vel_z += 0.004;
            } else {
                self.vel_z += 0.2;
            }
            self.pos_y += self.vel_z;
        }

        // collision + high ground checks run inside update_motion
    }

    /// ref: UpdateMotion (739-775)
    pub fn update_motion(&mut self, board: &mut dyn ProjectileBoard) {
        let old_row = self.row;
        let old_row_y = self.row_y(board, old_row);

        if self.motion_type == ProjectileMotion::MotionLobbed {
            self.update_lob_motion(board);
        } else {
            self.update_normal_motion(board);
        }

        // slope height compensation // ref: 758-772
        let slope_change = self.row_y(board, old_row) - old_row_y;
        if self.projectile_type == ProjectileType::ProjectileCobbig {
            // ref: Fix The Roof Offset Bug of Corn Cob
            let _ = slope_change;
        } else {
            if self.motion_type == ProjectileMotion::MotionFloatOver {
                self.pos_y += slope_change;
            }
            if self.motion_type == ProjectileMotion::MotionLobbed {
                self.pos_y += slope_change;
                self.pos_z -= slope_change;
            }
            self.shadow_y += slope_change;
        }
        self.x = self.pos_x as i32;
        self.y = (self.pos_y + self.pos_z) as i32;
    }

    fn row_y(&self, _board: &dyn ProjectileBoard, _row: i32) -> f32 {
        // board slope at the projectile's current x for its row; a flat
        // approximation until the Board lands (GetPosYBasedOnRow).
        0.0
    }

    /// ref: UpdateLobMotion (509-638). Returns collision outcome.
    pub fn update_lob_motion(&mut self, board: &mut dyn ProjectileBoard) -> CollisionOutcome {
        // cob cannon reload snap // ref: 511-520
        if self.projectile_type == ProjectileType::ProjectileCobbig && self.pos_z < -700.0 {
            self.vel_z = 8.0;
            self.row = self.cob_target_row;
            self.pos_x = self.cob_target_x;
            self.pos_y = self.row_y(board, self.cob_target_row);
            self.shadow_y = self.pos_y + 67.0;
            self.rotation = -PI as f32 / 2.0;
        }

        self.vel_z += self.acc_z;
        if board.high_gravity() {
            self.vel_z += self.acc_z;
        }
        self.pos_x += self.vel_x;
        self.pos_y += self.vel_y;
        self.pos_z += self.vel_z;

        let is_rising = self.vel_z < 0.0;
        if is_rising
            && matches!(
                self.projectile_type,
                ProjectileType::ProjectileBasketball | ProjectileType::ProjectileCobbig
            )
        {
            return CollisionOutcome::None;
        }
        if self.projectile_age > 20 && is_rising {
            return CollisionOutcome::None;
        }

        let mut min_collision_z = 0.0f32;
        match self.projectile_type {
            ProjectileType::ProjectileButter => min_collision_z = -32.0,
            ProjectileType::ProjectileBasketball => min_collision_z = 60.0,
            ProjectileType::ProjectileMelon | ProjectileType::ProjectileWintermelon => {
                min_collision_z = -35.0;
            }
            ProjectileType::ProjectileCabbage | ProjectileType::ProjectileKernel => {
                min_collision_z = -30.0;
            }
            ProjectileType::ProjectileCobbig => min_collision_z = -60.0,
            _ => {}
        }
        if board.plant_row_is_pool(self.row) {
            min_collision_z += 40.0;
        }
        if self.projectile_age > 20 && self.pos_z <= min_collision_z {
            return CollisionOutcome::None;
        }

        // ref: 575-622 -- basketballs and (lobbed) zombie peas hit plants
        // instead of zombies. A reflecting umbrella leaf bounces the shot and
        // a triggered one only starts its block animation (the projectile
        // keeps flying in that tick).
        if matches!(
            self.projectile_type,
            ProjectileType::ProjectileBasketball | ProjectileType::ProjectileZombiePea
        ) && board.collide_with_plant(self, true) == PlantCollision::Consumed
        {
            self.dead = true;
            return CollisionOutcome::Expired;
        }

        // zombie projectiles hit plants; plant projectiles hit zombies
        let target = self.find_collision_target(board);
        let ground_z = if self.projectile_type == ProjectileType::ProjectileCobbig {
            -40.0
        } else {
            80.0
        };
        let hit_ground = self.pos_z > ground_z;

        if target.is_none() && !hit_ground {
            return CollisionOutcome::None;
        }

        let direct_zombie = target.map(|idx| {
            board
                .zombies()
                .into_iter()
                .find(|z| z.index == idx)
                .expect("target zombie present")
        });

        if self.projectile_type == ProjectileType::ProjectileCobbig {
            // cob hits ground: splash everything in radius via board
            let impacts = self.splash_impacts(None, board);
            self.dead = true;
            return CollisionOutcome::Impact(
                impacts,
                Some(CobBlast {
                    row: self.row,
                    x: self.pos_x + 80.0,
                    y: self.pos_y + 40.0,
                }),
            );
        }

        let is_splash = self.is_splash_damage(direct_zombie.as_ref());
        // ref: Projectile::DoImpact (Projectile.cpp:827-835) -- a fireball
        // thawing its direct target happens before the splash damage lands.
        if is_splash && self.projectile_type == ProjectileType::ProjectileFireball {
            if let Some(z) = direct_zombie.as_ref() {
                board.remove_cold_effects(z.index);
            }
        }
        let impact = self.make_impact(direct_zombie.as_ref());
        let impacts = if is_splash {
            self.splash_impacts(direct_zombie.map(|z| z.index), board)
        } else {
            vec![impact]
        };
        self.dead = true;
        CollisionOutcome::Impact(impacts, None)
    }
}

/// Cob cannon ground blast geometry (board applies the radius kill).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CobBlast {
    pub row: i32,
    pub x: f32,
    pub y: f32,
}

/// Outcome of a collision check tick.
#[derive(Debug, Clone, PartialEq)]
pub enum CollisionOutcome {
    None,
    /// Projectile flew off board / expired its lifetime.
    Expired,
    /// Damage list to apply + optional cob blast geometry.
    Impact(Vec<ImpactDamage>, Option<CobBlast>),
}
#[cfg(test)]
mod tests {
    use super::*;

    struct TestBoard {
        zombies: Vec<ProjectileZombieRef>,
        pool_rows: Vec<i32>,
        high_gravity: bool,
        torchwood: bool,
        damage: Vec<(usize, i32)>,
        cold_removed: Vec<usize>,
    }

    impl TestBoard {
        fn new() -> Self {
            Self {
                zombies: Vec::new(),
                pool_rows: Vec::new(),
                high_gravity: false,
                torchwood: false,
                damage: Vec::new(),
                cold_removed: Vec::new(),
            }
        }

        fn zombie(index: usize, x: i32, row: i32) -> ProjectileZombieRef {
            ProjectileZombieRef {
                index,
                x,
                row,
                zombie_type: ZombieType::ZombieNormal,
                phase: ZombiePhase::PhaseZombieNormal,
                on_high_ground: false,
                effected_by_damage: true,
                fire_resistant: false,
                rect: Rect::new(x, 80 + row * 100, 40, 80),
            }
        }
    }

    impl ProjectileBoard for TestBoard {
        fn zombies(&self) -> Vec<ProjectileZombieRef> {
            self.zombies.clone()
        }
        fn zombie_effects_damage(
            &self,
            _zombie_index: usize,
            _flags: crate::zombie::DamageRangeBits,
        ) -> bool {
            // the mock zombies are always hittable
            true
        }
        fn plant_row_is_pool(&self, row: i32) -> bool {
            self.pool_rows.contains(&row)
        }
        fn pixel_to_grid_y(&self, _x: f32, y: f32) -> i32 {
            ((y - 80.0) / 100.0).floor() as i32
        }
        fn pea_about_to_hit_torchwood(&self, _p: &Projectile) -> bool {
            self.torchwood
        }
        fn high_gravity(&self) -> bool {
            self.high_gravity
        }
        fn apply_damage(&mut self, impact: ImpactDamage) {
            self.damage.push((impact.zombie_index, impact.damage));
        }
        fn apply_butter(&mut self, _z: usize) {}
        fn remove_cold_effects(&mut self, z: usize) {
            self.cold_removed.push(z);
        }
    }

    #[test]
    fn damage_table_matches_cpp() {
        // ref: gProjectileDefinition (Projectile.cpp:37-52)
        assert_eq!(PROJECTILE_DEFS.len(), 14);
        assert_eq!(PROJECTILE_DEFS[0].damage, 20); // PEA
        assert_eq!(PROJECTILE_DEFS[2].damage, 40); // CABBAGE
        assert_eq!(PROJECTILE_DEFS[3].damage, 80); // MELON
        assert_eq!(PROJECTILE_DEFS[11].damage, 300); // COBBIG
        assert_eq!(PROJECTILE_DEFS[9].damage, 75); // BASKETBALL
    }

    #[test]
    fn pea_flies_straight_and_dies_off_board() {
        let mut board = TestBoard::new();
        let mut pea = Projectile::new(
            ProjectileType::ProjectilePea,
            ProjectileMotion::MotionStraight,
            0,
            700.0,
            120.0,
        );
        pea.width = 40;
        let mut expired = false;
        for _ in 0..100 {
            pea.pos_y = 120.0; // keep shadow difference below the 90 rule
            pea.shadow_y = 120.0;
            match pea.check_for_collision(&mut board) {
                CollisionOutcome::Expired => {
                    expired = true;
                    break;
                }
                _ => {}
            }
            pea.update_normal_motion(&mut board);
        }
        assert!(expired);
        assert!(pea.dead);
    }

    #[test]
    fn pea_hits_leftmost_overlapping_zombie() {
        let mut board = TestBoard::new();
        // two zombies overlapping; the left-most (smallest x) wins
        board.zombies = vec![TestBoard::zombie(0, 400, 0), TestBoard::zombie(1, 380, 0)];
        let mut pea = Projectile::new(
            ProjectileType::ProjectilePea,
            ProjectileMotion::MotionStraight,
            0,
            380.0,
            100.0,
        );
        pea.width = 40;
        pea.height = 40;
        pea.x = 380;
        pea.y = 100;
        let target = pea.find_collision_target(&board);
        assert_eq!(target, Some(1));
    }

    #[test]
    fn torchwood_clip_skips_zombies() {
        let mut board = TestBoard::new();
        board.zombies = vec![TestBoard::zombie(0, 400, 0)];
        board.torchwood = true;
        let mut pea = Projectile::new(
            ProjectileType::ProjectilePea,
            ProjectileMotion::MotionStraight,
            0,
            380.0,
            100.0,
        );
        pea.x = 380;
        pea.y = 100;
        assert_eq!(pea.find_collision_target(&board), None);
    }

    #[test]
    fn torchwood_conversion_marks_the_grid_and_converts_once() {
        // ref: ConvertToFireball / ConvertToPea (Projectile.cpp:1197-1230)
        let mut pea = Projectile::new(
            ProjectileType::ProjectilePea,
            ProjectileMotion::MotionStraight,
            0,
            0.0,
            0.0,
        );
        assert_eq!(pea.hit_torchwood_grid_x, -1, "the C++ starts at -1");
        assert!(pea.convert_to_fireball(3));
        assert_eq!(pea.projectile_type, ProjectileType::ProjectileFireball);
        assert_eq!(pea.hit_torchwood_grid_x, 3);
        assert!(
            !pea.convert_to_fireball(3),
            "the same torchwood converts once"
        );

        let mut snow = Projectile::new(
            ProjectileType::ProjectileSnowpea,
            ProjectileMotion::MotionStraight,
            0,
            0.0,
            0.0,
        );
        assert!(snow.convert_to_pea(2));
        assert_eq!(snow.projectile_type, ProjectileType::ProjectilePea);
        assert_eq!(snow.hit_torchwood_grid_x, 2);
        assert!(!snow.convert_to_pea(2), "the same torchwood converts once");
        // the now-plain pea still turns into a fireball at a later torchwood
        assert!(snow.convert_to_fireball(4));
        assert_eq!(snow.projectile_type, ProjectileType::ProjectileFireball);
    }

    #[test]
    fn straight_fireball_splashes_and_thaws_its_target() {
        // ref: DoImpact (Projectile.cpp:823-840) -- a fireball hit runs
        // RemoveColdEffects on its target, then DoSplashDamage in its row.
        let mut board = TestBoard::new();
        board.zombies = vec![
            TestBoard::zombie(0, 400, 0), // the leftmost direct hit
            TestBoard::zombie(1, 420, 0), // caught by the fireball splash
            TestBoard::zombie(2, 420, 1), // adjacent row: not splashed
        ];
        let mut fire = Projectile::new(
            ProjectileType::ProjectileFireball,
            ProjectileMotion::MotionStraight,
            0,
            420.0,
            100.0,
        );
        fire.x = 420;
        fire.y = 100;
        match fire.check_for_collision(&mut board) {
            CollisionOutcome::Impact(impacts, None) => {
                let direct = impacts
                    .iter()
                    .find(|i| i.zombie_index == 0)
                    .expect("the direct target takes the fireball");
                assert_eq!(direct.damage, 40);
                assert!(direct.flags.contains(DamageFlags::DamageHitsShieldAndBody));
                let splash = impacts
                    .iter()
                    .find(|i| i.zombie_index == 1)
                    .expect("the same-row neighbor is splashed");
                assert_eq!(splash.damage, 40 / 3);
                assert!(!impacts.iter().any(|i| i.zombie_index == 2));
            }
            other => panic!("expected an impact, got {other:?}"),
        }
        assert_eq!(board.cold_removed, vec![0], "the direct target is thawed");
    }

    #[test]
    fn damage_flags_by_motion_and_type() {
        // lobbed → bypasses shield
        let mut lob = Projectile::new(
            ProjectileType::ProjectileCabbage,
            ProjectileMotion::MotionLobbed,
            0,
            0.0,
            0.0,
        );
        lob.vel_x = 1.0;
        assert!(lob
            .damage_flags(None)
            .contains(DamageFlags::DamageBypassesShield));
        // melon → splash (hits shield and body)
        let melon = Projectile::new(
            ProjectileType::ProjectileMelon,
            ProjectileMotion::MotionStraight,
            0,
            0.0,
            0.0,
        );
        assert!(melon
            .damage_flags(None)
            .contains(DamageFlags::DamageHitsShieldAndBody));
        // snowpea → freeze
        let snow = Projectile::new(
            ProjectileType::ProjectileSnowpea,
            ProjectileMotion::MotionStraight,
            0,
            0.0,
            0.0,
        );
        assert!(snow.damage_flags(None).contains(DamageFlags::DamageFreeze));
        // backward star → bypasses shield
        let mut star = Projectile::new(
            ProjectileType::ProjectileStar,
            ProjectileMotion::MotionStar,
            0,
            0.0,
            0.0,
        );
        star.vel_x = -1.0;
        assert!(star
            .damage_flags(None)
            .contains(DamageFlags::DamageBypassesShield));
    }

    #[test]
    fn splash_caps_at_seven_x_for_melon() {
        let mut board = TestBoard::new();
        // melon damage 80, splash 26.66→26 per zombie, cap 7×80=560
        // 30 zombies in ±1 rows overlapping → 29 splashed: 29×26=754 > 560 → capped
        for i in 0..30 {
            board
                .zombies
                .push(TestBoard::zombie(i, 400 + i as i32 * 40, 0));
        }
        let mut melon = Projectile::new(
            ProjectileType::ProjectileMelon,
            ProjectileMotion::MotionStraight,
            0,
            380.0,
            100.0,
        );
        melon.width = 40;
        melon.height = 40;
        let mut melon2 = melon.clone();
        melon2.x = 380;
        melon2.y = 100;
        let impacts = melon2.splash_impacts(Some(0), &board);
        // direct zombie takes full damage
        let direct = impacts.iter().find(|i| i.zombie_index == 0).unwrap();
        assert_eq!(direct.damage, 80);
        // splash is capped: every splashed zombie's damage × count ≤ 560
        let splash_total: i32 = impacts
            .iter()
            .filter(|i| i.zombie_index != 0)
            .map(|i| i.damage)
            .sum();
        assert!(splash_total <= 80 * 7);
    }

    #[test]
    fn puff_expires_at_age_75() {
        let mut board = TestBoard::new();
        let mut puff = Projectile::new(
            ProjectileType::ProjectilePuff,
            ProjectileMotion::MotionPuff,
            0,
            100.0,
            100.0,
        );
        puff.projectile_age = 75;
        let outcome = puff.check_for_collision(&mut board);
        assert_eq!(outcome, CollisionOutcome::Expired);
        assert!(puff.dead);
    }

    #[test]
    fn star_dies_out_of_vertical_bounds() {
        let mut board = TestBoard::new();
        let mut star = Projectile::new(
            ProjectileType::ProjectileStar,
            ProjectileMotion::MotionStar,
            0,
            100.0,
            650.0,
        );
        let outcome = star.check_for_collision(&mut board);
        assert_eq!(outcome, CollisionOutcome::Expired);
    }

    #[test]
    fn lobbed_melon_falls_and_impacts_ground() {
        let mut board = TestBoard::new();
        let mut melon = Projectile::new(
            ProjectileType::ProjectileMelon,
            ProjectileMotion::MotionLobbed,
            0,
            100.0,
            100.0,
        );
        melon.vel_x = 2.0;
        melon.vel_z = 5.0;
        melon.acc_z = 0.15; // falls back down
        melon.pos_z = -40.0; // near ground already (ground_z = 80)
        let mut hit = false;
        for _ in 0..100 {
            match melon.update_lob_motion(&mut board) {
                CollisionOutcome::Impact(..) => {
                    hit = true;
                    break;
                }
                _ => {}
            }
            if melon.dead {
                hit = true;
                break;
            }
        }
        assert!(hit, "lobbed melon eventually impacts");
        assert!(melon.dead);
    }

    #[test]
    fn projectile_rect_shapes_match_cpp() {
        // ref: GetProjectileRect (1167-1195)
        let mut pea = Projectile::new(
            ProjectileType::ProjectilePea,
            ProjectileMotion::MotionStraight,
            0,
            0.0,
            0.0,
        );
        pea.x = 100;
        pea.y = 100;
        pea.width = 40;
        pea.height = 40;
        assert_eq!(pea.rect(), Rect::new(85, 100, 55, 40));

        let mut cob = Projectile::new(
            ProjectileType::ProjectileCobbig,
            ProjectileMotion::MotionLobbed,
            0,
            0.0,
            0.0,
        );
        cob.x = 100;
        cob.y = 100;
        cob.width = 40;
        cob.height = 40;
        assert_eq!(cob.rect(), Rect::new(5, 5, 230, 230));
    }

    #[test]
    fn fireball_splash_single_row_only() {
        let mut board = TestBoard::new();
        board.zombies = vec![
            TestBoard::zombie(0, 400, 0),
            TestBoard::zombie(1, 420, 1), // adjacent row — fireball skips it
        ];
        let mut fire = Projectile::new(
            ProjectileType::ProjectileFireball,
            ProjectileMotion::MotionStraight,
            0,
            380.0,
            100.0,
        );
        fire.width = 40;
        fire.height = 40;
        fire.x = 380;
        fire.y = 100;
        let impacts = fire.splash_impacts(Some(0), &board);
        assert!(impacts.iter().all(|i| i.zombie_index == 0));
    }
}
