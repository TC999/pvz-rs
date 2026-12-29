//! Zombie damage pipeline (layered health: flying → shield → helm → body).
//!
//! Clean-room translation of the damage half of `src/Lawn/Zombie.cpp`:
//! `TakeDamage` (7970-7997), `TakeShieldDamage` (7600-7664),
//! `TakeHelmDamage` (7717-7801), `TakeFlyingDamage` (7803-7819),
//! `TakeBodyDamage` (7821-7968), `EffectedByDamage` (8081-8174),
//! `IsDeadOrDying` (9617-9624), `CanBeChilled`/`CanBeFrozen` (8032-8079),
//! damage-index helpers (5797-5857). View overrides (image swaps,
//! particles, sounds) surface as events; health logic is exact.

use crate::constants::WIDE_BOARD_WIDTH;
use crate::enums::{
    DamageFlags as CppDamageFlag, DamageRangeFlags, HelmType, ShieldType, ZombieHeight,
    ZombiePhase, ZombieType,
};
use crate::rect::Rect;

/// ref: enum DamageFlags bit helpers (u32 like the C++ uint)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ZombieDamageFlags(pub u32);

impl ZombieDamageFlags {
    pub fn has(&self, flag: CppDamageFlag) -> bool {
        self.0 & (1 << flag as u32) != 0
    }

    pub fn set(&mut self, flag: CppDamageFlag) {
        self.0 |= 1 << flag as u32;
    }
}

/// ref: enum DamageRangeFlags bit helpers
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DamageRangeBits(pub u32);

impl DamageRangeBits {
    pub fn has(&self, flag: DamageRangeFlags) -> bool {
        self.0 & (1 << flag as u32) != 0
    }

    pub fn with(mut self, flag: DamageRangeFlags) -> Self {
        self.0 |= 1 << flag as u32;
        self
    }

    /// Every real damage range set. // ref: the `1 << NUM_DAMAGE_RANGE_FLAGS`
    /// mask the C++ uses when a zombie answers "does this hit me?".
    ///
    /// This includes `DamagesOnlyMindcontrolled`, so a zombie that is *not*
    /// mind-controlled answers "no" to it. Use [`Self::ground_only`] for the
    /// common case of a plain shooter.
    pub fn from_all() -> Self {
        DamageRangeFlags::ALL
            .iter()
            .fold(Self(0), |bits, flag| bits.with(*flag))
    }

    /// The default shooter mask: `DAMAGES_GROUND` only.
    ///
    /// // ref: Plant::GetDamageRangeFlags (Plant.cpp:604-638) -- the default
    /// arm of that switch returns 1, which is the `DAMAGES_GROUND` bit.
    pub fn ground_only() -> Self {
        Self(0).with(DamageRangeFlags::DamagesGround)
    }
}

/// Events the damage pipeline emits for the view/sound layers.
#[derive(Debug, Clone, PartialEq)]
pub enum ZombieDamageEvent {
    ShieldHitSound,
    /// helm dropped (traffic cone/pail/football/digger/bobsled crash)
    HelmDropped(HelmType),
    /// shield gone (door/newspaper/ladder)
    ShieldDropped(ShieldType),
    /// flyer landed (balloon popped)
    FlyerLanded,
    /// ref: `LandFlyer` (Zombie.cpp:1651-1658) -- a flyer over a pool row dies
    /// with its loot; anywhere else the body starts falling. The board owns
    /// the row/pool test, so the zombie only reports that LandFlyer ran.
    FlyerLanding,
    /// body health hit 0 → death anim + loot
    Died,
    /// ref: `DropHead`'s tail (Zombie.cpp:3544-3581) -- the head came off on
    /// the damage threshold and becomes a `PARTICLE_ZOMBIE_HEAD` system (or the
    /// pool / mowered flavour). Carries the phase the C++ branches on so the
    /// caller picks the right effect.
    DroppedHead(HeadDropKind),
    /// ref: `DropArm` (Zombie.cpp:3821-3832) -- the arm came off; the mowered
    /// phase uses its own sprite.
    DroppedArm(MoweredFlavour),
    /// ref: DropHead / DropArm (Zombie.cpp:3692, 3901) -- the limb foley
    /// (`FOLEY_LIMBS_POP`), emitted even when the body stays limbless in the
    /// pool or under DAMAGE_DOESNT_LEAVE_BODY.
    LimbsPop,
    /// ref: `DropFlag` (Zombie.cpp:3377-3383) -- the flag zombie's flag
    DroppedFlag,
    /// ref: DropHead (Zombie.cpp:3561-3565) -- a pogo zombie whose head comes
    /// off also snaps its pogo stick via PogoBreak. The C++ spawns
    /// PARTICLE_ZOMBIE_POGO at the stick's current track position, 30 px
    /// below it; the core has no reanimation, so the board derives the
    /// anchor (board_update.rs).
    PogoBroke,
    /// boss threshold explosion // ref: BOSS_FLASH_HEALTH_FRACTION
    BossThresholdExplosion,
    /// ref: ApplyChill (Zombie.cpp:7524-7527) -- the first chill on a
    /// zombie plays FOLEY_FROZEN; the board owns the sound system.
    Chilled,
    /// ref: UpdatePlaying (4616) / PlayDeathAnim (8924) -- the ice block
    /// shatters (PARTICLE_ICE_TRAP_RELEASE at +75/+106 of the zombie).
    IceTrapReleased,
    /// ref: ApplyBurn (Zombie.cpp:8687-8704, 8802) -- `DieWithLoot`: the body
    /// leaves the board the same tick (no `anim_death`), then drops its loot.
    /// The port's ordinary death path (`Died`) plays the falling-over anim,
    /// so the burn needs its own marker.
    DieWithLoot,
    /// ref: ApplyBurn (Zombie.cpp:8726-8802) -- the charred body animation
    /// (`mApp->AddReanimation(aCharredPosX, aCharredPosY, mRenderOrder,
    /// aReanimType)`); the board queues it as a one-shot effect.
    Charred(CharredCorpse),
    /// ref: ApplyBurn (Zombie.cpp:8705-8723) -- a zombie that keeps its body
    /// in `PHASE_ZOMBIE_BURNED` for 300 ticks (the body turns black). Only
    /// the loot is dropped; the zombie itself is not removed yet.
    Burned,
    /// ref: TakeBodyDamage (Zombie.cpp:7840-7843) -- every body hit on the
    /// zamboni plays FOLEY_SHIELD_HIT (unless the hit is told not to flash).
    ZamboniHitSound,
    /// ref: TakeBodyDamage (Zombie.cpp:7862-7867) -- the damage index just
    /// reached 2: the C++ attaches PARTICLE_ZAMBONI_SMOKE at (27, 72).
    ZamboniSmoke,
}

/// Where the C++ spawn anchor of a zombie type sits relative to the port's
/// row line.
///
/// // ref: `Zombie::GetPosYBasedOnRow` (Zombie.cpp:7999-8024) -- the C++ spawns
/// a zombie 30 px above the board row (60 above for the balloon, 46 for the
/// pogo), and `mPosY` keeps that anchor. The port stores the row line itself
/// in [`Zombie::pos_y`], so the draw side adds this offset back to recover the
/// C++ `mPosY`.
pub fn row_y_anchor(zombie_type: ZombieType) -> f32 {
    match zombie_type {
        ZombieType::ZombieBalloon => -60.0,
        ZombieType::ZombiePogo => -46.0,
        _ => -30.0,
    }
}

/// The per-type default of `Zombie::mScaleZombie` before any mode override.
/// // ref: Zombie.cpp:206 / 648-666 -- 1.0 for everything, 0.8 for the
/// dancing zombie and its backups. The Little Trouble 0.5 (871-878) is
/// applied at spawn time in `gameplay::initialize_zombie`, not by type.
pub fn zombie_type_scale(zombie_type: ZombieType) -> f32 {
    match zombie_type {
        ZombieType::ZombieDancer | ZombieType::ZombieBackupDancer => 0.8,
        _ => 1.0,
    }
}

