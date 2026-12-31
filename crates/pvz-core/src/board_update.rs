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

/// Map the damage pipeline's drop events to particle requests.
///
/// // ref: the limb/armour drops (Zombie.cpp:3534-3581, 3821-3832, 7541-7595,
/// 7666-7715) -- every part that comes off leaves a particle one render layer
/// above the body. The C++ measures most of them from a reanimation track
/// (`GetTrackPosition("anim_cone")`, `"Zombie_outerarm_lower"`, ...); the core
/// has no reanimation, so the anchors are the body/head baseline the port
/// already draws with: the head sits at `(pos_x + 11, pos_y + 21)`
/// (Zombie.cpp:3537-3538) and the head-mounted armour a few pixels above it
/// (7673-7674). The flag, the door, the newspaper and the ladder use their own
/// offsets from the same C++ blocks.
pub fn zombie_drop_particles(
    zombie: &crate::zombie::Zombie,
    events: &[crate::zombie::ZombieDamageEvent],
) -> Vec<(
    crate::enums::ParticleEffect,
    f32,
    f32,
    i32,
    f32,
    Option<&'static str>,
)> {
    use crate::enums::ParticleEffect as E;
    use crate::zombie::ZombieDamageEvent as Ev;
    let order = zombie.render_order + 1;
    // ref: Zombie::DropHead/DropArm/DropFlag call OverrideParticleScale
    // (Zombie.cpp:3342-3348, 3382, 3583, 3831) -- the system draws at mScaleZombie.
    let drop_scale = zombie.scale_zombie;
    let head_x = zombie.pos_x + 11.0;
    let head_y = zombie.pos_y + 21.0;
    // ref: 7673-7674 -- the helmet anchors a little above the head
    let helm_x = zombie.pos_x + 14.0;
    let helm_y = zombie.pos_y + 18.0;
    let mut out = Vec::new();
    for event in events {
        match event {
            Ev::DroppedHead(kind) => {
                // ref: 3618-3630 -- the snorkel and the dolphin rider override
                // the dropped head's art with their own head image
                let image = match zombie.zombie_type {
                    crate::enums::ZombieType::ZombieSnorkel => {
                        Some("IMAGE_REANIM_ZOMBIE_SNORKLE_HEAD")
                    }
                    crate::enums::ZombieType::ZombieDolphinRider => {
                        Some("IMAGE_ZOMBIEDOLPHINRIDERHEAD")
                    }
                    crate::enums::ZombieType::ZombieDigger => {
                        Some("IMAGE_ZOMBIEDIGGERHEAD")
                    }
                    _ => None,
                };
                out.push((
                    head_particle(*kind),
                    head_x,
                    head_y,
                    order,
                    drop_scale,
                    image,
                ))
            }
            Ev::DroppedArm(flavour) => {
                // ref: 3823-3827
                let effect = match flavour {
                    crate::zombie::MoweredFlavour::Mowered => E::ParticleMoweredZombieArm,
                    crate::zombie::MoweredFlavour::Ordinary => E::ParticleZombieArm,
                };
                // ref: 3861-3863 -- the digger's dropped arm carries its own art
                let image = match zombie.zombie_type {
                    crate::enums::ZombieType::ZombieDigger => Some("IMAGE_ZOMBIEDIGGERARM"),
                    _ => None,
                };
                out.push((effect, head_x, head_y, order, drop_scale, image));
            }
            Ev::HelmDropped(helm) => {
                let effect = match helm {
                    crate::enums::HelmType::HelmtypeTrafficCone => {
                        Some(E::ParticleZombieTrafficCone)
                    }
                    crate::enums::HelmType::HelmtypePail => Some(E::ParticleZombiePail),
                    crate::enums::HelmType::HelmtypeFootball => Some(E::ParticleZombieHelmet),
                    // ref: 7697-7702 -- the digger's hard hat carries the headlight
                    crate::enums::HelmType::HelmtypeDigger => Some(E::ParticleZombieHeadlight),
                    _ => None,
                };
                if let Some(effect) = effect {
                    out.push((effect, helm_x, helm_y, order, drop_scale, None));
                }
            }
            Ev::ShieldDropped(shield) => {
                // ref: 7541-7595 -- the door and the newspaper use their own
                // track, and the ladder sits low on the body
                let anchor = match shield {
                    crate::enums::ShieldType::ShieldtypeDoor
                    | crate::enums::ShieldType::ShieldtypeNewspaper => Some((head_x, head_y)),
                    crate::enums::ShieldType::ShieldtypeLadder => {
                        Some((zombie.pos_x + 31.0, zombie.pos_y + 80.0))
                    }
                    _ => None,
                };
                let effect = match shield {
                    crate::enums::ShieldType::ShieldtypeDoor => E::ParticleZombieDoor,
                    crate::enums::ShieldType::ShieldtypeNewspaper => E::ParticleZombieNewspaper,
                    crate::enums::ShieldType::ShieldtypeLadder => E::ParticleZombieLadder,
                    _ => continue,
                };
                if let Some((x, y)) = anchor {
                    out.push((effect, x, y, order, drop_scale, None));
                }
            }
            // ref: 3377-3383 -- the flag rides the flag hand, up and forward
            Ev::DroppedFlag => out.push((
                E::ParticleZombieFlag,
                zombie.pos_x + 6.0,
                zombie.pos_y - 45.0,
                order,
                drop_scale,
                None,
            )),
            // ref: PogoBreak (Zombie.cpp:1407-1410) -- the broken stick is a
            // PARTICLE_ZOMBIE_POGO system spawned at the Zombie_pogo_stick
            // track position, 30 px below it. The track sits around (8, 65)
            // in the body reanim's coordinates; the port's pos_y is the board
            // row line, so the pogo's -46 row anchor is folded back in.
            Ev::PogoBroke => out.push((
                E::ParticleZombiePogo,
                zombie.pos_x + 8.0,
                zombie.pos_y + crate::zombie::row_y_anchor(zombie.zombie_type) + 95.0,
                order,
                drop_scale,
                None,
            )),
            Ev::ShieldHitSound
            | Ev::FlyerLanded
            | Ev::FlyerLanding
            | Ev::LimbsPop
            | Ev::Died
            | Ev::BossThresholdExplosion
            | Ev::Chilled
            | Ev::IceTrapReleased
            | Ev::DieWithLoot
            | Ev::Burned
            | Ev::Charred(_)
            | Ev::ZamboniHitSound
            | Ev::ZamboniSmoke => {}
        }
    }
    out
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
    /// The game-object and fog steps are ported; the challenge and level-end
    /// steps run from the shell, where the wave and end-of-level timers live.
    pub fn update(&mut self, scene_playing: bool) {
        // ref: LawnApp::UpdateFrames (LawnApp.cpp:1584-1588) -- every frame
        // starts by reaping the entities that marked themselves dead. The C++
        // calls ProcessDeleteQueue before the widget update; the port folds it
        // into the board tick, which is the only per-tick driver the core has.
        // Without this the slot-maps never recycle: after 1024 peas the
        // projectile array was full and every shooter silently stopped firing.
        self.process_delete_queue();

        // ref: Board::Update (Board.cpp:5700) -- mBoardUpdateCounter: ticks
        // since level start; unlike mMainCounter it also advances outside
        // SCENE_PLAYING (CutScene.cpp:1392 reads it to defer its first tick).
        self.board_update_counter = self.board_update_counter.wrapping_add(1);

        // ref: Board::UpdateGame (5651-5654) -- mMainCounter advances only in
        // SCENE_PLAYING, or while the opening film / upsell keeps the board
        // running (ShouldRunUpsellBoard, CutScene.cpp:2312-2315). A normal
        // level intro leaves the wave clock frozen.
        if scene_playing || self.should_run_upsell_board() {
            self.base.main_counter = self.base.main_counter.wrapping_add(1);
        }

        // ref: Board::Update 5703-5706 -- the zen garden's own update runs
        // every tick before the pause check (it also gates on the store box).
        if self.game_mode == crate::enums::GameMode::GamemodeChallengeZenGarden {
            crate::zen_runtime::zen_board_update(self);
        }

        // ref: Board::UpdateGame (5657) -> UpdateIce (5381-5417) -- the ice
        // sheets melt while the level is playing. The melt clock runs before
        // the lawn-freeze counter in the C++ order.
        if scene_playing {
            self.update_ice();
        }

        // ref: Board.cpp:5658-5669 -- the lawn-freeze countdown ticks only
        // while the level is playing (the intro passes false and keeps the
        // counter untouched). Reaching zero lets the pool sparkly particles
        // resume; that persistent system is view-side and not modelled here.
        if scene_playing && self.base.ice_trap_counter > 0 {
            self.base.ice_trap_counter -= 1;
        }

        // ref: Board::Update (5762-5765) -- the coin-bank counter counts down
        // every frame; the purchase dialog gate is not modelled on the board.
        if self.base.coin_bank_fade_count > 0 {
            self.base.coin_bank_fade_count -= 1;
        }

        // ref: Board.cpp:5744-5761 -- the board shake the squash's landing
        // (and other thumps) trigger: 12 ticks of a bounce curve, flipping
        // the x amount when the board RNG rolls 0, and resetting the offset
        // when it finishes. The port keeps the cutscene pan and the shake in
        // the same offset fields, like the C++ Widget::mX/mY.
        if self.base.shake_counter > 0 {
            self.base.shake_counter -= 1;
            if self.base.shake_counter == 0 {
                self.offset_x = 0;
                self.offset_y = 0;
            } else {
                if self.rand.next_bounded(3) == 0 {
                    self.base.shake_amount_x = -self.base.shake_amount_x;
                }
                self.offset_x = crate::curve::animate_curve(
                    12,
                    0,
                    self.base.shake_counter,
                    0,
                    self.base.shake_amount_x,
                    crate::enums::PvzpCurves::CurveBounce,
                );
                self.offset_y = crate::curve::animate_curve(
                    12,
                    0,
                    self.base.shake_counter,
                    0,
                    self.base.shake_amount_y,
                    crate::enums::PvzpCurves::CurveBounce,
                );
            }
        }

        // ref: 9250-9270 -- UpdateGridItems: the grid items tick first
        // ref: Board::Update (5771) -- mEffectCounter++: the shared effect
        // clock. Challenge::DrawRain reads it for the rain sheet's scroll
        // phase, so it has to advance every board tick (the port has no
        // mTimeStopCounter early return here).
        self.base.effect_counter = self.base.effect_counter.wrapping_add(1);
        self.update_grid_items(scene_playing);

        // ref: 4953-5001 -- UpdateGameObjects: the six entity arrays
        self.update_plants();
        self.update_zombies(scene_playing);
        self.update_projectiles();
        self.update_coins(scene_playing);
        self.update_lawn_mowers(scene_playing);

        // ref: Board::UpdateGame (5634-5649) -- the fog drift runs after the
        // entities and before the blow-back counter ticks down (the C++ reads
        // the countdown before the decrement at 5671-5674). The port's
        // `scene_playing` flag is false exactly on SCENE_LEVEL_INTRO, which is
        // the branch the C++ tests for.
        self.update_fog_offset(!scene_playing);

        // ref: Board::UpdateGame (5671-5674) -- the fog's blow-back counter
        // ticks while the level is playing (the blower sets it to 4000).
        if scene_playing && self.base.fog_blown_countdown > 0 {
            self.base.fog_blown_countdown -= 1;
        }

        // ref: Board::Update (5786) -- UpdateFog runs after UpdateGame.
        self.update_fog();
    }

    /// ref: Board::ProcessDeleteQueue (Board.cpp:8489-8547) -- free every
    /// dead plant, zombie, projectile, coin, mower and grid item.
    ///
    /// The C++ walks each DataArray once and frees what has `mDead` set. This
    /// is the only place those slots return to the free list, so skipping it
    /// lets the arrays fill up: the projectile pool (1024) was the first to
    /// run out, which is why every peashooter went silent after the first flag
    /// wave or so -- roughly a thousand peas into the level.
    pub fn process_delete_queue(&mut self) {
        let dead_plants: Vec<_> = self
            .plants
            .iter()
            .filter(|(_, p)| p.dead)
            .map(|(id, _)| id)
            .collect();
        for id in dead_plants {
            self.plants.free(id);
        }
        let dead_zombies: Vec<_> = self
            .zombies
            .iter()
            .filter(|(_, z)| z.dead)
            .map(|(id, _)| id)
            .collect();
        for id in dead_zombies {
            self.zombies.free(id);
        }
        let dead_projectiles: Vec<_> = self
            .projectiles
            .iter()
            .filter(|(_, p)| p.dead)
            .map(|(id, _)| id)
            .collect();
        for id in dead_projectiles {
            self.projectiles.free(id);
        }
        let dead_coins: Vec<_> = self
            .coins
            .iter()
            .filter(|(_, c)| c.dead)
            .map(|(id, _)| id)
            .collect();
        for id in dead_coins {
            self.coins.free(id);
        }
        let dead_mowers: Vec<_> = self
            .lawn_mowers
            .iter()
            .filter(|(_, m)| m.dead)
            .map(|(id, _)| id)
            .collect();
        for id in dead_mowers {
            self.lawn_mowers.free(id);
        }
        let dead_grid_items: Vec<_> = self
            .grid_items
            .iter()
            .filter(|(_, g)| g.dead)
            .map(|(id, _)| id)
            .collect();
        for id in dead_grid_items {
            self.grid_items.free(id);
        }
    }

    /// ref: UpdateGridItems (Board.cpp:9250-9274)
    fn update_grid_items(&mut self, scene_playing: bool) {
        for index in 0..self.grid_items.max_used_count() {
            let Some(mut item) = self.grid_items.get_at(index).cloned() else {
                continue;
            };
            if item.dead {
                continue;
            }
            // ref: 9256-9259 -- once the intro turns the gravestones on, every
            // one of them grows out of the ground: the counter climbs from the
            // negative spawn value up to 100 (DrawGraveStone draws nothing
            // while it is <= 0, and SpawnZombiesFromGraves needs 100).
            if self.base.enable_gravestones
                && item.grid_item_type == crate::enums::GridItemType::GriditemGravestone
                && item.grid_item_counter < 100
            {
                item.grid_item_counter += 1;
            }
            // ref: Board::UpdateGridItems (Board.cpp:9261-9271) -- a crater's
            // counter ticks only while the level is playing; at zero the item
            // is removed (GridItemDie).
            if item.grid_item_type == crate::enums::GridItemType::GriditemCrater && scene_playing {
                if item.grid_item_counter > 0 {
                    item.grid_item_counter -= 1;
                }
                if item.grid_item_counter == 0 {
                    item.dead = true;
                }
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

    /// ref: Board::UpdateIce (Board.cpp:5381-5417) -- every row's zamboni ice
    /// counts its melt timer down; when it hits zero the sheet is gone (the
    /// front resets to BOARD_ICE_START). The ice-sparkle particle the C++
    /// moves along the front and fades with clamp(timer / 10, 0, 255) is
    /// view-side in the port; the sheet itself is drawn from these two fields.
    fn update_ice(&mut self) {
        for row in 0..self.base.ice_timer.len() {
            if self.base.ice_timer[row] == 0 {
                continue;
            }
            self.base.ice_timer[row] -= 1;
            if self.base.ice_timer[row] == 0 {
                self.base.ice_min_x[row] = crate::constants::BOARD_ICE_START;
            }
        }
    }

    /// ref: the zombie loop of UpdateGameObjects (Board.cpp:4962-4967)
    fn update_zombies(&mut self, scene_playing: bool) {
        for index in 0..self.zombies.max_used_count() {
            let Some(mut zombie) = self.zombies.get_at(index).cloned() else {
                continue;
            };
            if zombie.dead {
                continue;
            }
            // ref: Zombie::Update (4309-4322) -- doUpdate is true in
            // SCENE_PLAYING, for an off-board zombie (the intro props) and for
            // the winner walk. Everything else stands still for the intro: the
            // film's garden and the street preview do not move.
            let winner = zombie.from_wave == crate::level_end::ZOMBIE_WAVE_WINNER;
            if !scene_playing && zombie.is_on_board() && !winner {
                continue;
            }
            zombie.update(self, index as usize);
            // ref: Zombie.cpp:4507-4514 -- UpdateActions runs the dancer branches
            // inside UpdatePlaying; the core keeps the board-owned half here
            // because the summon writes new zombies into the board. Only a
            // live zombie runs UpdatePlaying (the burned/mowed/dying phases
            // take their own branches in `Zombie::update`), so the dying
            // zombie's phase must not be turned back into a dance pose.
            if zombie.is_on_board()
                && !matches!(
                    zombie.zombie_phase,
                    crate::enums::ZombiePhase::PhaseZombieDying
                        | crate::enums::ZombiePhase::PhaseZombieBurned
                        | crate::enums::ZombiePhase::PhaseZombieMowered
                )
            {
                match zombie.zombie_type {
                    crate::enums::ZombieType::ZombieDancer => {
                        crate::gameplay::update_zombie_dancer(self, index as usize, &mut zombie);
                    }
                    crate::enums::ZombieType::ZombieBackupDancer => {
                        crate::gameplay::update_zombie_backup_dancer(self, &mut zombie);
                    }
                    _ => {}
                }
            }
            // ref: Zombie::UpdateBurn (Zombie.cpp:4295-4302) -- the 300-tick
            // countdown ends in DieWithLoot. The zombie's own update only
            // ticks the counter; the board runs the death pipeline so the
            // award / loot resolve with the board context.
            let burned_out = zombie.zombie_phase == crate::enums::ZombiePhase::PhaseZombieBurned
                && zombie.phase_counter == 0;
            if let Some(slot) = self.zombies.get_at_mut(index) {
                *slot = zombie;
            }
            // ref: Zombie::UpdateZombieJackInTheBox (Zombie.cpp:2052-2076) --
            // the explosion latches mDead and DieNoLoot; the award half runs
            // here after the clone went back into its slot.
            let jack_exploded = self.zombies.get_at(index).is_some_and(|z| {
                z.zombie_type == crate::enums::ZombieType::ZombieJackInTheBox
                    && z.dead
                    && !z.dropped_loot
                    && z.zombie_phase == crate::enums::ZombiePhase::PhaseJackInTheBoxPopping
                    && z.phase_counter <= 0
            });
            if jack_exploded {
                crate::level_end::die_no_loot(self, index as usize, self.finished_adventure);
            }
            if burned_out {
                self.die_with_loot(index as usize);
            }
            // ref: UpdateDeath (Zombie.cpp:9251-9269) -- the flat-tyred
            // zamboni's 280-tick wheelie ends in the explosion (the second
            // particle when the long wheelie2 track was picked) and DieWithLoot.
            let zamboni_exploded = self.zombies.get_at(index).is_some_and(|z| {
                z.zombie_type == crate::enums::ZombieType::ZombieZamboni
                    && z.flat_tires
                    && !z.dead
                    && z.zombie_phase == crate::enums::ZombiePhase::PhaseZombieDying
                    && z.phase_counter == 0
            });
            if zamboni_exploded {
                if let Some(z) = self.zombies.get_at(index).cloned() {
                    let effect = if z.zamboni_wheelie2 {
                        crate::enums::ParticleEffect::ParticleZamboniExplosion2
                    } else {
                        crate::enums::ParticleEffect::ParticleZamboniExplosion
                    };
                    self.add_particle(
                        effect,
                        z.pos_x + 80.0,
                        z.pos_y + 60.0,
                        z.render_order + 1,
                    );
                    self.pending_sounds.push("FOLEY_EXPLOSION");
                    self.zombie_drop_loot_and_die(index as usize);
                }
            }
            // ref: UpdatePlaying (Zombie.cpp:4657-4685) -- a zamboni below 200
            // body health is coming apart: on one tick in five it takes a
            // small self-damage hit (3, flags 9 = bypasses shield + no flash).
            // The C++ runs this inside UpdatePlaying for every headless zombie
            // too; the port's head-loss model collapses that to Died at the
            // damage threshold, so only the zamboni low-health half is added.
            let zamboni_low = self.zombies.get_at(index).is_some_and(|z| {
                z.zombie_type == crate::enums::ZombieType::ZombieZamboni
                    && !z.dead
                    && !z.is_dead_or_dying()
                    && z.body_health > 0
                    && z.body_health < 200
                    && z.from_wave != crate::level_end::ZOMBIE_WAVE_WINNER
            });
            if zamboni_low && self.rand.next_bounded(5) == 0 {
                // ref: 4670-4678 -- 1 damage for a small body, 3 once the
                // body's max health is 500 or more (1350 for a zamboni, 337
                // in Little Trouble -> 1)
                let a_damage = if self
                    .zombies
                    .get_at(index)
                    .is_some_and(|z| z.body_max_health >= 500)
                {
                    3
                } else {
                    1
                };
                self.damage_zombie(index as usize, a_damage, 9);
            }
            // ref: Zombie.cpp:1967-1970 -- a headless snorkel still in the pool
            // takes the death blow; it needs the slot index this loop owns
            if self.zombies.get_at(index).is_some_and(|zombie| {
                zombie.zombie_type == crate::enums::ZombieType::ZombieSnorkel
                    && zombie.zombie_phase == crate::enums::ZombiePhase::PhaseSnorkelWalkingInPool
                    && !zombie.has_head
            }) {
                self.damage_zombie(index as usize, 1800, 9);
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
            // ref: mAttachmentID -- the coin's own handle, so the bounce arrow
            // it spawns can be detached when the coin is collected
            coin.attachment_id = index + 1;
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
        use crate::zombie::ZombieDamageFlags;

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
        // ref: the trauma pipeline -- zombie_drop_particles turns the limb and
        // armour drops (Zombie.cpp:3534-3581, 3821-3832, 7541-7595,
        // 7666-7715) into particles one render layer above the body; the shared
        // handler also covers the first-chill foley (ApplyChill 7526) and the
        // freeze's death pipeline (TakeBodyDamage 7962-7967).
        self.handle_zombie_damage_events(impact.zombie_index, &events, flags.0);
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
