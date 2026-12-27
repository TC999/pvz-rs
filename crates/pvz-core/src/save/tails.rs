//! Per-entity save tails — the `PORTABLE_FIELD_TAIL` (field 100) payloads.
//!
//! Clean-room translation of the `Sync*TailPortable` functions in
//! `src/Lawn/System/SaveGame.cpp`. Each struct mirrors its C++ `Sync` call
//! order one-to-one; field order here **is** the on-disk order and must never
//! be rearranged.
//!
//! These are wire types, kept separate from the logic structs in
//! `zombie.rs`/`plant.rs`/... on purpose: the logic structs model the subset of
//! behaviour translated so far, while a tail record must carry every field the
//! C++ writer emits or a load/save cycle would silently drop game state.
//! Conversions to the logic types arrive with their behaviour batches.
//!
//! `SyncEnumU32` writes the enum as a u32 and `SyncEnum32` as an i32; both are
//! four bytes on the wire, so they differ only in which reader a field uses.

use crate::enums::{HelmType, ShieldType, ZombieHeight, ZombiePhase, ZombieType};
use crate::rect::Rect;
use crate::save::datasync::{DataError, DataSync};
use crate::save::player::sync_enum32;

/// ref: MAX_ZOMBIE_FOLLOWERS (Zombie.h:29)
pub const MAX_ZOMBIE_FOLLOWERS: usize = 4;

/// ref: SyncZombieTailPortable (SaveGame.cpp:774-851).
///
/// Measured width: 288 bytes against the original fixtures. The current C++
/// source writes `mZombatarHeadReanimID` last (line 851), making the record
/// 292 bytes; the fixtures predate that field, so it is read only when four
/// bytes remain. `has_zombatar_head_reanim_id` remembers which width the
/// record had (see `sync`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ZombieTail {
    pub zombie_type: ZombieType,
    pub zombie_phase: ZombiePhase,
    pub pos_x: f32,
    pub pos_y: f32,
    pub vel_x: f32,
    pub anim_counter: i32,
    pub groan_counter: i32,
    pub anim_ticks_per_frame: i32,
    pub anim_frames: i32,
    pub frame: i32,
    pub prev_frame: i32,
    pub variant: bool,
    pub is_eating: bool,
    pub just_got_shot_counter: i32,
    pub shield_just_got_shot_counter: i32,
    pub shield_recoil_counter: i32,
    pub zombie_age: i32,
    pub zombie_height: ZombieHeight,
    pub phase_counter: i32,
    pub from_wave: i32,
    pub dropped_loot: bool,
    pub zombie_fade: i32,
    pub flat_tires: bool,
    pub use_ladder_col: i32,
    pub target_col: i32,
    pub altitude: f32,
    pub hit_umbrella: bool,
    pub zombie_rect: Rect,
    pub zombie_attack_rect: Rect,
    pub chilled_counter: i32,
    pub buttered_counter: i32,
    pub ice_trap_counter: i32,
    pub mind_controlled: bool,
    pub blowing_away: bool,
    pub has_head: bool,
    pub has_arm: bool,
    pub has_object: bool,
    pub in_pool: bool,
    pub on_high_ground: bool,
    pub yucky_face: bool,
    pub yucky_face_counter: i32,
    pub helm_type: HelmType,
    pub body_health: i32,
    pub body_max_health: i32,
    pub helm_health: i32,
    pub helm_max_health: i32,
    pub shield_type: ShieldType,
    pub shield_health: i32,
    pub shield_max_health: i32,
    pub flying_health: i32,
    pub flying_max_health: i32,
    pub dead: bool,
    pub related_zombie_id: u32,
    pub follower_zombie_id: [u32; MAX_ZOMBIE_FOLLOWERS],
    pub playing_song: bool,
    pub particle_offset_x: i32,
    pub particle_offset_y: i32,
    pub attachment_id: i32,
    pub summon_counter: i32,
    pub body_reanim_id: u32,
    pub scale_zombie: f32,
    pub vel_z: f32,
    pub original_anim_rate: f32,
    pub target_plant_id: u32,
    pub boss_mode: i32,
    pub target_row: i32,
    pub boss_bungee_counter: i32,
    pub boss_stomp_counter: i32,
    pub boss_head_counter: i32,
    pub boss_fireball_reanim_id: u32,
    pub special_head_reanim_id: u32,
    pub fireball_row: i32,
    pub is_fireball: bool,
    pub mowered_reanim_id: u32,
    pub last_portal_x: i32,
    pub zombatar_head_reanim_id: u32,
    /// Tracks the tail width, not a disk field: `true` means the record carries
    /// `zombatar_head_reanim_id` and is written as the current 292-byte C++
    /// layout. A pre-Zombatar 288-byte record keeps its width on rewrite.
    pub has_zombatar_head_reanim_id: bool,
}