/// The charred corpse `Zombie::ApplyBurn` leaves on the board.
///
/// // ref: Zombie.cpp:8672-8802 -- every branch the C++ takes before it calls
/// `DieWithLoot`: the reanimation type per zombie type, the per-type position
/// offsets, the `RandRangeFloat(0.9, 1.1)` rate scale, the scale/mirror
/// override and the digger's layer / gargantuar's blanked tracks.
#[derive(Debug, Clone, PartialEq)]
pub struct CharredCorpse {
    /// ref: `aReanimType` -- `REANIM_ZOMBIE_CHARRED*`
    pub reanim_type: crate::reanim_defs::ReanimationType,
    /// ref: `aCharredPosX` after the per-type offsets and the scale/mirror
    /// shifts on the overlay matrix.
    pub pos_x: f32,
    /// ref: `aCharredPosY` after the per-type offsets.
    pub pos_y: f32,
    /// ref: `mRenderOrder` -- the zombie's render order at the moment of the burn.
    pub render_order: i32,
    /// ref: `aCharredReanim->mAnimRate *= RandRangeFloat(0.9f, 1.1f)` -- the factor
    /// applied on top of the definition's FPS (the bare `Reanimation` starts
    /// at `mDefinition->mFPS`, Reanimator.cpp:404).
    pub anim_rate_factor: f32,
    /// ref: overlay matrix m00 (`OverrideScale`, negated when walking backwards)
    pub scale_x: f32,
    /// ref: overlay matrix m11
    pub scale_y: f32,
    /// ref: `SetFramesForLayer("anim_crumble" / "anim_crumble_noaxe")` -- `None`
    /// keeps the whole definition as the frame span.
    pub layer: Option<&'static str>,
    /// ref: `SetImageOverride(track, IMAGE_BLANK)` -- the imp-less gargantuar
    /// blanks its `impblink` and `imphead` tracks.
    pub blank_tracks: &'static [&'static str],
}

/// Whether the flavour is the ordinary death or the mower's.
/// // ref: the `PHASE_ZOMBIE_MOWERED` branch in DropHead / DropArm
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MoweredFlavour {
    Ordinary,
    Mowered,
}

/// Which head-particle the zombie's death turns into.
/// // ref: Zombie.cpp:3544-3552 and 3564-3570
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeadDropKind {
    /// the ordinary ground head
    Normal,
    /// mowed down (the mower's own head particle)
    Mowered,
    /// fell in the pool
    Pool,
    /// pogo's spring is a different sprite
    Pogo,
    /// balloon's popped hat
    Balloon,
    /// the newspaper zombie loses its paper head
    Newspaper,
}

/// ref: class Zombie — the health/phase subset the damage pipeline uses
#[derive(Debug, Clone)]
pub struct Zombie {
    pub zombie_type: ZombieType,
    pub zombie_phase: ZombiePhase,
    pub zombie_height: ZombieHeight,
    pub pos_x: f32,
    pub pos_y: f32,
    pub vel_x: f32,
    pub vel_z: f32,
    pub row: i32,
    pub altitude: f32,
    /// ref: mScaleZombie (Zombie.h:146) -- the body reanimation's draw scale:
    /// 1.0 normally, 0.8 for the dancer pair, 0.5 in Little Trouble (3-5).
    pub scale_zombie: f32,
    pub dead: bool,
    pub has_head: bool,
    pub has_arm: bool,
    pub has_object: bool,
    pub in_pool: bool,
    pub on_high_ground: bool,
    pub is_eating: bool,
    pub mind_controlled: bool,
    pub body_health: i32,
    pub body_max_health: i32,
    pub helm_type: HelmType,
    pub helm_health: i32,
    pub helm_max_health: i32,
    pub shield_type: ShieldType,
    pub shield_health: i32,
    pub shield_max_health: i32,
    pub flying_health: i32,
    pub flying_max_health: i32,
    pub just_got_shot_counter: i32,
    pub shield_just_got_shot_counter: i32,
    pub shield_recoil_counter: i32,
    pub chilled_counter: i32,
    pub buttered_counter: i32,
    pub ice_trap_counter: i32,
    pub blowing_away: bool,
    pub target_col: i32,
    /// ref: mRelatedZombieID (Zombie.cpp:200) -- the bungee's dropped zombie
    /// (or the dancer pair link). 0 is ZombieID::ZOMBIEID_NULL.
    pub related_zombie_id: u32,
    /// ref: mFollowerZombieID (Zombie.h:139) -- the backup dancers a dancing
    /// zombie summoned. 0 is ZombieID::ZOMBIEID_NULL, matching the wire
    /// format of `ZombieTail::follower_zombie_id`.
    pub follower_zombie_id: [u32; 4],
    /// ref: mSummonCounter (Zombie.h:144) -- ticks until the dancing zombie
    /// tries to summon another batch of backup dancers.
    pub summon_counter: i32,
    /// ref: mGroanCounter (Zombie.h:92) -- ticks until the zombie tries to
    /// groan again (UpdatePlaying 4580-4608). Seeded in ZombieInitialize (190).
    pub groan_counter: i32,
    /// ref: mVariant (Zombie.h) -- the alternate "brains" groan voice.
    pub variant: bool,
    /// width/height for GetZombieRect
    pub width: i32,
    pub height: i32,
    /// ref: GameObject::mRenderOrder (Zombie.cpp:893)
    pub render_order: i32,
    /// ref: mZombieRect -- the cached body rect *relative* to the draw
    /// position. GetZombieRect offsets it by mX/(mY + bodyY); the port keeps
    /// it relative so a moving zombie's rect always follows (Zombie.cpp:8298).
    pub zombie_rect: Rect,
    /// ref: mZombieAttackRect -- the bite rect, relative the same way
    /// (Zombie.cpp:8318).
    pub zombie_attack_rect: Rect,
    /// ref: mFromWave -- which wave spawned the zombie, or one of the
    /// `ZOMBIE_WAVE_*` sentinels (Zombie.h:79-82).
    pub from_wave: i32,
    /// ref: mZombieAge -- ticks since the zombie spawned (eating cadence,
    /// limp speed and the chill half-speed all read it)
    pub zombie_age: i32,
    /// ref: mDroppedLoot -- the award/loot has already been handed out, so
    /// neither DropLoot nor TrySpawnLevelAward may fire again for this zombie
    /// (Zombie.cpp:7139, 7289).
    pub dropped_loot: bool,
    /// ref: mAnimTicksPerFrame (12 for a slow zombie, 15 for a fast one)
    pub anim_ticks_per_frame: i32,
    /// ref: mAnimCounter -- ticks into the walk cycle. The C++ only moves a
    /// zombie on the walk frames (Zombie.cpp:4190-4197: mFrame 0-2 and 6-8),
    /// so the port gates movement on the same cycle or the zombie runs twice
    /// as fast as the original.
    pub anim_counter: i32,
    /// ref: mFrame -- the current animation frame (mAnimCounter /
    /// mAnimTicksPerFrame).
    pub frame: i32,
    /// ref: mZombieFade (Zombie.cpp:4380-4386, 9280-9283) -- the death fade
    /// counter. -1 means no fade; when > 0 the body fades out over that many
    /// ticks and the zombie is reaped when it reaches 0.
    pub zombie_fade: i32,
    /// ref: mPhaseCounter (Zombie.cpp:4340-4343) -- a per-phase tick counter
    /// the live branch counts down. The pole vaulter uses it to measure its
    /// jump: the C++ reads the jump animation's own clock
    /// (`UpdateZombiePolevaulter` 1750 / 1765), which the logic layer cannot
    /// see, so the port counts the same ticks down here.
    pub phase_counter: i32,
    /// ref: mFlatTires (Zombie.h) -- the zamboni's tyres are popped. It stops
    /// leaving ice and stops running plants over, and its speed bleeds off to
    /// a crawl (UpdateZamboni 4029-4032).
    pub flat_tires: bool,
    /// View-facing record of which wheelie track the spike death picked
    /// (`anim_wheelie2`, ZamboniDeath 6508-6524). The choice is rolled with
    /// the board RNG in the logic layer so the replay stays deterministic; the
    /// view only reads this flag. Not part of the save format.
    pub zamboni_wheelie2: bool,
}

impl Zombie {
    /// ref: IsDeadOrDying (9617-9624)
    pub fn is_dead_or_dying(&self) -> bool {
        self.dead
            || self.zombie_phase == ZombiePhase::PhaseZombieDying
            || self.zombie_phase == ZombiePhase::PhaseZombieBurned
            || self.zombie_phase == ZombiePhase::PhaseZombieMowered
    }

    /// ref: IsFlying (Zombie.cpp:9575-9578) -- the balloon's two flight
    /// phases, not the type: a balloon that lost its balloon lands as a
    /// `ZombieBalloon` and walks (`PHASE_BALLOON_WALKING`), so it no longer
    /// counts as flying for damage ranges, freezing and biting.
    pub fn is_flying(&self) -> bool {
        matches!(
            self.zombie_phase,
            ZombiePhase::PhaseBalloonFlying | ZombiePhase::PhaseBalloonPopping
        )
    }

    /// ref: GetZombieRect (Zombie.cpp:8298-8316) -- the body box in board space.
    ///
    /// Deliberately *not* the 120x120 sprite box: the body is `mZombieRect`
    /// (36, 0, 42, 115) inside it, mirrored while the zombie walks backwards.
    /// Every damage scan, projectile and plant-target test uses this rect, and
    /// the C++ feeds the same one to all of them. (The C++ also adds the draw
    /// position's `mBodyY` and clips the height under a low ceiling; the port
    /// does not model either, so the body sits at the zombie's own y.)
    pub fn rect(&self) -> Rect {
        let mut rect = self.zombie_rect;
        if self.is_walking_backwards() {
            rect.x = self.width - rect.x - rect.width;
        }
        Rect::new(
            self.pos_x as i32 + rect.x,
            self.pos_y as i32 + rect.y,
            rect.width,
            rect.height,
        )
    }

