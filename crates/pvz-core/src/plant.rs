//! Plant runtime: state enum, shooter targeting/production logic.
//!
//! Clean-room translation of `src/Lawn/Plant.h` (`PlantState` 49-100) and the
//! behavior cores of `src/Lawn/Plant.cpp`: `FindTargetZombie` (4770-4905),
//! `FindTargetAndFire` counters (732-818), `UpdateShooter` (945-997),
//! `UpdateProductionPlant` (1004-1074), `UpdateSunShroom` (1076-1102),
//! `GetPlantRect`/`GetPlantAttackRect` (5137-5190),
//! `DistanceToClosestZombie` (4907-4929). Reanimation and particle effects
//! are view hooks.

use crate::curve::{animate_curve, animate_curve_f32_time};
use crate::enums::{
    CoinMotion, CoinType, GameMode, HelmType, MagnetItemType, ProjectileType, PvzpCurves, SeedType,
    ShieldType, ZombieHeight, ZombiePhase, ZombieType,
};
use crate::plant_table::{plant_def, PlantSubClass, PlantWeapon};
use crate::rect::Rect;

/// ref: enum PlantState (Plant.h:49-100)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum PlantState {
    Notready = 0,
    Ready,
    DoingSpecial,
    SquashLook,
    SquashPreLaunch,
    SquashRising,
    SquashFalling,
    SquashDoneFalling,
    GravebusterLanding,
    GravebusterEating,
    ChomperBiting,
    ChomperBitingGotOne,
    ChomperBitingMissed,
    ChomperDigesting,
    ChomperSwallowing,
    PotatoRising,
    PotatoArmed,
    PotatoMashed,
    SpikeweedAttacking,
    SpikeweedAttacking2,
    ScaredyshroomLowering,
    ScaredyshroomScared,
    ScaredyshroomRaising,
    SunshroomSmall,
    SunshroomGrowing,
    SunshroomBig,
    MagnetshroomSucking,
    MagnetshroomCharging,
    BowlingUp,
    BowlingDown,
    CactusLow,
    CactusRising,
    CactusHigh,
    CactusLowering,
    TanglekelpGrabbing,
    CobcannonArming,
    CobcannonLoading,
    CobcannonReady,
    CobcannonFiring,
    KernelpultButter,
    UmbrellaTriggered,
    UmbrellaReflecting,
    ImitaterMorphing,
    ZenGardenWatered,
    ZenGardenNeedy,
    ZenGardenHappy,
    MarigoldEnding,
    FlowerpotInvulnerable,
    LilypadInvulnerable,
}

impl PlantState {
    /// Every `PlantState` in discriminant order (`ref: enum PlantState,
    /// Plant.h:49-100`). The save format stores the state as an `i32`, so the
    /// loader needs the table to map a wire value back to a variant.
    pub const ALL: [PlantState; 49] = [
        PlantState::Notready,
        PlantState::Ready,
        PlantState::DoingSpecial,
        PlantState::SquashLook,
        PlantState::SquashPreLaunch,
        PlantState::SquashRising,
        PlantState::SquashFalling,
        PlantState::SquashDoneFalling,
        PlantState::GravebusterLanding,
        PlantState::GravebusterEating,
        PlantState::ChomperBiting,
        PlantState::ChomperBitingGotOne,
        PlantState::ChomperBitingMissed,
        PlantState::ChomperDigesting,
        PlantState::ChomperSwallowing,
        PlantState::PotatoRising,
        PlantState::PotatoArmed,
        PlantState::PotatoMashed,
        PlantState::SpikeweedAttacking,
        PlantState::SpikeweedAttacking2,
        PlantState::ScaredyshroomLowering,
        PlantState::ScaredyshroomScared,
        PlantState::ScaredyshroomRaising,
        PlantState::SunshroomSmall,
        PlantState::SunshroomGrowing,
        PlantState::SunshroomBig,
        PlantState::MagnetshroomSucking,
        PlantState::MagnetshroomCharging,
        PlantState::BowlingUp,
        PlantState::BowlingDown,
        PlantState::CactusLow,
        PlantState::CactusRising,
        PlantState::CactusHigh,
        PlantState::CactusLowering,
        PlantState::TanglekelpGrabbing,
        PlantState::CobcannonArming,
        PlantState::CobcannonLoading,
        PlantState::CobcannonReady,
        PlantState::CobcannonFiring,
        PlantState::KernelpultButter,
        PlantState::UmbrellaTriggered,
        PlantState::UmbrellaReflecting,
        PlantState::ImitaterMorphing,
        PlantState::ZenGardenWatered,
        PlantState::ZenGardenNeedy,
        PlantState::ZenGardenHappy,
        PlantState::MarigoldEnding,
        PlantState::FlowerpotInvulnerable,
        PlantState::LilypadInvulnerable,
    ];

    /// ref: the `SyncEnum32(mState)` read half -- an unknown value (a save from
    /// a newer build) falls back to NOTREADY, which draws the idle pose.
    pub fn from_i32(value: i32) -> PlantState {
        usize::try_from(value)
            .ok()
            .and_then(|index| Self::ALL.get(index).copied())
            .unwrap_or(PlantState::Notready)
    }
}

/// ref: the `SyncEnum32(mState)` read half -- see [`PlantState::from_i32`].
pub fn plant_state_from_i32(value: i32) -> PlantState {
    PlantState::from_i32(value)
}
/// Zombie probe for plant targeting.
/// ref: the field reads in FindTargetZombie / DistanceToClosestZombie
#[derive(Debug, Clone, Copy)]
pub struct PlantTargetZombie {
    pub index: usize,
    pub x: i32,
    pub row: i32,
    pub zombie_type: ZombieType,
    pub phase: ZombiePhase,
    pub has_head: bool,
    pub is_tangle_kelp_target: bool,
    pub is_eating: bool,
    pub in_pool: bool,
    pub is_flying: bool,
    pub target_col: i32,
    pub effected_by_damage: bool,
    pub rect: Rect,
    /// ref: mHelmType -- the bowling ball breaks the pail / cone with a 900
    /// helm hit (Plant.cpp:2435-2447)
    pub helm_type: HelmType,
    /// ref: mShieldType -- a shield takes 400, and a door 1800 (2427-2434)
    pub shield_type: ShieldType,
    /// ref: IsImmobilizied (Zombie.cpp:6584-6587) -- ice-trapped or buttered.
    /// The chomper still eats an immobilized zombie; a bouncing pogo or a
    /// pole-vaulter mid-vault is only *missed* when it is free to move
    /// (Plant.cpp:1784-1791).
    pub is_immobilized: bool,
    /// ref: mOnHighGround -- Plant::DoRowAreaDamage (Plant.cpp:691) only
    /// hits zombies that share the plant's high-ground state.
    pub on_high_ground: bool,
    /// ref: IsWalkingBackwards (Zombie.cpp:5074-5102) -- the squash target
    /// check lets a backtracking zombie pass even when its left edge is left
    /// of the plant.
    pub walking_backwards: bool,
    /// ref: IsBobsledTeamWithSled (Zombie.cpp:7068) -- a bobsled team with
    /// its sled is skipped by FindSquashTarget.
    pub bobsled_with_sled: bool,
    /// ref: mMindControlled -- the scaredy shroom ignores a hypnotized zombie
    /// (Plant.cpp:1326).
    pub mind_controlled: bool,
    /// ref: Zombie::IsDeadOrDying() -- the scaredy shroom ignores a dying
    /// zombie (Plant.cpp:1326, 2076).
    pub dead_or_dying: bool,
    /// ref: mHasObject -- the pogo stick / pickaxe the magnet shroom has to
    /// see before it will pull (Plant.cpp:2087-2088).
    pub has_object: bool,
    /// ref: mZombieHeight -- the magnet shroom only targets
    /// HEIGHT_ZOMBIE_NORMAL zombies (Plant.cpp:2073).
    pub zombie_height: ZombieHeight,
}

/// One projectile as `Plant::UpdateTorchwood` sees it.
///
/// // ref: the `mBoard->mProjectiles` loop (Plant.cpp:1381-1401) -- the plant
/// reads each live projectile's row, type and `GetProjectileRect`, then asks
/// the board to run `ConvertToFireball` / `ConvertToPea` on the matching
/// slot. The board owns the projectile array, so the snapshot only carries
/// what the reach test needs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlantProjectileRef {
    /// DataArray slot index used to write the conversion back.
    pub index: usize,
    pub row: i32,
    pub projectile_type: ProjectileType,
    pub dead: bool,
    /// ref: Projectile::GetProjectileRect (Projectile.cpp:1167-1195)
    pub rect: Rect,
}

/// Board view for plant behavior.
pub trait PlantBoard {
    fn zombies(&self) -> Vec<PlantTargetZombie>;
    /// Whether a zombie can be hit by this plant.
    ///
    /// The C++ answers this per plant: `Plant::GetDamageRangeFlags`
    /// (Plant.cpp:604-638) gives the plant's damage mask and
    /// `Zombie::EffectedByDamage` (Zombie.cpp:8081-8174) compares the zombie
    /// against it. The mask is a property of the *plant*, so the board asks
    /// the zombie with the plant in hand.
    ///
    /// ref: Plant::FindTargetZombie (Plant.cpp:4800-4884)
    fn zombie_effects_damage(&self, zombie_index: usize, seed_type: SeedType) -> bool;
    /// ref: Plant::FindTargetZombie -- the C++ asks
    /// `GetDamageRangeFlags(thePlantWeapon)`, which differs per weapon for
    /// the cactus (primary hits flying, secondary the ground).
    fn zombie_effects_damage_weapon(
        &self,
        zombie_index: usize,
        seed_type: SeedType,
        _weapon: PlantWeapon,
    ) -> bool {
        self.zombie_effects_damage(zombie_index, seed_type)
    }
    /// ref: Plant::IsOnHighGround (Plant.cpp:641-644) -- the square the plant
    /// stands on is GRIDSQUARE_HIGH_GROUND.
    fn is_high_ground_square(&self, plant_col: i32, row: i32) -> bool;
    fn game_mode(&self) -> GameMode;
    /// ref: mBoard->HasLevelAwardDropped()
    fn level_award_dropped(&self) -> bool;
    /// ref: mBoard->mCurrentWave == mBoard->mNumWaves
    fn is_final_wave(&self) -> bool;
    /// ref: mChallenge->mChallengeState != LAST_STAND_ONSLAUGHT
    fn last_stand_onslaught(&self) -> bool;
    /// ref: mBoard->AddCoin(...) — sun/coin spawn (RNG via the board MTRand).
    ///
    /// `motion` is the `CoinMotion` the C++ `UpdateProductionPlant`
    /// (Plant.cpp:1037-1060) passes per seed: a sunflower's sun pops out of
    /// the plant (`COIN_MOTION_FROM_PLANT`), a marigold's coin hops
    /// (`COIN_MOTION_COIN`). The motion decides the launch velocity, the
    /// landing row and the grow-in scale, so a plant coin spawned with the
    /// sky motion simply drops on the spot.
    fn add_coin(&mut self, x: i32, y: i32, coin_type: CoinType, motion: CoinMotion);
    /// ref: mBoard->AddProjectile(...) — the projectile spawn
    ///
    /// The C++ `Plant::Fire` (Plant.cpp:4476-4766) creates the projectile
    /// through the board; the port keeps that split so the plant logic does
    /// not have to own the projectile array.
    fn add_projectile(&mut self, projectile: crate::projectile::Projectile);
    /// Live projectiles in the board's own slot order.
    ///
    /// // ref: the `mBoard->mProjectiles` scan in `Plant::UpdateTorchwood`
    /// (Plant.cpp:1381-1401). A plant that does not look at projectiles
    /// (every plant but the torchwood) keeps the empty default.
    fn projectiles(&self) -> Vec<PlantProjectileRef> {
        Vec::new()
    }
    /// ref: `aProjectile->ConvertToFireball(mPlantCol)` (Plant.cpp:1393) --
    /// a pea passing over this torchwood becomes a fireball.
    fn convert_projectile_to_fireball(&mut self, _index: usize, _grid_x: i32) {}
    /// ref: `aProjectile->ConvertToPea(mPlantCol)` (Plant.cpp:1397) -- a snow
    /// pea passing over this torchwood loses its chill.
    fn convert_projectile_to_pea(&mut self, _index: usize, _grid_x: i32) {}
    /// Queue one `AddPvzpParticle` for the shell.
    ///
    /// // ref: `Plant::Fire`'s muzzle puffs (Plant.cpp:4662-4676) and the
    /// explosions in `DoSpecial` (2412, 4366, 4381). The core owns the
    /// decision and the position; the shell owns the effect definitions.
    fn add_particle(
        &mut self,
        effect: crate::enums::ParticleEffect,
        x: f32,
        y: f32,
        render_order: i32,
    );
    /// ref: `mApp->RemoveParticle(mParticleID)` (Plant.cpp:2310) -- the shell
    /// owns the live system; the board queues its death by the attachment the
    /// plant was spawned with. The default is a no-op for test boards.
    fn detach_particle_type(
        &mut self,
        _attachment: u32,
        _effect: crate::enums::ParticleEffect,
    ) {
    }
    /// ref: `Plant::IceZombies` (Plant.cpp:4203-4214) -- the ice-shroom freezes
    /// every live zombie and starts the trap counter.
    fn ice_zombies(&mut self);
    /// ref: Sexy::Rand — the board's deterministic MTRand
    fn rand(&mut self, range: i32) -> i32;
    /// ref: RandRangeInt (derived from the same MTRand)
    fn rand_range_i32(&mut self, min: i32, max: i32) -> i32;
    /// ref: RandRangeFloat (PvzpCommon.cpp:387-391) -- `Rand(max - min) + min`.
    /// The plant layer uses it for the scaredy shroom's grow rate and the
    /// magnet shroom's item scatter offsets.
    fn rand_range_f32(&mut self, min: f32, _max: f32) -> f32 {
        min
    }
    /// ref: mApp->IsIZombieLevel()
    fn is_izombie_level(&self) -> bool;
    /// ref: mApp->IsWallnutBowlingLevel()
    fn is_wallnut_bowling(&self) -> bool;
    /// ref: GAMEMODE_CHALLENGE_PORTAL_COMBAT active
    fn portal_combat(&self) -> bool;
    /// ref: mBoard->mChallenge->CanTargetZombieWithPortals
    fn portal_can_target(&self, plant_col: i32, zombie_index: usize) -> bool;
    /// ref: mBoard->GetFlowerPotAt(mPlantCol, mRow) (Board.cpp:2125-2137) --
    /// a plant growing in a flower pot sits 5 px higher, so `Plant::Fire`
    /// (Plant.cpp:4657-4660) lifts the muzzle with it.
    fn flower_pot_at(&self, plant_col: i32, row: i32) -> bool;

    /// ref: Plant::Die (Plant.cpp:4954-4963) -- the board half of the dying
    /// plant's last step: when a flower pot is the only plant left on the
    /// square, its body animation resumes at a fresh `RandRangeFloat(10, 15)`
    /// rate. The default is a no-op for the headless test boards.
    fn plant_died(&mut self, _plant: &Plant) {}

    /// ref: mBoard->GetGraveStoneAt(mPlantCol, mRow) -- the grave the grave
    /// buster is chewing on (Plant.cpp:1118). Returns whether a live grave is
    /// still there.
    fn grave_stone_at(&self, grid_x: i32, grid_y: i32) -> bool;

    /// ref: Board::PixelToGridXKeepOnBoard (Board.cpp:8800-8804) -- the column
    /// the squash's target x falls in.
    fn pixel_to_grid_x_keep_on_board(&self, _x: i32, _y: i32) -> i32 {
        0
    }
    /// ref: Board::PixelToGridYKeepOnBoard (Board.cpp:8840-8844) -- the row
    /// the cob cannon's target y falls in.
    fn pixel_to_grid_y_keep_on_board(&self, _x: i32, _y: i32) -> i32 {
        0
    }
    /// ref: Board::GridToPixelX (Board.cpp:8846-8861) -- the squash's origin
    /// column for the rising curve.
    fn grid_to_pixel_x(&self, grid_x: i32, _grid_y: i32) -> i32 {
        grid_x * 80 + crate::constants::LAWN_XMIN
    }
    /// ref: Board::GridToPixelY (Board.cpp:8879-8922) -- the squash's origin
    /// row baseline and landing y.
    fn grid_to_pixel_y(&self, _grid_x: i32, grid_y: i32) -> i32 {
        grid_y * 100 + crate::constants::LAWN_YMIN
    }
    /// ref: Board::IsPoolSquare -- a squash landing in the pool drowns.
    fn is_pool_square(&self, _grid_x: i32, _row: i32) -> bool {
        false
    }
    /// ref: Board::ShakeBoard (Board.cpp:9428-9433) -- the landing thump.
    fn shake_board(&mut self, _amount_x: i32, _amount_y: i32) {}
    /// ref: Board::StageHasRoof -- the dust anchor is 69 on the roof, 80 on
    /// the lawn (Plant.cpp:1568).
    fn stage_has_roof(&self) -> bool {
        false
    }
    /// ref: mApp->AddReanimation(..., REANIM_SPLASH) -- the squash's pool
    /// landing and the tangle kelp's final splash. The core records the
    /// request; the shell owns the live reanimation.
    fn add_splash_reanim(
        &mut self,
        _x: f32,
        _y: f32,
        _render_order: i32,
        _scale_x: f32,
        _scale_y: f32,
    ) {
    }
    /// ref: Zombie::ZombieTargetLeadX (Zombie.cpp:3932-3952) -- where the
    /// zombie's center will be in `time` seconds. The default is the current
    /// rect center; the board overrides it with the live zombie.
    fn zombie_target_lead_x(&self, zombie_index: usize, _time: f32) -> f32 {
        self.zombies()
            .into_iter()
            .find(|z| z.index == zombie_index)
            .map(|z| z.rect.x as f32 + z.rect.width as f32 / 2.0)
            .unwrap_or(0.0)
    }
    /// ref: aGraveStone->GridItemDie(); mBoard->mGravesCleared++ -- the grave
    /// buster finishes its meal (Plant.cpp:1118-1123). Returns true when a
    /// grave was actually destroyed.
    fn kill_grave_stone_at(&mut self, grid_x: i32, grid_y: i32) -> bool;
    /// ref: Plant::Squish (Plant.cpp:2349-2353) -- GetLadderAt -> GridItemDie:
    /// the ladder on a squished plant's square dies with it.
    fn remove_ladder_at(&mut self, _grid_x: i32, _grid_y: i32) {}
    /// ref: mBoard->DropLootPiece(mX + 40, mY, 12) -- the coin roll a dying
    /// grave buster makes (Plant.cpp:1127).
    fn drop_loot_piece(&mut self, x: i32, y: i32, drop_factor: i32);

    /// ref: `Plant::KillAllPlantsNearDoom` (Plant.cpp:4278-4289) -- the doom
    /// shroom blast kills every plant sharing its own square.
    fn kill_all_plants_near_doom(&mut self, plant_col: i32, row: i32);

    /// ref: `mBoard->AddACrater(mPlantCol, mRow)->mGridItemCounter = 18000`
    /// (Plant.cpp:4330) -- the doom shroom leaves a crater on its square.
    fn add_a_crater(&mut self, grid_x: i32, grid_y: i32, counter: i32);

    /// ref: mBoard->KillAllZombiesInRadius (Board.cpp:9292-9340) -- an area
    /// plant hands its blast to the board, which owns the zombie array and
    /// the damage-range test. Returns how many zombies the blast caught (the
    /// cherry bomb's Explodonator achievement counts on it).
    // the C++ call site passes all six values positionally; keeping the same
    // shape here is clearer than packing them into a struct for one caller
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
    ) -> i32;

    /// ref: mBoard->BurnRow via `Plant::BurnRow` (4226-4256) -- the jalapeno
    /// burns everything standing in its row.
    fn burn_row(&mut self, row: i32, seed_type: SeedType);

    /// ref: mApp->PlayFoley(...) -- the board cannot play a sound itself, so
    /// the entity queues the id and the shell plays it after the tick.
    fn queue_sound(&mut self, sound: &'static str);

    /// ref: Board::RowCanHaveZombies (Board.cpp:5808-5814) -- a row the lawn
    /// treats as dirt cannot hold zombies. The threepeater uses it to decide
    /// whether the rows above and below it need a head animation.
    fn row_can_have_zombies(&self, row: i32) -> bool {
        (0..crate::board::MAX_GRID_SIZE_Y as i32).contains(&row)
    }

    /// ref: Plant::BlowAwayFliers (Plant.cpp:4258-4276) -- the blover sets
    /// every airborne balloon zombie's mBlowingAway, plays SOUND_BLOVER and
    /// starts the fog's 4000-tick blow-back.
    fn blow_away_fliers(&mut self) {}

    /// ref: Plant::ImitaterMorph (Plant.cpp:4406-4434) -- the imitater dies,
    /// and the board adds the real plant on its square with the washed-out
    /// filter applied (the filter is view-side).
    fn imitater_morph(&mut self, _grid_x: i32, _grid_y: i32, _imitater_type: SeedType) {}

    /// ref: Plant.cpp:4389-4393 -- `GetTopPlantAt(...TOPPLANT_ONLY_NORMAL_POSITION)`
    /// and, when that plant is asleep, `aPlant->mWakeUpCounter = 100`.
    fn wake_sleeping_plant_at(&mut self, _grid_x: i32, _grid_y: i32) {}

    // =================================================================
    // Magnet shroom / gold magnet (Plant::UpdateMagnetShroom, 2007-2158)
    // =================================================================

    /// ref: Plant::MagnetShroomAttactItem (Plant.cpp:1857-1969) -- strips the
    /// zombie's metal item and returns which MagnetItemType the plant keeps.
    /// The view-side track hiding / StartWalkAnim stay with the shell; the
    /// logic state (helm/shield cleared, pogo/stomp/digger phases) is the
    /// board's.
    fn magnet_take_zombie_item(&mut self, _zombie_index: usize) -> Option<MagnetItemType> {
        None
    }

    /// ref: Plant::UpdateMagnetShroom (2120-2156) -- the closest ladder grid
    /// item within two squares is destroyed; returns its pixel anchor
    /// (GridToPixelX + 40, GridToPixelY).
    fn magnet_take_ladder(&mut self, _plant_col: i32, _row: i32) -> Option<(f32, f32)> {
        None
    }

    /// ref: Plant::FindGoldMagnetTarget (2160-2181) + `aCoin->Die()` in
    /// GoldMagnetFindTargets (2214) -- consumes the closest eligible coin
    /// (money, not FROM_PRESENT, not being collected, age >= 50) and returns
    /// its type and position. `plant_center_x/y` is the plant's rect centre.
    fn gold_magnet_take_coin(
        &mut self,
        _plant_center_x: i32,
        _plant_center_y: i32,
    ) -> Option<(CoinType, f32, f32)> {
        None
    }

    /// ref: Plant::FindGoldMagnetTarget without consuming -- the "is there
    /// anything to pull" test of UpdateGoldMagnetShroom (2300).
    fn gold_magnet_has_target(&self, _plant_center_x: i32, _plant_center_y: i32) -> bool {
        false
    }

    /// ref: Plant::UpdateGoldMagnetShroom (2260-2265) -- AddCoins + the
    /// mCoinsCollected counter + FOLEY_COIN when a pulled coin arrives.
    fn magnet_collect_coin(&mut self, _coin_type: CoinType) {}

    /// ref: Plant::IsAGoldMagnetAboutToSuck (2218-2235) -- whether another
    /// gold magnet (not the one at plant_col,row) is in the first half of its
    /// attract animation.
    fn another_gold_magnet_about_to_suck(&self, _plant_col: i32, _row: i32) -> bool {
        false
    }

    /// ref: mBoard->ShowCoinBank() (Board.cpp:4643-4646) -- 1000 ticks.
    fn show_coin_bank(&mut self, _duration: i32) {}

    /// ref: theZombie->DieWithLoot() (Zombie.cpp:7320-7324) -- the chomper's
    /// meal vanishes on the spot: no death animation, but the kill still
    /// counts for the level award and drops its loot.
    fn die_with_loot(&mut self, zombie_index: usize);

    /// ref: Zombie::PoolSplash(false) (Zombie.cpp:6897-6918) -- the tangle
    /// kelp's grab splashes the water under its target.
    fn zombie_pool_splash(&mut self, _zombie_index: usize) {}

    /// ref: Zombie::DragUnder (Zombie.cpp:3072-3077) -- the tangle kelp's
    /// victim stops eating and sinks under the water.
    fn drag_zombie_under(&mut self, _zombie_index: usize) {}

    // =================================================================
    // Wall-nut bowling (Plant::UpdateBowling, Plant.cpp:2361-2511)
    // =================================================================

    /// ref: `GridToPixelY(0, row)` -- the y a plant on this row rests at. The
    /// roll only re-aims once the ball has settled back onto a row's baseline.
    fn ground_pixel_y(&self, row: i32) -> i32;
    /// ref: `theZombie->TakeDamage(1800, 0U)` (2425-2451)
    fn damage_zombie(&mut self, zombie_index: usize, damage: i32);
    /// ref: Zombie::TakeDamage(damage, flags) as called by
    /// Plant::DoRowAreaDamage (Plant.cpp:712). `flags` is the
    /// `1 << DamageFlags` bit mask; the fume and gloom shrooms pass 2
    /// (DAMAGE_HITS_SHIELD_AND_BODY).
    fn damage_zombie_with_flags(&mut self, zombie_index: usize, damage: i32, flags: u32) {
        let _ = flags;
        self.damage_zombie(zombie_index, damage);
    }
    /// ref: `theZombie->TakeHelmDamage(900, 0U)` (2446)
    fn damage_zombie_helm(&mut self, zombie_index: usize, damage: i32);
    /// ref: `theZombie->TakeShieldDamage(400, 0U)` (2433)
    fn damage_zombie_shield(&mut self, zombie_index: usize, damage: i32);
    /// ref: `Plant::CalcRenderOrder` (503-560) -- the roll changes rows, so the
    /// order has to be recomputed after a lane change. Bowling plants ride the
    /// projectile layer (512-515).
    fn plant_render_order(&self, plant: &Plant) -> i32;
    /// ref: mApp->IsFirstTimeAdventureMode() -- the bowling ball's coin reward
    /// only exists on a replay or past level 10 (2453)
    fn is_first_time_adventure(&self) -> bool;
    /// ref: mApp->mPlayerInfo->GetLevel() (2453)
    fn level(&self) -> i32;
}