impl Default for ZombieTail {
    /// The C++ zeros the whole object before use, so every enum starts at its
    /// zero-value discriminator.
    fn default() -> Self {
        Self {
            zombie_type: ZombieType::ZombieInvalid,
            zombie_phase: ZombiePhase::PhaseZombieNormal,
            pos_x: 0.0,
            pos_y: 0.0,
            vel_x: 0.0,
            anim_counter: 0,
            groan_counter: 0,
            anim_ticks_per_frame: 0,
            anim_frames: 0,
            frame: 0,
            prev_frame: 0,
            variant: false,
            is_eating: false,
            just_got_shot_counter: 0,
            shield_just_got_shot_counter: 0,
            shield_recoil_counter: 0,
            zombie_age: 0,
            zombie_height: ZombieHeight::HeightZombieNormal,
            phase_counter: 0,
            from_wave: 0,
            dropped_loot: false,
            zombie_fade: 0,
            flat_tires: false,
            use_ladder_col: 0,
            target_col: 0,
            altitude: 0.0,
            hit_umbrella: false,
            zombie_rect: Rect::default(),
            zombie_attack_rect: Rect::default(),
            chilled_counter: 0,
            buttered_counter: 0,
            ice_trap_counter: 0,
            mind_controlled: false,
            blowing_away: false,
            has_head: false,
            has_arm: false,
            has_object: false,
            in_pool: false,
            on_high_ground: false,
            yucky_face: false,
            yucky_face_counter: 0,
            helm_type: HelmType::HelmtypeNone,
            body_health: 0,
            body_max_health: 0,
            helm_health: 0,
            helm_max_health: 0,
            shield_type: ShieldType::ShieldtypeNone,
            shield_health: 0,
            shield_max_health: 0,
            flying_health: 0,
            flying_max_health: 0,
            dead: false,
            related_zombie_id: 0,
            follower_zombie_id: [0; MAX_ZOMBIE_FOLLOWERS],
            playing_song: false,
            particle_offset_x: 0,
            particle_offset_y: 0,
            attachment_id: 0,
            summon_counter: 0,
            body_reanim_id: 0,
            scale_zombie: 0.0,
            vel_z: 0.0,
            original_anim_rate: 0.0,
            target_plant_id: 0,
            boss_mode: 0,
            target_row: 0,
            boss_bungee_counter: 0,
            boss_stomp_counter: 0,
            boss_head_counter: 0,
            boss_fireball_reanim_id: 0,
            special_head_reanim_id: 0,
            fireball_row: 0,
            is_fireball: false,
            mowered_reanim_id: 0,
            last_portal_x: 0,
            zombatar_head_reanim_id: 0,
            // a freshly built tail uses the current C++ writer's 292-byte layout
            has_zombatar_head_reanim_id: true,
        }
    }
}
impl ZombieTail {
    pub fn sync(&mut self, sync: &mut DataSync<'_>) -> Result<(), DataError> {
        sync_enum32(sync, &mut self.zombie_type, "Zombie.mZombieType")?;
        sync_enum32(sync, &mut self.zombie_phase, "Zombie.mZombiePhase")?;
        sync.sync_f32(&mut self.pos_x)?;
        sync.sync_f32(&mut self.pos_y)?;
        sync.sync_f32(&mut self.vel_x)?;
        sync.sync_i32(&mut self.anim_counter)?;
        sync.sync_i32(&mut self.groan_counter)?;
        sync.sync_i32(&mut self.anim_ticks_per_frame)?;
        sync.sync_i32(&mut self.anim_frames)?;
        sync.sync_i32(&mut self.frame)?;
        sync.sync_i32(&mut self.prev_frame)?;
        sync.sync_bool(&mut self.variant)?;
        sync.sync_bool(&mut self.is_eating)?;
        sync.sync_i32(&mut self.just_got_shot_counter)?;
        sync.sync_i32(&mut self.shield_just_got_shot_counter)?;
        sync.sync_i32(&mut self.shield_recoil_counter)?;
        sync.sync_i32(&mut self.zombie_age)?;
        sync_enum32(sync, &mut self.zombie_height, "Zombie.mZombieHeight")?;
        sync.sync_i32(&mut self.phase_counter)?;
        sync.sync_i32(&mut self.from_wave)?;
        sync.sync_bool(&mut self.dropped_loot)?;
        sync.sync_i32(&mut self.zombie_fade)?;
        sync.sync_bool(&mut self.flat_tires)?;
        sync.sync_i32(&mut self.use_ladder_col)?;
        sync.sync_i32(&mut self.target_col)?;
        sync.sync_f32(&mut self.altitude)?;
        sync.sync_bool(&mut self.hit_umbrella)?;
        sync_rect(sync, &mut self.zombie_rect)?;
        sync_rect(sync, &mut self.zombie_attack_rect)?;
        sync.sync_i32(&mut self.chilled_counter)?;
        sync.sync_i32(&mut self.buttered_counter)?;
        sync.sync_i32(&mut self.ice_trap_counter)?;
        sync.sync_bool(&mut self.mind_controlled)?;
        sync.sync_bool(&mut self.blowing_away)?;
        sync.sync_bool(&mut self.has_head)?;
        sync.sync_bool(&mut self.has_arm)?;
        sync.sync_bool(&mut self.has_object)?;
        sync.sync_bool(&mut self.in_pool)?;
        sync.sync_bool(&mut self.on_high_ground)?;
        sync.sync_bool(&mut self.yucky_face)?;
        sync.sync_i32(&mut self.yucky_face_counter)?;
        sync_enum32(sync, &mut self.helm_type, "Zombie.mHelmType")?;
        sync.sync_i32(&mut self.body_health)?;
        sync.sync_i32(&mut self.body_max_health)?;
        sync.sync_i32(&mut self.helm_health)?;
        sync.sync_i32(&mut self.helm_max_health)?;
        sync_enum32(sync, &mut self.shield_type, "Zombie.mShieldType")?;
        sync.sync_i32(&mut self.shield_health)?;
        sync.sync_i32(&mut self.shield_max_health)?;
        sync.sync_i32(&mut self.flying_health)?;
        sync.sync_i32(&mut self.flying_max_health)?;
        sync.sync_bool(&mut self.dead)?;
        sync.sync_u32(&mut self.related_zombie_id)?;
        for id in self.follower_zombie_id.iter_mut() {
            sync.sync_u32(id)?;
        }
        sync.sync_bool(&mut self.playing_song)?;
        sync.sync_i32(&mut self.particle_offset_x)?;
        sync.sync_i32(&mut self.particle_offset_y)?;
        sync.sync_i32(&mut self.attachment_id)?;
        sync.sync_i32(&mut self.summon_counter)?;
        sync.sync_u32(&mut self.body_reanim_id)?;
        sync.sync_f32(&mut self.scale_zombie)?;
        sync.sync_f32(&mut self.vel_z)?;
        sync.sync_f32(&mut self.original_anim_rate)?;
        sync.sync_u32(&mut self.target_plant_id)?;
        sync.sync_i32(&mut self.boss_mode)?;
        sync.sync_i32(&mut self.target_row)?;
        sync.sync_i32(&mut self.boss_bungee_counter)?;
        sync.sync_i32(&mut self.boss_stomp_counter)?;
        sync.sync_i32(&mut self.boss_head_counter)?;
        sync.sync_u32(&mut self.boss_fireball_reanim_id)?;
        sync.sync_u32(&mut self.special_head_reanim_id)?;
        sync.sync_i32(&mut self.fireball_row)?;
        sync.sync_bool(&mut self.is_fireball)?;
        sync.sync_u32(&mut self.mowered_reanim_id)?;
        sync.sync_i32(&mut self.last_portal_x)?;
        // ref: SaveGame.cpp:851 — mZombatarHeadReanimID is the current writer's
        // last field (292-byte tail). Pre-Zombatar saves are 288 bytes: read the
        // field only when four bytes remain and remember it was absent, so a
        // read/write cycle of such a save stays byte-identical. Newly built
        // tails emit it, matching the current C++ writer.
        if sync.is_reading() {
            if sync.remaining() >= 4 {
                sync.sync_u32(&mut self.zombatar_head_reanim_id)?;
                self.has_zombatar_head_reanim_id = true;
            } else {
                self.has_zombatar_head_reanim_id = false;
            }
        } else if self.has_zombatar_head_reanim_id || self.zombatar_head_reanim_id != 0 {
            // A non-zero id must never be dropped, even on a legacy record.
            sync.sync_u32(&mut self.zombatar_head_reanim_id)?;
        }
        Ok(())
    }
}

