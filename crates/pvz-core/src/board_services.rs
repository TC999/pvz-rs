//! The board services the entities ask for.
//!
//! The C++ `Board` is both the entity owner and the service the entity
//! logic calls back into: a plant asks the board which zombies are alive,
//! a projectile asks it to apply damage, a coin asks it to add sun. The
//! port keeps that split -- the entity logic lives in its own module and
//! talks to the board through a trait -- and this file is the board side of
//! those calls.

use crate::board::{Board, CharredReanim, MAX_GRID_SIZE_X, MAX_GRID_SIZE_Y};
use crate::coin::CoinBoard;
use crate::enums::{
    CoinMotion, CoinType, DamageFlags, GameMode, PlantRowType, ProjectileMotion, ProjectileType,
    SeedType, ZombieHeight,
};
use crate::grid_item::{GridItemBoard, RakeZombieRef};
use crate::lawn_mower::{MowerBoard, ZombieRef};
use crate::plant::{Plant, PlantBoard, PlantProjectileRef, PlantTargetZombie};
use crate::plant_table::PlantWeapon;
use crate::projectile::{ImpactDamage, Projectile, ProjectileBoard, ProjectileZombieRef};
use crate::rect::Rect;
use crate::zombie::{Zombie, ZombieDamageFlags};
use crate::zombie_move::ZombieBoard;

impl Board {
    /// ref: Zombie::IsTangleKelpTarget (Zombie.cpp:8424-8440) -- a zombie is
    /// a tangle kelp target while it is being dragged under, or while a live
    /// tangle kelp on the board names it in mTargetZombieID.
    pub fn zombie_is_tangle_kelp_target(&self, zombie_index: usize) -> bool {
        let Some(zombie) = self.zombies.get_at(zombie_index as u32) else {
            return false;
        };
        zombie.zombie_height == ZombieHeight::HeightDraggedUnder
            || self.zombie_is_tanglekelp_plant_target(zombie_index)
    }

    /// ref: Zombie::IsTanglekelpTarget (Zombie.cpp:1797-1810) -- the
    /// plant-only half (no height check), used by the dolphin rider.
    pub fn zombie_is_tanglekelp_plant_target(&self, zombie_index: usize) -> bool {
        self.plants.iter().any(|(_, plant)| {
            !plant.dead
                && plant.seed_type == SeedType::SeedTanglekelp
                && plant.target_zombie_index == Some(zombie_index)
        })
    }

    /// ref: Zombie::PoolSplash (Zombie.cpp:6897-6918) -- the splash particle,
    /// the splash reanimation and the water foley.
    ///
    /// The port queues the PARTICLE_PLANTING_POOL request and the foley. The
    /// REANIM_SPLASH reanimation (AddReanimation at mRenderOrder + 1, scale
    /// 0.8) has no spawn path yet, so only its particle plays for now.
    pub fn pool_splash(&mut self, zombie: &Zombie, in_to_pool_sound: bool) {
        // ref: 6899-6908 -- mX / mY are the C++ integer positions; the port's
        // pos_y is the row line, so the C++ mY is pos_y + row_y_anchor
        let m_x = zombie.pos_x as i32;
        let m_y = (zombie.pos_y + crate::zombie::row_y_anchor(zombie.zombie_type)) as i32;
        let mut offset_x = 23.0f32;
        let mut offset_y = 78.0f32;
        if zombie.zombie_phase == crate::enums::ZombiePhase::PhaseSnorkelWalkingInPool {
            // ref: 6901-6905
            offset_x -= 37.0;
            offset_y -= -8.0;
        }
        // ref: 6907 -- the splash reanimation at 0.8 scale
        self.add_splash_reanim(
            m_x as f32 + offset_x,
            m_y as f32 + offset_y,
            zombie.render_order + 1,
            0.8,
            0.8,
        );
        self.add_particle(
            crate::enums::ParticleEffect::ParticlePlantingPool,
            m_x as f32 + offset_x + 37.0,
            m_y as f32 + offset_y + 42.0,
            zombie.render_order + 1,
        );
        self.pending_sounds.push(if in_to_pool_sound {
            "FOLEY_ZOMBIESPLASH"
        } else {
            "FOLEY_PLANT_WATER"
        });
    }

    /// The live zombies, in scan order.
    ///
    /// ref: the `for (Zombie* aZombie : mZombies)` loops -- the C++ iterates
    /// the DataArray in slot order and skips the dead ones.
    fn live_zombies(&self) -> Vec<(usize, &Zombie)> {
        self.zombies
            .iter()
            .map(|(id, z)| (id.index() as usize, z))
            .filter(|(_, z)| !z.dead && !z.is_dead_or_dying())
            .collect()
    }

    /// The plants that are alive, in scan order.
    fn live_plants(&self) -> Vec<(usize, &Plant)> {
        self.plants
            .iter()
            .map(|(id, p)| (id.index() as usize, p))
            .filter(|(_, p)| !p.dead)
            .collect()
    }

    /// Whether a zombie is affected by a damage range.
    ///
    /// ref: Zombie::EffectedByDamage (Zombie.cpp:8081-8174) -- the zombie
    /// answers for itself; the board only passes the flags through.
    ///
    /// The default mask is the plain shooter's one (`DAMAGES_GROUND`): the
    /// full mask includes `DAMAGES_ONLY_MINDCONTROLLED`, which would make
    /// every ordinary zombie unhittable.
    fn zombie_effected_by_damage(z: &Zombie) -> bool {
        z.effected_by_damage(crate::zombie::DamageRangeBits::ground_only())
    }
}

// =====================================================================
// PlantBoard
// =====================================================================

impl PlantBoard for Board {
    fn zombies(&self) -> Vec<PlantTargetZombie> {
        self.live_zombies()
            .into_iter()
            .map(|(index, z)| PlantTargetZombie {
                index,
                x: z.pos_x as i32,
                row: z.row,
                zombie_type: z.zombie_type,
                phase: z.zombie_phase,
                has_head: z.has_head,
                // ref: IsTangleKelpTarget (Zombie.cpp:8424-8440) -- either
                // dragged under or held by a live tangle kelp's target id.
                is_tangle_kelp_target: self.zombie_is_tangle_kelp_target(index),
                is_eating: z.is_eating,
                is_immobilized: z.is_immobilized(),
                in_pool: z.in_pool,
                is_flying: z.is_flying(),
                target_col: z.target_col,
                effected_by_damage: Board::zombie_effected_by_damage(z),
                // ref: Plant::FindTargetZombie (4880) -- the reach test runs
                // against `Zombie::GetZombieRect()`, which is what
                // `Zombie::rect()` returns (the 42x115 body box).
                rect: z.rect(),
                helm_type: z.helm_type,
                shield_type: z.shield_type,
                on_high_ground: z.on_high_ground,
                walking_backwards: z.is_walking_backwards(),
                bobsled_with_sled: z.is_bobsled_team_with_sled(),
                mind_controlled: z.mind_controlled,
                dead_or_dying: z.is_dead_or_dying(),
                has_object: z.has_object,
                zombie_height: z.zombie_height,
            })
            .collect()
    }

    fn zombie_effects_damage(&self, zombie_index: usize, seed_type: SeedType) -> bool {
        // ref: Plant::GetDamageRangeFlags (Plant.cpp:604-638) -- the plant's
        // damage mask, then Zombie::EffectedByDamage (Zombie.cpp:8081-8174).
        // ref: Plant::GetDamageRangeFlags default argument is WEAPON_PRIMARY;
        // the cactus' per-weapon split is handled by
        // `zombie_effects_damage_weapon` below.
        let flags = plant_damage_range_flags(seed_type, PlantWeapon::Primary);
        let Some(zombie) = self.zombies.get_at(zombie_index as u32) else {
            return false;
        };
        zombie.effected_by_damage(flags)
    }

    fn zombie_effects_damage_weapon(
        &self,
        zombie_index: usize,
        seed_type: SeedType,
        weapon: PlantWeapon,
    ) -> bool {
        // ref: Plant::GetDamageRangeFlags (Plant.cpp:608-609) -- the cactus
        // shoots at flying targets with WEAPON_PRIMARY (mask 2) and at the
        // ground with WEAPON_SECONDARY (mask 1); every other plant has the
        // same mask for both weapons.
        if seed_type == SeedType::SeedCactus {
            let mask = if weapon == PlantWeapon::Secondary { 1 } else { 2 };
            let Some(zombie) = self.zombies.get_at(zombie_index as u32) else {
                return false;
            };
            return zombie.effected_by_damage(crate::zombie::DamageRangeBits(mask));
        }
        PlantBoard::zombie_effects_damage(self, zombie_index, seed_type)
    }

    fn is_high_ground_square(&self, plant_col: i32, row: i32) -> bool {
        if plant_col < 0
            || row < 0
            || plant_col as usize >= crate::board::MAX_GRID_SIZE_X
            || row as usize >= crate::board::MAX_GRID_SIZE_Y
        {
            return false;
        }
        self.base.grid_square_type[plant_col as usize][row as usize]
            == crate::enums::GridSquareType::GridsquareHighGround
    }

    fn game_mode(&self) -> GameMode {
        self.game_mode
    }

    fn level_award_dropped(&self) -> bool {
        self.base.level_award_spawned
    }

    fn is_final_wave(&self) -> bool {
        self.base.current_wave >= self.base.num_waves
    }

    fn last_stand_onslaught(&self) -> bool {
        // ref: mChallenge->mChallengeState != LAST_STAND_ONSLAUGHT -- the
        // challenge layer does not exist in the port yet, so the pre-
        // onslaught window is not modelled.
        true
    }

    fn add_coin(&mut self, x: i32, y: i32, coin_type: CoinType, motion: CoinMotion) {
        // ref: Board::AddCoin (Board.cpp:1956-1965) -- allocate, run
        // CoinInitialize (which sets up the motion's velocity, landing row and
        // scale), and drop the coin into the array.
        self.add_coin_at(x, y, coin_type, motion);
    }

    fn add_projectile(&mut self, projectile: crate::projectile::Projectile) {
        // ref: mBoard->AddProjectile (Board.cpp) -- the projectile joins the
        // array and the board owns it from then on.
        let _ = self.projectiles.alloc(projectile);
    }

    fn projectiles(&self) -> Vec<PlantProjectileRef> {
        // ref: the mBoard->mProjectiles loop of Plant::UpdateTorchwood
        // (Plant.cpp:1381-1401) -- the torchwood checks each live projectile's
        // row, type and GetProjectileRect.
        self.projectiles
            .iter()
            .map(|(id, p)| PlantProjectileRef {
                index: id.index() as usize,
                row: p.row,
                projectile_type: p.projectile_type,
                dead: p.dead,
                rect: p.rect(),
            })
            .collect()
    }

    fn convert_projectile_to_fireball(&mut self, index: usize, grid_x: i32) {
        // ref: Plant.cpp:1393 -> Projectile::ConvertToFireball (1197-1219)
        let converted = self
            .projectiles
            .get_at_mut(index as u32)
            .map(|p| p.convert_to_fireball(grid_x))
            .unwrap_or(false);
        if converted {
            // ref: 1204 PlayFoley(FOLEY_FIREPEA)
            self.pending_sounds.push("FOLEY_FIREPEA");
            // ref: 1217 RandRangeFloat(50.0f, 80.0f) sets the attached fire-pea
            // reanimation's anim rate. The view is declarative in the port, but
            // the draw still consumes one MTRand value in the C++, so consume
            // it here to keep the board RNG stream aligned with the original.
            let _rate = crate::challenge::rand_range_float(50.0, 80.0, &mut self.rand);
        }
    }

    fn convert_projectile_to_pea(&mut self, index: usize, grid_x: i32) {
        // ref: Plant.cpp:1397 -> Projectile::ConvertToPea (1221-1230). The C++
        // dies the old attachment; the port derives the fire-pea reanimation
        // from the projectile type, so the type change is the whole detach.
        let converted = self
            .projectiles
            .get_at_mut(index as u32)
            .map(|p| p.convert_to_pea(grid_x))
            .unwrap_or(false);
        if converted {
            // ref: 1229 PlayFoley(FOLEY_THROW)
            self.pending_sounds.push("FOLEY_THROW");
        }
    }

    fn add_particle(
        &mut self,
        effect: crate::enums::ParticleEffect,
        x: f32,
        y: f32,
        render_order: i32,
    ) {
        Board::add_particle(self, effect, x, y, render_order);
    }

    fn detach_particle_type(
        &mut self,
        attachment: u32,
        effect: crate::enums::ParticleEffect,
    ) {
        Board::detach_particle_type(self, attachment, effect);
    }