/// ref: Plant::UpdateBowling (2366-2375) -- the roll speed.
///
/// `GetTrackVelocity` (Reanimator.cpp:1238-1248) is the `_ground` track's
/// x displacement between the current animation frames, scaled by
/// `SECONDS_PER_UPDATE * mAnimRate` (= 0.01 × frame rate). In
/// `reanim/Wallnut.reanim` the visible span is frames 43..55
/// (SetFramesForLayer, Plant.cpp:174): transX runs +44.8 → −179.8, a 224.6 px
/// sweep over its 12 steps (≈18.72 px/frame — not 55 frames). The bowling
/// wall-nut plays that span at 12-18 fps (Plant.cpp:176), so the roll is
/// ≈18.72 × 0.01 × 15 = 2.81 px per 100 Hz tick.
pub const BOWLING_ROLL_SPEED: f32 = 2.81;

/// ref: 2367-2370 + 177-178 -- the giant wall-nut doubles the track velocity
/// but plays the same 12-step span at 6-10 fps, so it rolls at
/// ≈18.72 × 0.01 × 8 × 2 = 2.99 px per tick.
pub const BOWLING_ROLL_SPEED_GIANT: f32 = 2.99;

/// ref: Plant.cpp:343-352 -- a potato mine planted during play is buried for
/// this many ticks (mStateCountdown = 1500, a 15 second arming delay) before
/// it starts to rise.
pub const POTATO_ARM_DELAY: i32 = 1500;

/// ref: Plant.cpp:362-363 -- the grave buster's `anim_land` plays at 12 fps
/// (`REANIM_PLAY_ONCE_AND_HOLD`). The port has no reanimation in the logic
/// layer, so the landing moment (C++: `mLoopCount > 0`, 1108) is carried as
/// a tick count.
///
/// Measured from the shipped `reanim/Gravebuster.reanim`: its `anim_land`
/// track has 7 visible frames (frames 0-6) and the definition's fps is 12.
/// `GetFramesForLayer` yields a 7-frame span, `Reanimation::Update` advances
/// `mAnimTime` by `0.01 * 12 / 7` per tick, so the loop count turns 1 on
/// the 59th update (58 ticks reach 0.994 < 1, the 59th reaches 1.011).
pub const GRAVEBUSTER_LANDING_TICKS: i32 = 59;

/// ref: Plant::UpdateCoffeeBean (1634-1644) -- `DoSpecial` starts
/// `anim_crumble` once-and-hold at 22 fps; the coffee bean dies when the
/// body reanimation's loop count turns positive. reanim/Coffeebean.reanim's
/// `anim_crumble` layer spans 15 frames (start 14 / count 15), so one loop
/// takes 15 / (0.01 * 22) = 68.18 updates and the loop count turns 1 on the
/// 69th.
pub const COFFEE_CRUMBLE_TICKS: i32 = 69;

/// ref: Plant::UpdateScaredyShroom (Plant.cpp:1313-1375) -- `anim_scared`
/// spans 13 visible frames and plays at 10 fps: the loop count flips on the
/// 130th 100 Hz tick (13 / (0.01 * 10) = 130). The raise is computed from
/// the random rate (RandRangeFloat(7, 12)) at the transition instead.
pub const SCAREDY_HIDE_TICKS: i32 = 130;

/// ref: UpdateCactus (Plant.cpp:1707-1749) -- `anim_rise` / `anim_lower`
/// play at the reanimation's own 12 fps (Cactus.reanim). `anim_rise` spans
/// 15 frames -> 125 ticks; `anim_lower` 13 frames -> 109 ticks.
pub const CACTUS_RISE_TICKS: i32 = 125;
pub const CACTUS_LOWER_TICKS: i32 = 109;

/// ref: Plant::DoSpecial / UpdateUmbrella (Plant.cpp:4350-4361, 1646-1666) --
/// the trigger keeps UMBRELLA_TRIGGERED for 5 ticks; `anim_block` plays at
/// 22 fps over 13 frames = 60 ticks, so REFLECTING lasts 55 ticks after the
/// switch (the animation starts when DoSpecial runs).
pub const UMBRELLA_TRIGGER_TICKS: i32 = 5;
pub const UMBRELLA_BLOCK_TICKS: i32 = 60;

/// ref: Plant::UpdateImitater (Plant.cpp:4436-4458) / ImitaterMorph --
/// `anim_explode` plays at 26 fps over 31 frames -> 120 ticks (Imitater.reanim).
pub const IMITATER_MORPH_TICKS: i32 = 120;

/// ref: Plant::UpdateCobCannon (Plant.cpp:1668-1705) -- `anim_charge` plays
/// at 12 fps over 15 frames -> 125 ticks. After the shot, `anim_shooting`
/// (42 frames at 12 fps) loops after 350 ticks; then the cannon waits 3000
/// ticks before rearming (3400-3409).
pub const COBCANNON_CHARGE_TICKS: i32 = 125;
pub const COBCANNON_FIRE_TICKS: i32 = 350;
pub const COBCANNON_REARM_TICKS: i32 = 3000;

/// ref: Plant::MagnetShroomAttactItem (Plant.cpp:1859-1860) /
/// UpdateMagnetShroom (2040-2053) -- the magnet-shroom's suck waits for
/// `anim_shooting` to loop: 26 visible frames at 12 fps -> 217 ticks.
pub const MAGNET_ATTACK_TICKS: i32 = 217;

/// ref: Plant::UpdateGoldMagnetShroom (2293-2305) -- `anim_attract` spans 31
/// frames at 12 fps -> 259 ticks. The timed event fires at 0.4 s (about
/// 103 ticks in, i.e. 156 ticks before the loop ends); IsAGoldMagnetAboutToSuck
/// treats the first half (<0.5 anim time, i.e. countdown > 130) as "about to
/// suck" and the coin-suck countdown is the same 259-tick attract.
pub const GOLD_MAGNET_SUCK_TICKS: i32 = 259;
pub const GOLD_MAGNET_FIND_TICK: i32 = 156;
pub const GOLD_MAGNET_HALF_TICKS: i32 = 130;

/// ref: Plant.cpp:1159-1177 -- the mine only leaves STATE_POTATO_RISING once
/// the body animation's loop count is positive, i.e. after the `anim_rise`
/// layer played through once (`PlayBodyReanim("anim_rise",
/// REANIM_PLAY_ONCE_AND_HOLD, 20, 18.0f)`).
///
/// The port has no reanimation in the logic layer, so the same moment is
/// carried as a tick count. In reanim/PotatoMine.reanim the `anim_rise`
/// track is blank on frame 0, visible from frame 1 on and blank again on
/// frame 20 (unset fields inherit the previous frame, Reanimator.cpp:205-259),
/// so `GetFramesForLayer` yields start 1 / count 19. `Reanimation::Update`
/// advances `mAnimTime` by `SECONDS_PER_UPDATE * mAnimRate / mFrameCount`
/// (Reanimator.cpp:430), `SECONDS_PER_UPDATE` is 1/100 and the C++ plays the
/// layer at 18 fps, so one loop takes 19 / (0.01 * 18) = 105.6 ticks and
/// `mLoopCount` turns 1 on the 106th. The reanimation and the board tick one
/// after the other, so the C++ arms the mine within a tick of this number.
pub const POTATO_RISE_TICKS: i32 = 106;

/// ref: Plant.cpp:1758-1760 -- the chomper opens its jaws for 70 ticks before
/// they close (`mStateCountdown = 70`).
///
/// The counter ticks down in Plant::Update (2546-2547) before UpdateChomper
/// runs, so the bite resolves 70 ticks after the target was spotted.
pub const CHOMPER_BITE_DELAY: i32 = 70;

/// ref: Plant.cpp:1758-1822 -- the bite track is `anim_bite` at 24 fps and
/// the chew starts on the tick its loop count turns positive.
///
/// The port has no reanimation in the logic layer, so the moment is carried
/// as a tick count, the same way [`POTATO_RISE_TICKS`] carries `anim_rise`'s.
/// In reanim/Chomper.reanim the `anim_bite` track is blank until frame 25 and
/// blank again from frame 50 on (unset fields inherit the previous frame,
/// Reanimator.cpp:205-259), so `GetFramesForLayer` yields start 25 / count 25.
/// `Reanimation::Update` advances `mAnimTime` by `SECONDS_PER_UPDATE *
/// mAnimRate / mFrameCount` (Reanimator.cpp:430) with `SECONDS_PER_UPDATE` =
/// 1/100, so one pass at 24 fps lasts 25 / (0.01 * 24) = 104.2 ticks and
/// `mLoopCount` turns 1 on the 105th.
pub const CHOMPER_BITE_TICKS: i32 = 105;

/// ref: Plant.cpp:1824-1836 -- `anim_swallow` at 12 fps; the same derivation
/// off reanim/Chomper.reanim (start 66 / count 28) gives 28 / (0.01 * 12) =
/// 233.3 ticks, so the loop count turns 1 on the 234th.
pub const CHOMPER_SWALLOW_TICKS: i32 = 234;

/// ref: Plant.cpp:1820-1821 -- the chew pause after a successful bite
/// (`mStateCountdown = 4000`).
pub const CHOMPER_DIGEST_TICKS: i32 = 4000;

/// ref: Plant::UpdateSquash (Plant.cpp:1483-1580) -- the squash's timed
/// beats, in the C++'s order: look at the target for 80 ticks, crouch for
/// 45, rise toward it for 50, fall for 10 (the 1800-damage slam lands at
/// countdown 5), then hold the landed pose for 100 before dying.
pub const SQUASH_LOOK_TICKS: i32 = 80;
pub const SQUASH_PRE_LAUNCH_TICKS: i32 = 45;
pub const SQUASH_RISING_TICKS: i32 = 50;
pub const SQUASH_FALLING_TICKS: i32 = 10;
pub const SQUASH_DONE_TICKS: i32 = 100;

/// ref: IsBouncingPogo (Zombie.cpp:1425-1428) -- the inclusive phase range the
/// chomper uses to tell "in the air" from "on the lawn". Repeated here because
/// the plant layer only gets the zombie's phase snapshot.
fn is_bouncing_pogo_phase(phase: ZombiePhase) -> bool {
    (ZombiePhase::PhasePogoBouncing as i32..=ZombiePhase::PhasePogoForwardBounce7 as i32)
        .contains(&(phase as i32))
}

/// ref: MAX_MAGNET_ITEMS (Plant.h:28) -- how many metal items a magnet
/// shroom / gold magnet can hold at once.
pub const MAGNET_ITEM_COUNT: usize = 5;

/// ref: class MagnetItem (Plant.h:149-157) -- one item a magnet shroom has
/// pulled off a zombie (or a coin the gold magnet is pulling in). The
/// positions are top-left board pixels, like the C++.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct PlantMagnetItem {
    pub pos_x: f32,
    pub pos_y: f32,
    pub dest_offset_x: f32,
    pub dest_offset_y: f32,
    pub item_type: MagnetItemType,
}

/// ref: class Plant logic fields
#[derive(Debug, Clone)]
pub struct Plant {
    pub seed_type: SeedType,
    pub imitater_type: SeedType,
    pub row: i32,
    pub plant_col: i32,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub state: PlantState,
    pub state_countdown: i32,
    pub launch_counter: i32,
    pub shooting_counter: i32,
    pub eaten_flash_countdown: i32,
    pub dead: bool,
    pub visible: bool,
    pub render_order: i32,
    /// ref: mPlantHealth -- 300 when planted, then the per-seed overrides
    /// (Plant.cpp:133, 289-492)
    pub plant_health: i32,
    /// ref: mPlantMaxHealth -- latched from mPlantHealth at the end of
    /// PlantInitialize (Plant.cpp:492)
    pub plant_max_health: i32,
    /// ref: mRecentlyEatenCountdown -- the red flash a bitten plant shows
    pub recently_eaten_countdown: i32,
    /// ref: mIsAsleep (Plant.cpp:153, 532-602) -- nocturnal plants sleep on a
    /// daytime board until an instant coffee wakes them.
    pub is_asleep: bool,
    /// ref: mWakeUpCounter (Plant.cpp:154, 2528-2539) -- the 100-tick wake
    /// animation armed by `DoSpecial`'s instant-coffee branch.
    pub wake_up_counter: i32,
    /// ref: mDoSpecialCountdown -- the fuse an instant-effect plant lights
    /// when it is planted (cherry bomb 100, jalapeno 100, blover 50, instant
    /// coffee 100). The counter ticks down in `UpdateAbilities` and fires
    /// `DoSpecial` on zero (Plant.cpp:2582-2589).
    pub do_special_countdown: i32,
    /// ref: mX is a float in the C++ and wall-nut bowling walks it ≈2.8 px per
    /// tick (see [`BOWLING_ROLL_SPEED`]), so the port accumulates the sub-pixel
    /// remainder here and moves the integer `x` by whole steps.
    pub roll_subpixel: f32,
    /// ref: Plant::mTargetZombieID -- the zombie the tangle kelp grabbed
    /// (`ZombieGetID` / `ZombieTryToGet`). Runtime-only: the save tail does
    /// not carry it, and a reloaded plant simply grabs again.
    pub target_zombie_index: Option<usize>,
    /// ref: mTargetX -- the squash's landing x (Plant.cpp:1494, 1517). The
    /// save tail carries it as `target_x`.
    pub target_x: i32,
    /// ref: mTargetY -- the cob cannon's landing y (Plant.cpp:4468-4469).
    /// The save tail carries it as `target_y`.
    pub target_y: i32,
    /// ref: mStartRow -- the row the plant was placed in, used by the squash
    /// rising curve (Plant.cpp:1532-1533). The save tail carries it as
    /// `start_row`.
    pub start_row: i32,
    /// ref: mSquished (Plant.h:210) -- flattened by the zamboni (or a squash
    /// landing). A squished plant stops acting, draws flat and disappears when
    /// `disappear_countdown` runs out.
    pub squished: bool,
    /// ref: mDisappearCountdown (Plant.h:177) -- 200 on a fresh plant, 500 once
    /// squished (Plant.cpp:135, 2345). UpdateAbilities counts it down and
    /// calls Die when it drops below zero (2518-2526).
    pub disappear_countdown: i32,
    /// ref: mMagnetItems (Plant.h:202) -- the five slots a magnet shroom
    /// (and its gold upgrade) keeps its pulled items in.
    pub magnet_items: [PlantMagnetItem; MAGNET_ITEM_COUNT],
    /// ref: mPottedPlantIndex (Plant.h) -- the profile potted-plant record a
    /// zen-garden plant stands for; -1 for every normal plant. The C++ keeps
    /// it as an int on the Plant and both SaveGame.cpp:897 and the zen
    /// interaction code read it.
    pub potted_plant_index: i32,
    /// ref: Plant::mParticleID (Plant.h:187) -- the particle system the plant
    /// owns (the plantern's lantern shine, Plant.cpp:412-419). The port keeps
    /// the attachment handle it was spawned with so `RemoveEffects` can kill
    /// the same system when the plant dies or is squished. Runtime-only.
    pub particle_attachment: Option<u32>,
    /// ref: ZenGarden::SetPlantAnimSpeed (ZenGarden.cpp:2163-2215) -- the rate
    /// the zen garden last assigned to this potted plant's body reanimation.
    /// 0 means the view uses the normal per-layer rate. Runtime-only.
    pub zen_anim_rate: f32,
    /// ref: ZenGarden::UpdatePlantEffectState (ZenGarden.cpp:708-722) -- the
    /// flower pot's `Pot_top` image override (IMAGE_REANIM_POT_TOP_DARK):
    /// the pot top stays dark unless the plant was watered/needy/happy.
    /// Runtime-only.
    pub zen_pot_top_dark: bool,
    /// ref: Plant::PlantInitialize (Plant.cpp:494-500) -- a non-flowerpot
    /// plant planted on a pot sets the pot's body reanimation rate to 0.
    /// Runtime-only.
    pub pot_anim_frozen: bool,
    /// ref: Plant::Die (Plant.cpp:4954-4963) -- the rate the pot resumes at
    /// once its occupant is gone (RandRangeFloat(10, 15)); 0 = none yet.
    /// Runtime-only.
    pub pot_anim_rate: f32,
    /// ref: mHighlighted (Plant.h:213) -- the hover/tool highlight that
    /// Board::UpdateMousePosition sets; the reanimation gets a white additive
    /// pass (UpdateReanimColor 2685-2693) and the save tail carries it.
    pub highlighted: bool,
}

impl Plant {
    pub fn new(seed_type: SeedType, row: i32, col: i32, x: i32, y: i32) -> Self {
        Self {
            seed_type,
            imitater_type: SeedType::SeedNone,
            row,
            plant_col: col,
            x,
            y,
            width: 80,
            height: 80,
            state: PlantState::Notready,
            state_countdown: 0,
            launch_counter: 0,
            shooting_counter: 0,
            eaten_flash_countdown: 0,
            dead: false,
            visible: true,
            render_order: 0,
            plant_health: 300,
            plant_max_health: 300,
            recently_eaten_countdown: 0,
            is_asleep: false,
            wake_up_counter: 0,
            do_special_countdown: 0,
            roll_subpixel: 0.0,
            target_zombie_index: None,
            target_x: -1,
            target_y: -1,
            start_row: row,
            squished: false,
            disappear_countdown: 200,
            magnet_items: [PlantMagnetItem::default(); MAGNET_ITEM_COUNT],
            potted_plant_index: -1,
            particle_attachment: None,
            zen_anim_rate: 0.0,
            zen_pot_top_dark: false,
            pot_anim_frozen: false,
            pot_anim_rate: 0.0,
            highlighted: false,
        }
    }

    /// ref: Plant::NotOnGround (Plant.cpp:2879-2888) -- a plant that left its
    /// square (dead, or a squash mid-leap) is not a thing the board returns
    /// from its square lookups.
    ///
    /// The bungee state is not modelled yet, so that term of the C++ expression
    /// is missing here.
    pub fn not_on_ground(&self) -> bool {
        // ref: 2887 -- mSquished is genuinely off the ground
        if self.squished {
            return true;
        }
        if self.seed_type == SeedType::SeedSquash
            && matches!(
                self.state,
                PlantState::SquashRising
                    | PlantState::SquashFalling
                    | PlantState::SquashDoneFalling
            )
        {
            return true;
        }
        self.dead
    }

    /// ref: Plant::SetSleeping (Plant.cpp:532-602) -- the logic half. The
    /// sleeping reanimation and the body layer swap are view-only.
    pub fn set_sleeping(&mut self, is_asleep: bool) {
        if self.is_asleep == is_asleep || self.not_on_ground() {
            return;
        }
        self.is_asleep = is_asleep;
    }

    /// ref: GetPlantRect (Plant.cpp:5137-5158)
    pub fn plant_rect(&self) -> Rect {
        match self.seed_type {
            SeedType::SeedTallnut => Rect::new(self.x + 10, self.y, self.width, self.height),
            SeedType::SeedPumpkinshell => Rect::new(self.x, self.y, self.width - 20, self.height),
            SeedType::SeedCobcannon => Rect::new(self.x, self.y, 140, 80),
            _ => Rect::new(self.x + 10, self.y, self.width - 20, self.height),
        }
    }

    /// ref: GetPlantAttackRect (Plant.cpp:5160-5190)
    pub fn attack_rect(&self, weapon: PlantWeapon, board: &dyn PlantBoard) -> Rect {
        if board.is_wallnut_bowling() {
            return Rect::new(self.x, self.y, self.width - 20, self.height);
        }
        if weapon == PlantWeapon::Secondary && self.seed_type == SeedType::SeedSplitpea {
            return Rect::new(0, self.y, self.x + 16, self.height);
        }
        match self.seed_type {
            SeedType::SeedLeftpeater => Rect::new(0, self.y, self.x, self.height),
            SeedType::SeedSquash => Rect::new(self.x + 20, self.y, self.width - 35, self.height),
            SeedType::SeedChomper => Rect::new(self.x + 80, self.y, 40, self.height),
            SeedType::SeedSpikeweed | SeedType::SeedSpikerock => {
                Rect::new(self.x + 20, self.y, self.width - 50, self.height)
            }
            SeedType::SeedPotatomine => Rect::new(self.x, self.y, self.width - 25, self.height),
            SeedType::SeedTorchwood => Rect::new(self.x + 50, self.y, 30, self.height),
            SeedType::SeedPuffshroom | SeedType::SeedSeashroom => {
                Rect::new(self.x + 60, self.y, 230, self.height)
            }
            SeedType::SeedFumeshroom => Rect::new(self.x + 60, self.y, 340, self.height),
            SeedType::SeedGloomshroom => Rect::new(self.x - 80, self.y - 80, 240, 240),
            SeedType::SeedTanglekelp => Rect::new(self.x, self.y, self.width, self.height),
            // cattail: whole board
            SeedType::SeedCattail => Rect::new(
                -crate::constants::BOARD_WIDTH,
                -crate::constants::BOARD_HEIGHT,
                crate::constants::BOARD_WIDTH * 2,
                crate::constants::BOARD_HEIGHT * 2,
            ),
            _ => Rect::new(
                self.x + 60,
                self.y,
                crate::constants::BOARD_WIDTH,
                self.height,
            ),
        }
    }

    /// ref: Plant::FindTargetZombie (Plant.cpp:4770-4905).
    /// Returns the index of the chosen zombie (highest weight).
    pub fn find_target_zombie(
        &self,
        board: &mut dyn PlantBoard,
        the_row: i32,
        weapon: PlantWeapon,
    ) -> Option<usize> {
        let mut attack_rect = self.attack_rect(weapon, board);
        let mut highest_weight = 0i32;
        let mut best: Option<usize> = None;

        for z in board.zombies() {
            let mut row_deviation = z.row - the_row;
            if z.zombie_type == ZombieType::ZombieBoss {
                row_deviation = 0;
            }

            // headless/tangled zombies skipped by the grabbers // ref: 4787-4793
            if !z.has_head || z.is_tangle_kelp_target {
                if matches!(
                    self.seed_type,
                    SeedType::SeedPotatomine | SeedType::SeedChomper | SeedType::SeedTanglekelp
                ) {
                    continue;
                }
            }

            let need_portal_check = board.portal_combat()
                && matches!(
                    self.seed_type,
                    SeedType::SeedPeashooter | SeedType::SeedCactus | SeedType::SeedRepeater
                );

            // row filter // ref: 4804-4824
            if self.seed_type != SeedType::SeedCattail {
                if self.seed_type == SeedType::SeedGloomshroom {
                    if row_deviation < -1 || row_deviation > 1 {
                        continue;
                    }
                } else if need_portal_check {
                    if !board.portal_can_target(self.plant_col, z.index) {
                        continue;
                    }
                } else if row_deviation != 0 {
                    continue;
                }
            }

            if board.zombie_effects_damage_weapon(z.index, self.seed_type, weapon) {
                let mut extra_range = 0i32;

                // chomper adjustments // ref: 4830-4847
                if self.seed_type == SeedType::SeedChomper {
                    if z.phase == ZombiePhase::PhaseDiggerWalking {
                        attack_rect.x += 20;
                        attack_rect.width -= 20;
                    }
                    if z.phase == ZombiePhase::PhasePogoBouncing
                        || (z.zombie_type == ZombieType::ZombieBungee
                            && z.target_col == self.plant_col)
                    {
                        continue;
                    }
                    if z.is_eating || self.state == PlantState::ChomperBiting {
                        extra_range = 60;
                    }
                }

                // potato mine quirks // ref: 4849-4872
                if self.seed_type == SeedType::SeedPotatomine {
                    if (z.zombie_type == ZombieType::ZombiePogo && z.has_head)
                        || z.phase == ZombiePhase::PhasePolevaulterInVault
                        || z.phase == ZombiePhase::PhasePolevaulterPreVault
                    {
                        continue;
                    }
                    if z.zombie_type == ZombieType::ZombiePolevaulter {
                        // classic potato mine quirk: lets pole-vaulters set
                        // off the mine ("four pole-vaulters" trick)
                        attack_rect.x += 40;
                        attack_rect.width -= 40;
                    }
                    if z.zombie_type == ZombieType::ZombieBungee && z.target_col != self.plant_col {
                        continue;
                    }
                    if z.is_eating {
                        extra_range = 30;
                    }
                }

                // explode-o-nut / tanglekelp restrictions // ref: 4874-4878
                if (self.seed_type == SeedType::SeedExplodeONut
                    && z.phase == ZombiePhase::PhasePolevaulterInVault)
                    || (self.seed_type == SeedType::SeedTanglekelp && !z.in_pool)
                {
                    continue;
                }

                // reachability // ref: 4880-4884
                if !need_portal_check && Rect::overlap(&attack_rect, &z.rect) < -extra_range {
                    continue;
                }

                // weight: left-most wins; cattail prefers nearest + flying
                // ref: 4886-4894
                let mut weight = -z.rect.x;
                if self.seed_type == SeedType::SeedCattail {
                    let cx = self.x as f32 + 40.0;
                    let cy = self.y as f32 + 40.0;
                    let zx = z.rect.x as f32 + z.rect.width as f32 / 2.0;
                    let zy = z.rect.y as f32 + z.rect.height as f32 / 2.0;
                    let dx = cx - zx;
                    let dy = cy - zy;
                    weight = -((dx * dx + dy * dy).sqrt() as i32);
                    if z.is_flying {
                        weight += 10000;
                    }
                }

                if best.is_none() || weight > highest_weight {
                    highest_weight = weight;
                    best = Some(z.index);
                }
            }
        }
        best
    }