/// ref: SyncRectPortable (SaveGame.cpp:351-357)
pub fn sync_rect(sync: &mut DataSync<'_>, rect: &mut Rect) -> Result<(), DataError> {
    sync.sync_i32(&mut rect.x)?;
    sync.sync_i32(&mut rect.y)?;
    sync.sync_i32(&mut rect.width)?;
    sync.sync_i32(&mut rect.height)
}

/// ref: SyncMagnetItemPortable (SaveGame.cpp:632-639)
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct MagnetItem {
    pub pos_x: f32,
    pub pos_y: f32,
    pub dest_offset_x: f32,
    pub dest_offset_y: f32,
    /// ref: MagnetItemType (Plant.h:122) — kept as the raw discriminator until
    /// that enum is translated; the wire format is a plain i32.
    pub item_type: i32,
}

impl MagnetItem {
    pub fn sync(&mut self, sync: &mut DataSync<'_>) -> Result<(), DataError> {
        sync.sync_f32(&mut self.pos_x)?;
        sync.sync_f32(&mut self.pos_y)?;
        sync.sync_f32(&mut self.dest_offset_x)?;
        sync.sync_f32(&mut self.dest_offset_y)?;
        sync.sync_i32(&mut self.item_type)?;
        Ok(())
    }
}

/// ref: MAX_MAGNET_ITEMS (Plant.h:28)
pub const MAX_MAGNET_ITEMS: usize = 5;

/// ref: SyncPlantTailPortable (SaveGame.cpp:854-903). Measured width: 290 bytes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlantTail {
    pub seed_type: i32,
    pub plant_col: i32,
    pub anim_counter: i32,
    pub frame: i32,
    pub frame_length: i32,
    pub num_frames: i32,
    pub state: i32,
    pub plant_health: i32,
    pub plant_max_health: i32,
    pub subclass: i32,
    pub disappear_countdown: i32,
    pub do_special_countdown: i32,
    pub state_countdown: i32,
    pub launch_counter: i32,
    pub launch_rate: i32,
    pub plant_rect: Rect,
    pub plant_attack_rect: Rect,
    pub target_x: i32,
    pub target_y: i32,
    pub start_row: i32,
    pub particle_id: u32,
    pub shooting_counter: i32,
    pub body_reanim_id: u32,
    pub head_reanim_id: u32,
    pub head_reanim_id2: u32,
    pub head_reanim_id3: u32,
    pub blink_reanim_id: u32,
    pub light_reanim_id: u32,
    pub sleeping_reanim_id: u32,
    pub blink_countdown: i32,
    pub recently_eaten_countdown: i32,
    pub eaten_flash_countdown: i32,
    pub beghouled_flash_countdown: i32,
    pub shake_offset_x: f32,
    pub shake_offset_y: f32,
    pub magnet_items: [MagnetItem; MAX_MAGNET_ITEMS],
    pub target_zombie_id: u32,
    pub wake_up_counter: i32,
    pub on_bungee_state: i32,
    pub imitater_type: i32,
    pub potted_plant_index: i32,
    pub anim_ping: bool,
    pub dead: bool,
    pub squished: bool,
    pub is_asleep: bool,
    pub is_on_board: bool,
    pub highlighted: bool,
}

impl Default for PlantTail {
    fn default() -> Self {
        Self {
            seed_type: -1,
            plant_col: 0,
            anim_counter: 0,
            frame: 0,
            frame_length: 0,
            num_frames: 0,
            state: 0,
            plant_health: 0,
            plant_max_health: 0,
            subclass: 0,
            disappear_countdown: 0,
            do_special_countdown: 0,
            state_countdown: 0,
            launch_counter: 0,
            launch_rate: 0,
            plant_rect: Rect::default(),
            plant_attack_rect: Rect::default(),
            target_x: 0,
            target_y: 0,
            start_row: 0,
            particle_id: 0,
            shooting_counter: 0,
            body_reanim_id: 0,
            head_reanim_id: 0,
            head_reanim_id2: 0,
            head_reanim_id3: 0,
            blink_reanim_id: 0,
            light_reanim_id: 0,
            sleeping_reanim_id: 0,
            blink_countdown: 0,
            recently_eaten_countdown: 0,
            eaten_flash_countdown: 0,
            beghouled_flash_countdown: 0,
            shake_offset_x: 0.0,
            shake_offset_y: 0.0,
            magnet_items: [MagnetItem::default(); MAX_MAGNET_ITEMS],
            target_zombie_id: 0,
            wake_up_counter: 0,
            on_bungee_state: 0,
            imitater_type: -1,
            potted_plant_index: 0,
            anim_ping: false,
            dead: false,
            squished: false,
            is_asleep: false,
            is_on_board: false,
            highlighted: false,
        }
    }
}

impl PlantTail {
    pub fn sync(&mut self, sync: &mut DataSync<'_>) -> Result<(), DataError> {
        sync.sync_i32(&mut self.seed_type)?;
        sync.sync_i32(&mut self.plant_col)?;
        sync.sync_i32(&mut self.anim_counter)?;
        sync.sync_i32(&mut self.frame)?;
        sync.sync_i32(&mut self.frame_length)?;
        sync.sync_i32(&mut self.num_frames)?;
        sync.sync_i32(&mut self.state)?;
        sync.sync_i32(&mut self.plant_health)?;
        sync.sync_i32(&mut self.plant_max_health)?;
        sync.sync_i32(&mut self.subclass)?;
        sync.sync_i32(&mut self.disappear_countdown)?;
        sync.sync_i32(&mut self.do_special_countdown)?;
        sync.sync_i32(&mut self.state_countdown)?;
        sync.sync_i32(&mut self.launch_counter)?;
        sync.sync_i32(&mut self.launch_rate)?;
        sync_rect(sync, &mut self.plant_rect)?;
        sync_rect(sync, &mut self.plant_attack_rect)?;
        sync.sync_i32(&mut self.target_x)?;
        sync.sync_i32(&mut self.target_y)?;
        sync.sync_i32(&mut self.start_row)?;
        sync.sync_u32(&mut self.particle_id)?;
        sync.sync_i32(&mut self.shooting_counter)?;
        sync.sync_u32(&mut self.body_reanim_id)?;
        sync.sync_u32(&mut self.head_reanim_id)?;
        sync.sync_u32(&mut self.head_reanim_id2)?;
        sync.sync_u32(&mut self.head_reanim_id3)?;
        sync.sync_u32(&mut self.blink_reanim_id)?;
        sync.sync_u32(&mut self.light_reanim_id)?;
        sync.sync_u32(&mut self.sleeping_reanim_id)?;
        sync.sync_i32(&mut self.blink_countdown)?;
        sync.sync_i32(&mut self.recently_eaten_countdown)?;
        sync.sync_i32(&mut self.eaten_flash_countdown)?;
        sync.sync_i32(&mut self.beghouled_flash_countdown)?;
        sync.sync_f32(&mut self.shake_offset_x)?;
        sync.sync_f32(&mut self.shake_offset_y)?;
        for item in self.magnet_items.iter_mut() {
            item.sync(sync)?;
        }
        sync.sync_u32(&mut self.target_zombie_id)?;
        sync.sync_i32(&mut self.wake_up_counter)?;
        sync.sync_i32(&mut self.on_bungee_state)?;
        sync.sync_i32(&mut self.imitater_type)?;
        sync.sync_i32(&mut self.potted_plant_index)?;
        sync.sync_bool(&mut self.anim_ping)?;
        sync.sync_bool(&mut self.dead)?;
        sync.sync_bool(&mut self.squished)?;
        sync.sync_bool(&mut self.is_asleep)?;
        sync.sync_bool(&mut self.is_on_board)?;
        sync.sync_bool(&mut self.highlighted)?;
        Ok(())
    }
}