    /// ref: GetHelmDamageIndex (5797-5810)
    pub fn helm_damage_index(&self) -> i32 {
        if self.helm_health < self.helm_max_health / 3 {
            return 2;
        }
        if self.helm_health < self.helm_max_health * 2 / 3 {
            return 1;
        }
        0
    }

    /// ref: GetBodyDamageIndex (5812-5842) — boss uses 1/2 and 4/5 thresholds
    pub fn body_damage_index(&self) -> i32 {
        if self.zombie_type == ZombieType::ZombieBoss {
            if self.body_health < self.body_max_health / 2 {
                return 2;
            }
            if self.body_health < self.body_max_health * 4 / 5 {
                return 1;
            }
            return 0;
        }
        if self.body_health < self.body_max_health / 3 {
            return 2;
        }
        if self.body_health < self.body_max_health * 2 / 3 {
            return 1;
        }
        0
    }

    /// ref: GetShieldDamageIndex (5844-5857)
    pub fn shield_damage_index(&self) -> i32 {
        if self.shield_health < self.shield_max_health / 3 {
            return 2;
        }
        if self.shield_health < self.shield_max_health * 2 / 3 {
            return 1;
        }
        0
    }

    /// ref: Zombie::DetachShield (Zombie.cpp:8839-8880) -- drops the shield
    /// without leaving a body. The magnet shroom's door / ladder branches
    /// call this; the door branch then forces PHASE_ZOMBIE_NORMAL, while the
    /// ladder branch relies on the phase change inside this call.
    pub fn detach_shield(&mut self) {
        match self.shield_type {
            ShieldType::ShieldtypeDoor | ShieldType::ShieldtypeLadder => {
                self.zombie_phase = ZombiePhase::PhaseZombieNormal;
            }
            _ => {}
        }
        self.shield_type = ShieldType::ShieldtypeNone;
        self.shield_health = 0;
    }

    /// ref: Zombie::PogoBreak (Zombie.cpp:1397-1423) -- the magnet shroom
    /// snaps the pogo stick: the zombie falls, loses the stick and drops back
    /// into the ordinary walk. The 16 flag (DAMAGE_DOESNT_LEAVE_BODY) only
    /// suppresses the falling-stick particle, which is view-side.
    pub fn pogo_break(&mut self, _damage_flags: u32) {
        if !self.has_object {
            return;
        }
        self.zombie_height = ZombieHeight::HeightFalling;
        self.zombie_phase = ZombiePhase::PhaseZombieNormal;
        // ref: 1418-1419 -- the rects snap back to the pogo-less boxes
        self.zombie_rect = Rect::new(36, 17, 42, 115);
        self.zombie_attack_rect = Rect::new(20, 17, 50, 115);
        self.shield_health = 0;
        self.shield_type = ShieldType::ShieldtypeNone;
        self.has_object = false;
    }

    /// ref: Zombie::DiggerLoseAxe (Zombie.cpp:2695-2710) -- the magnet shroom
    /// takes the digger's pickaxe. A tunnelling digger halts without it for
    /// 200 ticks (TUNNELING_PAUSE_WITHOUT_AXE); the object is gone.
    pub fn digger_lose_axe(&mut self) {
        if self.zombie_phase == ZombiePhase::PhaseDiggerTunneling {
            self.zombie_phase = ZombiePhase::PhaseDiggerTunnelingPauseWithoutAxe;
            self.phase_counter = 200;
        }
        self.has_object = false;
    }

    /// ref: EffectedByDamage (8081-8174)
    pub fn effected_by_damage(&self, range_flags: DamageRangeBits) -> bool {
        if !range_flags.has(DamageRangeFlags::DamagesDying) && self.is_dead_or_dying() {
            return false;
        }

        // ref: 8088-8098 — mind-controlled zombies take only mind-control damage
        if range_flags.has(DamageRangeFlags::DamagesOnlyMindcontrolled) {
            if !self.mind_controlled {
                return false;
            }
        } else if self.mind_controlled {
            return false;
        }

        // bungee only hittable at the bottom // ref: 8100-8103
        if self.zombie_type == ZombieType::ZombieBungee
            && self.zombie_phase != ZombiePhase::PhaseBungeeAtBottom
            && self.zombie_phase != ZombiePhase::PhaseBungeeGrabbing
        {
            return false;
        }

        // airdrop protection // ref: 8105-8108
        if self.zombie_height == ZombieHeight::HeightGettingBungeeDropped {
            return false;
        }

        // boss head windows // ref: 8110-8128 (the anim-time halves are view
        // state; the phase gate is the logic-visible rule)
        if self.zombie_type == ZombieType::ZombieBoss
            && self.zombie_phase != ZombiePhase::PhaseBossHeadIdleBeforeSpit
            && self.zombie_phase != ZombiePhase::PhaseBossHeadIdleAfterSpit
            && self.zombie_phase != ZombiePhase::PhaseBossHeadSpit
        {
            return false;
        }

        // bobsled: while the sled exists only the lead zombie is hittable
        // ref: 8130-8133 (has_object == sled present for the team members)
        if self.zombie_type == ZombieType::ZombieBobsled && self.has_object {
            return false;
        }

        // off-ground phases need DAMAGES_OFF_GROUND // ref: 8135-8149
        if matches!(
            self.zombie_phase,
            ZombiePhase::PhasePolevaulterInVault
                | ZombiePhase::PhaseImpGettingThrown
                | ZombiePhase::PhaseDiggerRising
                | ZombiePhase::PhaseDiggerTunnelingPauseWithoutAxe
                | ZombiePhase::PhaseDiggerRiseWithoutAxe
                | ZombiePhase::PhaseDolphinIntoPool
                | ZombiePhase::PhaseDolphinInJump
                | ZombiePhase::PhaseSnorkelIntoPool
                | ZombiePhase::PhaseBalloonPopping
                | ZombiePhase::PhaseRisingFromGrave
                | ZombiePhase::PhaseBobsledCrashing
                | ZombiePhase::PhaseDancerRising
        ) {
            return range_flags.has(DamageRangeFlags::DamagesOffGround);
        }

        // off-board except bobsled // ref: 8151-8154
        if self.zombie_type != ZombieType::ZombieBobsled && self.rect().x > WIDE_BOARD_WIDTH {
            return false;
        }

        let submerged =
            self.zombie_type == ZombieType::ZombieSnorkel && self.in_pool && !self.is_eating;
        if range_flags.has(DamageRangeFlags::DamagesSubmerged) && submerged {
            return true;
        }

        let underground = self.zombie_phase == ZombiePhase::PhaseDiggerTunneling;
        if range_flags.has(DamageRangeFlags::DamagesUnderground) && underground {
            return true;
        }

        if range_flags.has(DamageRangeFlags::DamagesFlying) && self.is_flying() {
            return true;
        }

        range_flags.has(DamageRangeFlags::DamagesGround)
            && !self.is_flying()
            && !submerged
            && !underground
    }

    /// ref: CanBeChilled (8032-8056)
    pub fn can_be_chilled(&self) -> bool {
        if self.zombie_type == ZombieType::ZombieZamboni || self.is_bobsled_team_with_sled() {
            return false;
        }
        if self.is_dead_or_dying() {
            return false;
        }
        if matches!(
            self.zombie_phase,
            ZombiePhase::PhaseDiggerTunneling
                | ZombiePhase::PhaseDiggerRising
                | ZombiePhase::PhaseDiggerTunnelingPauseWithoutAxe
                | ZombiePhase::PhaseDiggerRiseWithoutAxe
                | ZombiePhase::PhaseRisingFromGrave
                | ZombiePhase::PhaseDancerRising
        ) {
            return false;
        }
        if self.mind_controlled {
            return false;
        }
        self.zombie_type != ZombieType::ZombieBoss
            || matches!(
                self.zombie_phase,
                ZombiePhase::PhaseBossHeadIdleBeforeSpit
                    | ZombiePhase::PhaseBossHeadIdleAfterSpit
                    | ZombiePhase::PhaseBossHeadSpit
            )
    }