    /// ref: Plant::DoRowAreaDamage (Plant.cpp:673-717) -- the fume and gloom
    /// shrooms' row blast. Every living zombie on the plant's row (one row up
    /// and down for the gloom shroom) that shares the plant's high-ground
    /// state, is reachable by the plant's damage range, and overlaps the
    /// attack rect takes `the_damage` with `damage_flags`.
    pub fn do_row_area_damage(
        &mut self,
        board: &mut dyn PlantBoard,
        the_damage: i32,
        damage_flags: u32,
    ) {
        let attack_rect = self.attack_rect(PlantWeapon::Primary, board);
        let on_high_ground = board.is_high_ground_square(self.plant_col, self.row);

        for z in board.zombies() {
            // ref: 682-689 -- the boss ignores the row band; the gloom shroom
            // covers the row above and below, the fume shroom only its own.
            let diff_y = if z.zombie_type == ZombieType::ZombieBoss {
                0
            } else {
                z.row - self.row
            };
            if self.seed_type == SeedType::SeedGloomshroom {
                if !(-1..=1).contains(&diff_y) {
                    continue;
                }
            } else if diff_y != 0 {
                continue;
            }

            // ref: 691-694 -- high ground must match, the plant's damage range
            // decides reachability, then the rect overlap must be positive.
            if z.on_high_ground != on_high_ground {
                continue;
            }
            if !board.zombie_effects_damage(z.index, self.seed_type) {
                continue;
            }
            if Rect::overlap(&attack_rect, &z.rect) <= 0 {
                continue;
            }

            // ref: 696-712 -- the spike branch: a zamboni or catapult driving
            // over the spikes takes 1800 (a flat-tyre kill), and the spikeweed
            // is spent (the spikerock only loses 50 health and survives until
            // its health runs out). The fume/gloom callers pass flags 2, so
            // they never take this branch.
            let mut a_damage = the_damage;
            if matches!(
                z.zombie_type,
                ZombieType::ZombieZamboni | ZombieType::ZombieCatapult
            ) && damage_flags & (1 << crate::enums::DamageFlags::DamageSpike as u32) != 0
            {
                a_damage = 1800;
                if self.seed_type == SeedType::SeedSpikerock {
                    self.spike_rock_take_damage(board);
                } else {
                    self.die(board);
                }
            }
            board.damage_zombie_with_flags(z.index, a_damage, damage_flags);
            board.queue_sound("FOLEY_SPLAT");
        }
    }

    /// ref: Plant::SpikeRockTakeDamage (Plant.cpp:646-666) -- the spikerock
    /// loses 50 health per car it takes down, restarts its attack state and
    /// dies when its health runs out (the three-spike art stages at 300/150
    /// are view-side and derive from plant_health).
    fn spike_rock_take_damage(&mut self, board: &mut dyn PlantBoard) {
        self.spikeweed_attack();
        self.plant_health -= 50;
        if self.plant_health <= 0 {
            board.queue_sound("FOLEY_SQUISH");
            self.die(board);
        }
    }

    /// ref: DistanceToClosestZombie (Plant.cpp:4907-4929)
    pub fn distance_to_closest_zombie(&self, board: &mut dyn PlantBoard) -> i32 {
        let attack_rect = self.attack_rect(PlantWeapon::Primary, board);
        let mut closest = 1000i32;
        for z in board.zombies() {
            if z.row == self.row && z.effected_by_damage {
                let distance = -Rect::overlap(&attack_rect, &z.rect);
                if distance < closest {
                    closest = distance.max(0);
                }
            }
        }
        closest
    }

    /// ref: FindTargetAndFire counter selection (Plant.cpp:732-818).
    /// Returns true when a target was found; the shooting counter is set per
    /// the C++ table (the projectile spawn is `Fire`, wired by the board).
    pub fn find_target_and_fire(
        &mut self,
        board: &mut dyn PlantBoard,
        the_row: i32,
        weapon: PlantWeapon,
    ) -> bool {
        let Some(zombie_index) = self.find_target_zombie(board, the_row, weapon) else {
            return false;
        };

        // ref: Plant::Fire (Plant.cpp:4476) -- the shot creates the projectile
        // through the board. The C++ calls Fire from FindTargetAndFire, so
        // the projectile appears on the same tick the target is found.
        self.fire(board, the_row, weapon, Some(zombie_index));

        // ref: the per-seed shooting counter table (742-813)
        self.shooting_counter = match self.seed_type {
            SeedType::SeedRepeater | SeedType::SeedSplitpea | SeedType::SeedLeftpeater => 26,
            SeedType::SeedGatlingpea => 100,
            SeedType::SeedGloomshroom => 200,
            SeedType::SeedCattail => 50,
            SeedType::SeedFumeshroom => 50,
            SeedType::SeedPuffshroom => 29,
            SeedType::SeedScaredyshroom => 25,
            SeedType::SeedCabbagepult => 32,
            SeedType::SeedMelonpult | SeedType::SeedWintermelon => 36,
            SeedType::SeedKernelpult => {
                // ref: 1-in-4 butter // Sexy::Rand(4) == 0
                if board.rand(4) == 0 {
                    self.state = PlantState::KernelpultButter;
                }
                30
            }
            SeedType::SeedCactus => 35,
            _ => 29,
        };
        // cactus high state special-cased to 23 // ref: 770-774
        if self.seed_type == SeedType::SeedCactus && self.state == PlantState::CactusHigh {
            self.shooting_counter = 23;
        }
        true
    }

    /// ref: Plant::Fire (Plant.cpp:4476-4766) -- the plant shoots.
    ///
    /// The C++ picks the projectile type from the seed type, computes the
    /// muzzle position from a per-plant table, and asks the board to add the
    /// projectile. The port does the same; the lobbed and backwards motion
    /// types are the ones the C++ sets per plant as well.
    ///
    /// `target_index` is the zombie the plant picked (or `None` when it
    /// shoots without a target, which the C++ allows for the star fruit).
    pub fn fire(
        &mut self,
        board: &mut dyn PlantBoard,
        the_row: i32,
        weapon: PlantWeapon,
        target_index: Option<usize>,
    ) {
        use crate::enums::{ProjectileMotion, ProjectileType};

        // ref: 4478-4488 -- the fume and gloom shrooms do row area damage
        // instead of spawning a projectile. The C++ returns right after the
        // blast, so no projectile/bubble object is created for them.
        if self.seed_type == SeedType::SeedFumeshroom {
            self.do_row_area_damage(
                board,
                20,
                1 << crate::enums::DamageFlags::DamageHitsShieldAndBody as u32,
            );
            board.queue_sound("FOLEY_FUME");
            return;
        }
        if self.seed_type == SeedType::SeedGloomshroom {
            self.do_row_area_damage(
                board,
                20,
                1 << crate::enums::DamageFlags::DamageHitsShieldAndBody as u32,
            );
            return;
        }

        // ref: 4495-4534 -- the projectile type per seed
        let projectile_type = match self.seed_type {
            SeedType::SeedPeashooter
            | SeedType::SeedRepeater
            | SeedType::SeedThreepeater
            | SeedType::SeedSplitpea
            | SeedType::SeedGatlingpea
            | SeedType::SeedLeftpeater => ProjectileType::ProjectilePea,
            SeedType::SeedSnowpea => ProjectileType::ProjectileSnowpea,
            SeedType::SeedPuffshroom | SeedType::SeedScaredyshroom | SeedType::SeedSeashroom => {
                ProjectileType::ProjectilePuff
            }
            SeedType::SeedCactus | SeedType::SeedCattail => ProjectileType::ProjectileSpike,
            SeedType::SeedCabbagepult => ProjectileType::ProjectileCabbage,
            SeedType::SeedMelonpult => ProjectileType::ProjectileMelon,
            SeedType::SeedWintermelon => ProjectileType::ProjectileWintermelon,
            SeedType::SeedKernelpult => {
                if weapon == PlantWeapon::Secondary {
                    ProjectileType::ProjectileButter
                } else {
                    ProjectileType::ProjectileKernel
                }
            }
            SeedType::SeedStarfruit => ProjectileType::ProjectileStar,
            SeedType::SeedCobcannon => ProjectileType::ProjectileCobbig,
            // the fume and gloom shrooms do area damage instead of shooting
            _ => return,
        };

        // ref: 4542-4550 -- every shot throws; the cold shots add the snow
        // pea sparkle and the shroom shots add the puff on top of it.
        board.queue_sound("FOLEY_THROW");
        if matches!(
            self.seed_type,
            SeedType::SeedSnowpea | SeedType::SeedWintermelon
        ) {
            board.queue_sound("FOLEY_SNOW_PEA_SPARKLES");
        } else if matches!(
            self.seed_type,
            SeedType::SeedPuffshroom | SeedType::SeedScaredyshroom | SeedType::SeedSeashroom
        ) {
            board.queue_sound("FOLEY_PUFF");
        }

        // ref: 4553-4653 -- the muzzle position per plant
        let (origin_x, mut origin_y) = self.fire_origin(weapon);
        // ref: 4657-4660 -- a flower-pot plant's muzzle rides 5 px up with
        // the pot.
        if board.flower_pot_at(self.plant_col, self.row) {
            origin_y -= 5;
        }

        let mut projectile = crate::projectile::Projectile::new(
            projectile_type,
            ProjectileMotion::MotionStraight,
            the_row,
            origin_x as f32,
            origin_y as f32,
        );
        projectile.render_order = self.render_order - 1;
        // ref: Plant::Fire (Plant.cpp:4690) -- the projectile carries the
        // plant's damage mask, so the zombie it hits is asked with it.
        projectile.set_damage_range_bits(crate::board_services::plant_damage_range_flags(
            self.seed_type,
            weapon,
        ));

        // ref: 4740-4766 -- the motion type per plant
        match self.seed_type {
            SeedType::SeedCabbagepult
            | SeedType::SeedKernelpult
            | SeedType::SeedMelonpult
            | SeedType::SeedWintermelon => {
                // ref: Plant.cpp:4681-4723 -- the lob is aimed at the target
                // zombie, not at a fixed screen column. aRangeX is how far the
                // target leads the muzzle (minus 30 px), aRangeY is the
                // target rect's top minus the muzzle, and the flight time is
                // fixed at 120 ticks so vel_x = rangeX / 120 and
                // vel_z = rangeY / 120 - 7 with gravity acc_z = 0.115.
                let mut range_x: f32;
                let mut range_y: f32;
                if let Some(zombie) = target_index.and_then(|index| {
                    board.zombies().into_iter().find(|z| z.index == index)
                }) {
                    let zombie_rect = zombie.rect;
                    range_x = board.zombie_target_lead_x(zombie.index, 50.0)
                        - origin_x as f32
                        - 30.0;
                    range_y = zombie_rect.y as f32 - origin_y as f32;

                    // ref: 4691-4694 -- a dolphin rider is led 60 px closer
                    if zombie.phase == ZombiePhase::PhaseDolphinRiding {
                        range_x -= 60.0;
                    }
                    // ref: 4695-4698 -- a pogo zombie still on its stick too
                    if zombie.zombie_type == ZombieType::ZombiePogo && zombie.has_object {
                        range_x -= 60.0;
                    }
                    // ref: 4699-4702 -- a snorkel walking in the pool too
                    if zombie.phase == ZombiePhase::PhaseSnorkelWalkingInPool {
                        range_x -= 40.0;
                    }
                    // ref: 4703-4706 -- the boss is aimed at row 8's baseline
                    if zombie.zombie_type == ZombieType::ZombieBoss {
                        range_y = board.grid_to_pixel_y(8, self.row) as f32 - origin_y as f32;
                    }
                } else {
                    // ref: 4708-4712 -- no target: a fixed 700 px shot
                    range_x = 700.0 - origin_x as f32;
                    range_y = 0.0;
                }
                // ref: 4713-4716 -- never lob less than 40 px
                if range_x < 40.0 {
                    range_x = 40.0;
                }
                projectile.motion_type = ProjectileMotion::MotionLobbed;
                projectile.vel_x = range_x / 120.0;
                projectile.vel_y = 0.0;
                projectile.vel_z = range_y / 120.0 - 7.0;
                projectile.acc_z = 0.115;
            }
            SeedType::SeedThreepeater => {
                projectile.motion_type = ProjectileMotion::MotionThreepeater;
                if the_row < self.row {
                    projectile.vel_y = -3.0;
                } else if the_row > self.row {
                    projectile.vel_y = 3.0;
                }
            }
            SeedType::SeedPuffshroom | SeedType::SeedSeashroom => {
                projectile.motion_type = ProjectileMotion::MotionPuff;
            }
            SeedType::SeedSplitpea if weapon == PlantWeapon::Secondary => {
                projectile.motion_type = ProjectileMotion::MotionBackwards;
            }
            SeedType::SeedLeftpeater => {
                projectile.motion_type = ProjectileMotion::MotionBackwards;
            }
            SeedType::SeedCattail => {
                projectile.motion_type = ProjectileMotion::MotionHoming;
                projectile.vel_x = 2.0;
                projectile.target_zombie_index = target_index;
            }
            SeedType::SeedCobcannon => {
                // ref: 4757-4766 -- the cob is lobbed from (mX-44, mY-184) at
                // the target CobCannonFire recorded (mTargetX / mTargetY) and
                // snaps to the target row when it climbs out of the screen.
                projectile.motion_type = ProjectileMotion::MotionLobbed;
                projectile.vel_x = 0.001;
                projectile.vel_y = 0.0;
                projectile.acc_z = 0.0;
                projectile.vel_z = -8.0;
                projectile.cob_target_x = self.target_x as f32 - 40.0;
                projectile.cob_target_row =
                    board.pixel_to_grid_y_keep_on_board(self.target_x, self.target_y);
            }
            _ => {}
        }

        board.add_projectile(projectile);

        // ref: 4662-4676 -- the muzzle puff. The snow pea and the shroom family
        // puff on every shot; everything else fires silently.
        let puff = match self.seed_type {
            SeedType::SeedSnowpea => Some((8.0, crate::enums::ParticleEffect::ParticleSnowpeaPuff)),
            SeedType::SeedPuffshroom => {
                Some((18.0, crate::enums::ParticleEffect::ParticlePuffshroomMuzzle))
            }
            SeedType::SeedScaredyshroom => {
                Some((27.0, crate::enums::ParticleEffect::ParticlePuffshroomMuzzle))
            }
            _ => None,
        };
        if let Some((dx, effect)) = puff {
            // ref: 4664 / 4669 -- the puff rides just above the lawn-mower layer
            let order = crate::board::Board::make_render_order(
                crate::enums::RenderLayer::RenderLayerLawnMower,
                the_row,
                1,
            );
            board.add_particle(effect, origin_x as f32 + dx, origin_y as f32 + 13.0, order);
        }
    }

    /// ref: the muzzle-position table of Plant::Fire (Plant.cpp:4553-4653)
    fn fire_origin(&self, weapon: PlantWeapon) -> (i32, i32) {
        match self.seed_type {
            SeedType::SeedPuffshroom => (self.x + 40, self.y + 40),
            SeedType::SeedSeashroom => (self.x + 45, self.y + 63),
            SeedType::SeedCabbagepult => (self.x + 5, self.y - 12),
            SeedType::SeedMelonpult | SeedType::SeedWintermelon => (self.x + 25, self.y - 46),
            SeedType::SeedCattail => (self.x + 20, self.y - 3),
            SeedType::SeedKernelpult if weapon == PlantWeapon::Primary => {
                (self.x + 19, self.y - 37)
            }
            SeedType::SeedKernelpult if weapon == PlantWeapon::Secondary => {
                (self.x + 12, self.y - 56)
            }
            // ref: 4588-4623 -- the pea family hangs its muzzle off the body
            // reanimation's `anim_stem` (or `anim_idle`) track: the transform's
            // translation is added to the +24 / -33 head offsets, and the
            // leftpeater mirrors the x term.
            SeedType::SeedPeashooter | SeedType::SeedSnowpea | SeedType::SeedRepeater => {
                let (head_x, head_y) = self.pea_head_offset();
                (self.x + head_x + 24, self.y + head_y - 33)
            }
            SeedType::SeedLeftpeater => {
                let (head_x, head_y) = self.pea_head_offset();
                (self.x - head_x + 27, self.y + head_y - 33)
            }
            SeedType::SeedGatlingpea => {
                let (head_x, head_y) = self.pea_head_offset();
                (self.x + head_x + 34, self.y + head_y - 33)
            }
            SeedType::SeedSplitpea if weapon == PlantWeapon::Secondary => {
                let (head_x, head_y) = self.pea_head_offset();
                (self.x + head_x - 64, self.y + head_y - 33)
            }
            SeedType::SeedSplitpea => {
                let (head_x, head_y) = self.pea_head_offset();
                (self.x + head_x + 24, self.y + head_y - 33)
            }
            SeedType::SeedThreepeater => (self.x + 45, self.y + 10),
            SeedType::SeedScaredyshroom => (self.x + 29, self.y + 21),
            SeedType::SeedCactus if weapon == PlantWeapon::Primary => (self.x + 93, self.y - 50),
            SeedType::SeedCactus => (self.x + 70, self.y + 23),
            SeedType::SeedCobcannon => (self.x - 44, self.y - 184),
            // ref: 4654 -- the default
            _ => (self.x + 10, self.y + 5),
        }
    }

    /// ref: Plant::GetPeaHeadOffset (Plant.cpp:3672-3690) -- the pea family
    /// aims from its body reanimation's `anim_stem` track (falling back to
    /// `anim_idle` when the reanimation has no stem), so the muzzle rides the
    /// head instead of sitting at a fixed spot.
    ///
    /// The C++ reads the track's live transform. `pvz-core` owns no
    /// reanimation instance (and may not depend on `pvz-reanim`), so the port
    /// latches the track's frame-0 translation instead, truncated to `int` the
    /// way the C++ reference-argument assignment truncates:
    ///
    /// ```text
    /// reanim/PeaShooterSingle.reanim   anim_stem frame 0  (37.6, 48.7)
    /// reanim/PeaShooter.reanim         anim_stem frame 0  (37.6, 48.7)
    /// reanim/SnowPea.reanim            anim_stem frame 0  (37.6, 48.7)
    /// reanim/SplitPea.reanim           anim_idle frame 0  (37.6, 48.7)
    /// reanim/GatlingPea.reanim         anim_idle frame 0  (37.6, 48.7)
    /// ```
    ///
    /// The idle stem sways over x 37.6..47.4 / y 42.8..48.7; the frame-0 value
    /// keeps the muzzle deterministic across replays.
    pub fn pea_head_offset(&self) -> (i32, i32) {
        (37, 48)
    }
    /// ref: UpdateShooter (Plant.cpp:945-997)
    pub fn update_shooter(&mut self, board: &mut dyn PlantBoard) {
        self.launch_counter -= 1;
        if self.launch_counter <= 0 {
            // ref: mLaunchRate - Sexy::Rand(15)
            let launch_rate = plant_def(self.seed_type)
                .map(|d| d.launch_rate)
                .unwrap_or(150);
            self.launch_counter = launch_rate - board.rand(15);

            match self.seed_type {
                // ref: 952-959 -- the threepeater and the star fruit have
                // their own multi-shot launch routines
                SeedType::SeedThreepeater => self.launch_threepeater(board),
                SeedType::SeedStarfruit => self.launch_star_fruit(board),
                SeedType::SeedSplitpea => {
                    self.find_target_and_fire(board, self.row, PlantWeapon::Primary);
                    self.find_target_and_fire(board, self.row, PlantWeapon::Secondary);
                }
                SeedType::SeedCactus => {
                    if self.state == PlantState::CactusHigh {
                        self.find_target_and_fire(board, self.row, PlantWeapon::Primary);
                    } else if self.state == PlantState::CactusLow {
                        self.find_target_and_fire(board, self.row, PlantWeapon::Secondary);
                    }
                }
                _ => {
                    self.find_target_and_fire(board, self.row, PlantWeapon::Primary);
                }
            }
        }

        // mid-cycle extra shots // ref: 982-996
        if self.launch_counter == 50 && self.seed_type == SeedType::SeedCattail {
            self.find_target_and_fire(board, self.row, PlantWeapon::Primary);
        }
        if self.launch_counter == 25 {
            if matches!(
                self.seed_type,
                SeedType::SeedRepeater | SeedType::SeedLeftpeater
            ) {
                self.find_target_and_fire(board, self.row, PlantWeapon::Primary);
            } else if self.seed_type == SeedType::SeedSplitpea {
                self.find_target_and_fire(board, self.row, PlantWeapon::Secondary);
            }
        }
    }

    /// ref: UpdateProductionPlant (Plant.cpp:1004-1074)
    /// Sun/coin spawns surface through board.add_coin.
    pub fn update_production_plant(&mut self, board: &mut dyn PlantBoard) {
        // ref: IsInPlay gate — the not-ready state stands in for it in logic
        if self.state == PlantState::Notready
            || board.is_izombie_level()
            || board.level_award_dropped()
        {
            return;
        }

        // marigold stops producing in the final wave // ref: 1012-1021
        if self.seed_type == SeedType::SeedMarigold && board.is_final_wave() {
            if self.state != PlantState::MarigoldEnding {
                self.state = PlantState::MarigoldEnding;
                self.state_countdown = 6000;
            } else if self.state_countdown <= 0 {
                return;
            }
        }

        // Last Stand pre-onslaught pause // ref: 1023-1024
        if board.game_mode() == GameMode::GamemodeChallengeLastStand
            && !board.last_stand_onslaught()
        {
            return;
        }

        self.launch_counter -= 1;
        // flash while close to producing // ref: 1026-1031
        if self.launch_counter <= 100 {
            let flash = animate_curve(100, 0, self.launch_counter, 0, 100, PvzpCurves::CurveLinear);
            self.eaten_flash_countdown = self.eaten_flash_countdown.max(flash);
        }
        if self.launch_counter <= 0 {
            let launch_rate = plant_def(self.seed_type)
                .map(|d| d.launch_rate)
                .unwrap_or(2500);
            // ref: RandRangeInt(mLaunchRate - 150, mLaunchRate)
            self.launch_counter = board.rand_range_i32(launch_rate - 150, launch_rate);

            // spawn sun/coin per seed // ref: 1037-1060
            //
            // The motion matters: a sun leaves the plant with
            // COIN_MOTION_FROM_PLANT (it hops up, grows in and lands just
            // below the plant), a marigold's coin with COIN_MOTION_COIN.
            // Spawning either with the sky motion leaves the coin without a
            // launch velocity, so it lands on the spot instead of dripping out
            // of the plant.
            let (x, y) = (self.x, self.y);
            match self.seed_type {
                SeedType::SeedSunshroom => {
                    let sun = if self.state == PlantState::SunshroomSmall {
                        CoinType::CoinSmallsun
                    } else {
                        CoinType::CoinSun
                    };
                    board.add_coin(x, y, sun, CoinMotion::CoinMotionFromPlant);
                }
                SeedType::SeedSunflower => {
                    board.add_coin(x, y, CoinType::CoinSun, CoinMotion::CoinMotionFromPlant)
                }
                SeedType::SeedTwinsunflower => {
                    board.add_coin(x, y, CoinType::CoinSun, CoinMotion::CoinMotionFromPlant);
                    board.add_coin(x, y, CoinType::CoinSun, CoinMotion::CoinMotionFromPlant);
                }
                SeedType::SeedMarigold => {
                    // ref: Sexy::Rand(100) < 10 → gold
                    let coin = if board.rand(100) < 10 {
                        CoinType::CoinGold
                    } else {
                        CoinType::CoinSilver
                    };
                    board.add_coin(x, y, coin, CoinMotion::CoinMotionCoin);
                }
                _ => {}
            }

            // BIG TIME challenge double spawn // ref: 1062-1072
            if board.game_mode() == GameMode::GamemodeChallengeBigTime {
                if self.seed_type == SeedType::SeedSunflower {
                    board.add_coin(x, y, CoinType::CoinSun, CoinMotion::CoinMotionFromPlant);
                } else if self.seed_type == SeedType::SeedMarigold {
                    board.add_coin(x, y, CoinType::CoinSilver, CoinMotion::CoinMotionCoin);
                }
            }
        }
    }