/// ref: SyncProjectileTailPortable (SaveGame.cpp:906-935). Width: 102 bytes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ProjectileTail {
    pub frame: i32,
    pub num_frames: i32,
    pub anim_counter: i32,
    pub pos_x: f32,
    pub pos_y: f32,
    pub pos_z: f32,
    pub vel_x: f32,
    pub vel_y: f32,
    pub vel_z: f32,
    pub acc_z: f32,
    pub shadow_y: f32,
    pub dead: bool,
    pub anim_ticks_per_frame: i32,
    pub motion_type: i32,
    pub projectile_type: i32,
    pub projectile_age: i32,
    pub click_backoff_counter: i32,
    pub rotation: f32,
    pub rotation_speed: f32,
    pub on_high_ground: bool,
    pub damage_range_flags: i32,
    pub hit_torchwood_grid_x: i32,
    pub attachment_id: i32,
    pub cob_target_x: f32,
    pub cob_target_row: i32,
    pub target_zombie_id: u32,
    pub last_portal_x: i32,
}

impl Default for ProjectileTail {
    fn default() -> Self {
        Self {
            frame: 0,
            num_frames: 0,
            anim_counter: 0,
            pos_x: 0.0,
            pos_y: 0.0,
            pos_z: 0.0,
            vel_x: 0.0,
            vel_y: 0.0,
            vel_z: 0.0,
            acc_z: 0.0,
            shadow_y: 0.0,
            dead: false,
            anim_ticks_per_frame: 0,
            motion_type: 0,
            projectile_type: 0,
            projectile_age: 0,
            click_backoff_counter: 0,
            rotation: 0.0,
            rotation_speed: 0.0,
            on_high_ground: false,
            damage_range_flags: 0,
            // ref: Projectile::Projectile (Projectile.cpp:75) -- -1, no torchwood
            hit_torchwood_grid_x: -1,
            attachment_id: 0,
            cob_target_x: 0.0,
            cob_target_row: 0,
            target_zombie_id: 0,
            last_portal_x: 0,
        }
    }
}

impl ProjectileTail {
    pub fn sync(&mut self, sync: &mut DataSync<'_>) -> Result<(), DataError> {
        sync.sync_i32(&mut self.frame)?;
        sync.sync_i32(&mut self.num_frames)?;
        sync.sync_i32(&mut self.anim_counter)?;
        sync.sync_f32(&mut self.pos_x)?;
        sync.sync_f32(&mut self.pos_y)?;
        sync.sync_f32(&mut self.pos_z)?;
        sync.sync_f32(&mut self.vel_x)?;
        sync.sync_f32(&mut self.vel_y)?;
        sync.sync_f32(&mut self.vel_z)?;
        sync.sync_f32(&mut self.acc_z)?;
        sync.sync_f32(&mut self.shadow_y)?;
        sync.sync_bool(&mut self.dead)?;
        sync.sync_i32(&mut self.anim_ticks_per_frame)?;
        sync.sync_i32(&mut self.motion_type)?;
        sync.sync_i32(&mut self.projectile_type)?;
        sync.sync_i32(&mut self.projectile_age)?;
        sync.sync_i32(&mut self.click_backoff_counter)?;
        sync.sync_f32(&mut self.rotation)?;
        sync.sync_f32(&mut self.rotation_speed)?;
        sync.sync_bool(&mut self.on_high_ground)?;
        sync.sync_i32(&mut self.damage_range_flags)?;
        sync.sync_i32(&mut self.hit_torchwood_grid_x)?;
        sync.sync_i32(&mut self.attachment_id)?;
        sync.sync_f32(&mut self.cob_target_x)?;
        sync.sync_i32(&mut self.cob_target_row)?;
        sync.sync_u32(&mut self.target_zombie_id)?;
        sync.sync_i32(&mut self.last_portal_x)?;
        Ok(())
    }
}

/// ref: SyncMotionTrailFramePortable (SaveGame.cpp:625-630)
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct TrailFrame {
    pub pos_x: f32,
    pub pos_y: f32,
    pub anim_time: f32,
}

impl TrailFrame {
    pub fn sync(&mut self, sync: &mut DataSync<'_>) -> Result<(), DataError> {
        sync.sync_f32(&mut self.pos_x)?;
        sync.sync_f32(&mut self.pos_y)?;
        sync.sync_f32(&mut self.anim_time)?;
        Ok(())
    }
}

/// ref: NUM_MOTION_TRAIL_FRAMES (GridItem.h)
pub const NUM_MOTION_TRAIL_FRAMES: usize = 12;

/// ref: SyncGridItemTailPortable (SaveGame.cpp:984-1007). Width: 218 bytes.
/// GridItem does not derive from GameObject, so this chunk carries no field 1.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GridItemTail {
    pub grid_item_type: i32,
    pub grid_item_state: i32,
    pub grid_x: i32,
    pub grid_y: i32,
    pub grid_item_counter: i32,
    pub render_order: i32,
    pub dead: bool,
    pub pos_x: f32,
    pub pos_y: f32,
    pub goal_x: f32,
    pub goal_y: f32,
    pub grid_item_reanim_id: u32,
    pub grid_item_particle_id: u32,
    pub zombie_type: i32,
    pub seed_type: i32,
    pub scary_pot_type: i32,
    pub highlighted: bool,
    pub transparent_counter: i32,
    pub sun_count: i32,
    pub motion_trail_frames: [TrailFrame; NUM_MOTION_TRAIL_FRAMES],
    pub motion_trail_count: i32,
}