    fn ice_zombies(&mut self) {
        // ref: Plant::IceZombies (Plant.cpp:4203-4224) -- every live zombie is
        // frozen and the trap counter starts. Each HitIceTrap draws its trap
        // length from the board RNG (RandRangeInt in the C++) and can kill a
        // 20-health body, so its damage events go through the shared handler.
        let count = self.zombies.max_used_count();
        for index in 0..count {
            let dead = self.zombies.get_at(index).map(|z| z.dead).unwrap_or(true);
            if dead {
                continue;
            }
            let mut events = Vec::new();
            {
                let Some(zombie) = self.zombies.get_at_mut(index) else {
                    continue;
                };
                zombie.hit_ice_trap(&mut self.rand, &mut events);
            }
            self.handle_zombie_damage_events(index as usize, &events, 1);
        }
        self.base.ice_trap_counter = 300;
        // ref: 4213-4217 -- the pool sparkly particle's DontUpdate flag and
        // 4219-4223 -- BossDestroyFireball are view-side effects; the port has
        // neither a persistent pool-sparkly system nor boss fireballs yet.
    }

    fn rand(&mut self, range: i32) -> i32 {
        // ref: Sexy::Rand -- the board MTRand. The generator lives on the
        // board so the sequence continues across ticks (AGENTS.md 5.4).
        self.rand.next_bounded(range.max(1) as u32) as i32
    }

    fn rand_range_i32(&mut self, min: i32, max: i32) -> i32 {
        min + self.rand(max - min + 1)
    }

    fn rand_range_f32(&mut self, min: f32, max: f32) -> f32 {
        // ref: RandRangeFloat (PvzpCommon.cpp:387-391) -- Rand(max - min) + min
        min + self.rand.next_f32(max - min)
    }

    fn plant_died(&mut self, plant: &Plant) {
        // The update loop writes the changed Plant back only after `update`
        // returns, so the array still holds the live copy. Mark it dead first,
        // matching the C++ where Plant::Die sets mDead on the shared object
        // before GetTopPlantAt / GetFlowerPotAt run (4954-4963).
        let same = |p: &Plant| {
            !p.dead
                && p.plant_col == plant.plant_col
                && p.row == plant.row
                && p.seed_type == plant.seed_type
                && p.potted_plant_index == plant.potted_plant_index
        };
        let slot = self
            .plants
            .iter()
            .find_map(|(id, p)| same(p).then_some(id.index()));
        if let Some(slot) = slot {
            if let Some(p) = self.plants.get_at_mut(slot) {
                p.dead = true;
            }
        }
        // ref: 4954-4963 -- GetFlowerPotAt && top plant == the pot: the pot
        // resumes its body animation at RandRangeFloat(10, 15).
        let Some(top) = self.get_top_plant_at(
            plant.plant_col,
            plant.row,
            crate::enums::PlantPriority::TopplantBungeeOrder,
        ) else {
            return;
        };
        let is_pot = self
            .plants
            .get_at(top as u32)
            .map(|p| p.seed_type == SeedType::SeedFlowerpot)
            .unwrap_or(false);
        if !is_pot {
            return;
        }
        let rate = PlantBoard::rand_range_f32(self, 10.0, 15.0);
        if let Some(pot) = self.plants.get_at_mut(top as u32) {
            pot.pot_anim_frozen = false;
            pot.pot_anim_rate = rate;
        }
    }

    fn row_can_have_zombies(&self, row: i32) -> bool {
        crate::level_init::row_can_have_zombies(self, row)
    }

    fn blow_away_fliers(&mut self) {
        // ref: Plant::BlowAwayFliers (Plant.cpp:4258-4276) -- an airborne
        // balloon zombie (PHASE_BALLOON_FLYING, not dying) starts drifting off;
        // a balloon mid-pop is left alone.
        for index in 0..self.zombies.max_used_count() {
            let Some(zombie) = self.zombies.get_at_mut(index) else {
                continue;
            };
            if zombie.dead || zombie.is_dead_or_dying() {
                continue;
            }
            if zombie.zombie_phase == crate::enums::ZombiePhase::PhaseBalloonFlying {
                zombie.blowing_away = true;
            }
        }
        self.pending_sounds.push("SOUND_BLOVER");
        // ref: 4275 -- the fog blows back for 4000 ticks
        self.base.fog_blown_countdown = 4000;
    }

    fn imitater_morph(&mut self, grid_x: i32, grid_y: i32, imitater_type: SeedType) {
        // ref: Plant::ImitaterMorph (Plant.cpp:4406-4409) -- AddPlant with the
        // imitated seed as the type and SEED_IMITATER as the imitater type
        // (the washed-out filter is applied by the view).
        let _ = crate::gameplay::add_plant(
            self,
            grid_x,
            grid_y,
            imitater_type,
            SeedType::SeedImitater,
        );
    }

    fn is_izombie_level(&self) -> bool {
        self.is_izombie_level()
    }

    fn is_wallnut_bowling(&self) -> bool {
        self.is_wallnut_bowling_level()
    }

    fn portal_combat(&self) -> bool {
        self.game_mode == GameMode::GamemodeChallengePortalCombat
    }

    fn portal_can_target(&self, _plant_col: i32, _zombie_index: usize) -> bool {
        // ref: mChallenge->CanTargetZombieWithPortals -- the portal challenge
        // is not ported, so every zombie is targetable.
        true
    }