    /// ref: UpdateSunShroom growth (Plant.cpp:1076-1102). The C++ waits on
    /// the grow reanimation's loop count; the logic layer uses state_countdown
    /// driven by the view (set it to the grow duration when starting).
    pub fn update_sunshroom(&mut self, board: &mut dyn PlantBoard) {
        if self.state == PlantState::SunshroomSmall {
            if self.state_countdown == 0 {
                // ref: PlayBodyReanim("anim_grow", ...) + mState = GROWING
                self.state = PlantState::SunshroomGrowing;
            }
            self.update_production_plant(board);
        } else if self.state == PlantState::SunshroomGrowing {
            // ref: aBodyReanim->mLoopCount > 0 → BIG
            self.state = PlantState::SunshroomBig;
        } else {
            self.update_production_plant(board);
        }
    }

    /// ref: Plant::UpdatePotato (Plant.cpp:1145-1195) -- the mine's whole life.
    ///
    /// Three states, in order:
    ///
    /// 1. NOTREADY (the arming delay) -- the mine is still buried. When the
    ///    countdown runs out it throws the PARTICLE_POTATO_MINE_RISE dirt
    ///    puff, plays FOLEY_DIRT_RISE and starts the rise animation.
    /// 2. POTATO_RISING -- the mine climbs out. The C++ waits on the body
    ///    reanimation's loop count; the logic layer has no reanimation, so
    ///    the view-independent equivalent is POTATO_RISE_TICKS (see the
    ///    constant's derivation).
    /// 3. POTATO_ARMED -- the mine looks for a zombie in its attack rect and
    ///    blows up on the tick it finds one, which is what kills the zombies
    ///    that would otherwise stroll across the lawn.
    ///
    /// The armed branch also re-times the glow reanimation from the distance
    /// to the closest zombie (1186-1193); that is a pure view effect and is
    /// left to the shell.
    pub fn update_potato(&mut self, board: &mut dyn PlantBoard) {
        match self.state {
            PlantState::Notready => {
                if self.state_countdown == 0 {
                    // ref: 1153-1156 -- the dirt puff, the rise track, the foley
                    let pos_x = (self.x + self.width / 2) as f32;
                    let pos_y = (self.y + self.height / 2) as f32;
                    board.add_particle(
                        crate::enums::ParticleEffect::ParticlePotatoMineRise,
                        pos_x,
                        pos_y,
                        self.render_order,
                    );
                    board.queue_sound("FOLEY_DIRT_RISE");
                    self.state = PlantState::PotatoRising;
                    self.state_countdown = POTATO_RISE_TICKS;
                }
            }
            PlantState::PotatoRising => {
                // ref: 1159-1178 -- the rise finished: arm the mine
                if self.state_countdown == 0 {
                    self.state = PlantState::PotatoArmed;
                }
            }
            PlantState::PotatoArmed => {
                // ref: 1180-1185 -- a zombie in reach sets the mine off
                if self
                    .find_target_zombie(board, self.row, PlantWeapon::Primary)
                    .is_some()
                {
                    self.do_special(board);
                }
            }
            _ => {}
        }
    }

    /// ref: UpdateGraveBuster (Plant.cpp:1104-1129) -- the two-state buster.
    ///
    /// LANDING waits on the `anim_land` loop count; the port has no
    /// reanimation in the logic layer, so the landing is carried as the
    /// tick count [GRAVEBUSTER_LANDING_TICKS] (the `anim_land` track of
    /// reanim/GraveBuster.reanim, played at 12 fps).
    /// EATING counts `mStateCountdown` down from 400 and on zero kills the
    /// gravestone under the plant, bumps `mGravesCleared`, spawns the
    /// GRAVE_BUSTER_DIE particle, dies and drops loot (DropLootPiece 12).
    pub fn update_grave_buster(&mut self, board: &mut dyn PlantBoard) {
        if self.state == PlantState::GravebusterLanding {
            // ref: 1108-1114 -- mLoopCount > 0: PlayBodyReanim("anim_idle", ...)
            if self.state_countdown == 0 {
                self.state_countdown = 400;
                self.state = PlantState::GravebusterEating;
                // AddAttachedParticle(mX + 40, mY + 40, mRenderOrder + 4, PARTICLE_GRAVE_BUSTER)
                board.add_particle(
                    crate::enums::ParticleEffect::ParticleGraveBuster,
                    (self.x + 40) as f32,
                    (self.y + 40) as f32,
                    self.render_order + 4,
                );
            }
        } else if self.state == PlantState::GravebusterEating && self.state_countdown == 0 {
            // ref: 1118-1123 -- the grave under the plant dies and counts
            board.kill_grave_stone_at(self.plant_col, self.row);
            // ref: 1125 -- AddPvzpParticle(mX + 40, mY + 80, mRenderOrder + 4, PARTICLE_GRAVE_BUSTER_DIE)
            board.add_particle(
                crate::enums::ParticleEffect::ParticleGraveBusterDie,
                (self.x + 40) as f32,
                (self.y + 80) as f32,
                self.render_order + 4,
            );
            self.die(board);
            // ref: 1127 -- mBoard->DropLootPiece(mX + 40, mY, 12)
            board.drop_loot_piece(self.x + 40, self.y, 12);
        }
    }

    /// ref: Plant::UpdateChomper (Plant.cpp:1751-1837) -- the chomper's whole
    /// cycle: spot a zombie, open up, bite, chew, swallow, reload.
    ///
    /// Two moments the C++ waits on come from the body reanimation's loop
    /// count; the logic layer has no reanimation, so each is carried as a tick
    /// count (see the constants above).
    ///
    /// 1. READY spots a target in the jaw rect and telegraphs the bite for
    ///    CHOMPER_BITE_DELAY ticks.
    /// 2. CHOMPER_BITING resolves the bite on the tick the counter hits zero:
    ///    a gargantuar / boss only takes 40 damage, a bouncing pogo or a
    ///    mid-vault pole-vaulter is missed, anything else is eaten whole.
    /// 3. CHOMPER_BITING_GOT_ONE waits out the rest of the bite animation,
    ///    then chews for CHOMPER_DIGEST_TICKS.
    /// 4. CHOMPER_DIGESTING swallows, and the swallow animation (or the missed
    ///    bite's own tail) returns it to READY.
    ///
    /// The C++ reads the reanimation with `ReanimationTryToGet`, i.e. it does
    /// not touch it when the view has none; the port has no such dependency at
    /// all.
    pub fn update_chomper(&mut self, board: &mut dyn PlantBoard) {
        match self.state {
            // ref: 1754-1761 -- a target in reach starts the bite
            PlantState::Ready => {
                if self
                    .find_target_zombie(board, self.row, PlantWeapon::Primary)
                    .is_some()
                {
                    self.state = PlantState::ChomperBiting;
                    self.state_countdown = CHOMPER_BITE_DELAY;
                }
            }
            // ref: 1763-1809 -- the jaws close
            PlantState::ChomperBiting => {
                if self.state_countdown == 0 {
                    board.queue_sound("FOLEY_BIGCHOMP");
                    let target = self.find_target_zombie(board, self.row, PlantWeapon::Primary);
                    let target = target
                        .and_then(|index| board.zombies().into_iter().find(|z| z.index == index));
                    // ref: 1770-1778 -- the big zombies are only bitten
                    let do_bite = target
                        .map(|z| {
                            matches!(
                                z.zombie_type,
                                ZombieType::ZombieGargantuar
                                    | ZombieType::ZombieRedeyeGargantuar
                                    | ZombieType::ZombieBoss
                            )
                        })
                        .unwrap_or(false);
                    // ref: 1779-1791 -- nothing there, or a jumping zombie
                    let do_miss = match target {
                        None => true,
                        Some(z) => {
                            !z.is_immobilized
                                && (is_bouncing_pogo_phase(z.phase)
                                    || matches!(
                                        z.phase,
                                        ZombiePhase::PhasePolevaulterInVault
                                            | ZombiePhase::PhasePolevaulterPreVault
                                    ))
                        }
                    };
                    if do_bite {
                        // ref: 1793-1798 -- FOLEY_SPLAT and a 40-damage chomp
                        board.queue_sound("FOLEY_SPLAT");
                        if let Some(z) = target {
                            board.damage_zombie(z.index, 40);
                        }
                        self.state = PlantState::ChomperBitingMissed;
                    } else if do_miss {
                        self.state = PlantState::ChomperBitingMissed;
                    } else {
                        // ref: 1803-1807 -- swallowed whole: no death anim
                        if let Some(z) = target {
                            board.die_with_loot(z.index);
                        }
                        self.state = PlantState::ChomperBitingGotOne;
                    }
                    // the C++ now waits on the reanimation's loop count; the
                    // bite has already been running for CHOMPER_BITE_DELAY
                    // ticks, so this is what is left of it.
                    self.state_countdown = (CHOMPER_BITE_TICKS - CHOMPER_BITE_DELAY).max(0);
                }
            }
            // ref: 1810-1823 -- swallow once the bite animation is over
            PlantState::ChomperBitingGotOne => {
                if self.state_countdown == 0 {
                    self.state = PlantState::ChomperDigesting;
                    self.state_countdown = CHOMPER_DIGEST_TICKS;
                }
            }
            // ref: 1824-1831 -- the meal is digested, reload
            PlantState::ChomperDigesting => {
                if self.state_countdown == 0 {
                    self.state = PlantState::ChomperSwallowing;
                    self.state_countdown = CHOMPER_SWALLOW_TICKS;
                }
            }
            // ref: 1832-1836 -- the swallow (or the missed bite's tail) ends
            PlantState::ChomperSwallowing | PlantState::ChomperBitingMissed
                if self.state_countdown == 0 =>
            {
                self.state = PlantState::Ready;
            }
            _ => {}
        }
    }

    /// ref: Plant::UpdateTanglekelp (Plant.cpp:1197-1264) -- the tangle kelp
    /// grabs the first swimmer in reach, sinks it 50 ticks later and drags
    /// itself under with it.
    ///
    /// The attached grab reanimation (`AddAttachedReanim`, 1221-1227) is a
    /// view-side effect with no analogue in the logic layer.
    pub fn update_tanglekelp(&mut self, board: &mut dyn PlantBoard) {
        if self.state != PlantState::TanglekelpGrabbing {
            if let Some(zombie_index) =
                self.find_target_zombie(board, self.row, PlantWeapon::Primary)
            {
                // ref: 1204-1207
                board.queue_sound("FOLEY_FLOOP");
                self.state = PlantState::TanglekelpGrabbing;
                self.state_countdown = 100;
                board.zombie_pool_splash(zombie_index);
                self.target_zombie_index = Some(zombie_index);
            }
        } else {
            let target_alive = self
                .target_zombie_index
                .is_some_and(|index| board.zombies().iter().any(|z| z.index == index));
            // ref: 1234-1242 -- halfway through, the victim is dragged under
            if self.state_countdown == 50 && target_alive {
                if let Some(index) = self.target_zombie_index {
                    board.drag_zombie_under(index);
                    board.zombie_pool_splash(index);
                }
            }
            // ref: 1244-1252 -- the splash twenty ticks before the end
            if self.state_countdown == 20 {
                let render_order = crate::board::Board::make_render_order(
                    crate::enums::RenderLayer::RenderLayerParticle,
                    self.row,
                    0,
                );
                // ref: 1247-1248 -- the splash reanimation, scaled 1.3
                board.add_splash_reanim(
                    self.x as f32 - 23.0,
                    self.y as f32 + 7.0,
                    render_order,
                    1.3,
                    1.3,
                );
                board.add_particle(
                    crate::enums::ParticleEffect::ParticlePlantingPool,
                    self.x as f32 + 31.0,
                    self.y as f32 + 64.0,
                    render_order,
                );
                board.queue_sound("FOLEY_ZOMBIE_ENTERING_WATER");
            }
            // ref: 1254-1262 -- the plant and its catch die together;
            // Plant::Die itself takes the tangle kelp's target with it.
            if self.state_countdown == 0 {
                self.die(board);
            }
        }
    }

    /// ref: Plant::FindSquashTarget (Plant.cpp:1424-1481) -- the squash's
    /// own target picker. A zombie qualifies when it is in the squash's row
    /// (or is the boss), still has a head, is not already held by a tangle
    /// kelp and can be hurt by the squash. The squash cannot catch a
    /// pole-vaulter mid-vault/starting-vault, a snorkel or dolphin mid-pool
    /// entry, a dolphin rider, or a bobsled team still carrying its sled.
    ///
    /// The reach is measured against the plant's attack rect: a zombie
    /// counts up to 70 px (110 while eating) outside it, and further when it
    /// walks backwards or is one of the fast/hopping types. The zombie the
    /// squash is already aiming at wins immediately; otherwise the closest
    /// one is kept.
    pub fn find_squash_target(&self, board: &mut dyn PlantBoard) -> Option<usize> {
        let attack_rect = self.attack_rect(PlantWeapon::Primary, board);
        let scary_potter = crate::challenge_defs::is_scary_potter_level(board.game_mode());
        let mut closest: Option<usize> = None;
        let mut closest_range = 0i32;

        for z in board.zombies() {
            if z.row != self.row && z.zombie_type != ZombieType::ZombieBoss {
                continue;
            }
            if !z.has_head
                || z.is_tangle_kelp_target
                || !board.zombie_effects_damage(z.index, self.seed_type)
            {
                continue;
            }

            let zombie_rect = z.rect;
            let phase_ok = if z.phase == ZombiePhase::PhasePolevaulterPreVault {
                zombie_rect.x < self.x + 20
            } else {
                !matches!(
                    z.phase,
                    ZombiePhase::PhasePolevaulterInVault
                        | ZombiePhase::PhaseSnorkelIntoPool
                        | ZombiePhase::PhaseDolphinIntoPool
                        | ZombiePhase::PhaseDolphinRiding
                        | ZombiePhase::PhaseDolphinInJump
                ) && !z.bobsled_with_sled
            };
            if !phase_ok {
                continue;
            }

            let range = -Rect::overlap(&attack_rect, &zombie_rect);
            if range > if z.is_eating { 110 } else { 70 } {
                continue;
            }

            let mut plant_x = attack_rect.x;
            if matches!(
                z.phase,
                ZombiePhase::PhasePolevaulterPostVault
                    | ZombiePhase::PhasePolevaulterPreVault
                    | ZombiePhase::PhaseDolphinWalkingInPool
            ) || matches!(z.zombie_type, ZombieType::ZombieImp | ZombieType::ZombieFootball)
                || scary_potter
            {
                plant_x = attack_rect.x - 60;
            }

            if z.walking_backwards || zombie_rect.x + zombie_rect.width >= plant_x {
                if self.target_zombie_index == Some(z.index) {
                    return Some(z.index);
                }
                if closest.is_none() || range < closest_range {
                    closest = Some(z.index);
                    closest_range = range;
                }
            }
        }

        closest
    }

    /// ref: Plant::DoSquashDamage (Plant.cpp:1404-1422) -- the squash's
    /// 1800-damage slam: every live zombie on its row (or the boss) that can
    /// be hurt by the squash and overlaps its attack rect (with 20 px of
    /// grace for the football zombie) takes 1800 with flags 18
    /// (DAMAGE_HITS_SHIELD_AND_BODY | DAMAGE_DOESNT_LEAVE_BODY).
    pub fn do_squash_damage(&mut self, board: &mut dyn PlantBoard) {
        let attack_rect = self.attack_rect(PlantWeapon::Primary, board);
        let targets: Vec<usize> = board
            .zombies()
            .into_iter()
            .filter(|z| {
                (z.row == self.row || z.zombie_type == ZombieType::ZombieBoss)
                    && board.zombie_effects_damage(z.index, self.seed_type)
            })
            .filter(|z| {
                let grace = if z.zombie_type == ZombieType::ZombieFootball {
                    -20
                } else {
                    0
                };
                Rect::overlap(&attack_rect, &z.rect) > grace
            })
            .map(|z| z.index)
            .collect();
        for index in targets {
            // ref: 1418 -- TakeDamage(1800, 18U)
            board.damage_zombie_with_flags(index, 1800, 18);
        }
    }

    /// ref: Plant::UpdateSquash (Plant.cpp:1483-1580) -- the squash's state
    /// machine. It spots a target in NOTREADY, looks at it for 80 ticks,
    /// crouches for 45, leaps toward the target's lead position (at 30 ticks
    /// ahead), slams 1800 damage 5 ticks into the fall, and then either
    /// drowns in a pool square or lands with a board shake + dust puff and
    /// disappears after 100 more ticks.
    ///
    /// The animation swaps (anim_lookleft/anim_lookright, anim_jumpup,
    /// anim_jumpdown) are view-side; the timing they carry is the state
    /// countdown here.
    pub fn update_squash(&mut self, board: &mut dyn PlantBoard) {
        match self.state {
            PlantState::Notready => {
                if let Some(index) = self.find_squash_target(board) {
                    // ref: 1493-1498
                    self.target_zombie_index = Some(index);
                    let lead_x = board.zombie_target_lead_x(index, 0.0);
                    self.target_x = (lead_x - self.width as f32 / 2.0) as i32;
                    self.state = PlantState::SquashLook;
                    self.state_countdown = SQUASH_LOOK_TICKS;
                    board.queue_sound("FOLEY_SQUASH_HMM");
                }
            }
            PlantState::SquashLook => {
                if self.state_countdown <= 0 {
                    // ref: 1505-1507
                    self.state = PlantState::SquashPreLaunch;
                    self.state_countdown = SQUASH_PRE_LAUNCH_TICKS;
                }
            }
            PlantState::SquashPreLaunch => {
                if self.state_countdown <= 0 {
                    // ref: 1514-1522
                    if let Some(index) = self.find_squash_target(board) {
                        let lead_x = board.zombie_target_lead_x(index, 30.0);
                        self.target_x = (lead_x - self.width as f32 / 2.0) as i32;
                    }
                    self.state = PlantState::SquashRising;
                    self.state_countdown = SQUASH_RISING_TICKS;
                    self.render_order = crate::board::Board::make_render_order(
                        crate::enums::RenderLayer::RenderLayerParticle,
                        self.row,
                        0,
                    );
                }
            }
            PlantState::SquashRising
            | PlantState::SquashFalling
            | PlantState::SquashDoneFalling => {
                // ref: 1527-1528 -- where it will land and on which column
                let target_col =
                    board.pixel_to_grid_x_keep_on_board(self.target_x, self.y);
                let dest_y = board.grid_to_pixel_y(target_col, self.row) + 8;

                if self.state == PlantState::SquashRising {
                    // ref: 1530-1540 -- leap from the original square toward
                    // the target, 120 px above the landing line
                    self.x = animate_curve(
                        SQUASH_RISING_TICKS,
                        20,
                        self.state_countdown,
                        board.grid_to_pixel_x(self.plant_col, self.start_row),
                        self.target_x,
                        PvzpCurves::CurveEaseInOut,
                    );
                    self.y = animate_curve(
                        SQUASH_RISING_TICKS,
                        20,
                        self.state_countdown,
                        board.grid_to_pixel_y(self.plant_col, self.start_row),
                        dest_y - 120,
                        PvzpCurves::CurveEaseInOut,
                    );
                    if self.state_countdown == 0 {
                        self.state = PlantState::SquashFalling;
                        self.state_countdown = SQUASH_FALLING_TICKS;
                    }
                } else if self.state == PlantState::SquashFalling {
                    // ref: 1542-1571 -- straight down; the slam lands at 5
                    self.y = animate_curve(
                        SQUASH_FALLING_TICKS,
                        0,
                        self.state_countdown,
                        dest_y - 120,
                        dest_y,
                        PvzpCurves::CurveLinear,
                    );
                    if self.state_countdown == 5 {
                        self.do_squash_damage(board);
                    }
                    if self.state_countdown == 0 {
                        if board.is_pool_square(target_col, self.row) {
                            // ref: 1553-1559 -- a splash and it drowns
                            board.queue_sound("FOLEY_SPLAT");
                            board.queue_sound("SOUND_ZOMBIESPLASH");
                            board.add_splash_reanim(
                                self.x as f32 - 11.0,
                                self.y as f32 + 20.0,
                                self.render_order + 1,
                                1.0,
                                1.0,
                            );
                            self.die(board);
                        } else {
                            // ref: 1563-1569 -- thump, shake, dust
                            self.state = PlantState::SquashDoneFalling;
                            self.state_countdown = SQUASH_DONE_TICKS;
                            board.shake_board(1, 4);
                            board.queue_sound("FOLEY_THUMP");
                            let offset_y = if board.stage_has_roof() { 69.0 } else { 80.0 };
                            board.add_particle(
                                crate::enums::ParticleEffect::ParticleDustSquash,
                                self.x as f32 + 40.0,
                                self.y as f32 + offset_y,
                                self.render_order + 4,
                            );
                        }
                    }
                } else if self.state_countdown == 0 {
                    // ref: 1573-1579
                    self.die(board);
                }
            }
            _ => {}
        }
    }
    /// ref: Plant::UpdateIceShroom (Plant.cpp:1603-1610) -- an awake
    /// ice-shroom arms its fuse on its first update; the shared DoSpecial
    /// countdown then runs it down and fires the freeze 100 ticks later. A
    /// sleeping one (a daytime lawn before the coffee bean wakes it) does
    /// nothing, and the state guard keeps the countdown from being re-armed.
    pub fn update_ice_shroom(&mut self) {
        if !self.is_asleep && self.state != PlantState::DoingSpecial {
            self.state = PlantState::DoingSpecial;
            self.do_special_countdown = 100;
        }
    }

    /// ref: `Plant::UpdateDoomShroom` (Plant.cpp:1583-1601) -- an awake doom
    /// shroom lights its fuse on the first update (the same 100-tick fuse the
    /// ice-shroom uses), plays the reverse-explosion foley and switches its
    /// body animation to `anim_explode` at 23 fps. A sleeping one (daytime
    /// lawn before a coffee bean wakes it) stays untouched.
    pub fn update_doom_shroom(&mut self, board: &mut dyn PlantBoard) {
        if self.is_asleep || self.state == PlantState::DoingSpecial {
            return;
        }
        self.state = PlantState::DoingSpecial;
        self.do_special_countdown = 100;
        // ref: 1594-1600 -- anim_explode / 23 fps / play-once-and-hold and
        // the three head shake overrides are derived by the draw path from
        // the special state; the only core-visible side effect is the foley.
        board.queue_sound("FOLEY_REVERSE_EXPLOSION");
    }