impl Default for GridItemTail {
    fn default() -> Self {
        Self {
            grid_item_type: 0,
            grid_item_state: 0,
            grid_x: 0,
            grid_y: 0,
            grid_item_counter: 0,
            render_order: 0,
            dead: false,
            pos_x: 0.0,
            pos_y: 0.0,
            goal_x: 0.0,
            goal_y: 0.0,
            grid_item_reanim_id: 0,
            grid_item_particle_id: 0,
            zombie_type: 0,
            seed_type: 0,
            scary_pot_type: 0,
            highlighted: false,
            transparent_counter: 0,
            sun_count: 0,
            motion_trail_frames: [TrailFrame::default(); NUM_MOTION_TRAIL_FRAMES],
            motion_trail_count: 0,
        }
    }
}

impl GridItemTail {
    pub fn sync(&mut self, sync: &mut DataSync<'_>) -> Result<(), DataError> {
        sync.sync_i32(&mut self.grid_item_type)?;
        sync.sync_i32(&mut self.grid_item_state)?;
        sync.sync_i32(&mut self.grid_x)?;
        sync.sync_i32(&mut self.grid_y)?;
        sync.sync_i32(&mut self.grid_item_counter)?;
        sync.sync_i32(&mut self.render_order)?;
        sync.sync_bool(&mut self.dead)?;
        sync.sync_f32(&mut self.pos_x)?;
        sync.sync_f32(&mut self.pos_y)?;
        sync.sync_f32(&mut self.goal_x)?;
        sync.sync_f32(&mut self.goal_y)?;
        sync.sync_u32(&mut self.grid_item_reanim_id)?;
        sync.sync_u32(&mut self.grid_item_particle_id)?;
        sync.sync_i32(&mut self.zombie_type)?;
        sync.sync_i32(&mut self.seed_type)?;
        sync.sync_i32(&mut self.scary_pot_type)?;
        sync.sync_bool(&mut self.highlighted)?;
        sync.sync_i32(&mut self.transparent_counter)?;
        sync.sync_i32(&mut self.sun_count)?;
        for frame in self.motion_trail_frames.iter_mut() {
            frame.sync(sync)?;
        }
        sync.sync_i32(&mut self.motion_trail_count)?;
        Ok(())
    }
}

/// ref: SyncCoinTailPortable (SaveGame.cpp:937-961)
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CoinTail {
    pub pos_x: f32,
    pub pos_y: f32,
    pub vel_x: f32,
    pub vel_y: f32,
    pub scale: f32,
    pub dead: bool,
    pub fade_count: i32,
    pub collect_x: f32,
    pub collect_y: f32,
    pub ground_y: i32,
    pub coin_age: i32,
    pub is_being_collected: bool,
    pub disappear_counter: i32,
    pub coin_type: i32,
    pub coin_motion: i32,
    pub attachment_id: i32,
    pub collection_distance: f32,
    pub usable_seed_type: i32,
    /// ref: SyncPottedPlantPortable (the compact 80-byte form, no padding)
    pub potted_plant_spec: crate::save::player::PottedPlant,
    pub needs_bouncy_arrow: bool,
    pub has_bouncy_arrow: bool,
    pub hit_ground: bool,
    pub times_dropped: i32,
}

impl Default for CoinTail {
    fn default() -> Self {
        Self {
            pos_x: 0.0,
            pos_y: 0.0,
            vel_x: 0.0,
            vel_y: 0.0,
            scale: 0.0,
            dead: false,
            fade_count: 0,
            collect_x: 0.0,
            collect_y: 0.0,
            ground_y: 0,
            coin_age: 0,
            is_being_collected: false,
            disappear_counter: 0,
            coin_type: 0,
            coin_motion: 0,
            attachment_id: 0,
            collection_distance: 0.0,
            usable_seed_type: -1,
            potted_plant_spec: Default::default(),
            needs_bouncy_arrow: false,
            has_bouncy_arrow: false,
            hit_ground: false,
            times_dropped: 0,
        }
    }
}

impl CoinTail {
    pub fn sync(&mut self, sync: &mut DataSync<'_>) -> Result<(), DataError> {
        sync.sync_f32(&mut self.pos_x)?;
        sync.sync_f32(&mut self.pos_y)?;
        sync.sync_f32(&mut self.vel_x)?;
        sync.sync_f32(&mut self.vel_y)?;
        sync.sync_f32(&mut self.scale)?;
        sync.sync_bool(&mut self.dead)?;
        sync.sync_i32(&mut self.fade_count)?;
        sync.sync_f32(&mut self.collect_x)?;
        sync.sync_f32(&mut self.collect_y)?;
        sync.sync_i32(&mut self.ground_y)?;
        sync.sync_i32(&mut self.coin_age)?;
        sync.sync_bool(&mut self.is_being_collected)?;
        sync.sync_i32(&mut self.disappear_counter)?;
        sync.sync_i32(&mut self.coin_type)?;
        sync.sync_i32(&mut self.coin_motion)?;
        sync.sync_i32(&mut self.attachment_id)?;
        sync.sync_f32(&mut self.collection_distance)?;
        sync.sync_i32(&mut self.usable_seed_type)?;
        // ref: SaveGame.cpp:957 uses the compact (no padding) layout
        self.potted_plant_spec.sync_portable(sync)?;
        sync.sync_bool(&mut self.needs_bouncy_arrow)?;
        sync.sync_bool(&mut self.has_bouncy_arrow)?;
        sync.sync_bool(&mut self.hit_ground)?;
        sync.sync_i32(&mut self.times_dropped)?;
        Ok(())
    }
}

/// ref: SyncLawnMowerTailPortable (SaveGame.cpp:964-982)
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LawnMowerTail {
    pub pos_x: f32,
    pub pos_y: f32,
    pub render_order: i32,
    pub row: i32,
    pub anim_ticks_per_frame: i32,
    pub reanim_id: u32,
    pub chomp_counter: i32,
    pub rolling_in_counter: i32,
    pub squished_counter: i32,
    pub mower_state: i32,
    pub dead: bool,
    pub visible: bool,
    pub mower_type: i32,
    pub altitude: f32,
    pub mower_height: i32,
    pub last_portal_x: i32,
}

impl Default for LawnMowerTail {
    fn default() -> Self {
        Self {
            pos_x: 0.0,
            pos_y: 0.0,
            render_order: 0,
            row: 0,
            anim_ticks_per_frame: 0,
            reanim_id: 0,
            chomp_counter: 0,
            rolling_in_counter: 0,
            squished_counter: 0,
            mower_state: 0,
            dead: false,
            visible: false,
            mower_type: 0,
            altitude: 0.0,
            mower_height: 0,
            last_portal_x: 0,
        }
    }
}

