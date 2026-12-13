//! The board's per-tick driver.
//!
//! ref: Board::Update (Board.cpp:5693-5800) -> Board::UpdateGame
//! (Board.cpp:5631-5691) -> Board::UpdateGameObjects (Board.cpp:4953-5001).
//!
//! The C++ walks its six entity arrays in a fixed order -- plants, zombies,
//! projectiles, coins, lawn mowers -- and skips the dead ones. The port
//! keeps that order, because the entities talk to each other through the
//! board (a plant fires, the projectile hits a zombie that an earlier
//! zombie moved) and the order decides who sees what.
//!
//! ## Why the entities are taken out and put back
//!
//! The C++ hands the entity a pointer to the board and keeps the entity in
//! the array. Rust cannot do that: `plant.update(self)` would need a
//! `&mut Plant` and a `&mut Board` at the same time, and the entity lives
//! inside the board.
//!
//! So each entity is moved out of its slot for the duration of its update
//! and written back afterwards. The entity is `Clone` (the whole entity
//! layer is value-typed), so the copy is cheap and the slot keeps its
//! identity -- the DataArray slot index is the entity's id, and it does
//! not change while the entity is being updated.
//!
//! A plant that frees itself during its own update cannot happen here:
//! nothing in the port frees entities from inside an update yet, and the
//! C++ marks the entity dead and lets the board's delete queue reap it
//! later (ref: Board::ProcessDeleteQueue).

use crate::board::Board;
use crate::grid_item::GridItemView;

/// ref: `Projectile::DoImpact`'s `switch (mProjectileType)` (Projectile.cpp:864-904)
/// -- which splat an impact leaves.
fn splat_effect(
    projectile_type: crate::enums::ProjectileType,
) -> Option<crate::enums::ParticleEffect> {
    use crate::enums::ParticleEffect;
    use crate::enums::ProjectileType as P;
    Some(match projectile_type {
        P::ProjectilePea => ParticleEffect::ParticlePeaSplat,
        P::ProjectileSnowpea => ParticleEffect::ParticleSnowpeaSplat,
        P::ProjectileStar => ParticleEffect::ParticleStarSplat,
        P::ProjectilePuff => ParticleEffect::ParticlePuffSplat,
        P::ProjectileCabbage => ParticleEffect::ParticleCabbageSplat,
        P::ProjectileButter => ParticleEffect::ParticleButterSplat,
        // ref: 855-862 -- the cob cannon drops a blast mark *and* a popcorn
        // splash; the blast mark rides the ground layer, so it is queued
        // separately by the caller's render order and skipped here
        P::ProjectileCobbig => ParticleEffect::ParticlePopcornsplash,
        _ => return None,
    })
}

/// ref: `DoImpact` (Projectile.cpp:842-898) -- the splat's anchor.
fn splat_position(projectile: &crate::projectile::Projectile) -> (f32, f32) {
    use crate::enums::ProjectileType as P;
    let mut x = projectile.pos_x;
    let mut y = projectile.pos_y + projectile.pos_z;
    match projectile.projectile_type {
        P::ProjectilePea | P::ProjectileSnowpea => x -= 15.0,
        P::ProjectilePuff => x -= 20.0,
        P::ProjectileCabbage => {
            // ref: 891-892 -- the cabbage splats where it came from
            x = projectile.pos_x - projectile.vel_x - 38.0;
            y = projectile.pos_y + projectile.pos_z - projectile.vel_y - projectile.vel_z + 23.0;
        }
        P::ProjectileButter => {
            // ref: 896-897
            x = projectile.pos_x - projectile.vel_x - 20.0;
            y = projectile.pos_y + projectile.pos_z - projectile.vel_y - projectile.vel_z + 63.0;
        }
        P::ProjectileCobbig => {
            x += 80.0;
            y += 40.0;
        }
        _ => {}
    }
    (x, y)
}

/// ref: `DropHead`'s effect choice (Zombie.cpp:3544-3570)
fn head_particle(kind: crate::zombie::HeadDropKind) -> crate::enums::ParticleEffect {
    use crate::enums::ParticleEffect as E;
    use crate::zombie::HeadDropKind as K;
    match kind {
        K::Normal => E::ParticleZombieHead,
        K::Mowered => E::ParticleMoweredZombieHead,
        K::Pool => E::ParticleZombieHeadPool,
        K::Pogo => E::ParticleZombiePogoHead,
        K::Balloon => E::ParticleZombieBalloonHead,
        K::Newspaper => E::ParticleZombieNewspaperHead,
    }
}