    /// ref: CanBeFrozen (8058-8079)
    pub fn can_be_frozen(&self) -> bool {
        if !self.can_be_chilled() {
            return false;
        }
        if matches!(
            self.zombie_phase,
            ZombiePhase::PhasePolevaulterInVault
                | ZombiePhase::PhaseDolphinIntoPool
                | ZombiePhase::PhaseDolphinInJump
                | ZombiePhase::PhaseSnorkelIntoPool
                | ZombiePhase::PhaseImpGettingThrown
                | ZombiePhase::PhaseImpLanding
                | ZombiePhase::PhaseBobsledCrashing
                | ZombiePhase::PhaseJackInTheBoxPopping
                | ZombiePhase::PhaseSquashRising
                | ZombiePhase::PhaseSquashFalling
                | ZombiePhase::PhaseSquashDoneFalling
        ) || self.is_flying()
            || self.is_bouncing_pogo()
        {
            return false;
        }
        self.zombie_type != ZombieType::ZombieBungee
            || self.zombie_phase == ZombiePhase::PhaseBungeeAtBottom
    }

    /// ref: IsBouncingPogo (Zombie.cpp:1425-1428) — an inclusive phase-range
    /// check (PHASE_POGO_BOUNCING..=PHASE_POGO_FORWARD_BOUNCE_7)
    pub fn is_bouncing_pogo(&self) -> bool {
        let phase = self.zombie_phase as i32;
        (ZombiePhase::PhasePogoBouncing as i32..=ZombiePhase::PhasePogoForwardBounce7 as i32)
            .contains(&phase)
    }

    /// ref: IsBobsledTeamWithSled — the team member still carrying the sled
    pub fn is_bobsled_team_with_sled(&self) -> bool {
        self.zombie_type == ZombieType::ZombieBobsled && self.has_object
    }

    /// ref: TakeDamage (Zombie.cpp:7970-7997) — the layered pipeline:
    /// flying → shield → helm → body.
    pub fn take_damage(&mut self, damage: i32, flags: ZombieDamageFlags) -> Vec<ZombieDamageEvent> {
        let mut events = Vec::new();
        // jack-in-the-box popping zombies are immune; so are dead/dying ones
        if self.zombie_phase == ZombiePhase::PhaseJackInTheBoxPopping || self.is_dead_or_dying() {
            return events;
        }

        let mut remaining = damage;

        // balloon flyers take damage on the balloon first
        if self.is_flying() {
            remaining = self.take_flying_damage(remaining, flags, &mut events);
        }
        if remaining > 0
            && self.shield_type != ShieldType::ShieldtypeNone
            && !flags.has(CppDamageFlag::DamageBypassesShield)
        {
            remaining = self.take_shield_damage(remaining, flags, &mut events);
            // ref: 7984-7987 — HITS_SHIELD_AND_BODY also applies the full
            // damage to the body again
            if flags.has(CppDamageFlag::DamageHitsShieldAndBody) {
                remaining = damage;
            }
        }
        if remaining > 0 && self.helm_type != HelmType::HelmtypeNone {
            remaining = self.take_helm_damage(remaining, flags, &mut events);
        }
        if remaining > 0 {
            self.take_body_damage(remaining, flags, &mut events);
        }
        events
    }

    /// ref: TakeShieldDamage (7600-7664)
    pub(crate) fn take_shield_damage(
        &mut self,
        damage: i32,
        flags: ZombieDamageFlags,
        events: &mut Vec<ZombieDamageEvent>,
    ) -> i32 {
        if !flags.has(CppDamageFlag::DamageDoesntCauseFlash) {
            self.shield_just_got_shot_counter = 25;
            self.just_got_shot_counter = self.just_got_shot_counter.max(0);
        }

        if !flags.has(CppDamageFlag::DamageDoesntCauseFlash)
            && !flags.has(CppDamageFlag::DamageHitsShieldAndBody)
        {
            self.shield_recoil_counter = 12;
            if self.shield_type == ShieldType::ShieldtypeDoor
                || self.shield_type == ShieldType::ShieldtypeLadder
            {
                events.push(ZombieDamageEvent::ShieldHitSound);
            }
        }

        let actual = self.shield_health.min(damage);
        let remaining = damage - actual;
        self.shield_health -= actual;
        if self.shield_health == 0 {
            // ref: DropShield (Zombie.cpp:7539-7598). The newspaper arm is the
            // one that changes the zombie's state: the zombie stops eating,
            // gasps (PHASE_NEWSPAPER_MADDENING) and then charges without the
            // paper (UpdateZombieNewspaper -> PHASE_NEWSPAPER_MAD).
            let dropped = self.shield_type;
            self.shield_type = ShieldType::ShieldtypeNone;
            if dropped == ShieldType::ShieldtypeNewspaper {
                self.stop_eating();
                self.zombie_phase = ZombiePhase::PhaseNewspaperMaddening;
                self.phase_counter = crate::zombie_move::NEWSPAPER_GASP_TICKS;
            }
            // ref: DropShield (7549 / 7571 / 7588) -- a hit told not to
            // leave a body still detaches the shield, it just never spawns
            // the door / newspaper / ladder particle.
            if !flags.has(CppDamageFlag::DamageDoesntLeaveBody) {
                events.push(ZombieDamageEvent::ShieldDropped(dropped));
            }
            return remaining;
        }
        remaining
    }

    /// ref: TakeHelmDamage (7717-7801)
    pub(crate) fn take_helm_damage(
        &mut self,
        damage: i32,
        flags: ZombieDamageFlags,
        events: &mut Vec<ZombieDamageEvent>,
    ) -> i32 {
        if !flags.has(CppDamageFlag::DamageDoesntCauseFlash) {
            self.just_got_shot_counter = 25;
        }

        let actual = self.helm_health.min(damage);
        let remaining = damage - actual;
        self.helm_health -= actual;
        // freeze flag chills // ref: 7728-7731
        if flags.has(CppDamageFlag::DamageFreeze) {
            self.apply_chill(false, events);
        }
        if self.helm_health == 0 {
            let dropped = self.helm_type;
            // ref: DropHelm (7666-7715) — bobsled crash for HELMTYPE_BOBSLED
            self.helm_type = HelmType::HelmtypeNone;
            // ref: DropHelm (7703 / 7708) -- same gate as the shield: the
            // helmet comes off, the particle (and the bobsled crash) do not.
            if !flags.has(CppDamageFlag::DamageDoesntLeaveBody) {
                events.push(ZombieDamageEvent::HelmDropped(dropped));
            }
            return remaining;
        }
        remaining
    }

    /// ref: TakeFlyingDamage (7803-7819)
    fn take_flying_damage(
        &mut self,
        damage: i32,
        flags: ZombieDamageFlags,
        events: &mut Vec<ZombieDamageEvent>,
    ) -> i32 {
        if !flags.has(CppDamageFlag::DamageDoesntCauseFlash) {
            self.just_got_shot_counter = 25;
        }
        let actual = self.flying_health.min(damage);
        let remaining = damage - actual;
        self.flying_health -= actual;
        if self.flying_health == 0 {
            // ref: TakeFlyingDamage (7803-7819) -> LandFlyer (1642-1659)
            self.land_flyer(flags, events);
        }
        remaining
    }

    /// ref: `Zombie::LandFlyer` (Zombie.cpp:1642-1659).
    ///
    /// The balloon pops (`anim_pop`, one-shot) and the body starts falling.
    /// The zombie keeps its type: `Zombie_balloon.reanim` carries the
    /// `anim_pop` and `anim_walk` layers too, and losing the balloon must not
    /// turn the body into an ordinary `Zombie_normal.reanim`.
    ///
    /// The pool branch of the C++ (`DieWithLoot` on a pool row) needs the
    /// board, so it rides the `FlyerLanding` event and the board applies it.
    pub(crate) fn land_flyer(
        &mut self,
        flags: ZombieDamageFlags,
        events: &mut Vec<ZombieDamageEvent>,
    ) {
        if !flags.has(CppDamageFlag::DamageDoesntLeaveBody)
            && self.zombie_phase == ZombiePhase::PhaseBalloonFlying
        {
            self.zombie_phase = ZombiePhase::PhaseBalloonPopping;
            self.phase_counter = crate::zombie_move::BALLOON_POP_TICKS;
            events.push(ZombieDamageEvent::FlyerLanded);
        }
        events.push(ZombieDamageEvent::FlyerLanding);
    }