impl LawnMowerTail {
    pub fn sync(&mut self, sync: &mut DataSync<'_>) -> Result<(), DataError> {
        sync.sync_f32(&mut self.pos_x)?;
        sync.sync_f32(&mut self.pos_y)?;
        sync.sync_i32(&mut self.render_order)?;
        sync.sync_i32(&mut self.row)?;
        sync.sync_i32(&mut self.anim_ticks_per_frame)?;
        sync.sync_u32(&mut self.reanim_id)?;
        sync.sync_i32(&mut self.chomp_counter)?;
        sync.sync_i32(&mut self.rolling_in_counter)?;
        sync.sync_i32(&mut self.squished_counter)?;
        sync.sync_i32(&mut self.mower_state)?;
        sync.sync_bool(&mut self.dead)?;
        sync.sync_bool(&mut self.visible)?;
        sync.sync_i32(&mut self.mower_type)?;
        sync.sync_f32(&mut self.altitude)?;
        sync.sync_i32(&mut self.mower_height)?;
        sync.sync_i32(&mut self.last_portal_x)?;
        Ok(())
    }
}

/// ref: SyncCursorObjectTailPortable (SaveGame.cpp:658-670)
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct CursorObjectTail {
    pub seed_bank_index: i32,
    pub cursor_type_holder: i32,
    pub imitater_type: i32,
    pub cursor_type: i32,
    pub coin_id: u32,
    pub glove_plant_id: u32,
    pub duplicator_plant_id: u32,
    pub cob_cannon_plant_id: u32,
    pub hammer_down_counter: i32,
    pub reanim_cursor_id: u32,
}

impl CursorObjectTail {
    pub fn sync(&mut self, sync: &mut DataSync<'_>) -> Result<(), DataError> {
        sync.sync_i32(&mut self.seed_bank_index)?;
        sync.sync_i32(&mut self.cursor_type_holder)?;
        sync.sync_i32(&mut self.imitater_type)?;
        sync.sync_i32(&mut self.cursor_type)?;
        sync.sync_u32(&mut self.coin_id)?;
        sync.sync_u32(&mut self.glove_plant_id)?;
        sync.sync_u32(&mut self.duplicator_plant_id)?;
        sync.sync_u32(&mut self.cob_cannon_plant_id)?;
        sync.sync_i32(&mut self.hammer_down_counter)?;
        sync.sync_u32(&mut self.reanim_cursor_id)?;
        Ok(())
    }
}

/// ref: SyncCursorPreviewTailPortable (SaveGame.cpp:672-676)
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct CursorPreviewTail {
    pub grid_x: i32,
    pub grid_y: i32,
}

impl CursorPreviewTail {
    pub fn sync(&mut self, sync: &mut DataSync<'_>) -> Result<(), DataError> {
        sync.sync_i32(&mut self.grid_x)?;
        sync.sync_i32(&mut self.grid_y)?;
        Ok(())
    }
}

/// ref: MAX_MESSAGE_LENGTH (MessageWidget.h)
pub const MAX_MESSAGE_LENGTH: usize = 32;
/// ref: the byte extent of mLabel / mLabelNext (MessageWidget.h)
pub const MESSAGE_LABEL_BYTES: usize = 256;

/// ref: SyncMessageWidgetTailPortable (SaveGame.cpp:678-689)
#[derive(Debug, Clone, PartialEq)]
pub struct MessageWidgetTail {
    pub label: Vec<u8>,
    pub display_time: i32,
    pub duration: i32,
    pub message_style: i32,
    /// ref: MessageWidget.h — `Reanimation* mTextReanimID[MAX_MESSAGE_LENGTH]`;
    /// the C++ sync writes each pointer as a u32, but the array stride on a
    /// 64-bit build is 8 bytes, which is why the record measures 792 bytes.
    pub text_reanim_id: [u64; MAX_MESSAGE_LENGTH],
    pub reanim_type: i32,
    pub slide_off_time: i32,
    pub label_next: Vec<u8>,
    pub message_style_next: i32,
}

impl Default for MessageWidgetTail {
    fn default() -> Self {
        Self {
            label: vec![0; MESSAGE_LABEL_BYTES],
            display_time: 0,
            duration: 0,
            message_style: 0,
            text_reanim_id: [0; MAX_MESSAGE_LENGTH],
            reanim_type: 0,
            slide_off_time: 0,
            label_next: vec![0; MESSAGE_LABEL_BYTES],
            message_style_next: 0,
        }
    }
}

impl MessageWidgetTail {
    pub fn sync(&mut self, sync: &mut DataSync<'_>) -> Result<(), DataError> {
        if self.label.len() != MESSAGE_LABEL_BYTES {
            self.label.resize(MESSAGE_LABEL_BYTES, 0);
        }
        if self.label_next.len() != MESSAGE_LABEL_BYTES {
            self.label_next.resize(MESSAGE_LABEL_BYTES, 0);
        }
        sync.sync_bytes(&mut self.label)?;
        sync.sync_i32(&mut self.display_time)?;
        sync.sync_i32(&mut self.duration)?;
        sync.sync_i32(&mut self.message_style)?;
        for id in self.text_reanim_id.iter_mut() {
            // pointer-sized on 64-bit builds: two LE u32 halves
            let mut low = *id as u32;
            let mut high = (*id >> 32) as u32;
            sync.sync_u32(&mut low)?;
            sync.sync_u32(&mut high)?;
            if sync.is_reading() {
                *id = ((high as u64) << 32) | low as u64;
            }
        }
        sync.sync_i32(&mut self.reanim_type)?;
        sync.sync_i32(&mut self.slide_off_time)?;
        sync.sync_bytes(&mut self.label_next)?;
        sync.sync_i32(&mut self.message_style_next)?;
        Ok(())
    }
}

/// ref: SyncSeedBankTailPortable (SaveGame.cpp:691-696)
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct SeedBankTail {
    pub num_packets: i32,
    pub cut_scene_darken: i32,
    pub conveyor_belt_counter: i32,
}

impl SeedBankTail {
    pub fn sync(&mut self, sync: &mut DataSync<'_>) -> Result<(), DataError> {
        sync.sync_i32(&mut self.num_packets)?;
        sync.sync_i32(&mut self.cut_scene_darken)?;
        sync.sync_i32(&mut self.conveyor_belt_counter)?;
        Ok(())
    }
}

/// ref: SyncSeedPacketTailPortable (SaveGame.cpp:698-712)
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct SeedPacketTail {
    pub refresh_counter: i32,
    pub refresh_time: i32,
    pub index: i32,
    pub offset_x: i32,
    pub packet_type: i32,
    pub imitater_type: i32,
    pub slot_machine_countdown: i32,
    pub slot_machining_next_seed: i32,
    pub slot_machining_position: f32,
    pub active: bool,
    pub refreshing: bool,
    pub times_used: i32,
}