impl Board {
    /// One logic tick of the whole board.
    ///
    /// ref: Board::Update (Board.cpp:5693-5800). The C++ order is:
    ///
    /// 1. `mBoardUpdateCounter++` and the cut scene update,
    /// 2. the grid items (`UpdateGridItems`),
    /// 3. the game objects (`UpdateGameObjects`) -- plants, zombies,
    ///    projectiles, coins, mowers,
    /// 4. the fog (`UpdateFog`),
    /// 5. the challenge and the level-end sequence.
    ///
    /// Only the game-object step is ported so far; the other steps are
    /// named in the comments so the remaining gaps stay visible.
    pub fn update(&mut self, scene_playing: bool) {
        // ref: 5700 -- the board's own tick counter
        self.base.main_counter = self.base.main_counter.wrapping_add(1);

        // ref: 9250-9270 -- UpdateGridItems: the grid items tick first
        self.update_grid_items();

        // ref: 4953-5001 -- UpdateGameObjects: the six entity arrays
        self.update_plants();
        self.update_zombies();
        self.update_projectiles();
        self.update_coins(scene_playing);
        self.update_lawn_mowers(scene_playing);
    }

    /// ref: UpdateGridItems (Board.cpp:9250-9270)
    fn update_grid_items(&mut self) {
        for index in 0..self.grid_items.max_used_count() {
            let Some(mut item) = self.grid_items.get_at(index).cloned() else {
                continue;
            };
            if item.dead {
                continue;
            }
            item.update(self, &mut NoGridItemView);
            self.write_back_grid_item(index, item);
        }
    }

    /// Put a grid item back into its slot after its update.
    fn write_back_grid_item(&mut self, index: u32, item: crate::grid_item::GridItem) {
        if let Some(slot) = self.grid_items.get_at_mut(index) {
            *slot = item;
        }
    }

    /// ref: the plant loop of UpdateGameObjects (Board.cpp:4955-4960)
    fn update_plants(&mut self) {
        for index in 0..self.plants.max_used_count() {
            let Some(mut plant) = self.plants.get_at(index).cloned() else {
                continue;
            };
            if plant.dead {
                continue;
            }
            plant.update(self);
            if let Some(slot) = self.plants.get_at_mut(index) {
                *slot = plant;
            }
        }
    }

    /// ref: the zombie loop of UpdateGameObjects (Board.cpp:4962-4967)
    fn update_zombies(&mut self) {
        for index in 0..self.zombies.max_used_count() {
            let Some(mut zombie) = self.zombies.get_at(index).cloned() else {
                continue;
            };
            if zombie.dead {
                continue;
            }
            zombie.update(self);
            if let Some(slot) = self.zombies.get_at_mut(index) {
                *slot = zombie;
            }
        }
    }

    /// ref: the projectile loop of UpdateGameObjects (Board.cpp:4969-4974)
    fn update_projectiles(&mut self) {
        for index in 0..self.projectiles.max_used_count() {
            let Some(mut projectile) = self.projectiles.get_at(index).cloned() else {
                continue;
            };
            if projectile.dead {
                continue;
            }
            projectile.update_motion(self);

            // ref: Projectile::UpdateNormalMotion (Projectile.cpp:940-973) --
            // the motion update ends with CheckForCollision(), so the hit is
            // resolved on the same tick the projectile reaches the zombie.
            let outcome = projectile.check_for_collision(self);
            // the splat is measured from the impact position, so it has to be
            // captured before the projectile goes back into its slot
            let splat = splat_effect(projectile.projectile_type)
                .map(|effect| (effect, splat_position(&projectile), projectile.render_order));
            if let Some(slot) = self.projectiles.get_at_mut(index) {
                *slot = projectile;
            }
            match outcome {
                crate::projectile::CollisionOutcome::Impact(impacts, _blast) => {
                    for impact in impacts {
                        self.apply_projectile_impact(impact);
                    }
                    // ref: Projectile::DoImpact (Projectile.cpp:909-935) -- the
                    // splat the hit leaves behind. The C++ attaches it to the
                    // zombie when the hit lands on one (`AddAttachedParticle`,
                    // 929) and spawns a free system otherwise (933); the port
                    // spawns the free form at the projectile's own position,
                    // which is where the attached offset is measured from.
                    if let Some((effect, (x, y), render_order)) = splat {
                        self.add_particle(effect, x, y, render_order + 1);
                    }
                    if let Some(slot) = self.projectiles.get_at_mut(index) {
                        slot.dead = true;
                    }
                }
                crate::projectile::CollisionOutcome::Expired => {
                    if let Some(slot) = self.projectiles.get_at_mut(index) {
                        slot.dead = true;
                    }
                }
                crate::projectile::CollisionOutcome::None => {}
            }
        }
    }