    /// ref: TakeBodyDamage (7821-7968)
    fn take_body_damage(
        &mut self,
        damage: i32,
        flags: ZombieDamageFlags,
        events: &mut Vec<ZombieDamageEvent>,
    ) {
        if !flags.has(CppDamageFlag::DamageDoesntCauseFlash) {
            self.just_got_shot_counter = 25;
        }
        if flags.has(CppDamageFlag::DamageFreeze) {
            self.apply_chill(false, events);
        }

        let health_origin = self.body_health;
        let zamboni_damage_index_before = self.body_damage_index();
        self.body_health -= damage;

        // boss never dies from body damage — clamps to 1 // ref: 7952-7955
        if self.zombie_type == ZombieType::ZombieBoss {
            // ref: 7945-7950 — the threshold explosion
            let threshold = self.body_max_health / BOSS_FLASH_HEALTH_FRACTION;
            if health_origin >= threshold && self.body_health < threshold {
                events.push(ZombieDamageEvent::BossThresholdExplosion);
            }
            if self.body_health <= 0 {
                self.body_health = 1;
            }
            return;
        }

        // ref: TakeBodyDamage (7837-7869) -- the zamboni's own armour branch:
        // a spike hit or a body that reaches zero runs ZamboniDeath instead of
        // the ordinary death animation. A surviving hit just swaps the dented
        // art (the view derives it from body_damage_index) and, at damage
        // index 2, attaches PARTICLE_ZAMBONI_SMOKE at (27, 72).
        if self.zombie_type == ZombieType::ZombieZamboni {
            if !flags.has(CppDamageFlag::DamageDoesntCauseFlash) {
                events.push(ZombieDamageEvent::ZamboniHitSound);
            }
            if flags.has(CppDamageFlag::DamageSpike) || self.body_health <= 0 {
                self.body_health = 0;
                events.push(ZombieDamageEvent::Died);
                return;
            }
            let damage_index_after = self.body_damage_index();
            if zamboni_damage_index_before != damage_index_after && damage_index_after == 2 {
                events.push(ZombieDamageEvent::ZamboniSmoke);
            }
            return;
        }

        // ref: UpdateDamageStates (3904-3930) -- the arm comes off below two
        // thirds of the body health and the head below one third. The port
        // keeps the flags on the zombie (`has_arm` / `has_head`) and the draw
        // path turns them into the render-group swap (SetupReanimForLostArm
        // 3695-3760, SetupReanimForLostHead 3502-3507).
        if self.body_health > 0
            && self.can_lose_body_parts()
            && self.has_arm
            && self.body_health < self.body_max_health * 2 / 3
            && self.can_drop_arm()
        {
            // ref: DropArm (3878-3902) -- mHasArm = false
            self.has_arm = false;
            // ref: 3901 -- PlayFoley(FOLEY_LIMBS_POP), regardless of the pool
            events.push(ZombieDamageEvent::LimbsPop);
            // ref: 3821-3832 -- the arm becomes a particle unless the zombie is
            // in the pool or the damage is told not to leave a body
            if !self.in_pool {
                let flavour = if self.zombie_phase == ZombiePhase::PhaseZombieMowered {
                    MoweredFlavour::Mowered
                } else {
                    MoweredFlavour::Ordinary
                };
                events.push(ZombieDamageEvent::DroppedArm(flavour));
            }
        }

        // ref: UpdateDamageStates (3904-3930) -- a zombie that can lose body
        // parts drops its head once its body health falls below a third of its
        // maximum, and a headless zombie is effectively dead: the C++ walks it
        // through a short self-damage fade (Update, 4657-4685) and it stops
        // fighting. The port collapses that fade into an immediate `Died`, so a
        // plain 270-health zombie -- which drops its head below 90 health -- dies
        // on the tenth 20-damage pea (270 -> 70 crosses the 270/3 head line),
        // exactly like the original instead of having to be ground down to 0.
        if self.body_health > 0
            && self.can_lose_body_parts()
            && self.has_head
            && self.body_health < self.body_max_health / 3
        {
            self.has_head = false;
            // ref: DropHead (3561-3565) -- the pogo stick snaps when the head
            // comes off (unless the damage is told not to leave a body, in
            // which case DropHead returned before PogoBreak). The C++ sets
            // the pogo-head particle flavour in the same branch.
            if self.zombie_type == ZombieType::ZombiePogo
                && !flags.has(CppDamageFlag::DamageDoesntLeaveBody)
            {
                self.pogo_break(flags.0);
                events.push(ZombieDamageEvent::PogoBroke);
            }
            // ref: DropHead (Zombie.cpp:3544-3581) -- the head becomes a particle,
            // and the flavour depends on the phase and the zombie's type
            events.push(ZombieDamageEvent::DroppedHead(self.head_drop_kind()));
            // ref: DropHead 3522-3525 / 3527-3532 / 3692 -- the limb foley is
            // skipped when the body must stay (DOESNT_LEAVE_BODY) or on the
            // zombotany heads (they rip their special-head reanim instead)
            if !flags.has(CppDamageFlag::DamageDoesntLeaveBody)
                && !crate::challenge::is_zombotany(self.zombie_type)
            {
                events.push(ZombieDamageEvent::LimbsPop);
            }
            self.clear_cold_for_death(events);
            // ref: UpdateDamageStates (3925-3928) -- a snorkel that loses its
            // head while swimming in the pool vanishes on the spot: DropLoot +
            // DieNoLoot instead of a death animation.
            if self.zombie_type == ZombieType::ZombieSnorkel
                && self.zombie_phase == ZombiePhase::PhaseSnorkelWalkingInPool
            {
                events.push(ZombieDamageEvent::DieWithLoot);
            } else {
                events.push(ZombieDamageEvent::Died);
            }
            return;
        }

        if self.body_health <= 0 {
            self.body_health = 0;
            // ref: PlayDeathAnim + DropLoot — view/board side effects
            self.clear_cold_for_death(events);
            events.push(ZombieDamageEvent::Died);
        }
    }

    /// ref: `DropHead` (Zombie.cpp:3544-3570) -- which head particle this
    /// zombie turns into.
    ///
    /// The C++ picks the mowered/pool flavour first and then overwrites it for
    /// the newspaper, pogo and balloon zombies, so those three win over the
    /// phase-based choice.
    fn head_drop_kind(&self) -> HeadDropKind {
        let base = if self.zombie_phase == ZombiePhase::PhaseZombieMowered {
            HeadDropKind::Mowered
        } else if self.in_pool {
            HeadDropKind::Pool
        } else {
            HeadDropKind::Normal
        };
        match self.zombie_type {
            ZombieType::ZombiePogo => HeadDropKind::Pogo,
            ZombieType::ZombieBalloon => HeadDropKind::Balloon,
            ZombieType::ZombieNewspaper => HeadDropKind::Newspaper,
            _ => base,
        }
    }

    /// ref: DropArm (3878-3902) -- the extra gates on top of
    /// `CanLoseBodyParts`: a zombie holding a screen door or a newspaper keeps
    /// both arms, and the swimming poses never lose one.
    fn can_drop_arm(&self) -> bool {
        if matches!(
            self.shield_type,
            ShieldType::ShieldtypeDoor | ShieldType::ShieldtypeNewspaper
        ) {
            return false;
        }
        !matches!(
            self.zombie_phase,
            ZombiePhase::PhaseSnorkelIntoPool
                | ZombiePhase::PhaseDolphinWalking
                | ZombiePhase::PhaseDolphinIntoPool
                | ZombiePhase::PhaseDolphinRiding
                | ZombiePhase::PhaseDolphinInJump
                | ZombiePhase::PhaseNewspaperReading
        )
    }

    /// ref: CanLoseBodyParts (Zombie.cpp:3884-3895) -- whether this zombie
    /// sheds limbs and drops its head on the damage thresholds.
    fn can_lose_body_parts(&self) -> bool {
        !matches!(
            self.zombie_type,
            ZombieType::ZombieZamboni
                | ZombieType::ZombieBungee
                | ZombieType::ZombieCatapult
                | ZombieType::ZombieGargantuar
                | ZombieType::ZombieRedeyeGargantuar
                | ZombieType::ZombieBoss
        ) && self.zombie_height != ZombieHeight::HeightZombiquarium
            && !self.is_flying()
            && !self.is_bobsled_team_with_sled()
    }