impl SeedPacketTail {
    pub fn sync(&mut self, sync: &mut DataSync<'_>) -> Result<(), DataError> {
        sync.sync_i32(&mut self.refresh_counter)?;
        sync.sync_i32(&mut self.refresh_time)?;
        sync.sync_i32(&mut self.index)?;
        sync.sync_i32(&mut self.offset_x)?;
        sync.sync_i32(&mut self.packet_type)?;
        sync.sync_i32(&mut self.imitater_type)?;
        sync.sync_i32(&mut self.slot_machine_countdown)?;
        sync.sync_i32(&mut self.slot_machining_next_seed)?;
        sync.sync_f32(&mut self.slot_machining_position)?;
        sync.sync_bool(&mut self.active)?;
        sync.sync_bool(&mut self.refreshing)?;
        sync.sync_i32(&mut self.times_used)?;
        Ok(())
    }
}

/// ref: NUM_BEGHOULED_UPGRADES (Challenge.h:48-54) — three upgrades,
/// REPEATER/FUMESHROOM/TALLNUT, then the sentinel.
pub const NUM_BEGHOULED_UPGRADES: usize = 3;

/// ref: SyncChallengeTailPortable (SaveGame.cpp:714-738)
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChallengeTail {
    pub beghouled_mouse_capture: i32,
    pub beghouled_mouse_down_x: i32,
    pub beghouled_mouse_down_y: i32,
    pub beghouled_eated: [i32; 54],
    pub beghouled_purchased_upgrade: [i32; NUM_BEGHOULED_UPGRADES],
    pub beghouled_matches_this_move: i32,
    pub challenge_state: i32,
    pub challenge_state_counter: i32,
    pub conveyor_belt_counter: i32,
    pub challenge_score: i32,
    pub show_bowling_line: i32,
    pub last_conveyor_seed_type: i32,
    pub survival_stage: i32,
    pub slot_machine_roll_count: i32,
    pub reanim_challenge: u32,
    pub reanim_clouds: [u32; 6],
    pub clouds_counter: [i32; 6],
    pub challenge_grid_x: i32,
    pub challenge_grid_y: i32,
    pub scary_potter_pots: i32,
    pub rain_counter: i32,
    pub tree_of_wisdom_talk_index: i32,
}

impl Default for ChallengeTail {
    fn default() -> Self {
        Self {
            beghouled_mouse_capture: 0,
            beghouled_mouse_down_x: 0,
            beghouled_mouse_down_y: 0,
            beghouled_eated: [0; 54],
            beghouled_purchased_upgrade: [0; NUM_BEGHOULED_UPGRADES],
            beghouled_matches_this_move: 0,
            challenge_state: 0,
            challenge_state_counter: 0,
            conveyor_belt_counter: 0,
            challenge_score: 0,
            show_bowling_line: 0,
            last_conveyor_seed_type: 0,
            survival_stage: 0,
            slot_machine_roll_count: 0,
            reanim_challenge: 0,
            reanim_clouds: [0; 6],
            clouds_counter: [0; 6],
            challenge_grid_x: 0,
            challenge_grid_y: 0,
            scary_potter_pots: 0,
            rain_counter: 0,
            tree_of_wisdom_talk_index: 0,
        }
    }
}

impl ChallengeTail {
    pub fn sync(&mut self, sync: &mut DataSync<'_>) -> Result<(), DataError> {
        sync.sync_i32(&mut self.beghouled_mouse_capture)?;
        sync.sync_i32(&mut self.beghouled_mouse_down_x)?;
        sync.sync_i32(&mut self.beghouled_mouse_down_y)?;
        for v in self.beghouled_eated.iter_mut() {
            sync.sync_i32(v)?;
        }
        for v in self.beghouled_purchased_upgrade.iter_mut() {
            sync.sync_i32(v)?;
        }
        sync.sync_i32(&mut self.beghouled_matches_this_move)?;
        sync.sync_i32(&mut self.challenge_state)?;
        sync.sync_i32(&mut self.challenge_state_counter)?;
        sync.sync_i32(&mut self.conveyor_belt_counter)?;
        sync.sync_i32(&mut self.challenge_score)?;
        sync.sync_i32(&mut self.show_bowling_line)?;
        sync.sync_i32(&mut self.last_conveyor_seed_type)?;
        sync.sync_i32(&mut self.survival_stage)?;
        sync.sync_i32(&mut self.slot_machine_roll_count)?;
        sync.sync_u32(&mut self.reanim_challenge)?;
        for v in self.reanim_clouds.iter_mut() {
            sync.sync_u32(v)?;
        }
        for v in self.clouds_counter.iter_mut() {
            sync.sync_i32(v)?;
        }
        sync.sync_i32(&mut self.challenge_grid_x)?;
        sync.sync_i32(&mut self.challenge_grid_y)?;
        sync.sync_i32(&mut self.scary_potter_pots)?;
        sync.sync_i32(&mut self.rain_counter)?;
        sync.sync_i32(&mut self.tree_of_wisdom_talk_index)?;
        Ok(())
    }
}

/// ref: SyncMusicTailPortable (SaveGame.cpp:740-772)
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct MusicTail {
    pub cur_music_tune: i32,
    pub cur_music_file_main: i32,
    pub cur_music_file_drums: i32,
    pub cur_music_file_hihats: i32,
    pub burst_override: i32,
    pub base_bpm: f32,
    pub base_mod_speed: f32,
    pub music_burst_state: i32,
    pub burst_state_counter: i32,
    pub music_drums_state: i32,
    pub queued_drum_track_packed_order: i32,
    pub drums_state_counter: i32,
    pub pause_offset: i32,
    pub pause_offset_drums: i32,
    pub paused: bool,
    /// ref: `mMusicDisabled` is a runtime capability flag; the saved value is
    /// read and discarded (SaveGame.cpp:757-769), so it is kept here only to
    /// occupy its byte in the record.
    pub music_disabled: bool,
    pub fade_out_counter: i32,
    pub fade_out_duration: i32,
}