    /// ref: Plant::DoSpecial (4291-4404) -- the instant-effect plants.
    ///
    /// The area blasts the port can resolve: the cherry bomb catches
    /// everything in a 115 px circle around itself (one row up and one down),
    /// the jalapeno burns its whole row, the ice-shroom freezes the lawn and
    /// the potato mine blows up a 60 px circle centred 20 px left of itself.
    /// The doom-shroom blasts a 250 px circle over three rows each way, kills
    /// the plants on its own square, leaves a crater and removes itself too.
    /// All of them remove the plant afterwards.
    ///
    /// Not ported yet (the branches of the same switch): blover, umbrella
    /// leaf.
    pub fn do_special(&mut self, board: &mut dyn PlantBoard) {
        // ref: 4293-4295 -- the blast is centred on the plant's own rect
        let pos_x = self.x + self.width / 2;
        let pos_y = self.y + self.height / 2;
        match self.seed_type {
            SeedType::SeedCherrybomb => {
                // ref: 4310-4320 -- FOLEY_CHERRYBOMB + FOLEY_JUICY, a 115 px
                // circle over the row above and below, then the plant is gone
                board.queue_sound("FOLEY_CHERRYBOMB");
                board.queue_sound("FOLEY_JUICY");
                board.kill_all_zombies_in_radius(
                    self.row,
                    pos_x,
                    pos_y,
                    115,
                    1,
                    true,
                    self.seed_type,
                );
                // ref: 4316 -- the blast leaves a Powie at the plant's centre
                board.add_particle(
                    crate::enums::ParticleEffect::ParticlePowie,
                    pos_x as f32,
                    pos_y as f32,
                    crate::enums::RenderLayer::RenderLayerTop as i32,
                );
                self.die(board);
            }
            SeedType::SeedDoomshroom => {
                // ref: 4322-4334 -- SOUND_DOOMSHROOM, a 250 px blast reaching
                // three rows each way (every damage range), the plants on its
                // own square die, the Doom particle, a crater lasting 18000
                // ticks, and the shroom itself is gone.
                board.queue_sound("SOUND_DOOMSHROOM");
                board.kill_all_zombies_in_radius(
                    self.row,
                    pos_x,
                    pos_y,
                    250,
                    3,
                    true,
                    self.seed_type,
                );
                board.kill_all_plants_near_doom(self.plant_col, self.row);
                board.add_particle(
                    crate::enums::ParticleEffect::ParticleDoom,
                    pos_x as f32,
                    pos_y as f32,
                    crate::enums::RenderLayer::RenderLayerTop as i32,
                );
                board.add_a_crater(self.plant_col, self.row, 18000);
                self.die(board);
            }
            SeedType::SeedJalapeno => {
                // ref: 4336-4348 -- DoFwoosh + BurnRow, then the plant is gone
                board.queue_sound("FOLEY_JALAPENO_IGNITE");
                board.queue_sound("FOLEY_JUICY");
                board.burn_row(self.row, self.seed_type);
                self.die(board);
            }
            // ref: 4360-4369 -- FOLEY_FROZEN, IceZombies, then the plant is gone
            SeedType::SeedIceshroom => {
                board.queue_sound("FOLEY_FROZEN");
                board.ice_zombies();
                board.add_particle(
                    crate::enums::ParticleEffect::ParticleIceTrap,
                    pos_x as f32,
                    pos_y as f32,
                    crate::enums::RenderLayer::RenderLayerTop as i32,
                );
                self.die(board);
            }
            // ref: 4371-4385 -- the potato mine blast, centred 20 px left of the
            // plant's own centre, with the effect drawn back at the middle
            SeedType::SeedPotatomine => {
                let blast_x = self.x + self.width / 2 - 20;
                let blast_y = self.y + self.height / 2;
                board.queue_sound("SOUND_POTATO_MINE");
                board.kill_all_zombies_in_radius(
                    self.row,
                    blast_x,
                    blast_y,
                    60,
                    0,
                    false,
                    self.seed_type,
                );
                // ref: 4380-4381 -- the effect rides the particle layer
                let order = crate::board::Board::make_render_order(
                    crate::enums::RenderLayer::RenderLayerParticle,
                    self.row,
                    0,
                );
                board.add_particle(
                    crate::enums::ParticleEffect::ParticlePotatoMine,
                    blast_x as f32 + 20.0,
                    blast_y as f32,
                    order,
                );
                self.die(board);
            }
            // ref: 4387-4400 -- the coffee bean wakes the sleeping plant under
            // it, starts its crumble animation and plays the coffee foley.
            SeedType::SeedInstantCoffee => {
                // ref: 4389-4393 -- GetTopPlantAt(..., TOPPLANT_ONLY_NORMAL_POSITION)
                // then aPlant->mWakeUpCounter = 100 when it is asleep.
                board.wake_sleeping_plant_at(self.plant_col, self.row);
                self.state = PlantState::DoingSpecial;
                self.state_countdown = COFFEE_CRUMBLE_TICKS;
                board.queue_sound("FOLEY_COFFEE");
            }
            // ref: 4299-4307 -- the blover starts its gust once: every
            // airborne balloon zombie is blown away and the fog turns around.
            SeedType::SeedBlover => {
                if self.state != PlantState::DoingSpecial {
                    self.state = PlantState::DoingSpecial;
                    board.blow_away_fliers();
                }
            }
            // ref: 4350-4361 -- the umbrella leaf opens for its reflect: the
            // triggered state holds for 5 ticks before UpdateUmbrella moves
            // it to REFLECTING (which checks the block animation's loop).
            SeedType::SeedUmbrella => {
                if self.state != PlantState::UmbrellaTriggered
                    && self.state != PlantState::UmbrellaReflecting
                {
                    self.state = PlantState::UmbrellaTriggered;
                    self.state_countdown = UMBRELLA_TRIGGER_TICKS;
                }
            }
            _ => {}
        }
    }

    /// ref: Plant::RemoveEffects (Plant.cpp:2308-2318) -- the particle half.
    /// The shell owns the live particle system; killing it by its attachment
    /// handle is the port's `mApp->RemoveParticle(mParticleID)`.
    fn remove_particle_effects(&mut self, board: &mut dyn PlantBoard) {
        if let Some(attachment) = self.particle_attachment.take() {
            board.detach_particle_type(
                attachment,
                crate::enums::ParticleEffect::ParticleLanternShine,
            );
        }
    }

    /// ref: Plant::Die (4931-4964) -- the logic half. A tangle kelp on the
    /// board takes its catch with it (DieWithLoot on mTargetZombieID); the
    /// view half (removing the reanimation, the ladder it holds up) rides on
    /// `dead`: the board skips a dead plant and the draw path drops it.
    pub fn die(&mut self, board: &mut dyn PlantBoard) {
        if self.plant_col >= 0 && self.seed_type == SeedType::SeedTanglekelp {
            if let Some(index) = self.target_zombie_index {
                if board.zombies().iter().any(|z| z.index == index) {
                    board.die_with_loot(index);
                }
            }
        }
        self.dead = true;
        // ref: 4942-4943 -- Die calls RemoveEffects, which kills the plant's
        // particle system (the plantern's lantern shine).
        self.remove_particle_effects(board);
        // ref: 4945-4952 -- a plant leaving the board takes the ladder on its
        // square with it; the flying coffee bean never carries one
        if !crate::plant_table::is_flying(self.seed_type)
            && self.plant_col >= 0
            && self.row >= 0
        {
            board.remove_ladder_at(self.plant_col, self.row);
        }
        // ref: 4954-4963 -- the flower pot left under the dead plant resumes
        // its body animation at a fresh random rate
        if self.plant_col >= 0 && self.row >= 0 {
            board.plant_died(self);
        }
    }

    /// ref: Plant::Squish (Plant.cpp:2320-2359) -- a plant run over by the
    /// zamboni. An awake instant-effect plant fires DoSpecial instead of
    /// flattening (a sleeping one just flattens), an armed potato mine
    /// detonates, and a squash that already left NOTREADY is skipped.
    /// Everything else becomes flattened for 500 ticks and stops acting.
    pub fn squish(&mut self, board: &mut dyn PlantBoard) {
        if self.not_on_ground() {
            return;
        }
        if !self.is_asleep {
            if matches!(
                self.seed_type,
                SeedType::SeedCherrybomb
                    | SeedType::SeedJalapeno
                    | SeedType::SeedDoomshroom
                    | SeedType::SeedIceshroom
            ) {
                self.do_special(board);
                return;
            }
            if self.seed_type == SeedType::SeedPotatomine
                && self.state != PlantState::Notready
            {
                self.do_special(board);
                return;
            }
        }
        if self.seed_type == SeedType::SeedSquash && self.state != PlantState::Notready {
            return;
        }

        self.squished = true;
        self.disappear_countdown = 500;
        board.queue_sound("FOLEY_SQUISH");
        // ref: 2347 -- RemoveEffects kills the plant's particle system (the
        // plantern's lantern shine); the remaining view effects draw from the
        // plant state.
        self.remove_particle_effects(board);
        // ref: 2349-2353 -- a ladder standing on the square dies with the plant
        board.remove_ladder_at(self.plant_col, self.row);
        // ref: 2355-2358 -- iZombie's IZombiePlantDropRemainingSun is not
        // ported (the challenge layer has no plant-drop sun yet)
    }

    /// ref: Plant::SpikeweedAttack (Plant.cpp:1267-1279) -- arm the attack
    /// state for 100 ticks. The tick's sound (SOUND_THROW) and the attack
    /// reanimation are view-side; the state is what gates the damage ticks.
    fn spikeweed_attack(&mut self) {
        if self.state != PlantState::SpikeweedAttacking {
            self.state = PlantState::SpikeweedAttacking;
            self.state_countdown = 100;
        }
    }

    /// ref: Plant::UpdateSpikeweed (Plant.cpp:1281-1311) -- the spikeweed /
    /// spikerock trigger: while attacking, the damage lands on the animation's
    /// own frames (spikeweed once at 75; spikerock at 70 and 32); otherwise
    /// any zombie standing in the spikes starts the attack.
    fn update_spikeweed(&mut self, board: &mut dyn PlantBoard) {
        if self.state == PlantState::SpikeweedAttacking {
            if self.state_countdown == 0 {
                self.state = PlantState::Notready;
            } else if self.seed_type == SeedType::SeedSpikerock {
                if self.state_countdown == 70 || self.state_countdown == 32 {
                    // ref: 1292-1295 -- DoRowAreaDamage(20, 33U)
                    self.do_row_area_damage(board, 20, 33);
                }
            } else if self.state_countdown == 75 {
                // ref: 1297-1300
                self.do_row_area_damage(board, 20, 33);
            }
        } else if self
            .find_target_zombie(board, self.row, PlantWeapon::Primary)
            .is_some()
        {
            self.spikeweed_attack();
        }
    }

    /// ref: Plant::UpdateTorchwood (Plant.cpp:1377-1402) -- every live pea or
    /// snow pea of this row whose rectangle overlaps the torchwood's 30-px
    /// attack strip by at least 10 px is converted. A pea becomes a fireball,
    /// a snow pea becomes an ordinary pea. Projectiles that already passed
    /// this torchwood (the grid marker) are ignored by the conversion guard.
    fn update_torchwood(&mut self, board: &mut dyn PlantBoard) {
        let attack_rect = self.attack_rect(PlantWeapon::Primary, board);
        for projectile in board.projectiles() {
            if projectile.dead {
                continue;
            }
            if projectile.row != self.row {
                continue;
            }
            if !matches!(
                projectile.projectile_type,
                ProjectileType::ProjectilePea | ProjectileType::ProjectileSnowpea
            ) {
                continue;
            }
            if Rect::overlap(&attack_rect, &projectile.rect) >= 10 {
                match projectile.projectile_type {
                    ProjectileType::ProjectilePea => {
                        board.convert_projectile_to_fireball(projectile.index, self.plant_col)
                    }
                    ProjectileType::ProjectileSnowpea => {
                        board.convert_projectile_to_pea(projectile.index, self.plant_col)
                    }
                    _ => {}
                }
            }
        }
    }

    /// The plant's per-tick logic -- the dispatcher the board calls.
    ///
    /// ref: Plant::Update (Plant.cpp:2855-2877) -> Plant::UpdateAbilities
    /// (Plant.cpp:2513-2590). The C++ picks exactly one ability by seed type
    /// (an if/else chain), then adds the shooter behaviour on top for the
    /// shooter subclass.
    ///
    /// The order matters and is preserved here:
    ///
    /// 1. the shooter's *aim* countdown (C++ `UpdateShooting`, 3204-3240) runs
    ///    before the ability dispatch,
    /// 2. the ability dispatch picks one branch by seed type,
    /// 3. the shooter's *fire* behaviour (C++ `UpdateShooter`, 945-997) runs
    ///    after it, for the shooter subclass only.
    ///
    /// The abilities that have no port yet are named in the comments; they
    /// have no logic to run, so the chain falls through to the next branch
    /// exactly as the C++ does when a branch does nothing.
    pub fn update(&mut self, board: &mut dyn PlantBoard) {
        // ref: Plant::IsInPlay (Plant.cpp:2734-2737) -- a plant standing on the
        // zen-garden / tree-of-wisdom board is driven by that garden's own
        // logic, not by the lawn abilities (UpdateAbilities returns at once).
        if matches!(
            board.game_mode(),
            GameMode::GamemodeChallengeZenGarden | GameMode::GamemodeTreeOfWisdom
        ) {
            return;
        }
        // ref: 2515 -- IsInPlay() only excludes a plant that is off the board
        // and the zen garden; NOTREADY is *not* an early-out. A buried potato
        // mine does all of its work while it is not ready (the rise, the
        // arming countdown), so the port must not skip a not-ready plant here.
        // ref: 2518-2526 -- a plant doing its special (and a squished one)
        // counts its disappear counter down and dies when it drops below
        // zero. This is what removes the blover after its gust and the
        // ice/doom shroom after their fuse fired; ticking this only for a
        // squished plant left the blower on the lawn forever.
        if self.state == PlantState::DoingSpecial || self.squished {
            self.disappear_countdown -= 1;
            if self.disappear_countdown < 0 {
                self.die(board);
                return;
            }
        }
        // ref: 2528-2539 -- the coffee bean's wake counter ticks before every
        // ability; FOLEY_WAKEUP plays at 60 and SetSleeping(false) at zero.
        if self.wake_up_counter > 0 {
            self.wake_up_counter -= 1;
            if self.wake_up_counter == 60 {
                board.queue_sound("FOLEY_WAKEUP");
            }
            if self.wake_up_counter == 0 {
                self.set_sleeping(false);
            }
        }
        // ref: 2541-2542 -- a sleeping plant does not shoot, count states or
        // run its ability; a squished plant never acts again either.
        if self.is_asleep || self.squished {
            // the view's Animate still counts the bite flash down
            if self.eaten_flash_countdown > 0 {
                self.eaten_flash_countdown -= 1;
            }
            return;
        }
        // ref: 2544 -- UpdateShooting() (the aim countdown) runs first
        self.update_shooting(board);

        // ref: 2546-2547 -- the state countdown ticks down before the
        // abilities run, so a plant that reaches zero arms on this very tick
        if self.state_countdown > 0 {
            self.state_countdown -= 1;
        }

        // ref: 2549-2553 -- a wall-nut bowling board hands its whole ability
        // pass to UpdateBowling and returns: the ball does not shoot, does not
        // produce and has no special fuse
        if board.is_wallnut_bowling() {
            self.update_bowling(board);
        } else {
            // ref: 2555-2576 -- the ability dispatch, one branch per seed type
            match self.seed_type {
                SeedType::SeedSunshroom => self.update_sunshroom(board),
                SeedType::SeedSunflower | SeedType::SeedTwinsunflower => {
                    self.update_production_plant(board)
                }
                SeedType::SeedMarigold => self.update_production_plant(board),
                SeedType::SeedPotatomine => self.update_potato(board),
                SeedType::SeedChomper => self.update_chomper(board),
                SeedType::SeedGravebuster => self.update_grave_buster(board),
                SeedType::SeedTorchwood => self.update_torchwood(board),
                SeedType::SeedInstantCoffee => self.update_coffee_bean(board),
                SeedType::SeedIceshroom => self.update_ice_shroom(),
                SeedType::SeedDoomshroom => self.update_doom_shroom(board),
                SeedType::SeedTanglekelp => self.update_tanglekelp(board),
                SeedType::SeedSquash => self.update_squash(board),
                // ref: 2573-2574 -- the spikeweed / spikerock attack trigger
                SeedType::SeedSpikeweed | SeedType::SeedSpikerock => {
                    self.update_spikeweed(board)
                }
                // ref: 2559-2561 -- the flower pot and lily pad are immune for
                // 100 ticks after planting (UpdateFlowerPot / UpdateLilypad)
                SeedType::SeedFlowerpot => self.update_flower_pot(),
                SeedType::SeedLilypad => self.update_lilypad(),
                // ref: 2562 -- the imitater's morph
                SeedType::SeedImitater => self.update_imitater(board),
                // ref: 2564-2568 -- umbrella, cob cannon, cactus and the
                // magnet family
                SeedType::SeedUmbrella => self.update_umbrella(board),
                SeedType::SeedCobcannon => self.update_cobcannon(),
                SeedType::SeedCactus => self.update_cactus(board),
                SeedType::SeedMagnetshroom => self.update_magnet_shroom(board),
                SeedType::SeedGoldMagnet => self.update_gold_magnet_shroom(board),
                // ref: 2576 -- the scaredy shroom's hide/show state machine
                SeedType::SeedScaredyshroom => self.update_scaredy_shroom(board),
                // ref: UpdateBlover (1612-1620) -- only swaps the body
                // reanimation back to its idle loop after the gust; the view
                // owns that, so the logic has nothing to do here.
                _ => {}
            }

            // ref: 2578-2581 -- the shooter subclass fires on top of its ability
            if plant_def(self.seed_type).map(|d| d.sub_class) == Some(PlantSubClass::Shooter) {
                self.update_shooter(board);
            }

            // ref: 2582-2589 -- the instant-effect fuse. A cherry bomb lights it
            // when it is planted, the counter ticks down here and `DoSpecial` runs
            // on the tick it reaches zero. Without this the planted bomb sat there
            // forever: the zombies walked past the plant that never went off.
            if self.do_special_countdown > 0 {
                self.do_special_countdown -= 1;
                if self.do_special_countdown == 0 {
                    self.do_special(board);
                }
            }
        }

        // ref: Animate (3431-3433) -- the spawn/bite flash countdown ticks down
        // every frame so the plant returns to its normal colour. Without it the
        // sunflower stayed in its bright spawn colour forever.
        if self.eaten_flash_countdown > 0 {
            self.eaten_flash_countdown -= 1;
        }
    }

    /// ref: Plant::UpdateBowling (Plant.cpp:2361-2511) -- the wall-nut rolls
    /// down the lawn, bounces between lanes and flattens what it meets.
    ///
    /// The C++ reads its speed off the reanimation's `_ground` track
    /// (2364-2372); the port has no reanim in the logic layer, so the two
    /// constants below carry that measurement (see their doc comments).
    fn update_bowling(&mut self, board: &mut dyn PlantBoard) {
        // ref: 2363-2376 -- only the wall-nut family carries the reanimation's
        // `_ground` track, so only they roll and re-aim. The C++ still runs
        // UpdateBowling for every plant on a bowling board; the rest simply
        // find no track and no row to switch to, which is the same outcome as
        // this early return.
        if !matches!(
            self.seed_type,
            SeedType::SeedWallnut | SeedType::SeedExplodeONut | SeedType::SeedGiantWallnut
        ) {
            return;
        }
        // ref: 2367-2375 -- the ball walks left-to-right and leaves the level
        // once it passes the lawn's right edge
        let speed = if self.seed_type == SeedType::SeedGiantWallnut {
            BOWLING_ROLL_SPEED_GIANT
        } else {
            BOWLING_ROLL_SPEED
        };
        // mX -= aSpeed with aSpeed negative, i.e. the nut rolls to the right.
        // The integer x only takes whole steps; the rest waits in
        // `roll_subpixel` (the C++ keeps mX as a float).
        self.roll_subpixel += speed;
        let step = self.roll_subpixel.trunc();
        if step >= 1.0 {
            self.x += step as i32;
            self.roll_subpixel -= step;
        }
        if self.x > crate::constants::BOARD_WIDTH {
            self.die(board);
            return;
        }

        // ref: 2377-2384 -- the lane change is a two-pixel-per-tick slide
        match self.state {
            PlantState::BowlingUp => self.y -= 2,
            PlantState::BowlingDown => self.y += 2,
            _ => {}
        }

        // ref: 2385-2387 -- nothing else happens until the ball is back on a
        // lane's baseline
        let distance_to_grid = board.ground_pixel_y(self.row) - self.y;
        if !(-2..=2).contains(&distance_to_grid) {
            return;
        }

        // ref: 2389-2397 -- the top and bottom lanes turn the ball around
        let mut new_state = self.state;
        if self.state == PlantState::BowlingUp && self.row <= 0 {
            new_state = PlantState::BowlingDown;
        } else if self.state == PlantState::BowlingDown && self.row >= 4 {
            new_state = PlantState::BowlingUp;
        }

        // ref: 2399-2497 -- whatever stands in the lane takes the hit
        if let Some(index) = self.find_target_zombie(board, self.row, PlantWeapon::Primary) {
            let pos_x = self.x + self.width / 2;
            let pos_y = self.y + self.height / 2;
            let target = board.zombies().into_iter().find(|z| z.index == index);
            let helm = target
                .map(|z| z.helm_type)
                .unwrap_or(HelmType::HelmtypeNone);
            let shield = target
                .map(|z| z.shield_type)
                .unwrap_or(ShieldType::ShieldtypeNone);

            if self.seed_type == SeedType::SeedExplodeONut {
                // ref: 2405-2418 -- the explode-o-nut clears the row band and
                // takes itself out
                board.queue_sound("FOLEY_CHERRYBOMB");
                board.queue_sound("SOUND_BOWLINGIMPACT2");
                board.kill_all_zombies_in_radius(
                    self.row,
                    pos_x,
                    pos_y,
                    90,
                    1,
                    true,
                    self.seed_type,
                );
                // ref: 2412 -- PARTICLE_POWIE on the top layer (the C++ passes
                // the bare layer id; the port uses the same MakeRenderOrder
                // the cherry bomb's own blast uses)
                board.add_particle(
                    crate::enums::ParticleEffect::ParticlePowie,
                    pos_x as f32,
                    pos_y as f32,
                    crate::board::Board::make_render_order(
                        crate::enums::RenderLayer::RenderLayerTop,
                        0,
                        0,
                    ),
                );
                self.die(board);
                return;
            }

            // ref: 2420-2421 -- the impact foley (the C++ also shakes the
            // board here; the port has no screen shake)
            board.queue_sound("FOLEY_BOWLINGIMPACT");
            if self.seed_type == SeedType::SeedGiantWallnut {
                // ref: 2423-2426
                board.damage_zombie(index, 1800);
            } else if shield == ShieldType::ShieldtypeDoor && self.state != PlantState::Notready {
                // ref: 2427-2430 -- the door cushions nothing against a ball
                board.damage_zombie(index, 1800);
            } else if shield != ShieldType::ShieldtypeNone {
                // ref: 2431-2434
                board.damage_zombie_shield(index, 400);
            } else if helm != HelmType::HelmtypeNone {
                // ref: 2435-2447 -- the pail rings, the cone clatters
                if helm == HelmType::HelmtypePail {
                    board.queue_sound("FOLEY_SHIELD_HIT");
                } else if helm == HelmType::HelmtypeTrafficCone {
                    board.queue_sound("FOLEY_PLASTIC_HIT");
                }
                board.damage_zombie_helm(index, 900);
            } else {
                // ref: 2448-2451
                board.damage_zombie(index, 1800);
            }

            // ref: 2453-2480 -- a wall-nut that keeps hitting hands out coins on
            // a replay or past adventure 10 (the Roll Some Heads achievement
            // rides on the fifth hit; achievements are the shell's job)
            if (!board.is_first_time_adventure() || board.level() > 10)
                && self.seed_type == SeedType::SeedWallnut
            {
                self.launch_counter += 1;
                let coins: &[(i32, CoinType)] = match self.launch_counter {
                    2 => &[(0, CoinType::CoinSilver)],
                    3 => &[(-5, CoinType::CoinSilver), (5, CoinType::CoinSilver)],
                    4 => &[
                        (-10, CoinType::CoinSilver),
                        (0, CoinType::CoinSilver),
                        (10, CoinType::CoinSilver),
                    ],
                    n if n >= 5 => &[(0, CoinType::CoinGold)],
                    _ => &[],
                };
                if !coins.is_empty() {
                    board.queue_sound("FOLEY_SPAWN_SUN");
                    for (offset, coin_type) in coins {
                        board.add_coin(
                            pos_x + *offset,
                            pos_y,
                            *coin_type,
                            CoinMotion::CoinMotionCoin,
                        );
                    }
                }
            }

            // ref: 2482-2496 -- the ball glances into a neighbouring lane
            if self.seed_type != SeedType::SeedGiantWallnut {
                if self.row == 4 || self.state == PlantState::BowlingDown {
                    new_state = PlantState::BowlingUp;
                } else if self.row == 0 || self.state == PlantState::BowlingUp {
                    new_state = PlantState::BowlingDown;
                } else {
                    new_state = if board.rand(2) != 0 {
                        PlantState::BowlingUp
                    } else {
                        PlantState::BowlingDown
                    };
                }
            }
        }

        // ref: 2499-2510 -- move into the new lane and re-sort the draw order
        if new_state == PlantState::BowlingUp {
            self.row -= 1;
            self.state = PlantState::BowlingUp;
            self.render_order = board.plant_render_order(self);
        } else if new_state == PlantState::BowlingDown {
            self.state = PlantState::BowlingDown;
            self.render_order = board.plant_render_order(self);
            self.row += 1;
        }
    }

    /// ref: UpdateShooting (Plant.cpp:3204-3240) -- the aim countdown.
    ///
    /// The C++ counts down `mShootingCounter` and fires at the moments the
    /// plant type asks for. The port fires projectiles from `update_shooter`,
    /// so this only advances the counter and queues the fume shroom's cloud
    /// particle (Plant.cpp:3211-3215).
    fn update_shooting(&mut self, board: &mut dyn PlantBoard) {
        // ref: 3206-3207 -- a plant that left the ground does not tick its aim
        if self.not_on_ground() || self.shooting_counter == 0 {
            return;
        }
        self.shooting_counter -= 1;
        // ref: 3211-3215 -- the fume shroom's cloud puffs when the shooting
        // counter reaches 15, at (mX + 85, mY + 31).
        if self.seed_type == SeedType::SeedFumeshroom && self.shooting_counter == 15 {
            let order = crate::board::Board::make_render_order(
                crate::enums::RenderLayer::RenderLayerParticle,
                self.row,
                0,
            );
            board.add_particle(
                crate::enums::ParticleEffect::ParticleFumecloud,
                (self.x + 85) as f32,
                (self.y + 31) as f32,
                order,
            );
        }
        // ref: 3247-3305 -- at counter 1 the shot leaves the barrel. Only the
        // cob cannon takes this path in the port: the other shooters fire
        // from find_target_and_fire on the trigger tick, so their counter is
        // just the aim animation. The cob spawns here so it keeps the
        // original 205-tick launch delay.
        if self.seed_type == SeedType::SeedCobcannon && self.shooting_counter == 1 {
            self.fire(board, self.row, PlantWeapon::Primary, None);
        }
    }