    /// ref: Zombie::ApplyBurn (Zombie.cpp:8661-8809) -- the area fire the
    /// cherry bomb and the jalapeno use.
    ///
    /// A zombie tough enough to survive the blast (1800+ body health, or the
    /// boss, which never dies to a body hit) just takes a big damage hit.
    /// Every other zombie branches three ways, in this order:
    ///
    /// * already dying / in the middle of an action the C++ cannot freeze /
    ///   in the pool -> `DieWithLoot` (the body leaves at once),
    /// * bungee, yeti, the zombotany heads, a bobsled team with its sled, a
    ///   flying balloon or a headless body -> the body stays in
    ///   `PHASE_ZOMBIE_BURNED` for 300 ticks with its animation frozen (the
    ///   draw path paints it black) and only drops its loot,
    /// * everything else -> a charred one-shot reanimation (`Charred`) plays
    ///   at the body's spot while the zombie itself leaves through
    ///   `DieWithLoot`.
    ///
    /// The port used to collapse all of these into `Died`, which made the
    /// renderer play the ordinary head-leaving death animation instead of the
    /// charred crumble the original shows.
    pub fn apply_burn(
        &mut self,
        rng: &mut crate::rng::MTRand,
        events: &mut Vec<ZombieDamageEvent>,
    ) {
        if self.dead || self.zombie_phase == ZombiePhase::PhaseZombieBurned {
            return;
        }
        if self.body_health >= BURN_DAMAGE || self.zombie_type == ZombieType::ZombieBoss {
            // ref: 8666-8669 -- TakeDamage(1800, 18U)
            events.extend(self.take_damage(BURN_DAMAGE, ZombieDamageFlags(18)));
            return;
        }
        // ref: 8672-8676 -- a squash-headed zombie that already lost its
        // special head removes that head reanimation first. The port has no
        // separate special-head reanimation to remove.
        // ref: 8678-8685 -- the ice block and the butter are gone. The zamboni
        // smoke detachment and BungeeDropPlant are view / bungee halves the
        // port does not model. The chill is *not* cleared here: the C++ only
        // does that in Plant::BurnRow (Plant.cpp:4236), not for the cherry
        // bomb's ApplyBurn call.
        if self.ice_trap_counter > 0 {
            self.remove_ice_trap();
        }
        self.buttered_counter = self.buttered_counter.min(0);

        if matches!(
            self.zombie_phase,
            ZombiePhase::PhaseZombieDying
                | ZombiePhase::PhasePolevaulterInVault
                | ZombiePhase::PhaseImpGettingThrown
                | ZombiePhase::PhaseRisingFromGrave
                | ZombiePhase::PhaseDancerRising
                | ZombiePhase::PhaseDolphinIntoPool
                | ZombiePhase::PhaseDolphinInJump
                | ZombiePhase::PhaseDolphinRiding
                | ZombiePhase::PhaseSnorkelIntoPool
                | ZombiePhase::PhaseDiggerTunneling
                | ZombiePhase::PhaseDiggerTunnelingPauseWithoutAxe
                | ZombiePhase::PhaseDiggerRising
                | ZombiePhase::PhaseDiggerRiseWithoutAxe
                | ZombiePhase::PhaseZombieMowered
        ) || self.in_pool
        {
            // ref: 8687-8704 -- the body cannot play a charred animation from
            // these poses; it leaves at once.
            events.push(ZombieDamageEvent::DieWithLoot);
        } else if matches!(
            self.zombie_type,
            ZombieType::ZombieBungee | ZombieType::ZombieYeti
        ) || crate::challenge::is_zombotany(self.zombie_type)
            || self.is_bobsled_team_with_sled()
            // ref: IsFlying (Zombie.cpp:9575-9578) is phase-based: a balloon
            // whose hat already popped still has the body type but is no
            // longer flying.
            || matches!(
                self.zombie_phase,
                ZombiePhase::PhaseBalloonFlying | ZombiePhase::PhaseBalloonPopping
            )
            || !self.has_head
        {
            // ref: 8705-8723 -- freeze the current animation (the draw path
            // derives rate 0 from the burned phase), park the body for 300
            // ticks and drop loot only.
            self.zombie_phase = ZombiePhase::PhaseZombieBurned;
            self.phase_counter = 300;
            self.just_got_shot_counter = 0;
            events.push(ZombieDamageEvent::Burned);
        } else {
            // ref: 8724-8802 -- the charred body animation, then DieWithLoot.
            events.push(ZombieDamageEvent::Charred(self.charred_corpse(rng)));
            events.push(ZombieDamageEvent::DieWithLoot);
        }

        // ref: 8805-8808 -- a bobsled team with its sled also burns its
        // followers. The bobsled follower behaviours are not ported yet, so
        // only the leader branch above runs.
    }

    /// ref: Zombie::ApplyBurn (Zombie.cpp:8726-8802) -- the charred corpse
    /// descriptor for this zombie.
    fn charred_corpse(&self, rng: &mut crate::rng::MTRand) -> CharredCorpse {
        use crate::reanim_defs::ReanimationType;
        let mut reanim_type = ReanimationType::ReanimZombieCharred;
        // ref: 8727-8728 -- aCharredPosX = mPosX + 22, aCharredPosY = mPosY - 10.
        // The port's pos_y is the board row line, not the C++ mPosY anchor, so
        // recover mPosY through the same row offset the zombie draw uses.
        let mut pos_x = self.pos_x + 22.0;
        let mut pos_y = self.pos_y + row_y_anchor(self.zombie_type) - 10.0;
        match self.zombie_type {
            ZombieType::ZombieBalloon => pos_y += 31.0,
            ZombieType::ZombieImp => {
                pos_x -= 6.0;
                reanim_type = ReanimationType::ReanimZombieCharredImp;
            }
            ZombieType::ZombieDigger => {
                if self.is_walking_backwards() {
                    pos_x += 14.0;
                }
                reanim_type = ReanimationType::ReanimZombieCharredDigger;
            }
            ZombieType::ZombieZamboni => {
                reanim_type = ReanimationType::ReanimZombieCharredZamboni;
                pos_x += 61.0;
                pos_y -= 16.0;
            }
            ZombieType::ZombieCatapult => {
                reanim_type = ReanimationType::ReanimZombieCharredCatapult;
                pos_x -= 36.0;
                pos_y -= 20.0;
            }
            ZombieType::ZombieGargantuar | ZombieType::ZombieRedeyeGargantuar => {
                reanim_type = ReanimationType::ReanimZombieCharredGargantuar;
                pos_x -= 15.0;
                pos_y -= 10.0;
            }
            _ => {}
        }
        // ref: 8781-8785 -- `mScaleZombie` (0.8 for the dancer pair, 0.5 in
        // Little Trouble) is forced to 1.0 for the dancers here.
        let scale = if matches!(
            self.zombie_type,
            ZombieType::ZombieDancer | ZombieType::ZombieBackupDancer
        ) {
            1.0
        } else {
            self.scale_zombie
        };
        let mut layer = None;
        let mut blank_tracks: &'static [&'static str] = &[];
        if self.zombie_phase == ZombiePhase::PhaseDiggerWalkingWithoutAxe {
            layer = Some("anim_crumble_noaxe");
        } else if self.zombie_type == ZombieType::ZombieDigger {
            layer = Some("anim_crumble");
        } else if matches!(
            self.zombie_type,
            ZombieType::ZombieGargantuar | ZombieType::ZombieRedeyeGargantuar
        ) && !self.has_object
        {
            // ref: 8775-8779 -- the imp-less gargantuar blanks its imp tracks.
            blank_tracks = &["impblink", "imphead"];
        }
        // ref: UpdateReanim (5304-5358) draws the zombie body at
        // `mPosX + 15 + <type x nudge> + 30 - 30s + opposite*90s`; the port's
        // body placement (pvz-ui entity_draw::placement_for) drops the
        // `15 + type nudge` part and draws at `pos_x + 30(1-s) + opposite*90s`.
        // The charred reanimation is placed in world space, so in the port's
        // frame its x has to drop that same body origin shift to sit where
        // the zombie body stood.
        let body_x_shift = 15.0
            + match self.zombie_type {
                ZombieType::ZombieCatapult => -25.0,
                ZombieType::ZombiePolevaulter => -6.0,
                ZombieType::ZombieZamboni => 68.0,
                _ => 0.0,
            };
        pos_x -= body_x_shift;
        // ref: 8787-8794 -- the overlay matrix shifts a shrunken body back
        // onto its spot; with scale 1.0 this is a no-op.
        pos_x += 20.0 - scale * 20.0;
        pos_y += 120.0 - scale * 120.0;
        let mut scale_x = scale;
        // ref: 8796-8800 -- `IsWalkingBackwards()` flips the charred body
        // and shifts it right by 60 * scale.
        if self.is_walking_backwards() {
            scale_x = -scale;
            pos_x += 60.0 * scale;
        }
        // ref: 8766 -- `aCharredReanim->mAnimRate *= RandRangeFloat(0.9f, 1.1f)`
        let anim_rate_factor = 0.9 + rng.next_f32(0.2);
        CharredCorpse {
            reanim_type,
            pos_x,
            pos_y,
            render_order: self.render_order,
            anim_rate_factor,
            scale_x,
            scale_y: scale,
            layer,
            blank_tracks,
        }
    }

    /// ref: Zombie::RemoveIceTrap (Zombie.cpp:8373-8383) -- the logic half.
    /// The balloon propeller spin and the animation speed are derived from
    /// the counters by the view, so clearing the counter is enough.
    pub fn remove_ice_trap(&mut self) {
        self.ice_trap_counter = 0;
    }

    /// ref: Zombie::RemoveColdEffects (Zombie.cpp:8647-8659) -- a fire or a
    /// jalapeno strips both the ice block and the chill. The C++ calls
    /// RemoveIceTrap without the release puff, so this emits no event.
    pub fn remove_cold_effects(&mut self) {
        if self.ice_trap_counter > 0 {
            self.remove_ice_trap();
        }
        if self.chilled_counter > 0 {
            self.chilled_counter = 0;
        }
    }

    /// ref: Zombie::PlayDeathAnim's cold clearing (Zombie.cpp:8922-8927) --
    /// a dying zombie drops its ice block with the shatter puff. The port
    /// collapses the headless fade into `Died`, so the clear rides the death
    /// path of TakeBodyDamage.
    fn clear_cold_for_death(&mut self, events: &mut Vec<ZombieDamageEvent>) {
        if self.ice_trap_counter > 0 {
            self.ice_trap_counter = 0;
            events.push(ZombieDamageEvent::IceTrapReleased);
        }
        if self.buttered_counter > 0 {
            self.buttered_counter = 0;
        }
    }

    /// ref: Zombie::ApplyChill (Zombie.cpp:7519-7537) -- the first chill
    /// plays FOLEY_FROZEN; a snow pea's chill lasts 1000 ticks, an ice-shroom
    /// freeze 2000.
    pub(crate) fn apply_chill(&mut self, from_ice: bool, events: &mut Vec<ZombieDamageEvent>) {
        if !self.can_be_chilled() {
            return;
        }
        if self.chilled_counter == 0 {
            events.push(ZombieDamageEvent::Chilled);
        }
        let chill_time = if from_ice { 2000 } else { 1000 };
        self.chilled_counter = self.chilled_counter.max(chill_time);
    }

    /// ref: `Zombie::HitIceTrap` (Zombie.cpp:8385-8422) -- the ice-shroom's
    /// freeze. The trap length depends on whether the zombie was already
    /// cold, and an unfreezable zombie only takes the chill. The random draw
    /// comes from the board RNG, matching the C++ `RandRangeInt` (Sexy::Rand).
    pub fn hit_ice_trap(
        &mut self,
        rng: &mut crate::rng::MTRand,
        events: &mut Vec<ZombieDamageEvent>,
    ) {
        let cold = self.chilled_counter > 0 || self.ice_trap_counter != 0;
        self.apply_chill(true, events);
        if !self.can_be_frozen() {
            return;
        }
        // ref: 8397-8408 -- the pool gets a fixed 300; an already-cold zombie
        // 300..=400; a fresh one 400..=600 (inclusive: RandRangeInt draws
        // max - min + 1 values)
        self.ice_trap_counter = if self.in_pool {
            300
        } else if cold {
            crate::level_init::rand_range_int(rng, 300, 400)
        } else {
            crate::level_init::rand_range_int(rng, 400, 600)
        };
        // ref: 8410-8418 -- StopZombieSound, the balloon's propeller and the
        // boss's fireball puff are view effects; the view derives them from
        // the counters and the boss head-spit phase.
        // ref: 8420 -- the trap itself deals a small hit (1U bypasses shield)
        events.extend(self.take_damage(20, ZombieDamageFlags(1)));
    }
}