impl MusicTail {
    pub fn sync(&mut self, sync: &mut DataSync<'_>) -> Result<(), DataError> {
        sync.sync_i32(&mut self.cur_music_tune)?;
        sync.sync_i32(&mut self.cur_music_file_main)?;
        sync.sync_i32(&mut self.cur_music_file_drums)?;
        sync.sync_i32(&mut self.cur_music_file_hihats)?;
        sync.sync_i32(&mut self.burst_override)?;
        sync.sync_f32(&mut self.base_bpm)?;
        sync.sync_f32(&mut self.base_mod_speed)?;
        sync.sync_i32(&mut self.music_burst_state)?;
        sync.sync_i32(&mut self.burst_state_counter)?;
        sync.sync_i32(&mut self.music_drums_state)?;
        // ref: Music.h:104 — `int32_t mQueuedDrumTrackPackedOrder`, a plain i32
        sync.sync_i32(&mut self.queued_drum_track_packed_order)?;
        sync.sync_i32(&mut self.drums_state_counter)?;
        sync.sync_i32(&mut self.pause_offset)?;
        sync.sync_i32(&mut self.pause_offset_drums)?;
        sync.sync_bool(&mut self.paused)?;
        // ref: SaveGame.cpp:757-769 — read and discard; never applied
        if sync.is_reading() {
            let mut saved = false;
            sync.sync_bool(&mut saved)?;
        } else {
            sync.sync_bool(&mut self.music_disabled)?;
        }
        sync.sync_i32(&mut self.fade_out_counter)?;
        sync.sync_i32(&mut self.fade_out_duration)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::save::v4;

    fn zombie_tail_bytes() -> Vec<u8> {
        let path = format!("{}/tests/fixtures/game1_31.v4", env!("CARGO_MANIFEST_DIR"));
        let raw = std::fs::read(&path).expect("fixture game1_31.v4");
        let parsed = v4::parse_save(&raw).unwrap();
        let chunk = parsed.chunks.iter().find(|c| c.chunk_type == 2).unwrap();
        let payload = chunk.field(1).unwrap();
        let max_used = u32::from_le_bytes(payload[4..8].try_into().unwrap());
        let mut pos = 20usize;
        for _ in 0..max_used {
            pos += 4;
            let item_size = u32::from_le_bytes(payload[pos..pos + 4].try_into().unwrap()) as usize;
            pos += 4;
            if item_size > 0 {
                let item = &payload[pos..pos + item_size];
                let mut p = 0usize;
                while p + 8 <= item.len() {
                    let fid = u32::from_le_bytes(item[p..p + 4].try_into().unwrap());
                    let flen = u32::from_le_bytes(item[p + 4..p + 8].try_into().unwrap()) as usize;
                    p += 8;
                    if fid == 100 {
                        return item[p..p + flen].to_vec();
                    }
                    p += flen;
                }
            }
            pos += item_size;
        }
        panic!("no zombie tail");
    }

    #[test]
    fn zombie_tail_reads_a_real_record_exactly() {
        let bytes = zombie_tail_bytes();
        assert_eq!(bytes.len(), 288, "fixture tail width");

        let mut tail = ZombieTail::default();
        let mut sync = DataSync::reader(&bytes);
        tail.sync(&mut sync).unwrap();

        // the reader must land exactly on the end of the record
        assert_eq!(
            sync.remaining(),
            0,
            "tail consumed exactly {} bytes",
            bytes.len()
        );

        // sanity: these are real values, not the all-zero default
        assert_eq!(tail.zombie_type as i32, 5);
        assert_eq!(tail.zombie_phase as i32, 29);
        assert!((tail.pos_x - 741.84).abs() < 0.01);
        assert_eq!(tail.pos_y, 135.0);
        assert_eq!(tail.body_health, 270);
        assert_eq!(tail.body_max_health, 270);
        assert_eq!(tail.shield_type as i32, 2);
        assert_eq!(tail.shield_health, 150);
        assert_eq!(tail.shield_max_health, 150);
        assert!(tail.has_head);
        assert!(tail.has_arm);
        assert!(!tail.has_object);
        assert!(!tail.dead);
        assert_eq!(tail.zombie_rect, Rect::new(36, 0, 42, 115));
        assert_eq!(tail.zombie_attack_rect, Rect::new(20, 0, 50, 115));
        assert_eq!(tail.from_wave, 6);
        assert_eq!(tail.phase_counter, 0);
        assert_eq!(tail.target_col, -1);
        // ref: SaveGame.cpp:836 -- mScaleZombie is part of the zombie tail
        assert_eq!(tail.scale_zombie, 1.0);
    }

    #[test]
    fn zombie_tail_round_trips_byte_for_byte() {
        let bytes = zombie_tail_bytes();
        let mut tail = ZombieTail::default();
        {
            let mut sync = DataSync::reader(&bytes);
            tail.sync(&mut sync).unwrap();
        }

        let mut out = Vec::new();
        {
            let mut sync = DataSync::writer(&mut out);
            tail.sync(&mut sync).unwrap();
        }
        assert_eq!(out, bytes);
    }

    #[test]
    fn a_new_zombie_tail_uses_the_current_292_byte_layout() {
        // ref: SaveGame.cpp:851 -- the current C++ writer always emits
        // mZombatarHeadReanimID as the last u32.
        let mut tail = ZombieTail::default();
        assert!(tail.has_zombatar_head_reanim_id);
        tail.zombatar_head_reanim_id = 0xDEAD_BEEF;

        let mut out = Vec::new();
        {
            let mut sync = DataSync::writer(&mut out);
            tail.sync(&mut sync).unwrap();
        }
        assert_eq!(out.len(), 292, "current C++ zombie tail width");
        assert_eq!(
            &out[288..],
            &0xDEAD_BEEFu32.to_le_bytes(),
            "mZombatarHeadReanimID is the last field"
        );
    }

    #[test]
    fn a_292_byte_zombie_tail_reads_and_rewrites_byte_for_byte() {
        let mut bytes = zombie_tail_bytes();
        bytes.extend_from_slice(&0x0102_0304u32.to_le_bytes());

        let mut tail = ZombieTail::default();
        {
            let mut sync = DataSync::reader(&bytes);
            tail.sync(&mut sync).unwrap();
        }
        assert_eq!(tail.zombatar_head_reanim_id, 0x0102_0304);
        assert!(tail.has_zombatar_head_reanim_id);

        let mut out = Vec::new();
        {
            let mut sync = DataSync::writer(&mut out);
            tail.sync(&mut sync).unwrap();
        }
        assert_eq!(out, bytes);
    }

    #[test]
    fn a_legacy_288_byte_tail_gains_the_field_when_it_becomes_non_zero() {
        let bytes = zombie_tail_bytes();
        let mut tail = ZombieTail::default();
        {
            let mut sync = DataSync::reader(&bytes);
            tail.sync(&mut sync).unwrap();
        }
        assert!(!tail.has_zombatar_head_reanim_id, "legacy tail flagged");
        assert_eq!(tail.zombatar_head_reanim_id, 0);

        // An untouched legacy tail keeps its 288-byte width (see the test
        // above); a non-zero value must not be dropped, so it grows to 292.
        tail.zombatar_head_reanim_id = 77;
        let mut out = Vec::new();
        {
            let mut sync = DataSync::writer(&mut out);
            tail.sync(&mut sync).unwrap();
        }
        assert_eq!(out.len(), 292);
        assert_eq!(&out[288..], &77u32.to_le_bytes());
    }
}