    /// ref: the coin loop of UpdateGameObjects (Board.cpp:4976-4981)
    fn update_coins(&mut self, scene_playing: bool) {
        for index in 0..self.coins.max_used_count() {
            let Some(mut coin) = self.coins.get_at(index).cloned() else {
                continue;
            };
            if coin.dead {
                continue;
            }
            // ref: Coin::UpdateCollected (Coin.cpp:720-723) -- a collected
            // coin that reaches its counter is scored; the port used to drop
            // the result on the floor, so no sun was ever banked and nothing
            // could be planted.
            let scored = coin.update(self, scene_playing);
            if let Some(slot) = self.coins.get_at_mut(index) {
                *slot = coin;
            }
            if scored == Some(true) {
                if let Some(mut coin) = self.coins.get_at(index).cloned() {
                    coin.score_coin(self);
                    if let Some(slot) = self.coins.get_at_mut(index) {
                        *slot = coin;
                    }
                }
            }
        }
    }

    /// ref: Projectile::DoImpact (Projectile.cpp:823-840) -- the impact
    /// damage lands on the zombie, and the freeze / butter flags ride along.
    fn apply_projectile_impact(&mut self, impact: crate::projectile::ImpactDamage) {
        use crate::enums::DamageFlags;
        use crate::projectile::DamageFlagsSet;
        use crate::zombie::ZombieDamageFlags;

        let Some(zombie) = self.zombies.get_at_mut(impact.zombie_index as u32) else {
            return;
        };
        let mut flags = ZombieDamageFlags(0);
        for flag in DamageFlags::ALL {
            if impact.flags.contains(flag) {
                flags.set(flag);
            }
        }
        let events = zombie.take_damage(impact.damage, flags);
        let died = events.contains(&crate::zombie::ZombieDamageEvent::Died);
        // ref: DoImpact -- a frozen zombie is chilled, a butter projectile
        // stops the zombie in its tracks
        if impact.flags.contains(DamageFlags::DamageFreeze) {
            zombie.chilled_counter = zombie.chilled_counter.max(1000);
        }
        // ref: DropHead (Zombie.cpp:3534-3581) -- the lost head leaves a
        // particle at the zombie's head, one render layer above the body
        let head_drop = events.iter().find_map(|event| match event {
            crate::zombie::ZombieDamageEvent::DroppedHead(kind) => Some(*kind),
            _ => None,
        });
        let head_anchor = head_drop.map(|kind| {
            let x = zombie.pos_x + 11.0;
            let y = zombie.pos_y + 21.0;
            (head_particle(kind), x, y, zombie.render_order + 1)
        });
        // keep the unused import honest
        let _ = DamageFlagsSet::default();
        if let Some((effect, x, y, order)) = head_anchor {
            self.add_particle(effect, x, y, order);
        }
        if died {
            // ref: TakeBodyDamage (Zombie.cpp:7962-7967) -- PlayDeathAnim +
            // DropLoot; the level award and the money drop both ride on it
            self.on_zombie_died(impact.zombie_index);
        }
    }

    /// ref: the lawn mower loop of UpdateGameObjects (Board.cpp:4983-4988)
    fn update_lawn_mowers(&mut self, scene_playing: bool) {
        for index in 0..self.lawn_mowers.max_used_count() {
            let Some(mut mower) = self.lawn_mowers.get_at(index).cloned() else {
                continue;
            };
            if mower.dead {
                continue;
            }
            mower.update(self, scene_playing);
            if let Some(slot) = self.lawn_mowers.get_at_mut(index) {
                *slot = mower;
            }
        }
    }
}

/// The grid items' view hooks are not wired up yet.
///
/// The C++ grid items drive their own reanimations and play foley; the port
/// has no view for them yet, so the events go nowhere. The logic half of
/// the item (the rake swing, the pot transparency) still runs.
#[derive(Debug, Default)]
pub struct NoGridItemView;

impl GridItemView for NoGridItemView {
    fn reanim_loop_count(&self) -> i32 {
        0
    }

    fn reanim_is_play_once_and_hold(&self) -> bool {
        false
    }

    fn play_reanim(&mut self, _layer: &str) {}

    fn should_trigger_timed_event(&self, _fraction: f32) -> bool {
        false
    }

    fn on_event(&mut self, _event: crate::grid_item::GridItemEvent) {}
}