/// The neutral zombie: a plain, undamaged, unmoving body. // ref: the
/// `Zombie::ZombieInitialize` defaults (Zombie.cpp:159-210) before the type
/// switch moves anything. Tests and the render checks use it as the starting
/// point for one hand-built zombie.
impl Default for Zombie {
    fn default() -> Self {
        Self {
            zombie_type: ZombieType::ZombieNormal,
            zombie_phase: ZombiePhase::PhaseZombieNormal,
            zombie_height: ZombieHeight::HeightZombieNormal,
            pos_x: 0.0,
            pos_y: 0.0,
            vel_x: 0.0,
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
            body_health: 270,
            body_max_health: 270,
            helm_type: HelmType::HelmtypeNone,
            helm_health: 0,
            helm_max_health: 0,
            shield_type: ShieldType::ShieldtypeNone,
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
            follower_zombie_id: [0; 4],
            summon_counter: 0,
            groan_counter: 0,
            variant: false,
            width: 120,
            height: 120,
            render_order: 0,
            zombie_rect: Rect::new(36, 0, 42, 115),
            zombie_attack_rect: Rect::new(50, 0, 20, 115),
            from_wave: 0,
            zombie_age: 0,
            dropped_loot: false,
            anim_ticks_per_frame: 12,
            anim_counter: 0,
            frame: 0,
            zombie_fade: -1,
            phase_counter: 0,
            flat_tires: false,
            zamboni_wheelie2: false,
        }
    }
}

/// ref: BOSS_FLASH_HEALTH_FRACTION — the explosion threshold divisor
const BOSS_FLASH_HEALTH_FRACTION: i32 = 2;

/// ref: 8666 -- the body health a zombie needs to survive a burn hit
/// (ApplyBurn takes 1800 damage instead of killing outright).
const BURN_DAMAGE: i32 = 1800;

#[cfg(test)]
mod tests {
    use super::*;

    fn plain_zombie() -> Zombie {
        Zombie {
            zombie_type: ZombieType::ZombieNormal,
            zombie_phase: ZombiePhase::PhaseZombieNormal,
            zombie_height: ZombieHeight::HeightZombieNormal,
            pos_x: 400.0,
            pos_y: 80.0,
            vel_x: 0.0,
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
            helm_type: HelmType::HelmtypeNone,
            helm_health: 0,
            helm_max_health: 0,
            shield_type: ShieldType::ShieldtypeNone,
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
            follower_zombie_id: [0; 4],
            summon_counter: 0,
            render_order: 0,
            width: 40,
            height: 80,
            zombie_rect: Rect::new(36, 0, 42, 115),
            zombie_attack_rect: Rect::new(50, 0, 20, 115),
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
        }
    }

    #[test]
    fn damage_layers_in_order_flying_shield_helm_body() {
        // balloon zombie with door shield and pail helm
        let mut z = plain_zombie();
        z.zombie_type = ZombieType::ZombieBalloon;
        z.zombie_phase = ZombiePhase::PhaseBalloonFlying;
        z.flying_health = 50;
        z.flying_max_health = 50;
        z.shield_type = ShieldType::ShieldtypeDoor;
        z.shield_health = 1100;
        z.shield_max_health = 1100;
        z.helm_type = HelmType::HelmtypePail;
        z.helm_health = 1100;
        z.helm_max_health = 1100;

        let events = z.take_damage(30, ZombieDamageFlags::default());
        // flying took all 30: nothing else damaged yet
        assert_eq!(z.flying_health, 20);
        assert_eq!(z.shield_health, 1100);
        assert_eq!(z.body_health, 200);
        assert!(!events.contains(&ZombieDamageEvent::FlyerLanded));

        // more damage pops the balloon then moves down the layers
        let events = z.take_damage(40, ZombieDamageFlags::default());
        assert!(events.contains(&ZombieDamageEvent::FlyerLanded));
        assert!(events.contains(&ZombieDamageEvent::FlyerLanding));
        // the balloon zombie keeps its type and switches to the popping pose
        assert_eq!(z.zombie_type, ZombieType::ZombieBalloon);
        assert_eq!(z.zombie_phase, ZombiePhase::PhaseBalloonPopping);
        assert_eq!(z.phase_counter, crate::zombie_move::BALLOON_POP_TICKS);
        // balloon had 20 → absorbed, remaining 20 → shield
        assert_eq!(z.shield_health, 1080);
        assert_eq!(z.body_health, 200);
    }

    #[test]
    fn bypass_shield_skips_to_helm() {
        let mut z = plain_zombie();
        z.shield_type = ShieldType::ShieldtypeDoor;
        z.shield_health = 1100;
        z.shield_max_health = 1100;
        z.helm_type = HelmType::HelmtypeTrafficCone;
        z.helm_health = 100;
        z.helm_max_health = 100;

        let mut flags = ZombieDamageFlags::default();
        flags.set(CppDamageFlag::DamageBypassesShield);
        let _ = z.take_damage(40, flags);
        assert_eq!(z.shield_health, 1100);
        assert_eq!(z.helm_health, 60);
    }

    #[test]
    fn hits_shield_and_body_applies_twice() {
        // ref: 7984-7987 — melon splash: full damage to shield AND body
        let mut z = plain_zombie();
        z.shield_type = ShieldType::ShieldtypeDoor;
        z.shield_health = 1100;
        z.shield_max_health = 1100;

        let mut flags = ZombieDamageFlags::default();
        flags.set(CppDamageFlag::DamageHitsShieldAndBody);
        let _ = z.take_damage(80, flags);
        assert_eq!(z.shield_health, 1020);
        assert_eq!(z.body_health, 120);
    }

    #[test]
    fn helm_drop_gates_damage() {
        let mut z = plain_zombie();
        z.helm_type = HelmType::HelmtypeTrafficCone;
        z.helm_health = 30;
        z.helm_max_health = 30;
        let events = z.take_damage(30, ZombieDamageFlags::default());
        assert_eq!(z.helm_type, HelmType::HelmtypeNone);
        assert!(events.contains(&ZombieDamageEvent::HelmDropped(
            HelmType::HelmtypeTrafficCone
        )));
        assert_eq!(z.body_health, 200);

        // next hit reaches the body
        let _ = z.take_damage(10, ZombieDamageFlags::default());
        assert_eq!(z.body_health, 190);
    }