    fn flower_pot_at(&self, plant_col: i32, row: i32) -> bool {
        // ref: Board::GetFlowerPotAt (Board.cpp:2125-2137) -- the live flower
        // pot on the square. A pot still fading in
        // (STATE_FLOWERPOT_INVULNERABLE) is not on the ground yet, so it does
        // not lift the muzzle.
        self.plants.iter().any(|(_, p)| {
            p.plant_col == plant_col
                && p.row == row
                && p.seed_type == SeedType::SeedFlowerpot
                && !p.not_on_ground()
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn kill_all_zombies_in_radius(
        &mut self,
        row: i32,
        x: i32,
        y: i32,
        radius: i32,
        row_range: i32,
        burn: bool,
        seed_type: SeedType,
    ) -> i32 {
        // ref: Board::KillAllZombiesInRadius (9292-9340) -- walk the array in
        // slot order, keep every zombie the plant's own damage mask reaches,
        // and catch the ones inside the row band and the blast circle.
        // ref: KillAllZombiesInRadius (9299) asks the plant's default mask
        let flags = plant_damage_range_flags(seed_type, PlantWeapon::Primary);
        let mut killed = 0;
        for index in 0..self.zombies.max_used_count() {
            let Some(zombie) = self.zombies.get_at(index) else {
                continue;
            };
            if zombie.dead || !zombie.effected_by_damage(flags) {
                continue;
            }
            // ref: 9303-9306 -- the boss ignores the row band
            let row_dist = if zombie.zombie_type == crate::enums::ZombieType::ZombieBoss {
                0
            } else {
                zombie.row - row
            };
            if row_dist > row_range || row_dist < -row_range {
                continue;
            }
            // ref: GetCircleRectOverlap (Board.cpp:8945-8952)
            if !Rect::circle_overlaps(x, y, radius, &zombie.rect()) {
                continue;
            }
            if burn {
                // ref: 9310-9313 -- the burn kills outright (and the charred
                // body carries the death animation)
                self.apply_burn_to_zombie(index as usize);
            } else {
                // ref: 9316 -- the plain blast
                self.damage_zombie(index as usize, 1800, 18);
            }
            killed += 1;
        }

        // ref: 9324-9337 -- any ladder standing in the blast is destroyed
        let grid_x = self.pixel_to_grid_x_keep_on_board(x, y);
        let grid_y = self.pixel_to_grid_y_keep_on_board(x, y);
        for items in 0..self.grid_items.max_used_count() {
            let Some(item) = self.grid_items.get_at(items) else {
                continue;
            };
            if item.dead || item.grid_item_type != crate::enums::GridItemType::GriditemLadder {
                continue;
            }
            if (item.grid_x - grid_x).abs() <= row_range
                && (item.grid_y - grid_y).abs() <= row_range
            {
                if let Some(slot) = self.grid_items.get_at_mut(items) {
                    slot.dead = true;
                }
            }
        }
        killed
    }

    fn grave_stone_at(&self, grid_x: i32, grid_y: i32) -> bool {
        // ref: mBoard->GetGraveStoneAt (Plant.cpp:1118)
        self.get_grave_stone_at(grid_x, grid_y).is_some()
    }

    fn kill_grave_stone_at(&mut self, grid_x: i32, grid_y: i32) -> bool {
        // ref: Plant.cpp:1118-1123 -- GridItemDie() and mGravesCleared++
        let Some(id) = self.get_grave_stone_at(grid_x, grid_y) else {
            return false;
        };
        let index = id.index();
        if let Some(slot) = self.grid_items.get_at_mut(index) {
            slot.dead = true;
        }
        self.base.graves_cleared = self.base.graves_cleared.wrapping_add(1);
        true
    }

    fn remove_ladder_at(&mut self, grid_x: i32, grid_y: i32) {
        // ref: Plant::Squish (Plant.cpp:2349-2353) -- GridItemDie the ladder
        // standing on this square
        for index in 0..self.grid_items.max_used_count() {
            let Some(item) = self.grid_items.get_at(index) else {
                continue;
            };
            if !item.dead
                && item.grid_item_type == crate::enums::GridItemType::GriditemLadder
                && item.grid_x == grid_x
                && item.grid_y == grid_y
            {
                if let Some(slot) = self.grid_items.get_at_mut(index) {
                    slot.dead = true;
                }
            }
        }
    }

    fn drop_loot_piece(&mut self, x: i32, y: i32, drop_factor: i32) {
        // ref: Plant.cpp:1127 -- mBoard->DropLootPiece(mX + 40, mY, 12)
        let packet_upgrades = self.packet_upgrades;
        crate::level_end::drop_loot_piece(self, x, y, drop_factor, packet_upgrades);
    }

    fn kill_all_plants_near_doom(&mut self, plant_col: i32, row: i32) {
        // ref: Plant::KillAllPlantsNearDoom (Plant.cpp:4278-4289) -- every
        // live plant sharing the doom shroom's own square dies with it.
        let doomed: Vec<u32> = self
            .plants
            .iter()
            .filter(|(_, plant)| {
                !plant.dead && plant.row == row && plant.plant_col == plant_col
            })
            .map(|(id, _)| id.index())
            .collect();
        for index in doomed {
            let Some(mut plant) = self.plants.get_at(index).cloned() else {
                continue;
            };
            plant.die(self);
            if let Some(slot) = self.plants.get_at_mut(index) {
                *slot = plant;
            }
        }
    }

    fn add_a_crater(&mut self, grid_x: i32, grid_y: i32, counter: i32) {
        // ref: Plant.cpp:4330 -- AddACrater(...)->mGridItemCounter = 18000
        if let Some(id) = Board::add_a_crater(self, grid_x, grid_y) {
            if let Some(item) = self.grid_items.get_at_mut(id.index()) {
                item.grid_item_counter = counter;
            }
        }
    }

    fn queue_sound(&mut self, sound: &'static str) {
        self.pending_sounds.push(sound);
    }

    fn wake_sleeping_plant_at(&mut self, grid_x: i32, grid_y: i32) {
        // ref: Plant.cpp:4389-4393 -- GetTopPlantAt with
        // TOPPLANT_ONLY_NORMAL_POSITION; the normal slot is what
        // PlantsOnLawn::normal_plant returns.
        let Some(index) = self.plants_on_lawn(grid_x, grid_y).normal_plant else {
            return;
        };
        if let Some(plant) = self.plants.get_at_mut(index as u32) {
            if plant.is_asleep {
                plant.wake_up_counter = 100;
            }
        }
    }

    fn die_with_loot(&mut self, zombie_index: usize) {
        // ref: Zombie::DieWithLoot (Zombie.cpp:7320-7324) -- DieNoLoot
        // (`mDead = true`, TrySpawnLevelAward) and then DropLoot. The port's
        // death pipeline does both: `on_zombie_died` runs the award / loot
        // half, then the slot is marked dead so the zombie leaves the draw
        // list at once -- an eaten zombie gets no death animation.
        Board::die_with_loot(self, zombie_index);
    }

    fn zombie_pool_splash(&mut self, zombie_index: usize) {
        let Some(zombie) = self.zombies.get_at(zombie_index as u32).cloned() else {
            return;
        };
        if zombie.dead {
            return;
        }
        self.pool_splash(&zombie, false);
    }

    fn drag_zombie_under(&mut self, zombie_index: usize) {
        let Some(zombie) = self.zombies.get_at_mut(zombie_index as u32) else {
            return;
        };
        zombie.drag_under();
    }

    fn pixel_to_grid_x_keep_on_board(&self, x: i32, y: i32) -> i32 {
        Board::pixel_to_grid_x_keep_on_board(self, x, y)
    }

    fn pixel_to_grid_y_keep_on_board(&self, x: i32, y: i32) -> i32 {
        Board::pixel_to_grid_y_keep_on_board(self, x, y)
    }

    fn grid_to_pixel_x(&self, grid_x: i32, _grid_y: i32) -> i32 {
        Board::grid_to_pixel_x(self, grid_x)
    }

    fn grid_to_pixel_y(&self, grid_x: i32, grid_y: i32) -> i32 {
        Board::grid_to_pixel_y(self, grid_x, grid_y)
    }

    fn is_pool_square(&self, grid_x: i32, row: i32) -> bool {
        Board::is_pool_square(self, grid_x, row)
    }

    fn shake_board(&mut self, amount_x: i32, amount_y: i32) {
        Board::shake_board(self, amount_x, amount_y);
    }

    fn stage_has_roof(&self) -> bool {
        self.stage.has_roof()
    }

    fn add_splash_reanim(
        &mut self,
        x: f32,
        y: f32,
        render_order: i32,
        scale_x: f32,
        scale_y: f32,
    ) {
        Board::add_splash_reanim(self, x, y, render_order, scale_x, scale_y);
    }

    fn zombie_target_lead_x(&self, zombie_index: usize, time: f32) -> f32 {
        self.zombies
            .get_at(zombie_index as u32)
            .map(|z| z.zombie_target_lead_x(time))
            .unwrap_or(0.0)
    }

    /// ref: `GridToPixelY(0, row)` (Board.cpp:8884-8902) -- the row's baseline
    /// y, which is what update_bowling compares the ball against.
    fn ground_pixel_y(&self, row: i32) -> i32 {
        self.grid_to_pixel_y(0, row)
    }

    /// ref: `theZombie->TakeDamage(1800, 0U)` (Plant.cpp:2425-2451) -- the
    /// bowling ball's own flags are 0, so nothing is filtered out.
    fn damage_zombie(&mut self, zombie_index: usize, damage: i32) {
        Board::damage_zombie(self, zombie_index, damage, 0);
    }

    fn damage_zombie_with_flags(&mut self, zombie_index: usize, damage: i32, flags: u32) {
        Board::damage_zombie(self, zombie_index, damage, flags);
    }

    fn damage_zombie_helm(&mut self, zombie_index: usize, damage: i32) {
        Board::damage_zombie_helm(self, zombie_index, damage);
    }

    fn damage_zombie_shield(&mut self, zombie_index: usize, damage: i32) {
        Board::damage_zombie_shield(self, zombie_index, damage);
    }

    fn plant_render_order(&self, plant: &crate::plant::Plant) -> i32 {
        Board::plant_render_order(self, plant)
    }

    fn is_first_time_adventure(&self) -> bool {
        self.first_time_adventure
    }

    fn level(&self) -> i32 {
        Board::level(self)
    }

    fn burn_row(&mut self, row: i32, seed_type: SeedType) {
        // ref: Plant::BurnRow (4226-4256) -- the boss burns wherever it stands,
        // everyone else only in its own row.
        // ref: BurnRow (4228) asks the plant's default mask
        let flags = plant_damage_range_flags(seed_type, PlantWeapon::Primary);
        for index in 0..self.zombies.max_used_count() {
            let Some(zombie) = self.zombies.get_at(index) else {
                continue;
            };
            if zombie.dead || !zombie.effected_by_damage(flags) {
                continue;
            }
            if zombie.zombie_type != crate::enums::ZombieType::ZombieBoss && zombie.row != row {
                continue;
            }
            // ref: Plant::BurnRow (Plant.cpp:4236) -- RemoveColdEffects runs
            // before ApplyBurn, so even a zombie tough enough to survive the
            // blast (the 1800+ health types take the damage branch of
            // ApplyBurn) loses its ice block and chill.
            if let Some(slot) = self.zombies.get_at_mut(index) {
                slot.remove_cold_effects();
            }
            self.apply_burn_to_zombie(index as usize);
        }
        // ref: 4241-4249 -- the ladders in the row burn up too
        for index in 0..self.grid_items.max_used_count() {
            let Some(item) = self.grid_items.get_at(index) else {
                continue;
            };
            if item.dead
                || item.grid_item_type != crate::enums::GridItemType::GriditemLadder
                || item.grid_y != row
            {
                continue;
            }
            if let Some(slot) = self.grid_items.get_at_mut(index) {
                slot.dead = true;
            }
        }
    }

    fn magnet_take_zombie_item(
        &mut self,
        zombie_index: usize,
    ) -> Option<crate::enums::MagnetItemType> {
        use crate::enums::{HelmType, MagnetItemType as M, ShieldType, ZombiePhase, ZombieType};
        // ref: Plant::MagnetShroomAttactItem (Plant.cpp:1857-1969) -- the order
        // of the branches is the C++ order: pail, football helmet, door,
        // ladder, pogo, jack-in-the-box, digger.
        let mut zombie = self.zombies.get_at(zombie_index as u32)?.clone();
        if zombie.dead {
            return None;
        }
        let (item_type, jack_box) = if zombie.helm_type == HelmType::HelmtypePail {
            let idx = zombie.helm_damage_index();
            zombie.helm_health = 0;
            zombie.helm_type = HelmType::HelmtypeNone;
            let item = match idx {
                0 => M::MagnetItemPail1,
                1 => M::MagnetItemPail2,
                _ => M::MagnetItemPail3,
            };
            (item, false)
        } else if zombie.helm_type == HelmType::HelmtypeFootball {
            let idx = zombie.helm_damage_index();
            zombie.helm_health = 0;
            zombie.helm_type = HelmType::HelmtypeNone;
            let item = match idx {
                0 => M::MagnetItemFootballHelmet1,
                1 => M::MagnetItemFootballHelmet2,
                _ => M::MagnetItemFootballHelmet3,
            };
            (item, false)
        } else if zombie.shield_type == ShieldType::ShieldtypeDoor {
            let idx = zombie.shield_damage_index();
            zombie.detach_shield();
            // ref: 1902-1907 -- a door zombie goes back to PHASE_ZOMBIE_NORMAL
            zombie.zombie_phase = ZombiePhase::PhaseZombieNormal;
            let item = match idx {
                0 => M::MagnetItemDoor1,
                1 => M::MagnetItemDoor2,
                _ => M::MagnetItemDoor3,
            };
            (item, false)
        } else if zombie.shield_type == ShieldType::ShieldtypeLadder {
            let idx = zombie.shield_damage_index();
            // ref: DetachShield (8862-8870) sets the normal phase for a ladder
            zombie.detach_shield();
            let item = match idx {
                0 => M::MagnetItemLadder1,
                1 => M::MagnetItemLadder2,
                _ => M::MagnetItemLadder3,
            };
            (item, false)
        } else if zombie.zombie_type == ZombieType::ZombiePogo {
            if !zombie.has_object {
                return None;
            }
            zombie.pogo_break(1 << 4);
            // ref: PogoBreak (1397-1423) -> StartWalkAnim(0) ->
            // PickRandomSpeed (6753) -- the broken stick puts the zombie
            // back on its ordinary walking speed (a mid-bounce pogo had the
            // horizontal jump speed in mVelX).
            crate::gameplay::pick_random_speed(self, &mut zombie);
            let item = if zombie.has_arm {
                M::MagnetItemPogo1
            } else {
                M::MagnetItemPogo3
            };
            (item, false)
        } else if zombie.zombie_phase == ZombiePhase::PhaseJackInTheBoxRunning {
            // ref: 1943-1957 -- the box is gone, the zombie picks a new speed
            zombie.zombie_phase = ZombiePhase::PhaseZombieNormal;
            (M::MagnetItemJackInTheBox, true)
        } else if zombie.zombie_type == ZombieType::ZombieDigger {
            // ref: DiggerLoseAxe (Zombie.cpp:2697-2705) -- only a tunnelling
            // digger freezes and drops its tunnel particle; a walking digger
            // just loses the object.
            let was_tunneling = zombie.zombie_phase == ZombiePhase::PhaseDiggerTunneling;
            zombie.digger_lose_axe();
            if was_tunneling {
                Board::detach_particle_type(
                    self,
                    Board::zombie_attachment_id(zombie_index),
                    crate::enums::ParticleEffect::ParticleDiggerTunnel,
                );
            }
            (M::MagnetItemPickAxe, false)
        } else {
            return None;
        };
        if jack_box {
            // ref: 1946 -- PickRandomSpeed
            crate::gameplay::pick_random_speed(self, &mut zombie);
        }
        if let Some(slot) = self.zombies.get_at_mut(zombie_index as u32) {
            *slot = zombie;
        }
        Some(item_type)
    }

    fn magnet_take_ladder(&mut self, plant_col: i32, row: i32) -> Option<(f32, f32)> {
        use crate::enums::GridItemType;
        // ref: Plant::UpdateMagnetShroom (Plant.cpp:2117-2156) -- the closest
        // ladder grid item whose Chebyshev square distance is at most 2, with
        // the vertical distance as the tie-break.
        let mut best: Option<(usize, i32, i32)> = None;
        let mut best_distance = 0.0f32;
        for index in 0..self.grid_items.max_used_count() {
            let Some(item) = self.grid_items.get_at(index) else {
                continue;
            };
            if item.dead || item.grid_item_type != GridItemType::GriditemLadder {
                continue;
            }
            let diff_x = (item.grid_x - plant_col).abs();
            let diff_y = (item.grid_y - row).abs();
            let square_distance = diff_x.max(diff_y);
            if square_distance > 2 {
                continue;
            }
            let distance = square_distance as f32 + diff_y as f32 * 0.05;
            if best.is_none() || distance < best_distance {
                best = Some((index as usize, item.grid_x, item.grid_y));
                best_distance = distance;
            }
        }
        let (index, grid_x, grid_y) = best?;
        // ref: 2148 -- GridItemDie
        if let Some(slot) = self.grid_items.get_at_mut(index as u32) {
            slot.dead = true;
        }
        let px = self.grid_to_pixel_x(grid_x) as f32 + 40.0;
        let py = self.grid_to_pixel_y(grid_x, grid_y) as f32;
        Some((px, py))
    }

    fn gold_magnet_take_coin(
        &mut self,
        plant_center_x: i32,
        plant_center_y: i32,
    ) -> Option<(CoinType, f32, f32)> {
        let index = closest_gold_magnet_coin(self, plant_center_x, plant_center_y)?;
        let coin = self.coins.get_at(index as u32)?.clone();
        // ref: GoldMagnetFindTargets (Plant.cpp:2214) -- aCoin->Die()
        if let Some(slot) = self.coins.get_at_mut(index as u32) {
            slot.dead = true;
        }
        Some((coin.coin_type, coin.pos_x, coin.pos_y))
    }

    fn gold_magnet_has_target(&self, plant_center_x: i32, plant_center_y: i32) -> bool {
        closest_gold_magnet_coin(self, plant_center_x, plant_center_y).is_some()
    }

    fn magnet_collect_coin(&mut self, coin_type: CoinType) {
        // ref: Plant::UpdateGoldMagnetShroom (Plant.cpp:2260-2264) --
        // AddCoins + mCoinsCollected + FOLEY_COIN
        let value = crate::coin::coin_value(coin_type);
        CoinBoard::add_money(self, value);
        self.pending_sounds.push("FOLEY_COIN");
    }

    fn another_gold_magnet_about_to_suck(&self, plant_col: i32, row: i32) -> bool {
        // ref: Plant::IsAGoldMagnetAboutToSuck (Plant.cpp:2218-2235) -- a
        // gold magnet in SUCKING state whose attract animation is in its
        // first half (anim time < 0.5 -> countdown > half the 259 ticks).
        self.plants.iter().any(|(_, plant)| {
            !plant.dead
                && !plant.not_on_ground()
                && plant.seed_type == SeedType::SeedGoldMagnet
                && plant.state == crate::plant::PlantState::MagnetshroomSucking
                && (plant.plant_col != plant_col || plant.row != row)
                && plant.state_countdown > crate::plant::GOLD_MAGNET_HALF_TICKS
        })
    }

    fn show_coin_bank(&mut self, duration: i32) {
        // ref: Board::ShowCoinBank (Board.cpp:4643-4646)
        Board::show_coin_bank(self, duration);
    }
}

/// ref: Plant::FindGoldMagnetTarget (Plant.cpp:2160-2181) -- the index of the
/// closest live money coin (not FROM_PRESENT, not being collected, age >= 50)
/// to the plant's centre.
fn closest_gold_magnet_coin(board: &Board, center_x: i32, center_y: i32) -> Option<usize> {
    let mut best: Option<(usize, f32)> = None;
    for index in 0..board.coins.max_used_count() {
        let Some(coin) = board.coins.get_at(index) else {
            continue;
        };
        if coin.dead {
            continue;
        }
        if coin.is_money()
            && coin.coin_motion != CoinMotion::CoinMotionFromPresent
            && !coin.is_being_collected
            && coin.coin_age >= 50
        {
            let dx = center_x as f32 - (coin.pos_x + coin.width as f32 / 2.0);
            let dy = center_y as f32 - (coin.pos_y + coin.height as f32 / 2.0);
            let distance = (dx * dx + dy * dy).sqrt();
            if best.iter().all(|(_, nearest)| distance < *nearest) {
                best = Some((index as usize, distance));
            }
        }
    }
    best.map(|(index, _)| index)
}

// =====================================================================
// ZombieBoard
// =====================================================================

impl ZombieBoard for Board {
    fn pos_y_based_on_row(&self, pos_x: f32, row: i32) -> f32 {
        Board::pos_y_based_on_row(self, pos_x, row)
    }

    /// ref: Zombie::UpdateZombiePosition (Zombie.cpp:4260-4268) -- the blover
    /// blow-away exits through DieWithLoot after x=850.
    fn die_with_loot(&mut self, zombie_index: usize) {
        Board::die_with_loot(self, zombie_index);
    }

    fn is_high_ground_at_pixel(&self, pixel_x: i32, pixel_y: i32, row: i32) -> bool {
        // ref: Zombie::IsOnHighGround (Zombie.cpp:6962-6965)
        Board::is_high_ground_at_pixel(self, pixel_x, pixel_y, row)
    }

    fn update_zombie_actions(
        &mut self,
        zombie_index: usize,
        zombie: &mut crate::zombie::Zombie,
    ) {
        // ref: 4438-4441 -- UpdateActions' pool height branch
        if (matches!(
            zombie.zombie_height,
            crate::enums::ZombieHeight::HeightOutOfPool
                | crate::enums::ZombieHeight::HeightInToPool
        ) || zombie.in_pool)
            && zombie.update_zombie_pool()
        {
            // ref: 3287 -- StartWalkAnim(0) picks the walk speed again
            crate::gameplay::pick_random_speed(self, zombie);
        }
        // ref: 4442-4445 -- UpdateActions' high-ground height branch
        if matches!(
            zombie.zombie_height,
            crate::enums::ZombieHeight::HeightUpToHighGround
                | crate::enums::ZombieHeight::HeightDownOffHighGround
        ) {
            zombie.update_zombie_high_ground();
        }
        // ref: 4446-4449 -- UpdateActions' falling branch
        if zombie.zombie_height == crate::enums::ZombieHeight::HeightFalling {
            let high = self.is_high_ground_at_pixel(
                zombie.pos_x as i32 + 75,
                zombie.pos_y as i32,
                zombie.row,
            );
            zombie.update_zombie_falling(high);
        }
        // ref: 4463-4470 -- the dolphin rider and the snorkel action branches
        if zombie.zombie_type == crate::enums::ZombieType::ZombieDolphinRider {
            crate::gameplay::update_zombie_dolphin_rider(self, zombie_index, zombie);
        }
        if zombie.zombie_type == crate::enums::ZombieType::ZombieSnorkel {
            crate::gameplay::update_zombie_snorkel(self, zombie);
        }
        // ref: 4471-4474 -- UpdateActions' balloon/flyer branch
        if zombie.zombie_type == crate::enums::ZombieType::ZombieBalloon {
            crate::gameplay::update_zombie_flyer(self, zombie_index, zombie);
        }
        // ref: 4455-4458 -- UpdateActions' pole vaulter branch
        if zombie.zombie_type == crate::enums::ZombieType::ZombiePolevaulter {
            crate::gameplay::update_zombie_polevaulter(self, zombie);
        }
        // ref: 4475-4478 -- UpdateActions' newspaper branch
        if zombie.zombie_type == crate::enums::ZombieType::ZombieNewspaper {
            crate::gameplay::update_zombie_newspaper(self, zombie);
        }
        // ref: 4479-4482 -- UpdateActions' digger branch
        if zombie.zombie_type == crate::enums::ZombieType::ZombieDigger {
            crate::gameplay::update_zombie_digger(self, zombie_index, zombie);
        }
        // ref: 4485 -- UpdateActions' jack-in-the-box branch
        if zombie.zombie_type == crate::enums::ZombieType::ZombieJackInTheBox {
            crate::gameplay::update_zombie_jack_in_the_box(self, zombie_index, zombie);
        }
        // ref: 4495-4498 -- UpdateActions' zamboni branch (the speed curve and
        // the ice trail it lays down)
        if zombie.zombie_type == crate::enums::ZombieType::ZombieZamboni {
            zombie.update_zamboni(self);
        }
    }

    fn update_zombie_pogo_action(&mut self, zombie: &mut crate::zombie::Zombie) {
        // ref: Zombie::Update (Zombie.cpp:4359-4366) -- UpdateZombiePogo runs
        // after UpdatePlaying (and outside it), before Animate.
        crate::gameplay::update_zombie_pogo(self, zombie);
    }

    fn stage_has_roof(&self) -> bool {
        self.stage.has_roof()
    }

    fn zamboni_ice_trail(&mut self, row: i32, an_ice_x: i32) {
        // ref: Zombie::UpdateZamboni (Zombie.cpp:4034-4051) -- the ice front
        // moves only forward and the melt timer is refreshed to 3000 ticks
        // (never, on Bobsled Bonanza) while the front is on the board.
        let row_index = row as usize;
        if row_index >= self.base.ice_min_x.len() {
            return;
        }
        self.base.ice_min_x[row_index] = self.base.ice_min_x[row_index].min(an_ice_x);
        if an_ice_x < 800 {
            self.base.ice_timer[row_index] =
                if self.game_mode == GameMode::GamemodeChallengeBobsledBonanza {
                    i32::MAX
                } else {
                    3000
                };
        }
    }

    fn check_for_zombie_step(&mut self, zombie: &mut crate::zombie::Zombie) {
        use crate::enums::ZombieType;
        // ref: CheckForZombieStep (Zombie.cpp:4243-4249) -- a zamboni (or a
        // catapult) that still has its tyres runs plants over as it drives.
        if matches!(zombie.zombie_type, ZombieType::ZombieZamboni | ZombieType::ZombieCatapult)
            && !zombie.flat_tires
        {
            self.zombie_check_squish_drive_over(zombie);
        }
    }

    fn check_for_pool(&mut self, zombie: &mut crate::zombie::Zombie) {
        use crate::enums::{ZombieHeight, ZombieType};
        // ref: 6922-6933 -- only the zombies that can swim run this, and the
        // dolphin rider / snorkel never use the generic walk-in transition
        if !crate::level_init::zombie_type_can_go_in_pool(zombie.zombie_type) || zombie.is_flying() {
            return;
        }
        if matches!(
            zombie.zombie_type,
            ZombieType::ZombieDolphinRider | ZombieType::ZombieSnorkel
        ) {
            return;
        }
        if matches!(
            zombie.zombie_height,
            ZombieHeight::HeightInToPool | ZombieHeight::HeightOutOfPool
        ) {
            return;
        }

        // ref: 6935-6938 -- both the front and the middle of the body must be
        // on pool squares and the zombie has not walked past the pool yet
        let zombie_x = zombie.pos_x as i32;
        let is_pool_square =
            self.is_pool_square(self.pixel_to_grid_x(zombie_x + 75), zombie.row)
                && self.is_pool_square(self.pixel_to_grid_x(zombie_x + 45), zombie.row)
                && zombie_x < 680;

        if !zombie.in_pool && is_pool_square {
            if self.base.ice_trap_counter > 0 {
                // ref: 6942-6945 -- walking into a frozen pool traps the
                // zombie in ice for the rest of the freeze
                zombie.ice_trap_counter = self.base.ice_trap_counter;
                let mut events = Vec::new();
                zombie.apply_chill(true, &mut events);
                if events.contains(&crate::zombie::ZombieDamageEvent::Chilled) {
                    self.pending_sounds.push("FOLEY_FROZEN");
                }
            } else {
                // ref: 6949-6951
                zombie.zombie_height = ZombieHeight::HeightInToPool;
                zombie.in_pool = true;
                self.pool_splash(zombie, true);
            }
        } else if zombie.in_pool && !is_pool_square {
            // ref: 6954-6958
            zombie.zombie_height = ZombieHeight::HeightOutOfPool;
            crate::gameplay::pick_random_speed(self, zombie);
            self.pool_splash(zombie, false);
        }
    }

    fn ice_trap_released(&mut self, zombie: &crate::zombie::Zombie) {
        // ref: Zombie::UpdatePlaying (Zombie.cpp:4616) -- AddAttachedParticle
        // (75, 106) of PARTICLE_ICE_TRAP_RELEASE at render order 0
        self.queue_ice_trap_release_particle(zombie);
    }

    fn tick_zombie_groan(&mut self, zombie: &mut crate::zombie::Zombie) {
        // ref: Zombie::UpdatePlaying (4580-4608) -- the groan timer. The RNG
        // draw order mirrors the C++ exactly: the live-count roll only after
        // the counter reaches zero, then the little-trouble pitch roll, then
        // the 500..1499 reset once a sound actually fired.
        zombie.groan_counter -= 1;
        if zombie.groan_counter != 0 {
            return;
        }
        let live_count = self.zombies.len();
        if self.rand.next_bounded(live_count.max(1)) != 0 {
            return;
        }
        if !zombie.has_head
            || zombie.zombie_type == crate::enums::ZombieType::ZombieBoss
            || crate::level_end::has_level_award_dropped(self)
        {
            return;
        }
        if self.is_little_trouble_level() {
            // ref: 4585-4588 -- the pitch roll is part of the RNG stream
            let _pitch = crate::challenge::rand_range_float(40.0, 50.0, &mut self.rand);
        }
        // ref: 4590-4605 -- the gargantuar low groan, the variant's brains
        // voice, else the ordinary groan (the sukhbir-mode easter egg is not
        // modelled; the foley channel carries no explicit pitch yet)
        let sound = if zombie.zombie_type == crate::enums::ZombieType::ZombieGargantuar {
            "FOLEY_LOW_GROAN"
        } else if zombie.variant {
            "FOLEY_BRAINS"
        } else {
            "FOLEY_GROAN"
        };
        self.pending_sounds.push(sound);
        zombie.groan_counter = self.rand.next_bounded(1000) as i32 + 500;
    }
}

// =====================================================================
// ProjectileBoard
// =====================================================================

impl ProjectileBoard for Board {
    fn zombies(&self) -> Vec<ProjectileZombieRef> {
        self.live_zombies()
            .into_iter()
            .map(|(index, z)| ProjectileZombieRef {
                index,
                x: z.pos_x as i32,
                row: z.row,
                zombie_type: z.zombie_type,
                phase: z.zombie_phase,
                on_high_ground: z.on_high_ground,
                effected_by_damage: Board::zombie_effected_by_damage(z),
                // ref: ButteredZombie -- a buttered zombie takes no fire
                // damage (Projectile.cpp:303)
                fire_resistant: z.buttered_counter > 0,
                rect: z.rect(),
            })
            .collect()
    }

    fn zombie_effects_damage(
        &self,
        zombie_index: usize,
        flags: crate::zombie::DamageRangeBits,
    ) -> bool {
        // ref: theZombie->EffectedByDamage(theDamageRangeFlags)
        // (Zombie.cpp:8081-8174)
        let Some(zombie) = self.zombies.get_at(zombie_index as u32) else {
            return false;
        };
        zombie.effected_by_damage(flags)
    }

    fn plant_row_is_pool(&self, row: i32) -> bool {
        self.plant_row(row) == PlantRowType::PlantrowPool
    }

    fn pixel_to_grid_y(&self, pos_x: f32, pos_y: f32) -> i32 {
        self.pixel_to_grid_y_keep_on_board(pos_x as i32, pos_y as i32)
    }

    fn pea_about_to_hit_torchwood(&self, proj: &Projectile) -> bool {
        // ref: Projectile::PeaAboutToHitTorchwood (Projectile.cpp:196-222) --
        // a straight pea or snow pea about to reach a torchwood of its row
        // skips zombie collision this tick, so the torchwood's update can
        // convert it first (the "torchwood clip" trick).
        if proj.motion_type != ProjectileMotion::MotionStraight {
            return false;
        }
        if !matches!(
            proj.projectile_type,
            ProjectileType::ProjectilePea | ProjectileType::ProjectileSnowpea
        ) {
            return false;
        }
        for (_, plant) in self.plants.iter() {
            if plant.dead {
                continue;
            }
            if plant.seed_type != SeedType::SeedTorchwood || plant.row != proj.row {
                continue;
            }
            if plant.not_on_ground() || proj.hit_torchwood_grid_x == plant.plant_col {
                continue;
            }
            let attack_rect = plant.attack_rect(PlantWeapon::Primary, self);
            let mut projectile_rect = proj.rect();
            // ref: 212 -- the C++ looks 40 px further right for the reach test.
            projectile_rect.x += 40;
            if Rect::overlap(&attack_rect, &projectile_rect) > 10 {
                return true;
            }
        }
        false
    }

    fn high_gravity(&self) -> bool {
        self.game_mode == GameMode::GamemodeChallengeHighGravity
    }

    fn apply_damage(&mut self, impact: ImpactDamage) {
        // ref: theZombie->TakeDamage(damage, flags) -- the zombie resolves
        // its own shield / helm / body layers.
        let mut flags = ZombieDamageFlags(0);
        for flag in DamageFlags::ALL {
            if impact.flags.contains(flag) {
                flags.set(flag);
            }
        }
        let events = {
            let Some(zombie) = self.zombies.get_at_mut(impact.zombie_index as u32) else {
                return;
            };
            zombie.take_damage(impact.damage, flags)
        };
        // ref: TakeBodyDamage (Zombie.cpp:7962-7967) -- the body health hit
        // zero, so the death anim runs and DropLoot follows on the same call.
        // The shared handler also queues the freeze/limb particles and the
        // first-chill foley; the award latch and the coin live on the board.
        self.handle_zombie_damage_events(impact.zombie_index, &events, flags.0);
    }

    fn apply_butter(&mut self, zombie_index: usize) {
        // ref: Zombie::ApplyButter (Zombie.cpp:8517-8556)
        let Some(zombie) = self.zombies.get_at(zombie_index as u32) else {
            return;
        };
        if !zombie.has_head || !zombie.can_be_frozen() {
            return;
        }
        if matches!(
            zombie.zombie_type,
            crate::enums::ZombieType::ZombieZamboni | crate::enums::ZombieType::ZombieBoss
        ) || self.zombie_is_tangle_kelp_target(zombie_index)
            || zombie.is_bobsled_team_with_sled()
            || zombie.is_flying()
        {
            return;
        }
        let pogo_altitude = if zombie.zombie_type == crate::enums::ZombieType::ZombiePogo
            && zombie.on_high_ground
        {
            crate::constants::HIGH_GROUND_HEIGHT as f32
        } else {
            0.0
        };
        if let Some(zombie) = self.zombies.get_at_mut(zombie_index as u32) {
            zombie.buttered_counter = 400;
            if zombie.zombie_type == crate::enums::ZombieType::ZombiePogo {
                zombie.altitude = pogo_altitude;
            }
        }
    }

    fn remove_cold_effects(&mut self, zombie_index: usize) {
        // ref: theZombie->RemoveColdEffects() (Zombie.cpp:8647-8659) -- drops
        // the ice block and the chill together
        if let Some(zombie) = self.zombies.get_at_mut(zombie_index as u32) {
            zombie.remove_cold_effects();
        }
    }

    fn collide_with_plant(
        &mut self,
        projectile: &Projectile,
        lobbed: bool,
    ) -> crate::projectile::PlantCollision {
        use crate::enums::PlantPriority;
        use crate::plant::PlantState;
        use crate::projectile::PlantCollision;
        // ref: Projectile::FindCollisionTargetPlant (Projectile.cpp:157-194) --
        // the first plant in the projectile's row whose rect overlaps by more
        // than 8 px; zombie peas skip the low plants, and the plant picked is
        // the square's top plant in the eating (zombie pea) or catapult (lobbed
        // shot) order.
        let proj_rect = projectile.rect();
        let is_zombie_pea = projectile.projectile_type == ProjectileType::ProjectileZombiePea;
        let mut hit: Option<usize> = None;
        for id in 0..self.plants.max_used_count() {
            let Some(plant) = self.plants.get_at(id) else {
                continue;
            };
            if plant.dead || plant.row != projectile.row {
                continue;
            }
            if is_zombie_pea
                && matches!(
                    plant.seed_type,
                    SeedType::SeedPuffshroom
                        | SeedType::SeedSunshroom
                        | SeedType::SeedPotatomine
                        | SeedType::SeedSpikeweed
                        | SeedType::SeedSpikerock
                        | SeedType::SeedLilypad
                )
            {
                continue;
            }
            let plant_rect = plant.plant_rect();
            if Rect::overlap(&proj_rect, &plant_rect) > 8 {
                let priority = if is_zombie_pea {
                    PlantPriority::TopplantEatingOrder
                } else {
                    PlantPriority::TopplantCatapultOrder
                };
                hit = self.get_top_plant_at(plant.plant_col, plant.row, priority);
                break;
            }
        }
        let Some(plant_index) = hit else {
            return PlantCollision::None;
        };

        if lobbed {
            // ref: 597-614 -- the lobbed path checks the square for an
            // umbrella leaf first. While the leaf is reflecting the shot is
            // bounced (splat foley + umbrella particle, projectile dies); if
            // it is not triggered yet, the hit starts its block animation and
            // the projectile keeps flying; a TRIGGERED leaf leaves the shot
            // alone. Only when there is no umbrella does the plant take the
            // damage.
            if let Some(plant) = self.plants.get_at(plant_index as u32).cloned() {
                if let Some(umbrella_index) = self
                    .find_umbrella_plant(plant.plant_col, plant.row)
                {
                    let state = self
                        .plants
                        .get_at(umbrella_index as u32)
                        .map(|p| p.state);
                    match state {
                        Some(PlantState::UmbrellaReflecting) => {
                            self.pending_sounds.push("FOLEY_SPLAT");
                            let order = crate::board::Board::make_render_order(
                                crate::enums::RenderLayer::RenderLayerTop,
                                0,
                                1,
                            );
                            Board::add_particle(
                                self,
                                crate::enums::ParticleEffect::ParticleUmbrellaReflect,
                                projectile.pos_x + 20.0,
                                projectile.pos_y + 20.0,
                                order,
                            );
                            return PlantCollision::Consumed;
                        }
                        Some(PlantState::UmbrellaTriggered) => {
                            return PlantCollision::None;
                        }
                        Some(_) => {
                            self.pending_sounds.push("FOLEY_UMBRELLA");
                            if let Some(mut umbrella) =
                                self.plants.get_at(umbrella_index as u32).cloned()
                            {
                                umbrella.do_special(self);
                                if let Some(slot) = self.plants.get_at_mut(umbrella_index as u32)
                                {
                                    *slot = umbrella;
                                }
                            }
                            return PlantCollision::None;
                        }
                        None => {}
                    }
                }
            }
        }

        // ref: 617-620 (lobbed) / 315-320 (straight) -- the plant takes the
        // projectile's damage and flashes; both paths play FOLEY_SPLAT. The
        // straight zombie-pea path also leaves a pea splat particle at
        // (mPosX - 3, mPosY + 17, mRenderOrder + 1).
        let damage = projectile.def().damage;
        if let Some(plant) = self.plants.get_at_mut(plant_index as u32) {
            plant.plant_health -= damage;
            plant.eaten_flash_countdown = plant.eaten_flash_countdown.max(25);
        }
        self.pending_sounds.push("FOLEY_SPLAT");
        if !lobbed {
            Board::add_particle(
                self,
                crate::enums::ParticleEffect::ParticlePeaSplat,
                projectile.pos_x - 3.0,
                projectile.pos_y + 17.0,
                projectile.render_order + 1,
            );
        }
        PlantCollision::Consumed
    }
}

// =====================================================================
// CoinBoard
// =====================================================================

impl CoinBoard for Board {
    fn game_mode(&self) -> GameMode {
        self.game_mode
    }

    fn store_dialog_open(&self) -> bool {
        // ref: mApp->GetDialog(DIALOG_STORE) -- the dialog list does not live
        // on the board in the port.
        false
    }

    fn crazy_dave_talking(&self) -> bool {
        // ref: mApp->mCrazyDaveState != CRAZY_DAVE_OFF
        false
    }

    fn is_scary_potter_level(&self) -> bool {
        Board::is_scary_potter_level(self)
    }

    fn last_stand_onslaught(&self) -> bool {
        true
    }

    fn add_sun_money(&mut self, amount: i32) {
        // ref: mBoard->AddSunMoney
        self.base.sun_money += amount;
    }

    fn add_money(&mut self, amount: i32) {
        // ref: Coin::ScoreCoin (Coin.cpp:442-456) -- mPlayerInfo->AddCoins and
        // mCoinsCollected both take the coin value; the profile lives in the
        // shell, so its share is queued on `pending_player_coins`.
        let amount = amount.max(0);
        self.base.coins_collected += amount as u32;
        self.pending_player_coins += amount;
    }

    fn add_level_coin(&mut self) {
        // ref: 450-454 -- only silver/gold coins count toward the level total
        self.base.level_coins_collected += 1;
    }

    fn add_diamond(&mut self) {
        // ref: mBoard->mDiamondsCollected++
        self.base.diamonds_collected += 1;
    }

    fn rand_range_f32(&mut self, min: f32, max: f32) -> f32 {
        // ref: RandRangeFloat -- derived from the same MTRand
        let range = (max - min).max(0.0);
        min + self.rand.next_f32(range)
    }

    fn on_level_award_collected(&mut self) {
        // ref: Coin.cpp:1224 -- a collected award coin starts the fade.
        // fade_out_level returns the win-music events once (it is idempotent);
        // they are buffered here for the app layer to play.
        let events = crate::level_end::fade_out_level(self, self.finished_adventure);
        self.pending_level_end_events.extend(events);
    }

    fn add_particle(
        &mut self,
        effect: crate::enums::ParticleEffect,
        x: f32,
        y: f32,
        render_order: i32,
    ) {
        Board::add_particle(self, effect, x, y, render_order);
    }

    fn add_attached_particle(
        &mut self,
        attachment: u32,
        effect: crate::enums::ParticleEffect,
        x: f32,
        y: f32,
        render_order: i32,
    ) {
        Board::add_attached_particle(self, attachment, effect, x, y, render_order);
    }

    fn detach_attached_particles(&mut self, attachment: u32, effect: crate::enums::ParticleEffect) {
        Board::detach_particle_type(self, attachment, effect);
    }

    fn is_first_coin_of_night_lesson(&self) -> bool {
        // ref: CoinGetsBouncyArrow (Coin.cpp:1486-1489) -- the first-time 1-5
        // lesson's very first silver/gold coin
        self.first_time_adventure && self.base.level == 11 && !self.base.dropped_first_coin
    }
}

// =====================================================================
// MowerBoard
// =====================================================================

impl MowerBoard for Board {
    fn pos_y_based_on_row(&self, pos_x: f32, row: i32) -> f32 {
        Board::pos_y_based_on_row(self, pos_x, row)
    }

    fn plant_row(&self, row: i32) -> PlantRowType {
        Board::plant_row(self, row)
    }

    fn mower_died(&mut self, row: i32) {
        // ref: LawnMower::Die (LawnMower.cpp:373-379) -- a purchased bonus
        // mower replaces the dead one and rolls in from the left, unless the
        // level award is already out.
        if self.base.bonus_lawn_mowers_remaining > 0
            && !crate::level_end::has_level_award_dropped(self)
        {
            let mut mower = self.new_lawn_mower(row);
            mower.mower_state = crate::enums::LawnMowerState::MowerRollingIn;
            self.base.bonus_lawn_mowers_remaining -= 1;
            let _ = self.lawn_mowers.alloc(mower);
        }
    }

    fn mower_triggered(&mut self, row: i32) {
        // ref: StartMower (LawnMower.cpp:401-402) -- the row records the wave
        // that triggered it (not a constant 1; the wave pacing subtracts this
        // value from the current wave, Board.cpp:1497), and the board keeps a
        // running count of triggered mowers.
        self.base.wave_row_got_lawn_mowered[row as usize] = self.base.current_wave;
        self.base.triggered_lawn_mowers += 1;
    }

    fn mower_started_foley(&mut self, mower_type: crate::enums::LawnMowerType) {
        // ref: LawnMower.cpp:390-399
        self.pending_sounds.push(
            if mower_type == crate::enums::LawnMowerType::LawnmowerPool {
                "FOLEY_POOL_CLEANER"
            } else {
                "FOLEY_LAWNMOWER"
            },
        );
    }

    fn mower_pool_splash(&mut self, x: f32, y: f32, render_order: i32, entering: bool) {
        // ref: LawnMower::UpdatePool (LawnMower.cpp:96-102, 118-124) -- splash
        // at (mPosX, mPosY + 25) scaled (1.2, 0.8), the pool-planting particle
        // at (mPosX + 50, mPosY + 42), both one render order above the mower,
        // and the water foley (ZOMBIESPLASH going in, PLANT_WATER coming out).
        self.add_splash_reanim(x, y + 25.0, render_order + 1, 1.2, 0.8);
        self.add_particle(
            crate::enums::ParticleEffect::ParticlePlantingPool,
            x + 50.0,
            y + 42.0,
            render_order + 1,
        );
        self.pending_sounds.push(if entering {
            "FOLEY_ZOMBIESPLASH"
        } else {
            "FOLEY_PLANT_WATER"
        });
    }

    fn collect_mowable_zombies(&mut self, row: i32, attack_rect: &Rect) -> Vec<ZombieRef> {
        self.live_zombies()
            .into_iter()
            .filter(|(_, z)| z.row == row)
            .map(|(index, z)| ZombieRef {
                index,
                zombie_type: z.zombie_type,
                phase: z.zombie_phase,
                has_head: z.has_head,
                // ref: LawnMower.cpp:221 -- the C++ passes 127U to
                // EffectedByDamage: every damage-range bit except
                // DAMAGES_ONLY_MINDCONTROLLED (bits 0..6). The plain shooter
                // mask (DAMAGES_GROUND) excludes a flying balloon, so a
                // flying balloon zombie could never trigger or be hit by the
                // mower.
                effected_by_damage: z.effected_by_damage(crate::zombie::DamageRangeBits(0x7F)),
                // ref: LawnMower.cpp:220 -- IsTangleKelpTarget skips a
                // zombie the kelp already holds.
                is_tangle_kelp_target: self.zombie_is_tangle_kelp_target(index),
                // ref: LawnMower.cpp:223 -- the C++ compares
                // `GetLawnMowerAttackRect()` against `GetZombieRect()`, which
                // is what `Zombie::rect()` returns (the 42x115 body box).
                rect: z.rect(),
            })
            // ref: LawnMower.cpp:217-233 -- the C++ asks only for the row and
            // a plain rect overlap; the extra 1-pixel row test the port used
            // to run compared the zombie's baseline against the mower's
            // (pos_y + 23) and never overlapped, so no mower ever fired
            .filter(|z| Rect::overlap(&z.rect, attack_rect) > 0)
            .collect()
    }

    fn mow_zombie_died(&mut self, zombie_index: usize, with_loot: bool) {
        // ref: Zombie::MowDown (Zombie.cpp:8547-8645) -- the lawn mower's
        // branch drops the loot after the mowered animation; the pool
        // cleaner's DieWithLoot (LawnMower.cpp:169) drops it at once.
        if with_loot {
            // ref: LawnMower::MowZombie (LawnMower.cpp:155-157) -- the pool
            // cleaner plays FOLEY_SHOOP as it vacuums each zombie
            self.pending_sounds.push("FOLEY_SHOOP");
            Board::on_zombie_died(self, zombie_index, 0);
            if let Some(slot) = self.zombies.get_at_mut(zombie_index as u32) {
                slot.dead = true;
            }
            return;
        }
        let Some(snapshot) = self.zombies.get_at(zombie_index as u32).cloned() else {
            return;
        };
        // ref: MowDown (Zombie.cpp:8560) -- an already dead / mowered body is
        // left alone (no foley, no parts)
        if snapshot.dead || snapshot.zombie_phase == crate::enums::ZombiePhase::PhaseZombieMowered {
            return;
        }
        // ref: MowDown (Zombie.cpp:8563-8577) -- the catapult and the zamboni
        // blow up with FOLEY_EXPLOSION and vanish through DieWithLoot
        if snapshot.zombie_type == crate::enums::ZombieType::ZombieCatapult {
            self.add_particle(
                crate::enums::ParticleEffect::ParticleCatapultExplosion,
                snapshot.pos_x + 80.0,
                snapshot.pos_y + 60.0,
                snapshot.render_order + 1,
            );
            self.pending_sounds.push("FOLEY_EXPLOSION");
            self.zombie_drop_loot_and_die(zombie_index);
            return;
        }
        if snapshot.zombie_type == crate::enums::ZombieType::ZombieZamboni {
            self.add_particle(
                crate::enums::ParticleEffect::ParticleZamboniExplosion,
                snapshot.pos_x + 80.0,
                snapshot.pos_y + 60.0,
                snapshot.render_order + 1,
            );
            self.pending_sounds.push("FOLEY_EXPLOSION");
            self.zombie_drop_loot_and_die(zombie_index);
            return;
        }
        // ref: 8579-8610 -- the zombies the mower cannot fling are puffed away:
        // a mower cloud plus their head, arm and armour
        if mow_puffs(&snapshot) {
            let order = snapshot.render_order;
            self.add_particle(
                crate::enums::ParticleEffect::ParticleMowerCloud,
                snapshot.pos_x + 110.0,
                snapshot.pos_y,
                order + 1,
            );
            // ref: 8600-8606 -- only a non-pool row leaves its parts behind
            if self.base.plant_row[snapshot.row.max(0) as usize]
                != crate::enums::PlantRowType::PlantrowPool
            {
                // ref: MowDown 8600-8606 -- DropHead / DropArm play the limb
                // foley, DropShield rips a newspaper
                self.pending_sounds.push("FOLEY_LIMBS_POP");
                if snapshot.shield_type
                    == crate::enums::ShieldType::ShieldtypeNewspaper
                {
                    self.pending_sounds.push("FOLEY_NEWSPAPER_RIP");
                }
                let events = vec![
                    crate::zombie::ZombieDamageEvent::DroppedHead(
                        crate::zombie::HeadDropKind::Mowered,
                    ),
                    crate::zombie::ZombieDamageEvent::DroppedArm(
                        crate::zombie::MoweredFlavour::Mowered,
                    ),
                ];
                for (effect, x, y, render_order, scale, image) in
                    crate::board_update::zombie_drop_particles(&snapshot, &events)
                {
                    self.add_particle_scaled_image(
                        effect,
                        x,
                        y,
                        render_order,
                        scale,
                        image,
                    );
                }
                if snapshot.helm_type != crate::enums::HelmType::HelmtypeNone {
                    let events = vec![crate::zombie::ZombieDamageEvent::HelmDropped(
                        snapshot.helm_type,
                    )];
                    for (effect, x, y, render_order, scale, image) in
                        crate::board_update::zombie_drop_particles(&snapshot, &events)
                    {
                        self.add_particle_scaled_image(
                            effect,
                            x,
                            y,
                            render_order,
                            scale,
                            image,
                        );
                    }
                }
                if snapshot.shield_type != crate::enums::ShieldType::ShieldtypeNone {
                    let events = vec![crate::zombie::ZombieDamageEvent::ShieldDropped(
                        snapshot.shield_type,
                    )];
                    for (effect, x, y, render_order, scale, image) in
                        crate::board_update::zombie_drop_particles(&snapshot, &events)
                    {
                        self.add_particle_scaled_image(
                            effect,
                            x,
                            y,
                            render_order,
                            scale,
                            image,
                        );
                    }
                }
            }
            if let Some(slot) = self.zombies.get_at_mut(zombie_index as u32) {
                slot.dead = true;
            }
            Board::on_zombie_died(self, zombie_index, 0);
            return;
        }
        // ref: MowDown 8618-8636 -- DropShield plays the newspaper rip; the
        // newspaper / balloon / pogo heads come off through DropHead (limb pop)
        if snapshot.shield_type == crate::enums::ShieldType::ShieldtypeNewspaper {
            self.pending_sounds.push("FOLEY_NEWSPAPER_RIP");
        }
        if snapshot.has_head
            && matches!(
                snapshot.zombie_type,
                crate::enums::ZombieType::ZombieNewspaper
                    | crate::enums::ZombieType::ZombieBalloon
                    | crate::enums::ZombieType::ZombiePogo
            )
        {
            self.pending_sounds.push("FOLEY_LIMBS_POP");
        }
        // ref: MowDown (8632-8636) -- the pogo head comes off through
        // DropHead(0U), which snaps the stick (PogoBreak -> the stick
        // particle) and leaves the pogo head particle; the body then drops
        // to the ground (mAltitude = 0, applied with the death state below).
        if snapshot.zombie_type == crate::enums::ZombieType::ZombiePogo && snapshot.has_head {
            let events = vec![
                crate::zombie::ZombieDamageEvent::PogoBroke,
                crate::zombie::ZombieDamageEvent::DroppedHead(
                    crate::zombie::HeadDropKind::Pogo,
                ),
            ];
            for (effect, x, y, render_order, scale, image) in
                crate::board_update::zombie_drop_particles(&snapshot, &events)
            {
                self.add_particle_scaled_image(effect, x, y, render_order, scale, image);
            }
        }
        if let Some(slot) = self.zombies.get_at_mut(zombie_index as u32) {
            if slot.dead || slot.zombie_phase == crate::enums::ZombiePhase::PhaseZombieMowered {
                return;
            }
            slot.zombie_phase = crate::enums::ZombiePhase::PhaseZombieMowered;
            slot.has_head = false;
            slot.has_arm = false;
            slot.has_object = false;
        }
        // ref: 8644 -- the loot lands with the mowered animation
        Board::on_zombie_died(self, zombie_index, 0);
    }
}

/// ref: `Zombie::MowDown`'s puff branch (Zombie.cpp:8579-8595) -- the zombies
/// a mower cannot fling are puffed instead.
fn mow_puffs(zombie: &crate::zombie::Zombie) -> bool {
    use crate::enums::ZombiePhase as P;
    use crate::enums::ZombieType as Z;
    matches!(
        zombie.zombie_phase,
        P::PhaseZombieDying
            | P::PhasePolevaulterInVault
            | P::PhaseRisingFromGrave
            | P::PhaseDancerRising
            | P::PhaseSnorkelIntoPool
            | P::PhaseZombieBurned
    ) || matches!(
        zombie.zombie_type,
        Z::ZombieGargantuar
            | Z::ZombieRedeyeGargantuar
            | Z::ZombieBungee
            | Z::ZombieDigger
            | Z::ZombieImp
            | Z::ZombieYeti
            | Z::ZombieDolphinRider
    ) || zombie.is_bobsled_team_with_sled()
        || zombie.is_flying()
        || zombie.in_pool
}

// =====================================================================
// GridItemBoard
// =====================================================================
impl GridItemBoard for Board {
    fn plantern_near(&self, grid_x: i32, grid_y: i32) -> bool {
        // ref: UpdateScaryPot -- a plantern in the eight neighbouring squares
        // makes the pot transparent.
        for dy in -1..=1 {
            for dx in -1..=1 {
                let x = grid_x + dx;
                let y = grid_y + dy;
                if x < 0 || y < 0 || x as usize >= MAX_GRID_SIZE_X || y as usize >= MAX_GRID_SIZE_Y
                {
                    continue;
                }
                for (_, plant) in self.live_plants() {
                    if plant.seed_type == SeedType::SeedPlantern
                        && plant.plant_col == x
                        && plant.row == y
                    {
                        return true;
                    }
                }
            }
        }
        false
    }

    fn zombies(&self) -> Vec<RakeZombieRef> {
        self.live_zombies()
            .into_iter()
            .map(|(_, z)| RakeZombieRef {
                dead_or_dying: z.is_dead_or_dying(),
                is_bobsled_team_with_sled: z.is_bobsled_team_with_sled(),
                row: z.row,
                effected_by_damage: Board::zombie_effected_by_damage(z),
                rect: z.rect(),
            })
            .collect()
    }

    fn shift_cheat_held(&self) -> bool {
        false
    }

    fn rake_damage_zombie(&mut self, zombie_index: usize, damage: i32) {
        // ref: aZombie->TakeDamage(1800, 0U)
        let died = if let Some(zombie) = self.zombies.get_at_mut(zombie_index as u32) {
            zombie
                .take_damage(damage, ZombieDamageFlags(0))
                .contains(&crate::zombie::ZombieDamageEvent::Died)
        } else {
            false
        };
        if died {
            Board::on_zombie_died(self, zombie_index, 0);
        }
    }
}

/// ref: Zombie::TakeBodyDamage (Zombie.cpp:7962-7967) -- the body health hit
/// zero, so PlayDeathAnim and DropLoot run.
impl Board {
    /// ref: `Zombie::DieWithLoot` (Zombie.cpp:7320-7324) -- DieNoLoot plus
    /// DropLoot: the body leaves the board the same tick with no death
    /// animation, the award/loot still resolves. The planted-eaten path
    /// (PlantBoard) and the burn path share it.
    pub fn die_with_loot(&mut self, zombie_index: usize) {
        // ref: Zombie::DieWithLoot (Zombie.cpp:7320-7324) -- DieNoLoot + DropLoot
        // for the zamboni too: the car vanishes at once without the ordinary
        // death animation and without ZamboniDeath's explosion (that one is
        // only the damage-driven death).
        if self.zombies.get_at(zombie_index as u32).is_some_and(|z| {
            z.zombie_type == crate::enums::ZombieType::ZombieZamboni
        }) {
            self.zombie_drop_loot_and_die(zombie_index);
            return;
        }
        self.on_zombie_died(zombie_index, 0);
        if let Some(slot) = self.zombies.get_at_mut(zombie_index as u32) {
            slot.dead = true;
        }
    }

    /// ref: `Zombie::LandFlyer` (Zombie.cpp:1651-1658) -- the board half.
    ///
    /// A balloon zombie that pops over a pool row leaves the board at once
    /// with its loot; anywhere else the body starts falling back to the row.
    pub fn apply_flyer_landing(&mut self, zombie_index: usize) {
        let Some(row) = self.zombies.get_at(zombie_index as u32).map(|z| z.row) else {
            return;
        };
        if self.plant_row(row) == crate::enums::PlantRowType::PlantrowPool {
            self.die_with_loot(zombie_index);
        } else if let Some(zombie) = self.zombies.get_at_mut(zombie_index as u32) {
            zombie.zombie_height = crate::enums::ZombieHeight::HeightFalling;
        }
    }

    /// ref: Zombie::DieNoLoot + DropLoot (Zombie.cpp:7419-7442, 7320-7324) --
    /// the body leaves the board immediately (no death animation) and the
    /// award / loot resolves. Used by the zamboni explosion and DieWithLoot.
    pub fn zombie_drop_loot_and_die(&mut self, zombie_index: usize) {
        // ref: Zombie::DieNoLoot (Zombie.cpp:7421-7422) -- AttachmentDie: every
        // system attached to the zombie (the zamboni's damage smoke) dies with
        // it instead of staying on the lawn as a lone column of smoke.
        self.detach_particle_type(
            Board::zombie_attachment_id(zombie_index),
            crate::enums::ParticleEffect::ParticleZamboniSmoke,
        );
        if let Some(slot) = self.zombies.get_at_mut(zombie_index as u32) {
            slot.dead = true;
            slot.vel_x = 0.0;
            slot.is_eating = false;
        }
        crate::level_end::drop_loot(
            self,
            zombie_index,
            self.finished_adventure,
            self.packet_upgrades,
        );
    }

    /// ref: Zombie::ZamboniDeath (Zombie.cpp:6498-6532) -- the zamboni's two
    /// deaths. A spike kill (DAMAGE_SPIKE) pops the tyres: the car slows to a
    /// stop, enters PHASE_ZOMBIE_DYING for 280 ticks and the board plays the
    /// wheelie track; the explosion and the loot follow when that counter
    /// reaches zero. Any other kill blows the car up on the spot and drops the
    /// loot through DieWithLoot.
    pub fn zamboni_death(&mut self, zombie_index: usize, damage_flags: u32) {
        use crate::enums::ParticleEffect;
        let Some(zombie) = self.zombies.get_at(zombie_index as u32).cloned() else {
            return;
        };
        let spike =
            damage_flags & (1 << crate::enums::DamageFlags::DamageSpike as u32) != 0;
        if spike {
            // ref: 6508-6524 -- one in four rolls (and only left of x=600)
            // picks the long wheelie2; the rest use wheelie1 with smoke.
            let wheelie2 = self.rand.next_bounded(4) == 0 && zombie.pos_x < 600.0;
            if let Some(slot) = self.zombies.get_at_mut(zombie_index as u32) {
                slot.flat_tires = true;
                slot.zombie_phase = crate::enums::ZombiePhase::PhaseZombieDying;
                slot.phase_counter = 280;
                slot.vel_x = 0.0;
                slot.is_eating = false;
                slot.zamboni_wheelie2 = wheelie2;
            }
            self.pending_sounds.push("FOLEY_TIRE_POP");
            self.add_particle(
                ParticleEffect::ParticleZamboniTire,
                zombie.pos_x + 29.0,
                zombie.pos_y + 114.0,
                zombie.render_order + 1,
            );
            // ref: 6516-6521 -- the smoke is attached to the body track
            // (zombie_zamboni_1); the view derives it from flat_tires. No
            // DropLoot here: TakeBodyDamage's tail drops it on the hit.
            crate::level_end::drop_loot(
                self,
                zombie_index,
                self.finished_adventure,
                self.packet_upgrades,
            );
        } else {
            self.add_particle(
                ParticleEffect::ParticleZamboniExplosion,
                zombie.pos_x + 80.0,
                zombie.pos_y + 60.0,
                zombie.render_order + 1,
            );
            self.pending_sounds.push("FOLEY_EXPLOSION");
            self.zombie_drop_loot_and_die(zombie_index);
        }
    }

    /// ref: Zombie::CheckSquish (Zombie.cpp:6555-6572) with ATTACKTYPE_DRIVE_OVER
    /// -- the zamboni's attack rect runs over the first plant of its row it
    /// overlaps by 20 px or more. The plants in the square are flattened by
    /// SquishAllInSquare (6476-6496). iZombie's brain target (6574-6585) is
    /// not modelled on the board.
    pub fn zombie_check_squish_drive_over(&mut self, zombie: &crate::zombie::Zombie) {
        let attack_rect = zombie.bite_rect();
        let mut target: Option<(i32, i32)> = None;
        for (id, plant) in self.plants.iter() {
            if plant.dead || plant.row != zombie.row {
                continue;
            }
            let plant_rect = plant.plant_rect();
            if Rect::overlap(&attack_rect, &plant_rect) >= 20
                && crate::gameplay::can_target_plant(
                    self,
                    zombie,
                    id.index() as usize,
                    crate::gameplay::PlantAttack::DriveOver,
                )
                && !crate::plant_table::is_spiky(plant.seed_type)
            {
                target = Some((plant.plant_col, plant.row));
                break;
            }
        }
        if let Some((col, row)) = target {
            self.squish_all_in_square(col, row, true);
        }
    }

    /// ref: Zombie::SquishAllInSquare (Zombie.cpp:6476-6496) -- every live
    /// plant in the square is flattened (a spiky plant is skipped under the
    /// drive-over attack; the spikerock is never counted as eaten).
    pub fn squish_all_in_square(&mut self, grid_x: i32, grid_y: i32, drive_over: bool) {
        let indices: Vec<usize> = self
            .plants
            .iter()
            .filter(|(_, p)| !p.dead && p.row == grid_y && p.plant_col == grid_x)
            .map(|(id, _)| id.index() as usize)
            .collect();
        for index in indices {
            let Some(plant) = self.plants.get_at(index as u32) else {
                continue;
            };
            if drive_over && crate::plant_table::is_spiky(plant.seed_type) {
                continue;
            }
            if plant.seed_type != SeedType::SeedSpikerock {
                self.base.plants_eaten = self.base.plants_eaten.wrapping_add(1);
            }
            let Some(mut plant) = self.plants.get_at(index as u32).cloned() else {
                continue;
            };
            plant.squish(self);
            if let Some(slot) = self.plants.get_at_mut(index as u32) {
                *slot = plant;
            }
        }
    }

    /// ref: Board::IsIceAt (Board.cpp:2679-2686) -- the zamboni's ice sheet
    /// covers a row from its front to the right edge after the 12 px lead-in.
    pub fn is_ice_at(&self, grid_x: i32, grid_y: i32) -> bool {
        let row = grid_y as usize;
        if !(0..self.base.ice_timer.len()).contains(&row) {
            return false;
        }
        if self.base.ice_timer[row] == 0 || self.base.ice_min_x[row] > 750 {
            return false;
        }
        grid_x >= self.pixel_to_grid_x_keep_on_board(self.base.ice_min_x[row] + 12, 0)
    }

    /// Queue a charred corpse animation (`Zombie::ApplyBurn`'s
    /// `mApp->AddReanimation` call). Assigning the stable id is the board's
    /// half; the shell owns the live reanimation and retires the entry.
    pub fn add_charred_reanim(&mut self, corpse: crate::zombie::CharredCorpse) {
        let id = self.next_charred_id;
        self.next_charred_id = self.next_charred_id.wrapping_add(1);
        self.charred_reanims.push(CharredReanim { id, corpse });
    }

    /// Queue a one-shot `REANIM_SPLASH` animation at `(x, y)` on the given
    /// render order. Mirrors `mApp->AddReanimation(..., REANIM_SPLASH)`
    /// followed by the optional `OverrideScale`.
    pub fn add_splash_reanim(
        &mut self,
        x: f32,
        y: f32,
        render_order: i32,
        scale_x: f32,
        scale_y: f32,
    ) {
        let id = self.next_splash_id;
        self.next_splash_id = self.next_splash_id.wrapping_add(1);
        self.splash_reanims.push(crate::board::SplashReanim {
            id,
            x,
            y,
            render_order,
            scale_x,
            scale_y,
        });
    }

    /// Queue a one-shot effect reanimation the logic added with
    /// `mApp->AddReanimation` (or `AddAttachedReanim`). Mirrors the C++ bare
    /// reanimation: the whole definition plays once (`REANIM_PLAY_ONCE`, the
    /// `Reanimation` constructor default) at the definition's fps scaled by
    /// `anim_rate_factor`. The classic caller is the digger's rising dirt
    /// (`Zombie.cpp:2729-2730`, 24 fps over its 12 fps definition) and the
    /// attached surprise mark (`AddAttachedReanim`, 2760).
    pub fn add_effect_reanim(
        &mut self,
        reanim_type: crate::reanim_defs::ReanimationType,
        x: f32,
        y: f32,
        render_order: i32,
        anim_rate_factor: f32,
    ) -> u32 {
        self.add_effect_reanim_styled(
            reanim_type,
            x,
            y,
            render_order,
            anim_rate_factor,
            1.0,
            1.0,
            [1.0, 1.0, 1.0, 1.0],
        )
    }

    /// ref: `Challenge::UpdateRain` (Challenge.cpp:4832-4849) -- the rain
    /// splashes are `AddReanimation` one-shots that also set `mColorOverride`
    /// and call `OverrideScale` right after creation. The style rides on the
    /// descriptor so the shell applies it to the live `Reanimation`.
    #[allow(clippy::too_many_arguments)]
    pub fn add_effect_reanim_styled(
        &mut self,
        reanim_type: crate::reanim_defs::ReanimationType,
        x: f32,
        y: f32,
        render_order: i32,
        anim_rate_factor: f32,
        scale_x: f32,
        scale_y: f32,
        color_override: [f32; 4],
    ) -> u32 {
        let id = self.next_effect_reanim_id;
        self.next_effect_reanim_id = self.next_effect_reanim_id.wrapping_add(1);
        self.effect_reanims.push(crate::board::EffectReanim {
            id,
            reanim_type,
            x,
            y,
            render_order,
            anim_rate_factor,
            scale_x,
            scale_y,
            color_override,
        });
        id
    }

    /// ref: Board::ShakeBoard (Board.cpp:9428-9433) -- the squash's landing
    /// thump shakes the board for 12 ticks.
    pub fn shake_board(&mut self, shake_amount_x: i32, shake_amount_y: i32) {
        self.base.shake_counter = 12;
        self.base.shake_amount_x = shake_amount_x;
        self.base.shake_amount_y = shake_amount_y;
    }

    /// Queue the ice-block shatter puff that `Zombie::UpdatePlaying` (4616)
    /// and `PlayDeathAnim` (8924) spawn: `AddAttachedParticle(75, 106,
    /// PARTICLE_ICE_TRAP_RELEASE)`, i.e. the zombie's own position plus
    /// (75, 106) at render order 0.
    pub(crate) fn queue_ice_trap_release_particle(&mut self, zombie: &Zombie) {
        let x = zombie.pos_x as i32 + 75;
        let y = zombie.pos_y as i32 + 106;
        self.add_particle(
            crate::enums::ParticleEffect::ParticleIceTrapRelease,
            x as f32,
            y as f32,
            0,
        );
    }

    /// Apply the view/sound side effects of a zombie damage pipeline: the
    /// first-chill foley, the limb/armour drop particles, the ice-block
    /// shatter puff and the death pipeline.
    ///
    /// ref: the `mApp->PlayFoley` / `AddPvzpParticle` calls inside
    /// `Zombie::ApplyChill` (7526), `DropHead`/`DropArm`/`DropHelm`/
    /// `DropShield` and `PlayDeathAnim` (8924). The borrow of the zombie slot
    /// ends before the requests are queued.
    pub fn handle_zombie_damage_events(
        &mut self,
        zombie_index: usize,
        events: &[crate::zombie::ZombieDamageEvent],
        damage_flags: u32,
    ) {
        use crate::zombie::ZombieDamageEvent as Ev;
        let Some(snapshot) = self.zombies.get_at(zombie_index as u32).cloned() else {
            return;
        };
        if events.contains(&Ev::Chilled) {
            // ref: Zombie.cpp:7524-7527 -- FOLEY_FROZEN on the first chill
            self.pending_sounds.push("FOLEY_FROZEN");
        }
        // ref: LandFlyer (Zombie.cpp:1644-1648) -- the balloon pop sample
        if events.contains(&Ev::FlyerLanded) {
            self.pending_sounds.push("SOUND_BALLOON_POP");
        }
        // ref: LandFlyer (Zombie.cpp:1651-1658) -- the board half of the
        // landing: a flyer over a pool row dies with its loot, anywhere else
        // the body falls. Runs before the death pipeline (the C++ LandFlyer
        // runs inside TakeFlyingDamage, before the body layer).
        if events.contains(&Ev::FlyerLanding) {
            self.apply_flyer_landing(zombie_index);
        }
        // ref: TakeShieldDamage (Zombie.cpp:7611-7614) -- a door / ladder takes
        // the shield-hit foley unless the hit does not cause a flash
        if events.contains(&Ev::ShieldHitSound) {
            self.pending_sounds.push("FOLEY_SHIELD_HIT");
        }
        // ref: DropShield (Zombie.cpp:7579-7583) -- the newspaper tears away
        if events.iter().any(|event| {
            matches!(
                event,
                Ev::ShieldDropped(crate::enums::ShieldType::ShieldtypeNewspaper)
            )
        }) {
            self.pending_sounds.push("FOLEY_NEWSPAPER_RIP");
        }
        // ref: DropHead / DropArm (Zombie.cpp:3692, 3901) -- the limb foley
        if events.contains(&Ev::LimbsPop) {
            self.pending_sounds.push("FOLEY_LIMBS_POP");
        }
        // ref: TakeBodyDamage (Zombie.cpp:7840-7843) -- every body hit on the
        // zamboni plays FOLEY_SHIELD_HIT unless the hit suppresses the flash.
        if events.contains(&Ev::ZamboniHitSound) {
            self.pending_sounds.push("FOLEY_SHIELD_HIT");
        }
        // ref: TakeBodyDamage (Zombie.cpp:7862-7867) -- the damage index just
        // reached 2: AddAttachedParticle(27, 72, PARTICLE_ZAMBONI_SMOKE). The
        // system is attached to the zombie so DieNoLoot's AttachmentDie kills
        // it with the body; a loose AddPvzpParticle smoke kept rising after the
        // car exploded.
        if events.contains(&Ev::ZamboniSmoke) {
            self.add_attached_particle(
                Board::zombie_attachment_id(zombie_index),
                crate::enums::ParticleEffect::ParticleZamboniSmoke,
                snapshot.pos_x + 27.0,
                snapshot.pos_y + 72.0,
                snapshot.render_order + 1,
            );
        }
        for (effect, x, y, order, scale, image) in
            crate::board_update::zombie_drop_particles(&snapshot, events)
        {
            self.add_particle_scaled_image(effect, x, y, order, scale, image);
        }
        if events.contains(&Ev::IceTrapReleased) {
            self.queue_ice_trap_release_particle(&snapshot);
        }
        if events.contains(&Ev::Died) {
            self.on_zombie_died(zombie_index, damage_flags);
        }
        // ref: ApplyBurn (Zombie.cpp:8714-8721) -- the burned phase keeps the
        // body on the board and only drops the loot; the 300-tick countdown
        // in `Zombie::Update` ends it.
        if events.contains(&Ev::Burned) {
            crate::level_end::drop_loot(
                self,
                zombie_index,
                self.finished_adventure,
                self.packet_upgrades,
            );
        }
        // ref: ApplyBurn (Zombie.cpp:8724-8802) -- the charred reanimation is
        // created before DieWithLoot; the event order carries that (Charred
        // is pushed first), so walk the list.
        for event in events {
            match event {
                Ev::Charred(corpse) => self.add_charred_reanim(corpse.clone()),
                Ev::DieWithLoot => self.die_with_loot(zombie_index),
                _ => {}
            }
        }
    }

    /// The death pipeline the damage sites share.
    ///
    /// ref: `TakeBodyDamage` (Zombie.cpp:7962-7967) runs `PlayDeathAnim` and
    /// then `DropLoot`, and `PlayDeathAnim` sets `PHASE_ZOMBIE_DYING` (8963)
    /// before the loot is resolved. That ordering matters:
    /// `AreEnemyZombiesOnScreen` (Board.cpp:258-270) skips dying zombies, so
    /// the zombie that just died must already be dying when the award check
    /// runs, or it would block its own award.
    ///
    /// `damage_flags` is the hit that killed the body. One flag changes the
    /// outcome: `DAMAGE_DOESNT_LEAVE_BODY` (the `18` the potato mine passes
    /// through `KillAllZombiesInRadius`, Board.cpp:9316) makes `PlayDeathAnim`
    /// call `DieNoLoot` on the spot instead of playing `anim_death`, so the
    /// zombie simply vanishes. DropLoot still runs first, so the loot and the
    /// level award resolve exactly as before.
    pub fn on_zombie_died(&mut self, zombie_index: usize, damage_flags: u32) {
        // ref: TakeBodyDamage (Zombie.cpp:7837-7869) -- the zamboni does not
        // fall over like an ordinary zombie: a spike hit pops the tyres and
        // any other death blows it up (ZamboniDeath, 6498-6532).
        if self
            .zombies
            .get_at(zombie_index as u32)
            .is_some_and(|z| z.zombie_type == crate::enums::ZombieType::ZombieZamboni)
        {
            self.zamboni_death(zombie_index, damage_flags);
            return;
        }
        let hides_body = damage_flags & (1 << DamageFlags::DamageDoesntLeaveBody as u32) != 0;
        let (death_type, death_phase) = match self.zombies.get_at(zombie_index as u32) {
            Some(z) => (z.zombie_type, z.zombie_phase),
            None => return,
        };
        let already_death_phase = matches!(
            death_phase,
            crate::enums::ZombiePhase::PhaseZombieDying
                | crate::enums::ZombiePhase::PhaseZombieBurned
                | crate::enums::ZombiePhase::PhaseZombieMowered
        );
        if let Some(slot) = self.zombies.get_at_mut(zombie_index as u32) {
            // ref: PlayDeathAnim (8902-8920) -- a body already in a death
            // phase is left alone; the dolphin rider only falls over in the
            // pool-walking phase, and the snorkel only once it is in the
            // water (INTO_POOL / WALKING vanish through DieNoLoot instead).
            let already_dying = matches!(
                slot.zombie_phase,
                crate::enums::ZombiePhase::PhaseZombieDying
                    | crate::enums::ZombiePhase::PhaseZombieBurned
                    | crate::enums::ZombiePhase::PhaseZombieMowered
            );
            let vanishes_by_pose = !already_dying
                && (slot.zombie_type == crate::enums::ZombieType::ZombieDolphinRider
                    && slot.zombie_phase
                        != crate::enums::ZombiePhase::PhaseDolphinWalkingInPool
                    || matches!(
                        slot.zombie_phase,
                        crate::enums::ZombiePhase::PhaseSnorkelIntoPool
                            | crate::enums::ZombiePhase::PhaseSnorkelWalking
                    ));
            // ref: 8935-8942 -- the gargantuar and the boss are the only
            // bodies the C++ still lets fall over.
            let falls_over = matches!(
                slot.zombie_type,
                crate::enums::ZombieType::ZombieBoss
                    | crate::enums::ZombieType::ZombieGargantuar
                    | crate::enums::ZombieType::ZombieRedeyeGargantuar
            );
            if (hides_body && !falls_over) || vanishes_by_pose {
                // ref: 8939 -- DieNoLoot: mDead = true and no anim_death at
                // all, so the draw path drops the slot this very frame.
                slot.dead = true;
            } else if slot.zombie_phase != crate::enums::ZombiePhase::PhaseZombieMowered {
                slot.zombie_phase = crate::enums::ZombiePhase::PhaseZombieDying;
            }
            // ref: PlayDeathAnim (Zombie.cpp:8944-8947) -- a pogo body drops to
            // the ground when it starts dying. DieNoLoot's early return
            // (8935-8941) keeps the altitude for DOESNT_LEAVE_BODY kills.
            if slot.zombie_type == crate::enums::ZombieType::ZombiePogo
                && !(hides_body && !falls_over)
            {
                slot.altitude = 0.0;
            }
            slot.vel_x = 0.0;
            slot.is_eating = false;
        }
        // ref: PlayDeathAnim (Zombie.cpp:8979-8987) -- the gargantuars roar
        // FOLEY_GARGANTUDEATH as they fall (an already dying body returns
        // before the rate switch, so it does not replay)
        if !already_death_phase
            && matches!(
                death_type,
                crate::enums::ZombieType::ZombieGargantuar
                    | crate::enums::ZombieType::ZombieRedeyeGargantuar
            )
        {
            self.pending_sounds.push("FOLEY_GARGANTUDEATH");
        }
        crate::level_end::drop_loot(
            self,
            zombie_index,
            self.finished_adventure,
            self.packet_upgrades,
        );
    }

    /// One zombie takes a hit from a board-level damage source (the cherry
    /// bomb's blast), and the death pipeline runs on the same tick.
    ///
    /// ref: `theZombie->TakeDamage(damage, flags)` (Board.cpp:9316)
    pub fn damage_zombie(&mut self, zombie_index: usize, damage: i32, flags: u32) {
        let events = match self.zombies.get_at_mut(zombie_index as u32) {
            Some(zombie) => zombie.take_damage(damage, ZombieDamageFlags(flags)),
            None => return,
        };
        if events.is_empty() {
            return;
        }
        // Every side effect rides the shared damage-event handler (the same one
        // the projectile impact path uses): limb / shield / balloon foleys,
        // dropped-part particles, Burned/DieWithLoot and PlayDeathAnim.
        self.handle_zombie_damage_events(zombie_index, &events, flags);
    }

    /// ref: `theZombie->TakeHelmDamage(900, 0U)` (Plant.cpp:2446) -- the
    /// wall-nut bowling ball only chews through the armour; the overflow does
    /// not reach the body.
    pub fn damage_zombie_helm(&mut self, zombie_index: usize, damage: i32) {
        let mut died = false;
        if let Some(zombie) = self.zombies.get_at_mut(zombie_index as u32) {
            let mut events = Vec::new();
            zombie.take_helm_damage(damage, crate::zombie::ZombieDamageFlags(0), &mut events);
            died = events.contains(&crate::zombie::ZombieDamageEvent::Died);
        }
        if died {
            self.on_zombie_died(zombie_index, 0);
        }
    }

    /// ref: `theZombie->TakeShieldDamage(400, 0U)` (Plant.cpp:2433)
    pub fn damage_zombie_shield(&mut self, zombie_index: usize, damage: i32) {
        let events = match self.zombies.get_at_mut(zombie_index as u32) {
            Some(zombie) => {
                let mut events = Vec::new();
                zombie.take_shield_damage(damage, crate::zombie::ZombieDamageFlags(0), &mut events);
                events
            }
            None => return,
        };
        if !events.is_empty() {
            self.handle_zombie_damage_events(zombie_index, &events, 0);
        }
    }

    /// ref: `theZombie->ApplyBurn()` (Board.cpp:9312) -- the area fire sorts
    /// the kill itself out (a 1800+ health zombie only takes a big hit), so
    /// the death pipeline is driven by the event it returns.
    pub fn apply_burn_to_zombie(&mut self, zombie_index: usize) {
        let events = match self.zombies.get_at_mut(zombie_index as u32) {
            Some(zombie) => {
                let mut events = Vec::new();
                zombie.apply_burn(&mut self.rand, &mut events);
                events
            }
            None => return,
        };
        if events.is_empty() {
            return;
        }
        // ref: ApplyBurn (Zombie.cpp:8661-8809) -- the 18 flags are the ones
        // the C++ passes to TakeDamage on the healthy-survivor branch
        // (HITS_SHIELD_AND_BODY | DOESNT_LEAVE_BODY); the event handler reads
        // them only for the Died event that branch can produce.
        self.handle_zombie_damage_events(zombie_index, &events, 18);
    }
}

/// ref: Plant::GetDamageRangeFlags (Plant.cpp:604-638) -- the damage mask a
/// plant shoots with.
///
/// The C++ returns a raw bit mask; the port returns the equivalent
/// [`DamageRangeBits`]. The default arm is 1, the `DAMAGES_GROUND` bit, which
/// is what a plain pea shoots with.
pub fn plant_damage_range_flags(
    seed_type: SeedType,
    weapon: PlantWeapon,
) -> crate::zombie::DamageRangeBits {
    use crate::enums::DamageRangeFlags as F;
    use crate::zombie::DamageRangeBits;

    let mut bits = DamageRangeBits(0);
    match seed_type {
        // ref: 609 -- the cactus shoots at the flying and the ground targets
        // with its two weapons
        SeedType::SeedCactus => {
            bits = if weapon == PlantWeapon::Secondary {
                bits.with(F::DamagesGround)
            } else {
                bits.with(F::DamagesFlying)
            }
        }
        // ref: 610-614 -- the area plants answer 127, i.e. every damage range
        // bit except DAMAGES_ONLY_MINDCONTROLLED. That last bit is not "hit
        // everything": it means the *opposite* (Zombie::EffectedByDamage
        // 8088-8098 rejects an ordinary zombie when it is set), so setting it
        // here would make the cherry bomb hit nothing at all.
        SeedType::SeedCherrybomb
        | SeedType::SeedJalapeno
        | SeedType::SeedCobcannon
        | SeedType::SeedDoomshroom => {
            for flag in F::ALL {
                if flag != F::DamagesOnlyMindcontrolled {
                    bits = bits.with(flag);
                }
            }
        }
        // ref: 615-619 -- the lobbed plants also hit the dying and the
        // off-ground zombies
        SeedType::SeedMelonpult
        | SeedType::SeedCabbagepult
        | SeedType::SeedKernelpult
        | SeedType::SeedWintermelon
        | SeedType::SeedSquash => {
            bits = bits
                .with(F::DamagesGround)
                .with(F::DamagesOffGround)
                .with(F::DamagesDying);
        }
        // ref: 620 -- the potato mine hits nearly everything
        SeedType::SeedPotatomine => {
            bits = bits
                .with(F::DamagesGround)
                .with(F::DamagesFlying)
                .with(F::DamagesSubmerged)
                .with(F::DamagesDog)
                .with(F::DamagesOffGround)
                .with(F::DamagesDying);
        }
        // ref: 623-629 -- the close-range plants hit the off-ground zombies
        SeedType::SeedPuffshroom
        | SeedType::SeedSeashroom
        | SeedType::SeedFumeshroom
        | SeedType::SeedGloomshroom
        | SeedType::SeedChomper => {
            bits = bits.with(F::DamagesGround).with(F::DamagesOffGround);
        }
        // ref: 630-631 -- the cattail also hits the flying zombies
        SeedType::SeedCattail => {
            bits = bits
                .with(F::DamagesGround)
                .with(F::DamagesFlying)
                .with(F::DamagesDying);
        }
        // ref: 632-633 -- the tangle kelp reaches into the pool
        SeedType::SeedTanglekelp => {
            bits = bits.with(F::DamagesGround).with(F::DamagesSubmerged);
        }
        // ref: 634-635 -- the giant wallnut also hits the dying zombies
        SeedType::SeedGiantWallnut => {
            bits = bits.with(F::DamagesGround).with(F::DamagesDying);
        }
        // ref: 636-637 -- the default arm returns 1, the DAMAGES_GROUND bit
        _ => bits = bits.with(F::DamagesGround),
    }
    bits
}