    /// ref: Plant::UpdateCoffeeBean (Plant.cpp:1634-1644) -- the coffee bean
    /// dies when its body reanimation's loop count turns positive. The
    /// reanim/ anim_crumble span is 15 frames at 22 fps: loop count reaches 1
    /// on the 69th 100 Hz update (15 / (0.01 * 22) = 68.18).
    fn update_coffee_bean(&mut self, board: &mut dyn PlantBoard) {
        if self.state == PlantState::DoingSpecial && self.state_countdown == 0 {
            self.die(board);
        }
    }

    /// ref: Plant::UpdateFlowerPot (Plant.cpp:1622-1626) -- the freshly
    /// planted pot is invulnerable (and cannot be eaten) for 100 ticks.
    fn update_flower_pot(&mut self) {
        if self.state == PlantState::FlowerpotInvulnerable && self.state_countdown == 0 {
            self.state = PlantState::Notready;
        }
    }

    /// ref: Plant::UpdateLilypad (Plant.cpp:1628-1632) -- same 100-tick
    /// invulnerable start as the flower pot.
    fn update_lilypad(&mut self) {
        if self.state == PlantState::LilypadInvulnerable && self.state_countdown == 0 {
            self.state = PlantState::Notready;
        }
    }

    /// ref: Plant::UpdateScaredyShroom (Plant.cpp:1313-1375) -- the scaredy
    /// shroom lowers its head when a zombie that can hurt plants stands
    /// within 120 px of (mX, mY+20) in its own or an adjacent row, and
    /// raises it again once the zombie is gone. While it is not READY the
    /// launch counter is pinned to the launch rate (so it cannot shoot).
    fn update_scaredy_shroom(&mut self, board: &mut dyn PlantBoard) {
        if self.shooting_counter > 0 {
            return;
        }
        let mut has_zombie_nearby = false;
        for z in board.zombies() {
            if z.dead_or_dying || z.mind_controlled {
                continue;
            }
            // ref: 1325 -- the boss counts as the same row whatever its own row is
            let diff_y = if z.zombie_type == ZombieType::ZombieBoss {
                0
            } else {
                z.row - self.row
            };
            if !(-1..=1).contains(&diff_y) {
                continue;
            }
            // ref: 1326 -- GetCircleRectOverlap(mX, mY + 20, 120, zombie rect)
            if Rect::circle_overlaps(self.x, self.y + 20, 120, &z.rect) {
                has_zombie_nearby = true;
                break;
            }
        }
        match self.state {
            PlantState::Ready => {
                if has_zombie_nearby {
                    // ref: 1338-1339 -- anim_scared at 10 fps (13 frames = 130 ticks)
                    self.state = PlantState::ScaredyshroomLowering;
                    self.state_countdown = SCAREDY_HIDE_TICKS;
                }
            }
            PlantState::ScaredyshroomLowering => {
                if self.state_countdown == 0 {
                    self.state = PlantState::ScaredyshroomScared;
                }
            }
            PlantState::ScaredyshroomScared => {
                if !has_zombie_nearby {
                    self.state = PlantState::ScaredyshroomRaising;
                    // ref: 1356-1357 -- anim_grow at RandRangeFloat(7.0, 12.0) fps;
                    // the layer spans 10 visible frames.
                    let rate = board.rand_range_f32(7.0, 12.0);
                    self.state_countdown = ((10.0 * 100.0) / rate).ceil() as i32;
                }
            }
            PlantState::ScaredyshroomRaising => {
                if self.state_countdown == 0 {
                    self.state = PlantState::Ready;
                }
            }
            _ => {}
        }
        // ref: 1371-1374 -- while not ready the launch counter rests at the rate
        if self.state != PlantState::Ready {
            self.launch_counter = plant_def(self.seed_type).map(|d| d.launch_rate).unwrap_or(150);
        }
    }

    /// ref: Plant::UpdateCactus (Plant.cpp:1707-1749) -- a cactus rises when
    /// a zombie is in its column, stays high while one is there and lowers
    /// again when the lane is clear. The rise starts at launch_counter = 1
    /// so the first shot comes immediately (1724).
    fn update_cactus(&mut self, board: &mut dyn PlantBoard) {
        if self.shooting_counter > 0 {
            return;
        }
        match self.state {
            PlantState::CactusRising => {
                if self.state_countdown == 0 {
                    self.state = PlantState::CactusHigh;
                    self.launch_counter = 1;
                }
            }
            PlantState::CactusHigh => {
                if self
                    .find_target_zombie(board, self.row, PlantWeapon::Primary)
                    .is_none()
                {
                    self.state = PlantState::CactusLowering;
                    self.state_countdown = CACTUS_LOWER_TICKS;
                }
            }
            PlantState::CactusLowering => {
                if self.state_countdown == 0 {
                    self.state = PlantState::CactusLow;
                }
            }
            _ => {
                if self
                    .find_target_zombie(board, self.row, PlantWeapon::Primary)
                    .is_some()
                {
                    self.state = PlantState::CactusRising;
                    self.state_countdown = CACTUS_RISE_TICKS;
                    board.queue_sound("FOLEY_PLANTGROW");
                }
            }
        }
    }

    /// ref: Plant::UpdateImitater (Plant.cpp:4436-4458) -- after its 200-tick
    /// countdown the imitater explodes (anim_explode at 26 fps = 120 ticks)
    /// and turns into the imitated plant on the same square.
    fn update_imitater(&mut self, board: &mut dyn PlantBoard) {
        if self.state != PlantState::ImitaterMorphing {
            if self.state_countdown == 0 {
                self.state = PlantState::ImitaterMorphing;
                self.state_countdown = IMITATER_MORPH_TICKS;
            }
        } else if self.state_countdown == 0 {
            // ref: 4453-4456 -- ImitaterMorph does Die() and AddPlant; the
            // board owns the array the new plant joins.
            let col = self.plant_col;
            let row = self.row;
            let imitater_type = self.imitater_type;
            board.imitater_morph(col, row, imitater_type);
            self.die(board);
        }
    }

    /// ref: Plant::UpdateUmbrella (Plant.cpp:1646-1666) -- TRIGGERED holds
    /// for the 5-tick DoSpecial countdown, then the leaf moves to the
    /// projectile render layer as it reflects; once anim_block has looped
    /// (60 ticks total) it returns to NOTREADY and its normal draw order.
    fn update_umbrella(&mut self, board: &mut dyn PlantBoard) {
        if self.state == PlantState::UmbrellaTriggered {
            if self.state_countdown == 0 {
                self.render_order = crate::board::Board::make_render_order(
                    crate::enums::RenderLayer::RenderLayerProjectile,
                    self.row + 1,
                    0,
                );
                self.state = PlantState::UmbrellaReflecting;
                self.state_countdown = UMBRELLA_BLOCK_TICKS - UMBRELLA_TRIGGER_TICKS;
            }
        } else if self.state == PlantState::UmbrellaReflecting && self.state_countdown == 0 {
            self.state = PlantState::Notready;
            self.render_order = board.plant_render_order(self);
        }
    }

    /// ref: Plant::UpdateCobCannon (Plant.cpp:1668-1705) -- ARMING (3000
    /// ticks) -> LOADING (anim_charge, 125 ticks) -> READY; FIRING waits for
    /// anim_shooting to loop (350 ticks) and then returns to ARMING with the
    /// 3000-tick rearm wait. The flashing "CobCannon_cob" track colour and
    /// the timed FOLEY_SHOOP / FOLEY_COB_LAUNCH events are view-side.
    fn update_cobcannon(&mut self) {
        match self.state {
            PlantState::CobcannonArming => {
                if self.state_countdown == 0 {
                    self.state = PlantState::CobcannonLoading;
                    self.state_countdown = COBCANNON_CHARGE_TICKS;
                }
            }
            PlantState::CobcannonLoading => {
                if self.state_countdown == 0 {
                    self.state = PlantState::CobcannonReady;
                }
            }
            PlantState::CobcannonFiring => {
                if self.state_countdown == 0 {
                    self.state = PlantState::CobcannonArming;
                    self.state_countdown = COBCANNON_REARM_TICKS;
                }
            }
            _ => {}
        }
    }

    /// ref: Plant::CobCannonFire (Plant.cpp:4460-4474) -- only a READY
    /// cannon can fire. The shot starts the firing state, arms the 206-tick
    /// shooting counter and records the target (x is nudged 47 px left).
    pub fn cobcannon_fire(&mut self, target_x: i32, target_y: i32) {
        if self.state != PlantState::CobcannonReady {
            return;
        }
        self.state = PlantState::CobcannonFiring;
        self.shooting_counter = 206;
        self.state_countdown = COBCANNON_FIRE_TICKS;
        self.target_x = target_x - 47;
        self.target_y = target_y;
    }

    /// ref: Plant::LaunchThreepeater (Plant.cpp:820-856) -- only one of the
    /// three rows needs a target for the heads to play; the shot then covers
    /// every row that can hold zombies (the outer ones only when
    /// RowCanHaveZombies is true).
    fn launch_threepeater(&mut self, board: &mut dyn PlantBoard) {
        let row_above = self.row - 1;
        let row_below = self.row + 1;
        let center = self
            .find_target_zombie(board, self.row, PlantWeapon::Primary)
            .is_some();
        let above_can = board.row_can_have_zombies(row_above);
        let below_can = board.row_can_have_zombies(row_below);
        let above = above_can
            && self
                .find_target_zombie(board, row_above, PlantWeapon::Primary)
                .is_some();
        let below = below_can
            && self
                .find_target_zombie(board, row_below, PlantWeapon::Primary)
                .is_some();
        if !(center || above || below) {
            return;
        }
        // ref: 833-854 -- the three head animations play; the logic keeps the
        // counter (35 ticks) the heads would run for
        self.shooting_counter = 35;
        if below_can {
            self.fire(board, row_below, PlantWeapon::Primary, None);
        }
        self.fire(board, self.row, PlantWeapon::Primary, None);
        if above_can {
            self.fire(board, row_above, PlantWeapon::Primary, None);
        }
    }

    /// ref: Plant::FindStarFruitTarget (Plant.cpp:858-910) -- the star fruit
    /// fires when a zombie that its damage mask reaches stands somewhere in
    /// the star's five directions (or a boss stands at column 5+), using the
    /// zombie's lead position for the diagonal shots.
    fn find_star_fruit_target(&self, board: &mut dyn PlantBoard) -> bool {
        if self.recently_eaten_countdown > 0 {
            return true;
        }
        let center_x = self.x + 40;
        let center_y = self.y + 40;
        for z in board.zombies() {
            if !board.zombie_effects_damage(z.index, self.seed_type) {
                continue;
            }
            if z.zombie_type == ZombieType::ZombieBoss && self.plant_col >= 5 {
                return true;
            }
            let mut rect = z.rect;
            if z.row == self.row {
                // ref: 877-881 -- a zombie in the star's own row must have its
                // right edge left of the star's centre
                if rect.x + rect.width < center_x {
                    return true;
                }
            } else {
                // ref: 883-890 -- the diagonal shots lead the zombie by the
                // flight time (3.33 px per tick)
                if z.zombie_type == ZombieType::ZombieDigger {
                    rect.width += 10;
                }
                let dx = (rect.x + rect.width / 2 - center_x) as f32;
                let dy = (rect.y + rect.height / 2 - center_y) as f32;
                let time = (dx * dx + dy * dy).sqrt() / 3.33;
                let hit_x = board.zombie_target_lead_x(z.index, time) - rect.width as f32 / 2.0;
                if hit_x + rect.width as f32 > center_x as f32 && hit_x < center_x as f32 {
                    return true;
                }
                let zombie_cx = hit_x + rect.width as f32 / 2.0;
                let zombie_cy = (rect.y + rect.height / 2) as f32;
                let angle = (zombie_cy - center_y as f32).atan2(zombie_cx - center_x as f32).to_degrees();
                if (z.row - self.row).abs() < 2 {
                    // ref: 895-899
                    if (angle > 20.0 && angle < 40.0) || (angle < -25.0 && angle > -45.0) {
                        return true;
                    }
                } else if (angle > 25.0 && angle < 35.0) || (angle < -28.0 && angle > -38.0) {
                    // ref: 900-904
                    return true;
                }
            }
        }
        false
    }

    /// ref: Plant::LaunchStarFruit (Plant.cpp:912-919) -- the star fruit only
    /// plays its shoot animation (and arms the 40-tick counter) when
    /// FindStarFruitTarget finds something.
    fn launch_star_fruit(&mut self, board: &mut dyn PlantBoard) {
        if self.find_star_fruit_target(board) {
            self.shooting_counter = 40;
            // the C++ fires from UpdateShooting at counter 1; the port fires
            // on the trigger tick like every other shooter
            self.star_fruit_fire(board);
        }
    }

    /// ref: Plant::StarFruitFire (Plant.cpp:921-943) -- five stars from
    /// (mX + 25, mY + 25): one left, two vertical and two at +-30 degrees.
    fn star_fruit_fire(&mut self, board: &mut dyn PlantBoard) {
        use crate::enums::{ProjectileMotion, ProjectileType};
        const SPEED: f32 = 3.33;
        let angle_x = (30.0f32.to_radians().cos()) * SPEED;
        let angle_y = (30.0f32.to_radians().sin()) * SPEED;
        let velocities = [
            (-SPEED, 0.0f32),
            (0.0, SPEED),
            (0.0, -SPEED),
            (angle_x, angle_y),
            (angle_x, -angle_y),
        ];
        board.queue_sound("FOLEY_THROW");
        for (vel_x, vel_y) in velocities {
            let mut projectile = crate::projectile::Projectile::new(
                ProjectileType::ProjectileStar,
                ProjectileMotion::MotionStar,
                self.row,
                (self.x + 25) as f32,
                (self.y + 25) as f32,
            );
            projectile.render_order = self.render_order - 1;
            projectile.vel_x = vel_x;
            projectile.vel_y = vel_y;
            projectile.set_damage_range_bits(crate::board_services::plant_damage_range_flags(
                self.seed_type,
                PlantWeapon::Primary,
            ));
            board.add_projectile(projectile);
        }
    }

    /// ref: Plant::UpdateMagnetShroom (Plant.cpp:2007-2158) -- held items
    /// drift toward their destination; CHARGING counts down and frees the
    /// first slot; SUCKING waits for the attract animation to loop; READY
    /// looks for the closest metal-carrying zombie (or a ladder grid item)
    /// and starts the suck.
    fn update_magnet_shroom(&mut self, board: &mut dyn PlantBoard) {
        // ref: 2009-2021 -- items drift 5% of the remaining vector each tick
        for item in self.magnet_items.iter_mut() {
            if item.item_type != MagnetItemType::MagnetItemNone {
                let vx = self.x as f32 + item.dest_offset_x - item.pos_x;
                let vy = self.y as f32 + item.dest_offset_y - item.pos_y;
                if (vx * vx + vy * vy).sqrt() > 20.0 {
                    item.pos_x += vx * 0.05;
                    item.pos_y += vy * 0.05;
                }
            }
        }
        if self.state == PlantState::MagnetshroomCharging {
            if self.state_countdown == 0 {
                self.state = PlantState::Ready;
                self.magnet_items[0].item_type = MagnetItemType::MagnetItemNone;
            }
            return;
        }
        if self.state == PlantState::MagnetshroomSucking {
            // ref: 2040-2053 -- anim_shooting looped -> recharge
            if self.state_countdown == 0 {
                self.state = PlantState::MagnetshroomCharging;
                self.state_countdown = board.rand_range_i32(200, 300);
            }
            return;
        }
        // ref: 2057-2109 -- the closest eligible zombie in reach
        let mut closest: Option<(usize, f32)> = None;
        for z in board.zombies() {
            if z.mind_controlled || !z.has_head || z.dead_or_dying {
                continue;
            }
            if z.zombie_height != ZombieHeight::HeightZombieNormal
                || z.phase == ZombiePhase::PhaseRisingFromGrave
            {
                continue;
            }
            let diff_y = z.row - self.row;
            if z.x > crate::constants::BOARD_WIDTH as i32 || !(-2..=2).contains(&diff_y) {
                continue;
            }
            let digger_or_pogo = matches!(
                z.phase,
                ZombiePhase::PhaseDiggerTunneling
                    | ZombiePhase::PhaseDiggerStunned
                    | ZombiePhase::PhaseDiggerWalking
            ) || z.zombie_type == ZombieType::ZombiePogo;
            if digger_or_pogo {
                if !z.has_object {
                    continue;
                }
            } else if !(z.helm_type == HelmType::HelmtypePail
                || z.helm_type == HelmType::HelmtypeFootball
                || z.shield_type == ShieldType::ShieldtypeDoor
                || z.shield_type == ShieldType::ShieldtypeLadder
                || z.phase == ZombiePhase::PhaseJackInTheBoxRunning)
            {
                continue;
            }
            let radius = if z.is_eating { 320 } else { 270 };
            if !Rect::circle_overlaps(self.x, self.y + 20, radius, &z.rect) {
                continue;
            }
            // ref: 2100-2102 -- distance from (mX, mY) to the rect corner,
            // plus 80 per row away
            let dx = (self.x - z.rect.x) as f32;
            let dy = (self.y - z.rect.y) as f32;
            let distance = (dx * dx + dy * dy).sqrt() + diff_y.abs() as f32 * 80.0;
            if closest.iter().all(|(_, best)| distance < *best) {
                closest = Some((z.index, distance));
            }
        }
        if let Some((zombie_index, _)) = closest {
            self.magnet_shroom_attack_item(board, zombie_index);
            return;
        }
        // ref: 2117-2156 -- a ladder grid item within two squares
        if let Some((px, py)) = board.magnet_take_ladder(self.plant_col, self.row) {
            self.state = PlantState::MagnetshroomSucking;
            self.state_countdown = MAGNET_ATTACK_TICKS;
            board.queue_sound("FOLEY_MAGNETSHROOM");
            let dest_x = board.rand_range_f32(-10.0, 10.0) + 10.0;
            let dest_y = board.rand_range_f32(-10.0, 10.0);
            if let Some(slot) = self
                .magnet_items
                .iter_mut()
                .find(|item| item.item_type == MagnetItemType::MagnetItemNone)
            {
                slot.pos_x = px;
                slot.pos_y = py;
                slot.dest_offset_x = dest_x;
                slot.dest_offset_y = dest_y;
                slot.item_type = MagnetItemType::MagnetItemLadderPlaced;
            }
        }
    }

    /// ref: Plant::MagnetShroomAttactItem (Plant.cpp:1857-1969) -- the magnet
    /// shroom starts its suck and stores the item the board stripped off the
    /// zombie in a free slot. The start position in the C++ is a reanimation
    /// track (GetTrackPosition) minus half the item art; the core has no
    /// reanimation, so magnet_item_anchor approximates it off the zombie
    /// snapshot (the same view-side-anchor compromise the drop particles make).
    fn magnet_shroom_attack_item(&mut self, board: &mut dyn PlantBoard, zombie_index: usize) {
        self.state = PlantState::MagnetshroomSucking;
        self.state_countdown = MAGNET_ATTACK_TICKS;
        board.queue_sound("FOLEY_MAGNETSHROOM");
        let Some(item_type) = board.magnet_take_zombie_item(zombie_index) else {
            return;
        };
        let Some(zombie) = board
            .zombies()
            .into_iter()
            .find(|z| z.index == zombie_index)
        else {
            return;
        };
        if !self
            .magnet_items
            .iter()
            .any(|item| item.item_type == MagnetItemType::MagnetItemNone)
        {
            return;
        }
        let (dx, dy) = magnet_item_dest_offset(item_type);
        let dest_x = board.rand_range_f32(-10.0, 10.0) + dx;
        let dest_y = board.rand_range_f32(-10.0, 10.0) + dy;
        let (px, py) = magnet_item_anchor(item_type, &zombie);
        let slot = self
            .magnet_items
            .iter_mut()
            .find(|item| item.item_type == MagnetItemType::MagnetItemNone)
            .expect("checked above");
        slot.pos_x = px;
        slot.pos_y = py;
        slot.dest_offset_x = dest_x;
        slot.dest_offset_y = dest_y;
        slot.item_type = item_type;
    }

    /// ref: Plant::UpdateGoldMagnetShroom (Plant.cpp:2237-2306) -- the pulled
    /// coins fly toward the magnet (2%..5% of the vector per tick, linear over
    /// 30..0 px); within 20 px they are collected. The attract animation timed
    /// event at 0.4 s pulls fresh coins; when it loops (and no coin is still
    /// in flight) the magnet recharges for 200-300 ticks. Otherwise a 1-in-50
    /// roll starts a suck if a coin exists and no other gold magnet suck is
    /// about to grab one.
    fn update_gold_magnet_shroom(&mut self, board: &mut dyn PlantBoard) {
        let mut is_sucking_coin = false;
        for item in self.magnet_items.iter_mut() {
            if item.item_type == MagnetItemType::MagnetItemNone {
                continue;
            }
            let vx = self.x as f32 + item.dest_offset_x - item.pos_x;
            let vy = self.y as f32 + item.dest_offset_y - item.pos_y;
            let distance = (vx * vx + vy * vy).sqrt();
            if distance < 20.0 {
                let coin = match item.item_type {
                    MagnetItemType::MagnetItemSilverCoin => CoinType::CoinSilver,
                    MagnetItemType::MagnetItemGoldCoin => CoinType::CoinGold,
                    MagnetItemType::MagnetItemDiamond => CoinType::CoinDiamond,
                    _ => return,
                };
                board.magnet_collect_coin(coin);
                item.item_type = MagnetItemType::MagnetItemNone;
            } else {
                // ref: 2269-2273 -- PvzpAnimateCurveFloatTime(30, 0, distance,
                // 0.02, 0.05, CURVE_LINEAR)
                let speed = animate_curve_f32_time(
                    30.0,
                    0.0,
                    distance,
                    0.02,
                    0.05,
                    PvzpCurves::CurveLinear,
                );
                item.pos_x += vx * speed;
                item.pos_y += vy * speed;
                is_sucking_coin = true;
            }
        }
        if self.state == PlantState::MagnetshroomCharging {
            if self.state_countdown == 0 {
                self.state = PlantState::Ready;
            }
            return;
        }
        if self.state == PlantState::MagnetshroomSucking {
            // ref: 2287-2291 -- the timed event at 0.4 s of anim_attract
            if self.state_countdown == GOLD_MAGNET_FIND_TICK {
                board.queue_sound("FOLEY_MAGNETSHROOM");
                self.gold_magnet_find_targets(board);
            }
            // ref: 2293-2298 -- the attract looped and no coin is still coming
            if self.state_countdown == 0 && !is_sucking_coin {
                self.state = PlantState::MagnetshroomCharging;
                self.state_countdown = board.rand_range_i32(200, 300);
            }
            return;
        }
        // ref: 2300-2305 -- 1-in-50 chance to start pulling a coin
        let center_x = self.x + self.width / 2;
        let center_y = self.y + self.height / 2;
        if !board.another_gold_magnet_about_to_suck(self.plant_col, self.row)
            && board.rand(50) == 0
            && board.gold_magnet_has_target(center_x, center_y)
        {
            board.show_coin_bank(1000);
            self.state = PlantState::MagnetshroomSucking;
            self.state_countdown = GOLD_MAGNET_SUCK_TICKS;
        }
    }

    /// ref: Plant::GoldMagnetFindTargets (Plant.cpp:2183-2216) -- fills every
    /// free slot with the closest coin until the board has no more.
    fn gold_magnet_find_targets(&mut self, board: &mut dyn PlantBoard) {
        loop {
            if !self
                .magnet_items
                .iter()
                .any(|item| item.item_type == MagnetItemType::MagnetItemNone)
            {
                break;
            }
            let center_x = self.x + self.width / 2;
            let center_y = self.y + self.height / 2;
            let Some((coin, px, py)) = board.gold_magnet_take_coin(center_x, center_y) else {
                break;
            };
            let dest_x = board.rand_range_f32(20.0, 40.0);
            let dest_y = board.rand_range_f32(-20.0, 0.0) + 20.0;
            let item_type = match coin {
                CoinType::CoinSilver => MagnetItemType::MagnetItemSilverCoin,
                CoinType::CoinGold => MagnetItemType::MagnetItemGoldCoin,
                CoinType::CoinDiamond => MagnetItemType::MagnetItemDiamond,
                _ => break,
            };
            let slot = self
                .magnet_items
                .iter_mut()
                .find(|item| item.item_type == MagnetItemType::MagnetItemNone)
                .expect("checked above");
            slot.pos_x = px + 15.0;
            slot.pos_y = py + 15.0;
            slot.dest_offset_x = dest_x;
            slot.dest_offset_y = dest_y;
            slot.item_type = item_type;
        }
    }
}