    #[test]
    fn body_death_emits_died_event() {
        let mut z = plain_zombie();
        let events = z.take_damage(200, ZombieDamageFlags::default());
        assert!(events.contains(&ZombieDamageEvent::Died));
        assert_eq!(z.body_health, 0);
    }

    #[test]
    fn dead_zombies_immune() {
        let mut z = plain_zombie();
        z.dead = true;
        let events = z.take_damage(200, ZombieDamageFlags::default());
        assert!(events.is_empty());
        assert_eq!(z.body_health, 200);
    }

    #[test]
    fn boss_body_health_clamps_at_one() {
        let mut z = plain_zombie();
        z.zombie_type = ZombieType::ZombieBoss;
        z.body_health = 40000;
        z.body_max_health = 40000;
        let events = z.take_damage(40000, ZombieDamageFlags::default());
        assert_eq!(z.body_health, 1);
        assert!(!events.contains(&ZombieDamageEvent::Died));
    }

    #[test]
    fn effected_by_damage_ground_defaults() {
        let mut z = plain_zombie();
        let flags = DamageRangeBits::default().with(DamageRangeFlags::DamagesGround);
        assert!(z.effected_by_damage(flags));
        // dead: not hittable without DAMAGES_DYING
        z.dead = true;
        assert!(!z.effected_by_damage(flags));
        assert!(z.effected_by_damage(flags.with(DamageRangeFlags::DamagesDying)));
    }

    #[test]
    fn snorkel_submerged_only_hittable_with_flag() {
        let mut z = plain_zombie();
        z.zombie_type = ZombieType::ZombieSnorkel;
        z.in_pool = true;
        let ground = DamageRangeBits::default().with(DamageRangeFlags::DamagesGround);
        assert!(!z.effected_by_damage(ground));
        assert!(z.effected_by_damage(ground.with(DamageRangeFlags::DamagesSubmerged)));
        // an eating snorkel surfaces → hittable by ground damage
        z.is_eating = true;
        assert!(z.effected_by_damage(ground));
    }

    #[test]
    fn digger_tunneling_needs_underground_flag() {
        let mut z = plain_zombie();
        z.zombie_phase = ZombiePhase::PhaseDiggerTunneling;
        let ground = DamageRangeBits::default().with(DamageRangeFlags::DamagesGround);
        assert!(!z.effected_by_damage(ground));
        assert!(z.effected_by_damage(ground.with(DamageRangeFlags::DamagesUnderground)));
    }

    #[test]
    fn balloon_flying_needs_flying_flag() {
        let mut z = plain_zombie();
        z.zombie_type = ZombieType::ZombieBalloon;
        z.zombie_phase = ZombiePhase::PhaseBalloonFlying;
        let ground = DamageRangeBits::default().with(DamageRangeFlags::DamagesGround);
        assert!(!z.effected_by_damage(ground));
        assert!(z.effected_by_damage(ground.with(DamageRangeFlags::DamagesFlying)));
        // ref: IsFlying (9575-9578) is phase-based: a landed balloon zombie
        // (PHASE_BALLOON_WALKING) is an ordinary ground target
        z.zombie_phase = ZombiePhase::PhaseBalloonWalking;
        assert!(z.effected_by_damage(ground));
    }

    #[test]
    fn pole_vaulting_needs_off_ground_flag() {
        let mut z = plain_zombie();
        z.zombie_type = ZombieType::ZombiePolevaulter;
        z.zombie_phase = ZombiePhase::PhasePolevaulterInVault;
        let ground = DamageRangeBits::default().with(DamageRangeFlags::DamagesGround);
        assert!(!z.effected_by_damage(ground));
        assert!(z.effected_by_damage(ground.with(DamageRangeFlags::DamagesOffGround)));
    }

    #[test]
    fn mind_controlled_excluded_from_normal_damage() {
        let mut z = plain_zombie();
        z.mind_controlled = true;
        let ground = DamageRangeBits::default().with(DamageRangeFlags::DamagesGround);
        assert!(!z.effected_by_damage(ground));
    }

    #[test]
    fn bungee_only_hittable_at_bottom() {
        let mut z = plain_zombie();
        z.zombie_type = ZombieType::ZombieBungee;
        z.zombie_phase = ZombiePhase::PhaseBungeeDiving;
        let ground = DamageRangeBits::default().with(DamageRangeFlags::DamagesGround);
        assert!(!z.effected_by_damage(ground));
        z.zombie_phase = ZombiePhase::PhaseBungeeAtBottom;
        assert!(z.effected_by_damage(ground));
    }

    #[test]
    fn freeze_and_chill_gates() {
        let z = plain_zombie();
        assert!(z.can_be_chilled());
        assert!(z.can_be_frozen());
        // bobsled team with sled can't be chilled
        let mut sled = plain_zombie();
        sled.zombie_type = ZombieType::ZombieBobsled;
        sled.has_object = true;
        assert!(!sled.can_be_chilled());
        // pogo bouncing can't be frozen
        let mut pogo = plain_zombie();
        pogo.zombie_type = ZombieType::ZombiePogo;
        pogo.zombie_phase = ZombiePhase::PhasePogoBouncing;
        assert!(!pogo.can_be_frozen());
        assert!(pogo.is_bouncing_pogo());
    }

    #[test]
    fn hit_ice_trap_chills_for_two_thousand_and_traps_for_the_right_range() {
        use crate::rng::MTRand;
        let mut z = plain_zombie();
        let health = z.body_health;
        let mut rng = MTRand::with_seed(1234);
        let mut events = Vec::new();
        z.hit_ice_trap(&mut rng, &mut events);
        assert_eq!(
            z.chilled_counter, 2000,
            "an ice-shroom chill lasts 2000 ticks"
        );
        assert!(
            (400..=600).contains(&z.ice_trap_counter),
            "a fresh zombie is trapped 400..=600 ticks, got {}",
            z.ice_trap_counter
        );
        assert_eq!(z.body_health, health - 20, "HitIceTrap deals 20");
        assert!(events.contains(&ZombieDamageEvent::Chilled));
    }

    #[test]
    fn hit_ice_trap_uses_the_shorter_range_on_an_already_cold_zombie() {
        use crate::rng::MTRand;
        let mut z = plain_zombie();
        z.chilled_counter = 10; // already cold
        let mut rng = MTRand::with_seed(1234);
        let mut events = Vec::new();
        z.hit_ice_trap(&mut rng, &mut events);
        assert!(
            (300..=400).contains(&z.ice_trap_counter),
            "an already-cold zombie is trapped 300..=400 ticks, got {}",
            z.ice_trap_counter
        );
        assert_eq!(z.chilled_counter, 2000);
        assert!(
            !events.contains(&ZombieDamageEvent::Chilled),
            "the chilled zombie already paid its first-chill foley"
        );
    }

    #[test]
    fn hit_ice_trap_uses_three_hundred_in_the_pool() {
        use crate::rng::MTRand;
        let mut z = plain_zombie();
        z.in_pool = true;
        let mut rng = MTRand::with_seed(1234);
        let mut events = Vec::new();
        z.hit_ice_trap(&mut rng, &mut events);
        assert_eq!(z.ice_trap_counter, 300);
    }

    #[test]
    fn an_unfreezable_zombie_only_takes_the_ice_shroom_chill() {
        use crate::rng::MTRand;
        let mut z = plain_zombie();
        z.zombie_type = ZombieType::ZombiePogo;
        z.zombie_phase = ZombiePhase::PhasePogoBouncing;
        let mut rng = MTRand::with_seed(1234);
        let mut events = Vec::new();
        z.hit_ice_trap(&mut rng, &mut events);
        assert_eq!(z.chilled_counter, 2000);
        assert_eq!(z.ice_trap_counter, 0);
    }

    #[test]
    fn a_freezing_hit_chills_for_a_thousand_ticks() {
        let mut z = plain_zombie();
        let mut flags = ZombieDamageFlags(0);
        flags.set(CppDamageFlag::DamageFreeze);
        let events = z.take_damage(20, flags);
        assert_eq!(z.chilled_counter, 1000, "snow-pea chill lasts 1000 ticks");
        assert!(events.contains(&ZombieDamageEvent::Chilled));
    }

    #[test]
    fn damage_indexes_progress() {
        let mut z = plain_zombie();
        z.helm_health = 1100;
        z.helm_max_health = 1100;
        assert_eq!(z.helm_damage_index(), 0);
        z.helm_health = 400; // < 2/3
        assert_eq!(z.helm_damage_index(), 1);
        z.helm_health = 300; // < 1/3
        assert_eq!(z.helm_damage_index(), 2);
    }
}