/// ref: the per-item mDestOffset constants of MagnetShroomAttactItem
/// (Plant.cpp:1877-1967)
fn magnet_item_dest_offset(item_type: MagnetItemType) -> (f32, f32) {
    use MagnetItemType::*;
    match item_type {
        MagnetItemPail1 | MagnetItemPail2 | MagnetItemPail3 => (25.0, 20.0),
        MagnetItemFootballHelmet1 | MagnetItemFootballHelmet2 | MagnetItemFootballHelmet3 => {
            (20.0, 20.0)
        }
        MagnetItemDoor1 | MagnetItemDoor2 | MagnetItemDoor3 => (30.0, 0.0),
        MagnetItemLadder1 | MagnetItemLadder2 | MagnetItemLadder3 | MagnetItemLadderPlaced => {
            (30.0, 0.0)
        }
        MagnetItemPogo1 | MagnetItemPogo2 | MagnetItemPogo3 => (30.0, 0.0),
        MagnetItemJackInTheBox => (20.0, 15.0),
        MagnetItemPickAxe => (45.0, 15.0),
        _ => (0.0, 0.0),
    }
}

/// The approximate start position of a magnet item. In the C++ each item
/// reads a zombie reanimation track (GetTrackPosition) and then subtracts
/// half the item art; the core has no reanimation, so these offsets stand in
/// for the tracks, measured from the zombie body rect.
fn magnet_item_anchor(item_type: MagnetItemType, zombie: &PlantTargetZombie) -> (f32, f32) {
    use MagnetItemType::*;
    let x = zombie.x as f32;
    let y = zombie.rect.y as f32;
    match item_type {
        MagnetItemPail1 | MagnetItemPail2 | MagnetItemPail3 => (x + 10.0, y + 5.0),
        MagnetItemFootballHelmet1 | MagnetItemFootballHelmet2 | MagnetItemFootballHelmet3 => {
            (x + 20.0, y - 10.0)
        }
        MagnetItemDoor1 | MagnetItemDoor2 | MagnetItemDoor3 => (x + 20.0, y + 30.0),
        MagnetItemLadder1 | MagnetItemLadder2 | MagnetItemLadder3 => (x + 31.0, y + 80.0),
        MagnetItemPogo1 | MagnetItemPogo2 | MagnetItemPogo3 => (x + 40.0, y + 60.0),
        MagnetItemJackInTheBox => (x + 15.0, y - 20.0),
        MagnetItemPickAxe => (x + 20.0, y + 40.0),
        _ => (x, y),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TestBoard {
        zombies: Vec<PlantTargetZombie>,
        mode: GameMode,
        award_dropped: bool,
        final_wave: bool,
        onslaught: bool,
        izombie: bool,
        bowling: bool,
        portal: bool,
        flower_pot: bool,
        coins: Vec<CoinType>,
        coin_motions: Vec<CoinMotion>,
        projectiles: Vec<crate::projectile::Projectile>,
        particles: Vec<(crate::enums::ParticleEffect, f32, f32, i32)>,
        iced: bool,
        rng_seq: Vec<i32>,
        blasts: Vec<(i32, i32, i32, i32, i32, bool)>,
        burned_rows: Vec<i32>,
        sounds: Vec<&'static str>,
        /// (zombie index, damage) from the bowling ball's body hits
        bowled: Vec<(usize, i32)>,
        /// (zombie index, damage) from the ball's armour hits
        bowled_helm: Vec<(usize, i32)>,
        bowled_shield: Vec<(usize, i32)>,
        /// (zombie index, damage, flags) from area-damage plants
        area_damage: Vec<(usize, i32, u32)>,
        /// whether the plant's square is high ground
        high_ground: bool,
        /// the row baseline the roll compares against
        ground_y: i32,
        /// zombies the chomper swallowed whole (DieWithLoot)
        looted: Vec<usize>,
        /// whether a gravestone still stands on grave_pos
        grave: bool,
        grave_pos: Option<(i32, i32)>,
        graves_cleared: i32,
        /// DropLootPiece drop factors the grave buster asked for
        loot_pieces: Vec<i32>,
        /// (plant_col, row) squares the doom shroom blasted
        doom_plant_kills: Vec<(i32, i32)>,
        /// (grid_x, grid_y, counter) craters the doom shroom added
        craters: Vec<(i32, i32, i32)>,
        /// (x, y, order, scale_x, scale_y) splash reanimations requested
        splashes: Vec<(f32, f32, i32, f32, f32)>,
        /// (amount_x, amount_y) board shakes requested
        shakes: Vec<(i32, i32)>,
        /// whether the board's squares are pool water
        pool_square: bool,
        /// whether the stage has a roof
        roof: bool,
    }

    impl TestBoard {
        fn new() -> Self {
            Self {
                zombies: Vec::new(),
                mode: GameMode::GamemodeAdventure,
                award_dropped: false,
                final_wave: false,
                onslaught: true,
                izombie: false,
                bowling: false,
                portal: false,
                flower_pot: false,
                coins: Vec::new(),
                coin_motions: Vec::new(),
                projectiles: Vec::new(),
                particles: Vec::new(),
                iced: false,
                rng_seq: Vec::new(),
                blasts: Vec::new(),
                burned_rows: Vec::new(),
                sounds: Vec::new(),
                bowled: Vec::new(),
                bowled_helm: Vec::new(),
                bowled_shield: Vec::new(),
                area_damage: Vec::new(),
                high_ground: false,
                ground_y: 0,
                looted: Vec::new(),
                grave: false,
                grave_pos: None,
                graves_cleared: 0,
                loot_pieces: Vec::new(),
                doom_plant_kills: Vec::new(),
                craters: Vec::new(),
                splashes: Vec::new(),
                shakes: Vec::new(),
                pool_square: false,
                roof: false,
            }
        }

        fn zombie(index: usize, x: i32, row: i32) -> PlantTargetZombie {
            PlantTargetZombie {
                index,
                x,
                row,
                zombie_type: ZombieType::ZombieNormal,
                phase: ZombiePhase::PhaseZombieNormal,
                has_head: true,
                is_tangle_kelp_target: false,
                is_eating: false,
                is_immobilized: false,
                in_pool: false,
                is_flying: false,
                target_col: -1,
                effected_by_damage: true,
                rect: Rect::new(x, 80 + row * 100, 40, 80),
                helm_type: crate::enums::HelmType::HelmtypeNone,
                shield_type: crate::enums::ShieldType::ShieldtypeNone,
                on_high_ground: false,
                walking_backwards: false,
                bobsled_with_sled: false,
                mind_controlled: false,
                dead_or_dying: false,
                has_object: false,
                zombie_height: ZombieHeight::HeightZombieNormal,
            }
        }
    }

    impl PlantBoard for TestBoard {
        fn zombies(&self) -> Vec<PlantTargetZombie> {
            self.zombies.clone()
        }
        fn zombie_effects_damage(&self, _zombie_index: usize, _seed_type: SeedType) -> bool {
            true
        }
        fn is_high_ground_square(&self, _plant_col: i32, _row: i32) -> bool {
            self.high_ground
        }
        fn game_mode(&self) -> GameMode {
            self.mode
        }
        fn level_award_dropped(&self) -> bool {
            self.award_dropped
        }
        fn is_final_wave(&self) -> bool {
            self.final_wave
        }
        fn last_stand_onslaught(&self) -> bool {
            self.onslaught
        }
        fn add_coin(&mut self, _x: i32, _y: i32, coin_type: CoinType, motion: CoinMotion) {
            self.coins.push(coin_type);
            self.coin_motions.push(motion);
        }
        fn add_projectile(&mut self, projectile: crate::projectile::Projectile) {
            self.projectiles.push(projectile);
        }
        fn projectiles(&self) -> Vec<PlantProjectileRef> {
            self.projectiles
                .iter()
                .enumerate()
                .map(|(index, p)| PlantProjectileRef {
                    index,
                    row: p.row,
                    projectile_type: p.projectile_type,
                    dead: p.dead,
                    rect: p.rect(),
                })
                .collect()
        }
        fn convert_projectile_to_fireball(&mut self, index: usize, grid_x: i32) {
            if let Some(p) = self.projectiles.get_mut(index) {
                if p.convert_to_fireball(grid_x) {
                    self.sounds.push("FOLEY_FIREPEA");
                }
            }
        }
        fn convert_projectile_to_pea(&mut self, index: usize, grid_x: i32) {
            if let Some(p) = self.projectiles.get_mut(index) {
                if p.convert_to_pea(grid_x) {
                    self.sounds.push("FOLEY_THROW");
                }
            }
        }
        fn add_particle(
            &mut self,
            effect: crate::enums::ParticleEffect,
            x: f32,
            y: f32,
            render_order: i32,
        ) {
            self.particles.push((effect, x, y, render_order));
        }
        fn ice_zombies(&mut self) {
            self.iced = true;
        }
        fn rand(&mut self, range: i32) -> i32 {
            if self.rng_seq.is_empty() {
                0
            } else {
                self.rng_seq.remove(0) % range
            }
        }
        fn rand_range_i32(&mut self, min: i32, _max: i32) -> i32 {
            min
        }
        fn is_izombie_level(&self) -> bool {
            self.izombie
        }
        fn is_wallnut_bowling(&self) -> bool {
            self.bowling
        }
        fn portal_combat(&self) -> bool {
            self.portal
        }
        fn portal_can_target(&self, _c: i32, _z: usize) -> bool {
            true
        }
        fn flower_pot_at(&self, _plant_col: i32, _row: i32) -> bool {
            self.flower_pot
        }
        fn kill_all_zombies_in_radius(
            &mut self,
            row: i32,
            x: i32,
            y: i32,
            radius: i32,
            row_range: i32,
            burn: bool,
            _seed_type: SeedType,
        ) -> i32 {
            self.blasts.push((row, x, y, radius, row_range, burn));
            0
        }
        fn burn_row(&mut self, row: i32, _seed_type: SeedType) {
            self.burned_rows.push(row);
        }
        fn queue_sound(&mut self, sound: &'static str) {
            self.sounds.push(sound);
        }
        fn wake_sleeping_plant_at(&mut self, _grid_x: i32, _grid_y: i32) {}

        fn grave_stone_at(&self, _grid_x: i32, _grid_y: i32) -> bool {
            self.grave
        }

        fn kill_grave_stone_at(&mut self, grid_x: i32, grid_y: i32) -> bool {
            if self.grave && self.grave_pos == Some((grid_x, grid_y)) {
                self.grave = false;
                self.graves_cleared += 1;
                true
            } else {
                false
            }
        }

        fn drop_loot_piece(&mut self, _x: i32, _y: i32, drop_factor: i32) {
            self.loot_pieces.push(drop_factor);
        }

        fn kill_all_plants_near_doom(&mut self, plant_col: i32, row: i32) {
            self.doom_plant_kills.push((plant_col, row));
        }

        fn add_a_crater(&mut self, grid_x: i32, grid_y: i32, counter: i32) {
            self.craters.push((grid_x, grid_y, counter));
        }

        fn die_with_loot(&mut self, zombie_index: usize) {
            self.looted.push(zombie_index);
        }

        fn pixel_to_grid_x_keep_on_board(&self, x: i32, _y: i32) -> i32 {
            ((x - crate::constants::LAWN_XMIN) / 80).max(0)
        }

        fn grid_to_pixel_x(&self, grid_x: i32, _grid_y: i32) -> i32 {
            grid_x * 80 + crate::constants::LAWN_XMIN
        }

        fn grid_to_pixel_y(&self, _grid_x: i32, grid_y: i32) -> i32 {
            grid_y * 100 + crate::constants::LAWN_YMIN
        }

        fn is_pool_square(&self, _grid_x: i32, _row: i32) -> bool {
            self.pool_square
        }

        fn shake_board(&mut self, amount_x: i32, amount_y: i32) {
            self.shakes.push((amount_x, amount_y));
        }

        fn stage_has_roof(&self) -> bool {
            self.roof
        }

        fn add_splash_reanim(
            &mut self,
            x: f32,
            y: f32,
            render_order: i32,
            scale_x: f32,
            scale_y: f32,
        ) {
            self.splashes.push((x, y, render_order, scale_x, scale_y));
        }

        fn ground_pixel_y(&self, _row: i32) -> i32 {
            self.ground_y
        }
        fn damage_zombie(&mut self, zombie_index: usize, damage: i32) {
            self.bowled.push((zombie_index, damage));
        }
        fn damage_zombie_with_flags(&mut self, zombie_index: usize, damage: i32, flags: u32) {
            self.area_damage.push((zombie_index, damage, flags));
        }
        fn damage_zombie_helm(&mut self, zombie_index: usize, damage: i32) {
            self.bowled_helm.push((zombie_index, damage));
        }
        fn damage_zombie_shield(&mut self, zombie_index: usize, damage: i32) {
            self.bowled_shield.push((zombie_index, damage));
        }
        fn plant_render_order(&self, plant: &Plant) -> i32 {
            plant.row * 1000 + plant.x
        }
        fn is_first_time_adventure(&self) -> bool {
            !self.bowling
        }
        fn level(&self) -> i32 {
            if self.bowling {
                5
            } else {
                1
            }
        }
    }

    #[test]
    fn peashooter_muzzle_rides_the_anim_stem() {
        // ref: Plant::GetPeaHeadOffset (Plant.cpp:3672-3690) + the pea-family
        // branch of Plant::Fire (4588-4608). The stem's frame-0 translation in
        // reanim/PeaShooterSingle.reanim is (37.6, 48.7), so a plant at
        // (100, 80) fires from (100 + 37 + 24, 80 + 48 - 33) = (161, 95).
        let pea = Plant::new(SeedType::SeedPeashooter, 0, 0, 100, 80);
        assert_eq!(pea.fire_origin(PlantWeapon::Primary), (161, 95));
        // the leftpeater mirrors the x term // ref: 4595-4601
        let lefty = Plant::new(SeedType::SeedLeftpeater, 0, 0, 100, 80);
        assert_eq!(lefty.fire_origin(PlantWeapon::Primary), (100 - 37 + 27, 95));
    }

    #[test]
    fn flower_pot_lifts_the_muzzle_by_five() {
        // ref: Plant::Fire (Plant.cpp:4657-4660) -- a flower-pot plant's
        // muzzle rides 5 px up with the pot.
        let mut board = TestBoard::new();
        board.zombies = vec![TestBoard::zombie(0, 300, 0)];
        board.flower_pot = true;
        let mut pea = Plant::new(SeedType::SeedPeashooter, 0, 0, 100, 80);
        pea.fire(&mut board, 0, PlantWeapon::Primary, Some(0));
        assert_eq!(board.projectiles.len(), 1);
        assert_eq!(board.projectiles[0].pos_y, 90.0, "95 - 5");
    }

    #[test]
    fn fumeshroom_sprays_its_row_and_puffs_a_cloud() {
        let mut board = TestBoard::new();
        board.zombies = vec![
            TestBoard::zombie(0, 300, 0),
            TestBoard::zombie(1, 300, 1),
            TestBoard::zombie(2, 900, 0),
        ];
        let mut fume = Plant::new(SeedType::SeedFumeshroom, 0, 0, 100, 80);
        fume.fire(&mut board, 0, PlantWeapon::Primary, Some(0));
        assert_eq!(board.area_damage, vec![(0, 20, 2)]);
        assert!(board.sounds.contains(&"FOLEY_FUME"));
        assert!(board.sounds.contains(&"FOLEY_SPLAT"));
        assert!(board.projectiles.is_empty());

        // ref: Plant.cpp:3211-3215 -- the cloud is queued on counter 15
        fume.shooting_counter = 16;
        fume.update_shooting(&mut board);
        assert_eq!(fume.shooting_counter, 15);
        let order = crate::board::Board::make_render_order(
            crate::enums::RenderLayer::RenderLayerParticle,
            0,
            0,
        );
        assert_eq!(
            board.particles,
            vec![(
                crate::enums::ParticleEffect::ParticleFumecloud,
                185.0,
                111.0,
                order
            )]
        );
    }

    #[test]
    fn gloomshroom_blasts_three_rows_with_its_rect() {
        let mut board = TestBoard::new();
        board.zombies = vec![
            TestBoard::zombie(0, 150, 0),
            TestBoard::zombie(1, 150, 1),
            TestBoard::zombie(2, 150, 2),
            TestBoard::zombie(3, 150, 3),
        ];
        let mut gloom = Plant::new(SeedType::SeedGloomshroom, 1, 0, 100, 180);
        gloom.fire(&mut board, 1, PlantWeapon::Primary, Some(0));
        assert_eq!(board.area_damage, vec![(0, 20, 2), (1, 20, 2), (2, 20, 2)]);
    }

    #[test]
    fn shooter_targets_leftmost_in_row() {
        let mut board = TestBoard::new();
        board.zombies = vec![TestBoard::zombie(0, 500, 0), TestBoard::zombie(1, 300, 0)];
        let pea = Plant::new(SeedType::SeedPeashooter, 0, 0, 100, 80);
        let target = pea.find_target_zombie(&mut board, 0, PlantWeapon::Primary);
        assert_eq!(target, Some(1), "left-most zombie wins");
    }

    #[test]
    fn gloomshroom_hits_adjacent_rows() {
        let mut board = TestBoard::new();
        // gloom attack rect is 240x240 centered around the plant; zombies must
        // be close horizontally to be in reach
        board.zombies = vec![
            TestBoard::zombie(0, 200, 0),
            TestBoard::zombie(1, 200, 1),
            TestBoard::zombie(2, 200, 3), // 2 rows away — skipped
        ];
        let gloom = Plant::new(SeedType::SeedGloomshroom, 1, 0, 100, 180);
        // ref: Plant.cpp:4883-4890 -- gloomshroom's row deviation window is ±1
        let t0 = gloom.find_target_zombie(&mut board, 1, PlantWeapon::Primary);
        assert_eq!(t0, Some(0), "row 0 is one row up: in range");

        // the row-3 zombie is two rows away, so it must never be targeted
        let mut board2 = TestBoard {
            zombies: vec![TestBoard::zombie(2, 200, 3)],
            ..TestBoard::new()
        };
        assert_eq!(
            gloom.find_target_zombie(&mut board2, 1, PlantWeapon::Primary),
            None
        );
        // ... and from its own row it is a perfectly good target. The returned
        // value is the zombie's own index (2), not its position in the vec.
        assert_eq!(
            gloom.find_target_zombie(&mut board2, 3, PlantWeapon::Primary),
            Some(2)
        );
    }

    #[test]
    fn a_potato_mine_is_buried_then_rises_then_arms() {
        // ref: Plant.cpp:337-355 (the 1500-tick countdown) + 1145-1178 (the
        // three states: buried, rising, armed)
        let mut board = TestBoard::new();
        let mut mine = Plant::new(SeedType::SeedPotatomine, 0, 0, 100, 80);
        mine.state_countdown = POTATO_ARM_DELAY;

        for tick in 0..POTATO_ARM_DELAY - 1 {
            mine.update(&mut board);
            assert_eq!(
                mine.state,
                PlantState::Notready,
                "still buried on tick {tick}"
            );
        }
        assert_eq!(mine.state_countdown, 1);
        assert!(board.particles.is_empty(), "a buried mine throws no dirt");

        // the tick the countdown reaches zero starts the rise
        mine.update(&mut board);
        assert_eq!(mine.state, PlantState::PotatoRising);
        assert_eq!(mine.state_countdown, POTATO_RISE_TICKS);
        assert!(board
            .particles
            .iter()
            .any(|(effect, ..)| *effect == crate::enums::ParticleEffect::ParticlePotatoMineRise));
        assert!(board.sounds.contains(&"FOLEY_DIRT_RISE"));

        // ... and it arms when the rise is over
        for _ in 0..POTATO_RISE_TICKS - 1 {
            mine.update(&mut board);
            assert_eq!(mine.state, PlantState::PotatoRising);
        }
        mine.update(&mut board);
        assert_eq!(mine.state, PlantState::PotatoArmed);
        assert!(!mine.dead, "nothing was in reach");
    }

    #[test]
    fn a_chomper_eats_a_zombie_and_reloads() {
        // ref: Plant.cpp:1751-1837 -- READY bites, GOT_ONE chews, DIGESTING
        // swallows and the plant returns to READY.
        let mut board = TestBoard::new();
        board.zombies = vec![TestBoard::zombie(0, 180, 0)];
        let mut chomper = Plant::new(SeedType::SeedChomper, 0, 0, 100, 80);
        chomper.state = PlantState::Ready;

        // the target in the 40-px jaw rect starts the bite at once
        chomper.update(&mut board);
        assert_eq!(chomper.state, PlantState::ChomperBiting);
        assert_eq!(chomper.state_countdown, CHOMPER_BITE_DELAY);

        // ... but nothing is eaten before the jaws close
        let mut bite = 0;
        while chomper.state == PlantState::ChomperBiting {
            chomper.update(&mut board);
            bite += 1;
            assert!(bite < 1000, "the bite has to resolve");
        }
        assert_eq!(chomper.state, PlantState::ChomperBitingGotOne);
        assert_eq!(board.looted, vec![0], "the zombie is swallowed whole");
        assert!(board.sounds.contains(&"FOLEY_BIGCHOMP"));
        assert_eq!(
            chomper.state_countdown,
            CHOMPER_BITE_TICKS - CHOMPER_BITE_DELAY
        );

        // the bite animation's tail, then the chew
        let mut tail = 0;
        while chomper.state == PlantState::ChomperBitingGotOne {
            chomper.update(&mut board);
            tail += 1;
            assert!(tail < 1000);
        }
        assert_eq!(tail, CHOMPER_BITE_TICKS - CHOMPER_BITE_DELAY);
        assert_eq!(chomper.state, PlantState::ChomperDigesting);

        // the chew runs 4000 ticks, then the swallow, then READY again
        let mut digest = 0;
        while chomper.state == PlantState::ChomperDigesting {
            chomper.update(&mut board);
            digest += 1;
            assert!(digest < CHOMPER_DIGEST_TICKS + 10);
        }
        assert_eq!(digest, CHOMPER_DIGEST_TICKS);
        assert_eq!(chomper.state, PlantState::ChomperSwallowing);

        let mut swallow = 0;
        while chomper.state == PlantState::ChomperSwallowing {
            chomper.update(&mut board);
            swallow += 1;
            assert!(swallow < CHOMPER_SWALLOW_TICKS + 10);
        }
        assert_eq!(swallow, CHOMPER_SWALLOW_TICKS);
        assert_eq!(chomper.state, PlantState::Ready);
    }

    #[test]
    fn a_chomper_only_takes_a_chunk_out_of_a_gargantuar() {
        // ref: 1770-1798 -- the gargantuar / boss cannot be swallowed, so the
        // bite is FOLEY_SPLAT plus 40 body damage.
        let mut board = TestBoard::new();
        let mut zombie = TestBoard::zombie(0, 180, 0);
        zombie.zombie_type = ZombieType::ZombieGargantuar;
        board.zombies = vec![zombie];
        let mut chomper = Plant::new(SeedType::SeedChomper, 0, 0, 100, 80);
        chomper.state = PlantState::Ready;

        chomper.update(&mut board);
        assert_eq!(chomper.state, PlantState::ChomperBiting);
        for _ in 0..CHOMPER_BITE_DELAY {
            chomper.update(&mut board);
        }
        assert_eq!(chomper.state, PlantState::ChomperBitingMissed);
        assert_eq!(board.bowled, vec![(0, 40)], "40 damage, not a kill");
        assert!(board.looted.is_empty());
        assert!(board.sounds.contains(&"FOLEY_SPLAT"));
    }

    #[test]
    fn a_chomper_misses_a_zombie_that_jumps_away() {
        // ref: 1779-1791 -- a zombie that starts bouncing after the bite
        // began is missed: FindTargetZombie skips it, so the re-find at the
        // bite comes back empty.
        let mut board = TestBoard::new();
        let mut zombie = TestBoard::zombie(0, 180, 0);
        zombie.zombie_type = ZombieType::ZombiePogo;
        board.zombies = vec![zombie];
        let mut chomper = Plant::new(SeedType::SeedChomper, 0, 0, 100, 80);
        chomper.state = PlantState::Ready;

        chomper.update(&mut board);
        assert_eq!(chomper.state, PlantState::ChomperBiting);
        board.zombies[0].phase = ZombiePhase::PhasePogoBouncing;
        for _ in 0..CHOMPER_BITE_DELAY {
            chomper.update(&mut board);
        }
        assert_eq!(chomper.state, PlantState::ChomperBitingMissed);
        assert!(board.looted.is_empty());
    }

    #[test]
    fn an_armed_potato_mine_detonates_on_a_zombie_in_reach() {
        // ref: Plant.cpp:1180-1185 + DoSpecial 4371-4385 -- the blast is a
        // 60 px circle centred 20 px left of the plant, and it consumes the
        // mine
        let mut board = TestBoard::new();
        board.zombies = vec![TestBoard::zombie(0, 120, 0)];
        let mut mine = Plant::new(SeedType::SeedPotatomine, 0, 0, 100, 80);
        mine.state = PlantState::PotatoArmed;
        mine.update(&mut board);
        assert!(mine.dead, "the mine is consumed by its own blast");
        assert_eq!(board.blasts, vec![(0, 120, 120, 60, 0, false)]);
        assert!(board.sounds.contains(&"SOUND_POTATO_MINE"));
    }

    #[test]
    fn a_potato_mine_with_an_empty_lawn_stays_armed() {
        // ref: 1180-1193 -- with no target the armed mine just waits (and
        // re-times its glow; that half is a view effect)
        let mut board = TestBoard::new();
        let mut mine = Plant::new(SeedType::SeedPotatomine, 0, 0, 100, 80);
        mine.state = PlantState::PotatoArmed;
        for _ in 0..10 {
            mine.update(&mut board);
        }
        assert!(!mine.dead);
        assert!(board.blasts.is_empty());
    }

    #[test]
    fn potatomine_skips_vaulting_polevaulter() {
        let mut board = TestBoard::new();
        let mut z = TestBoard::zombie(0, 120, 0);
        z.zombie_type = ZombieType::ZombiePolevaulter;
        z.phase = ZombiePhase::PhasePolevaulterInVault;
        board.zombies = vec![z];
        let mine = Plant::new(SeedType::SeedPotatomine, 0, 0, 100, 80);
        assert_eq!(
            mine.find_target_zombie(&mut board, 0, PlantWeapon::Primary),
            None
        );
    }

    #[test]
    fn potatomine_polevaulter_quirk_shrinks_rect() {
        // walking pole-vaulter CAN trigger the mine (rect shrunk by 40 from
        // the left — the "four pole-vaulters" trick)
        let mut board = TestBoard::new();
        let mut z = TestBoard::zombie(0, 115, 0);
        z.zombie_type = ZombieType::ZombiePolevaulter;
        board.zombies = vec![z];
        let mine = Plant::new(SeedType::SeedPotatomine, 0, 0, 100, 80);
        // plant attack rect: x=100 w=55; pole vault quirk: x=140 w=15 (140..155)
        // a walking pole-vaulter at 115 (rect 115..155) overlaps by 15 → triggers
        assert_eq!(
            mine.find_target_zombie(&mut board, 0, PlantWeapon::Primary),
            Some(0)
        );
        // and a normal zombie at the same spot would NOT (rect stays 100..155,
        // overlap is 40 — it triggers too); the quirk is about the *shrunk*
        // rect letting vaulters set it off from further left vs. other types.
        // zombie fully left of the shrunk rect does not trigger
        board.zombies = vec![TestBoard::zombie(0, 100, 0).with_polevaulter()];
        // rect 100..140 vs shrunk 140..155: overlap = 0 ≥ 0 → still triggers
        // (C++ uses >= 0), so test a clearly separated zombie instead
        board.zombies = vec![TestBoard::zombie(0, 20, 0).with_polevaulter()];
        assert_eq!(
            mine.find_target_zombie(&mut board, 0, PlantWeapon::Primary),
            None
        );
    }

    impl PlantTargetZombie {
        fn with_polevaulter(mut self) -> Self {
            self.zombie_type = ZombieType::ZombiePolevaulter;
            self
        }
    }

    #[test]
    fn cattail_sees_all_rows_prefers_flying() {
        let mut board = TestBoard::new();
        let ground = TestBoard::zombie(0, 500, 3); // 3 rows away
        let mut flying = TestBoard::zombie(1, 480, 3);
        flying.is_flying = true;
        board.zombies = vec![ground, flying];
        let cattail = Plant::new(SeedType::SeedCattail, 0, 0, 100, 80);
        let target = cattail.find_target_zombie(&mut board, 0, PlantWeapon::Primary);
        assert_eq!(target, Some(1), "flying zombies get +10000 weight");
    }

    #[test]
    fn shooter_launch_counter_jitters() {
        let mut board = TestBoard::new();
        board.rng_seq = vec![14]; // rand(15) → 14 → launch = 150-14 = 136
        let mut pea = Plant::new(SeedType::SeedPeashooter, 0, 0, 100, 80);
        pea.launch_counter = 1;
        pea.update_shooter(&mut board);
        assert_eq!(pea.launch_counter, 136);
    }

    #[test]
    fn repeater_double_shoots_at_25() {
        let mut board = TestBoard::new();
        board.zombies = vec![TestBoard::zombie(0, 300, 0)];
        let mut repeater = Plant::new(SeedType::SeedRepeater, 0, 0, 100, 80);
        repeater.launch_counter = 26;
        repeater.update_shooter(&mut board);
        // tick 1: counter 26→25, rand fired at ≤0? No: counter was 26 → 25 not ≤ 0.
        assert_eq!(repeater.launch_counter, 25);
        // next tick: 25→24, still not 0. Force the ==25 window:
        repeater.launch_counter = 25;
        repeater.update_shooter(&mut board);
        // at counter==25 the repeater fires its second pea (counter now 24)
        assert_eq!(repeater.launch_counter, 24);
    }

    #[test]
    fn sunflower_produces_sun_every_launch_rate() {
        let mut board = TestBoard::new();
        let mut sunflower = Plant::new(SeedType::SeedSunflower, 0, 0, 100, 80);
        sunflower.state = PlantState::Ready;
        sunflower.launch_counter = 1;
        sunflower.update_production_plant(&mut board);
        assert_eq!(board.coins, vec![CoinType::CoinSun]);
        // next launch interval drawn from [rate-150, rate]
        assert!(sunflower.launch_counter > 0);
    }

    #[test]
    fn twinsunflower_double_sun() {
        let mut board = TestBoard::new();
        let mut twin = Plant::new(SeedType::SeedTwinsunflower, 0, 0, 100, 80);
        twin.state = PlantState::Ready;
        twin.launch_counter = 1;
        twin.update_production_plant(&mut board);
        assert_eq!(board.coins, vec![CoinType::CoinSun, CoinType::CoinSun]);
    }

    #[test]
    fn big_time_challenge_doubles_sunflower() {
        let mut board = TestBoard::new();
        board.mode = GameMode::GamemodeChallengeBigTime;
        let mut sunflower = Plant::new(SeedType::SeedSunflower, 0, 0, 100, 80);
        sunflower.state = PlantState::Ready;
        sunflower.launch_counter = 1;
        sunflower.update_production_plant(&mut board);
        assert_eq!(board.coins, vec![CoinType::CoinSun, CoinType::CoinSun]);
    }

    #[test]
    fn marigold_stops_in_final_wave() {
        let mut board = TestBoard::new();
        board.final_wave = true;
        let mut marigold = Plant::new(SeedType::SeedMarigold, 0, 0, 100, 80);
        marigold.state = PlantState::Ready;
        marigold.launch_counter = 1;
        marigold.update_production_plant(&mut board);
        // entered ENDING state (6000 cs), and per the C++ the countdown>0
        // window KEEPS producing; only countdown<=0 stops
        assert_eq!(marigold.state, PlantState::MarigoldEnding);
        assert_eq!(marigold.state_countdown, 6000);
        // drain the countdown; production continues meanwhile
        for _ in 0..6000 {
            marigold.update_production_plant(&mut board);
        }
        // after the countdown, production stops
        let produced_before = board.coins.len();
        marigold.update_production_plant(&mut board);
        assert_eq!(board.coins.len(), produced_before);
    }

    #[test]
    fn last_stand_pre_onslaught_pauses_production() {
        let mut board = TestBoard::new();
        board.mode = GameMode::GamemodeChallengeLastStand;
        board.onslaught = false;
        let mut sunflower = Plant::new(SeedType::SeedSunflower, 0, 0, 100, 80);
        sunflower.state = PlantState::Ready;
        sunflower.launch_counter = 1;
        sunflower.update_production_plant(&mut board);
        assert!(board.coins.is_empty());
    }

    #[test]
    fn kernelpult_butter_is_one_in_four() {
        let mut board = TestBoard::new();
        board.zombies = vec![TestBoard::zombie(0, 300, 0)];
        // roll 0 → butter
        board.rng_seq = vec![0];
        let mut kernel = Plant::new(SeedType::SeedKernelpult, 0, 0, 100, 80);
        assert!(kernel.find_target_and_fire(&mut board, 0, PlantWeapon::Primary));
        assert_eq!(kernel.state, PlantState::KernelpultButter);
        assert_eq!(kernel.shooting_counter, 30);
        // roll 3 → normal kernel
        board.rng_seq = vec![3];
        let mut kernel2 = Plant::new(SeedType::SeedKernelpult, 0, 0, 100, 80);
        assert!(kernel2.find_target_and_fire(&mut board, 0, PlantWeapon::Primary));
        assert_ne!(kernel2.state, PlantState::KernelpultButter);
    }

    #[test]
    fn attack_rect_shapes_match_cpp() {
        let board = TestBoard::new();
        // puffshroom: 230 range from x+60
        let puff = Plant::new(SeedType::SeedPuffshroom, 0, 0, 100, 80);
        assert_eq!(
            puff.attack_rect(PlantWeapon::Primary, &board),
            Rect::new(160, 80, 230, 80)
        );
        // chomper: 40 wide at x+80
        let chomper = Plant::new(SeedType::SeedChomper, 0, 0, 100, 80);
        assert_eq!(
            chomper.attack_rect(PlantWeapon::Primary, &board),
            Rect::new(180, 80, 40, 80)
        );
        // torchwood: 30 wide at x+50
        let torch = Plant::new(SeedType::SeedTorchwood, 0, 0, 100, 80);
        assert_eq!(
            torch.attack_rect(PlantWeapon::Primary, &board),
            Rect::new(150, 80, 30, 80)
        );
        // leftpeater: everything left of the plant
        let lefty = Plant::new(SeedType::SeedLeftpeater, 0, 0, 100, 80);
        assert_eq!(
            lefty.attack_rect(PlantWeapon::Primary, &board),
            Rect::new(0, 80, 100, 80)
        );
    }

    #[test]
    fn torchwood_converts_peas_in_its_attack_strip() {
        // ref: Plant::UpdateTorchwood (Plant.cpp:1377-1402)
        use crate::enums::{ProjectileMotion, ProjectileType};
        use crate::projectile::Projectile;

        let mut board = TestBoard::new();
        let mut torch = Plant::new(SeedType::SeedTorchwood, 0, 2, 240, 80);
        // the strip is x+50..x+80 = 290..320 on row 0
        let mut pea = Projectile::new(
            ProjectileType::ProjectilePea,
            ProjectileMotion::MotionStraight,
            0,
            280.0,
            100.0,
        );
        pea.x = 280;
        pea.y = 100; // pea rect 265..320, overlaps the strip by 30 px
        let mut snow = Projectile::new(
            ProjectileType::ProjectileSnowpea,
            ProjectileMotion::MotionStraight,
            0,
            280.0,
            100.0,
        );
        snow.x = 280;
        snow.y = 100;
        let mut other_row = Projectile::new(
            ProjectileType::ProjectilePea,
            ProjectileMotion::MotionStraight,
            1,
            280.0,
            200.0,
        );
        other_row.x = 280;
        other_row.y = 200;
        let far_left = Projectile::new(
            ProjectileType::ProjectilePea,
            ProjectileMotion::MotionStraight,
            0,
            100.0,
            100.0,
        );
        board.add_projectile(pea);
        board.add_projectile(snow);
        board.add_projectile(other_row);
        board.add_projectile(far_left);

        torch.update(&mut board);

        assert_eq!(
            board.projectiles[0].projectile_type,
            ProjectileType::ProjectileFireball
        );
        assert_eq!(board.projectiles[0].hit_torchwood_grid_x, 2);
        assert_eq!(
            board.projectiles[1].projectile_type,
            ProjectileType::ProjectilePea
        );
        assert_eq!(board.projectiles[1].hit_torchwood_grid_x, 2);
        assert_eq!(
            board.projectiles[2].projectile_type,
            ProjectileType::ProjectilePea,
            "another row is untouched"
        );
        assert_eq!(
            board.projectiles[3].projectile_type,
            ProjectileType::ProjectilePea,
            "a pea outside the strip is untouched"
        );
        assert!(board.sounds.contains(&"FOLEY_FIREPEA"));
        assert!(board.sounds.contains(&"FOLEY_THROW"));

        // the same torchwood does not convert the same projectile twice
        let sounds = board.sounds.len();
        torch.update(&mut board);
        assert_eq!(board.sounds.len(), sounds);
    }

    #[test]
    fn sunshroom_small_produces_small_sun() {
        let mut board = TestBoard::new();
        let mut shroom = Plant::new(SeedType::SeedSunshroom, 0, 0, 100, 80);
        shroom.state = PlantState::SunshroomSmall;
        shroom.state_countdown = 0;
        shroom.launch_counter = 1;
        shroom.update_sunshroom(&mut board);
        // per the C++ ordering the state flips to GROWING before production,
        // so the spawn on this very tick is a full sun
        assert_eq!(board.coins, vec![CoinType::CoinSun]);
        assert_eq!(shroom.state, PlantState::SunshroomGrowing);
    }

    #[test]
    fn sunflower_flash_countdown_decays_back_to_zero() {
        // ref: Plant::UpdateProductionPlant (1030) sets mEatenFlashCountdown as
        // the sun is about to spawn, and Plant::Animate (3431-3433) decrements it
        // every tick so the flash fades and the plant returns to its normal
        // colour. The port's `update` used to leave the countdown stuck, so the
        // sunflower stayed in its bright spawn colour forever.
        let mut board = TestBoard::new();
        let mut sunflower = Plant::new(SeedType::SeedSunflower, 0, 0, 100, 80);
        sunflower.state = PlantState::Ready;
        sunflower.launch_counter = 100;
        // the pre-spawn flash is set when the counter is <= 100
        sunflower.update_production_plant(&mut board);
        assert!(sunflower.eaten_flash_countdown > 0, "the flash is on");

        // drive the full `update` so the decrement runs. The launch counter
        // still has to count down from 100 to 0 (spawning and re-setting the
        // flash each tick) before it resets to a large value and the flash
        // finally decays, so a generous number of ticks covers both phases.
        for _ in 0..300 {
            sunflower.update(&mut board);
        }
        assert_eq!(
            sunflower.eaten_flash_countdown, 0,
            "the flash decays and the plant returns to its normal colour"
        );
    }

    #[test]
    fn doom_shroom_arms_its_fuse_when_awake_and_plays_the_reverse_foley() {
        // ref: UpdateDoomShroom (Plant.cpp:1583-1601) -- awake: special state,
        // 100-tick fuse, reverse-explosion foley; asleep: nothing.
        let mut board = TestBoard::new();
        let mut asleep = Plant::new(SeedType::SeedDoomshroom, 2, 2, 200, 280);
        asleep.set_sleeping(true);
        asleep.update_doom_shroom(&mut board);
        assert_eq!(asleep.do_special_countdown, 0);
        assert_ne!(asleep.state, PlantState::DoingSpecial);
        assert!(board.sounds.is_empty());

        let mut awake = Plant::new(SeedType::SeedDoomshroom, 2, 2, 200, 280);
        awake.state = PlantState::Ready;
        awake.update_doom_shroom(&mut board);
        assert_eq!(awake.state, PlantState::DoingSpecial);
        assert_eq!(awake.do_special_countdown, 100);
        assert!(board.sounds.contains(&"FOLEY_REVERSE_EXPLOSION"));

        // the guard keeps a second update from re-arming the fuse
        awake.do_special_countdown = 50;
        awake.update_doom_shroom(&mut board);
        assert_eq!(awake.do_special_countdown, 50);
    }

    #[test]
    fn doom_shroom_special_blasts_three_rows_kills_its_square_and_leaves_a_crater() {
        // ref: DoSpecial (Plant.cpp:4322-4334) -- SOUND_DOOMSHROOM, radius 250
        // over three rows each way (burn), KillAllPlantsNearDoom, ParticleDoom,
        // a 18000-tick crater on its own square, then Die.
        let mut board = TestBoard::new();
        let mut shroom = Plant::new(SeedType::SeedDoomshroom, 3, 2, 280, 280);
        shroom.state = PlantState::DoingSpecial;
        let (pos_x, pos_y) = (shroom.x + shroom.width / 2, shroom.y + shroom.height / 2);
        shroom.do_special(&mut board);
        assert!(board.sounds.contains(&"SOUND_DOOMSHROOM"));
        // Plant::new(row=3, col=2, ...)
        assert_eq!(board.blasts, vec![(3, pos_x, pos_y, 250, 3, true)]);
        assert_eq!(board.doom_plant_kills, vec![(2, 3)]);
        assert_eq!(board.craters, vec![(2, 3, 18000)]);
        assert!(board.particles.iter().any(|(effect, x, y, order)| {
            *effect == crate::enums::ParticleEffect::ParticleDoom
                && *x == pos_x as f32
                && *y == pos_y as f32
                && *order == crate::enums::RenderLayer::RenderLayerTop as i32
        }));
        assert!(shroom.dead, "the doom shroom removes itself");
    }

    #[test]
    fn squash_looks_leaps_slams_and_lands_with_shake_and_dust() {
        // ref: Plant::FindSquashTarget / UpdateSquash / DoSquashDamage
        // (Plant.cpp:1404-1580). A zombie at (150, 80) is in reach of a
        // squash at (100, 80); the squash looks for 80 ticks, crouches for
        // 45, rises for 50, falls for 10 (1800 damage at 5), lands with a
        // 12-tick board shake and dust, then dies 100 ticks later.
        let mut board = TestBoard::new();
        board.zombies = vec![TestBoard::zombie(1, 150, 0)];
        let mut squash = Plant::new(SeedType::SeedSquash, 0, 0, 100, 80);

        squash.update(&mut board);
        assert_eq!(squash.state, PlantState::SquashLook);
        assert_eq!(squash.state_countdown, SQUASH_LOOK_TICKS);
        assert_eq!(squash.target_zombie_index, Some(1));
        assert_eq!(squash.target_x, 130, "rect center 170 - width/2 40");
        assert!(board.sounds.contains(&"FOLEY_SQUASH_HMM"));

        for _ in 0..SQUASH_LOOK_TICKS {
            squash.update(&mut board);
        }
        assert_eq!(squash.state, PlantState::SquashPreLaunch);
        assert_eq!(squash.state_countdown, SQUASH_PRE_LAUNCH_TICKS);

        for _ in 0..SQUASH_PRE_LAUNCH_TICKS {
            squash.update(&mut board);
        }
        assert_eq!(squash.state, PlantState::SquashRising);
        assert_eq!(squash.state_countdown, SQUASH_RISING_TICKS);
        assert_eq!(
            squash.render_order,
            crate::board::Board::make_render_order(
                crate::enums::RenderLayer::RenderLayerParticle,
                0,
                0
            )
        );

        for _ in 0..SQUASH_RISING_TICKS {
            squash.update(&mut board);
        }
        assert_eq!(squash.state, PlantState::SquashFalling);
        assert_eq!(squash.state_countdown, SQUASH_FALLING_TICKS);
        assert_eq!(squash.x, 130, "the leap ends on the target's column");
        assert_eq!(squash.y, 88 - 120, "the leap ends 120 px above the landing line");

        for _ in 0..5 {
            squash.update(&mut board);
        }
        assert_eq!(squash.state_countdown, 5);
        assert_eq!(
            board.area_damage,
            vec![(1, 1800, 18)],
            "the slam runs TakeDamage(1800, 18) on the zombie under it"
        );
        assert!(!squash.dead, "the squash is still falling after the slam");

        for _ in 0..5 {
            squash.update(&mut board);
        }
        assert_eq!(squash.state, PlantState::SquashDoneFalling);
        assert_eq!(squash.state_countdown, SQUASH_DONE_TICKS);
        assert_eq!(squash.y, 88, "the fall ends on the landing line");
        assert_eq!(board.shakes, vec![(1, 4)]);
        assert!(board.sounds.contains(&"FOLEY_THUMP"));
        assert!(board.particles.iter().any(|(effect, x, y, order)| {
            *effect == crate::enums::ParticleEffect::ParticleDustSquash
                && *x == 170.0
                && *y == 168.0
                && *order == squash.render_order + 4
        }));
        assert!(board.splashes.is_empty());

        for _ in 0..SQUASH_DONE_TICKS {
            squash.update(&mut board);
        }
        assert!(squash.dead, "the landed squash removes itself");
    }

    #[test]
    fn squash_landing_in_the_pool_drowns_with_a_splash() {
        // ref: 1551-1560 -- a pool square kills the squash with a splash,
        // FOLEY_SPLAT and SOUND_ZOMBIESPLASH, and no thump/shake/dust.
        let mut board = TestBoard::new();
        board.pool_square = true;
        board.zombies = vec![TestBoard::zombie(1, 150, 0)];
        let mut squash = Plant::new(SeedType::SeedSquash, 0, 0, 100, 80);
        for _ in 0..(1 + SQUASH_LOOK_TICKS + SQUASH_PRE_LAUNCH_TICKS + SQUASH_RISING_TICKS + SQUASH_FALLING_TICKS) {
            squash.update(&mut board);
        }
        assert!(squash.dead, "the squash drowns instead of landing");
        assert_eq!(squash.state, PlantState::SquashFalling);
        assert!(board.sounds.contains(&"FOLEY_SPLAT"));
        assert!(board.sounds.contains(&"SOUND_ZOMBIESPLASH"));
        assert_eq!(board.splashes.len(), 1);
        let (x, y, order, sx, sy) = board.splashes[0];
        assert_eq!((x, y), (130.0 - 11.0, 88.0 + 20.0));
        assert_eq!(order, squash.render_order + 1);
        assert_eq!((sx, sy), (1.0, 1.0));
        assert!(board.shakes.is_empty());
        assert!(!board.sounds.contains(&"FOLEY_THUMP"));
    }

    #[test]
    fn squash_target_rules_skip_held_headless_and_airborne_zombies() {
        // ref: FindSquashTarget (Plant.cpp:1432-1478) -- headless, tangle
        // kelp targets, vaulting pole-vaulters and bobsleds with sleds are
        // skipped; eating zombies get the 110 px reach.
        let squash = Plant::new(SeedType::SeedSquash, 0, 0, 100, 80);

        let mut board = TestBoard::new();
        let mut z = TestBoard::zombie(1, 150, 0);
        z.has_head = false;
        board.zombies = vec![z];
        assert_eq!(squash.find_squash_target(&mut board), None);

        let mut board = TestBoard::new();
        let mut z = TestBoard::zombie(1, 150, 0);
        z.is_tangle_kelp_target = true;
        board.zombies = vec![z];
        assert_eq!(squash.find_squash_target(&mut board), None);

        let mut board = TestBoard::new();
        let mut z = TestBoard::zombie(1, 150, 0);
        z.phase = ZombiePhase::PhasePolevaulterInVault;
        board.zombies = vec![z];
        assert_eq!(squash.find_squash_target(&mut board), None);

        let mut board = TestBoard::new();
        let mut z = TestBoard::zombie(1, 150, 0);
        z.bobsled_with_sled = true;
        board.zombies = vec![z];
        assert_eq!(squash.find_squash_target(&mut board), None);

        // attack rect ends at x=165; zombie at 235 is 70 px away (in reach),
        // at 236 it is 71 px away (out of reach) -- unless it is eating.
        let mut board = TestBoard::new();
        board.zombies = vec![TestBoard::zombie(1, 236, 0)];
        assert_eq!(squash.find_squash_target(&mut board), None);
        board.zombies[0].is_eating = true;
        assert_eq!(squash.find_squash_target(&mut board), Some(1));
    }

    #[test]
    fn squash_target_prefers_the_zombie_it_already_aims_at() {
        // ref: 1466-1467 -- the current target returns immediately even when
        // another zombie is closer.
        let mut squash = Plant::new(SeedType::SeedSquash, 0, 0, 100, 80);
        squash.target_zombie_index = Some(2);
        let mut board = TestBoard::new();
        board.zombies = vec![
            TestBoard::zombie(1, 150, 0),
            TestBoard::zombie(2, 160, 0),
        ];
        assert_eq!(squash.find_squash_target(&mut board), Some(2));
    }

    #[test]
    fn squash_damage_spares_other_rows_but_hits_the_boss_and_football_grace() {
        // ref: DoSquashDamage (Plant.cpp:1404-1422)
        let mut board = TestBoard::new();
        board.zombies = vec![
            TestBoard::zombie(1, 100, 0),
            TestBoard::zombie(2, 100, 1),
        ];
        let mut squash = Plant::new(SeedType::SeedSquash, 0, 0, 100, 80);
        squash.do_squash_damage(&mut board);
        assert_eq!(board.area_damage, vec![(1, 1800, 18)]);

        // the boss is hit from any row; the football zombie gets 20 px grace
        board.zombies = vec![
            TestBoard::zombie(3, 100, 3),
            TestBoard::zombie(4, 185, 0),
        ];
        board.zombies[0].zombie_type = ZombieType::ZombieBoss;
        board.zombies[1].zombie_type = ZombieType::ZombieFootball;
        // attack rect x 120..165, football rect x 185..225 overlaps 165..185
        // by -20 -> passes the > -20? no: -20 is not > -20, so move it 1 px
        board.zombies[1].rect.x = 184;
        board.area_damage.clear();
        squash.do_squash_damage(&mut board);
        assert_eq!(board.area_damage.len(), 2);
        assert!(board.area_damage.contains(&(3, 1800, 18)));
        assert!(board.area_damage.contains(&(4, 1800, 18)));
    }
}
