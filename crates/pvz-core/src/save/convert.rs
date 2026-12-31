//! Conversions between the wire tails and the logic structs.
//!
//! Design note: the **tail is the authority**. A tail record carries every
//! field the C++ writer persists, while the logic structs in `zombie.rs`,
//! `plant.rs`, ... model only the behaviour translated so far. Building a logic
//! struct from a tail is therefore total; the inverse is lossy, and is
//! expressed as `update_*_from_*`, which copies the overlapping fields into an
//! existing tail so a load/edit/save cycle never drops state the Rust side does
//! not yet model.
//!
//! Enums whose discriminators the logic structs already own are converted with
//! `TryFrom`; an out-of-range value (a save from a newer C++ build, or the
//! pointer junk found in `mZombiesInWave`) falls back to the zero variant so a
//! load never fails on a value the game itself could produce.

use crate::coin::Coin;
use crate::enums::{
    CoinMotion, CoinType, LawnMowerState, LawnMowerType, MowerHeight, ProjectileMotion,
    ProjectileType, SeedType, ZombieType,
};
use crate::grid_item::GridItem;
use crate::lawn_mower::LawnMower;
use crate::plant::{Plant, PlantState};
use crate::projectile::Projectile;
use crate::save::entity::GameObject;
use crate::save::tails::{
    CoinTail, GridItemTail, LawnMowerTail, PlantTail, ProjectileTail, ZombieTail,
};
use crate::zombie::Zombie;

/// Convert an i32 discriminator, falling back to `fallback` when out of range.
fn enum_or<T>(value: i32, fallback: T) -> T
where
    T: TryFrom<i32> + Copy,
{
    T::try_from(value).unwrap_or(fallback)
}

/// `PlantState`'s variants are contiguous 0..=48 (plant.rs:19-68) but it has no
/// `TryFrom<i32>`; a range check plus `transmute` is the exact inverse of its
/// `#[repr(i32)]`. Out-of-range values fold to `Notready` like every other
/// unknown discriminator on load.
fn plant_state_from(value: i32) -> PlantState {
    const COUNT: i32 = 49;
    if (0..COUNT).contains(&value) {
        // SAFETY: PlantState is #[repr(i32)] with contiguous discriminators
        // 0..=48, and the value was just range-checked against that set.
        unsafe { std::mem::transmute::<i32, PlantState>(value) }
    } else {
        PlantState::Notready
    }
}

/// ref: the tail fields a `Zombie` shares with `ZombieTail` (SaveGame.cpp:774-851).
pub fn update_zombie_tail_from(zombie: &Zombie, object: &GameObject, tail: &mut ZombieTail) {
    tail.zombie_type = zombie.zombie_type;
    tail.zombie_phase = zombie.zombie_phase;
    tail.zombie_height = zombie.zombie_height;
    tail.pos_x = zombie.pos_x;
    tail.pos_y = zombie.pos_y;
    tail.vel_x = zombie.vel_x;
    tail.vel_z = zombie.vel_z;
    tail.altitude = zombie.altitude;
    tail.scale_zombie = zombie.scale_zombie;
    tail.is_eating = zombie.is_eating;
    tail.mind_controlled = zombie.mind_controlled;
    tail.blowing_away = zombie.blowing_away;
    tail.has_head = zombie.has_head;
    tail.has_arm = zombie.has_arm;
    tail.has_object = zombie.has_object;
    tail.in_pool = zombie.in_pool;
    tail.on_high_ground = zombie.on_high_ground;
    tail.dead = zombie.dead;
    tail.body_health = zombie.body_health;
    tail.body_max_health = zombie.body_max_health;
    tail.helm_type = zombie.helm_type;
    tail.helm_health = zombie.helm_health;
    tail.helm_max_health = zombie.helm_max_health;
    tail.shield_type = zombie.shield_type;
    tail.shield_health = zombie.shield_health;
    tail.shield_max_health = zombie.shield_max_health;
    tail.flying_health = zombie.flying_health;
    tail.flying_max_health = zombie.flying_max_health;
    tail.just_got_shot_counter = zombie.just_got_shot_counter;
    tail.shield_just_got_shot_counter = zombie.shield_just_got_shot_counter;
    tail.shield_recoil_counter = zombie.shield_recoil_counter;
    tail.chilled_counter = zombie.chilled_counter;
    tail.buttered_counter = zombie.buttered_counter;
    tail.ice_trap_counter = zombie.ice_trap_counter;
    tail.target_col = zombie.target_col;
    tail.related_zombie_id = zombie.related_zombie_id;
    tail.follower_zombie_id = zombie.follower_zombie_id;
    tail.summon_counter = zombie.summon_counter;
    let _ = object;
    // ref: mZombieRect / mZombieAttackRect are cached, separately persisted
    // rects (Zombie.cpp GetZombieRect writes them). They are *relative* to the
    // draw position, so a read-modify-write writes back what it read.
    tail.zombie_rect = zombie.zombie_rect;
    tail.zombie_attack_rect = zombie.zombie_attack_rect;
    tail.from_wave = zombie.from_wave;
    tail.zombie_age = zombie.zombie_age;
    tail.anim_ticks_per_frame = zombie.anim_ticks_per_frame;
    tail.anim_counter = zombie.anim_counter;
    tail.frame = zombie.frame;
    tail.dropped_loot = zombie.dropped_loot;
    // ref: mZombieFade (Zombie.cpp:4380-4386) -- the death fade counter
    tail.zombie_fade = zombie.zombie_fade;
    // ref: SyncZombieTailPortable (SaveGame.cpp:794/798) -- the phase counter
    // (zamboni dying countdown) and the popped tyres
    tail.phase_counter = zombie.phase_counter;
    tail.flat_tires = zombie.flat_tires;
    // ref: SyncZombieTailPortable (SaveGame.cpp:782/787) -- the groan timer and
    // the groan voice variant ride in the zombie tail
    tail.groan_counter = zombie.groan_counter;
    tail.variant = zombie.variant;
}

/// Build a logic `Zombie` from a tail record.
/// // ref: the fields the damage/movement batches read
pub fn zombie_from_tail(tail: &ZombieTail, object: &GameObject) -> Zombie {
    Zombie {
        zombie_type: tail.zombie_type,
        zombie_phase: tail.zombie_phase,
        zombie_height: tail.zombie_height,
        pos_x: tail.pos_x,
        pos_y: tail.pos_y,
        vel_x: tail.vel_x,
        vel_z: tail.vel_z,
        row: object.row,
        altitude: tail.altitude,
        scale_zombie: if tail.scale_zombie > 0.0 {
            tail.scale_zombie
        } else {
            crate::zombie::zombie_type_scale(tail.zombie_type)
        },
        dead: tail.dead,
        has_head: tail.has_head,
        has_arm: tail.has_arm,
        has_object: tail.has_object,
        in_pool: tail.in_pool,
        on_high_ground: tail.on_high_ground,
        is_eating: tail.is_eating,
        mind_controlled: tail.mind_controlled,
        body_health: tail.body_health,
        body_max_health: tail.body_max_health,
        helm_type: tail.helm_type,
        helm_health: tail.helm_health,
        helm_max_health: tail.helm_max_health,
        shield_type: tail.shield_type,
        shield_health: tail.shield_health,
        shield_max_health: tail.shield_max_health,
        flying_health: tail.flying_health,
        flying_max_health: tail.flying_max_health,
        just_got_shot_counter: tail.just_got_shot_counter,
        shield_just_got_shot_counter: tail.shield_just_got_shot_counter,
        shield_recoil_counter: tail.shield_recoil_counter,
        chilled_counter: tail.chilled_counter,
        buttered_counter: tail.buttered_counter,
        ice_trap_counter: tail.ice_trap_counter,
        blowing_away: tail.blowing_away,
        target_col: tail.target_col,
        related_zombie_id: tail.related_zombie_id,
        follower_zombie_id: tail.follower_zombie_id,
        summon_counter: tail.summon_counter,
        width: object.width,
        height: object.height,
        // ref: mRenderOrder is a GameObject base field, not a tail field
        render_order: object.render_order,
        zombie_rect: tail.zombie_rect,
        zombie_attack_rect: tail.zombie_attack_rect,
        from_wave: tail.from_wave,
        zombie_age: tail.zombie_age,
        anim_ticks_per_frame: tail.anim_ticks_per_frame,
        anim_counter: tail.anim_counter,
        frame: tail.frame,
        // ref: SaveGame.cpp:796 -- the tail carries mDroppedLoot
        dropped_loot: tail.dropped_loot,
        // ref: mZombieFade (Zombie.cpp:4380-4386) -- the death fade counter
        zombie_fade: tail.zombie_fade,
        phase_counter: tail.phase_counter,
        flat_tires: tail.flat_tires,
        zamboni_wheelie2: false,
        groan_counter: tail.groan_counter,
        variant: tail.variant,
    }
}

/// Build a logic `Plant` from a tail record.
pub fn plant_from_tail(tail: &PlantTail, object: &GameObject) -> Plant {
    Plant {
        seed_type: enum_or(tail.seed_type, SeedType::SeedNone),
        imitater_type: enum_or(tail.imitater_type, SeedType::SeedNone),
        row: object.row,
        plant_col: tail.plant_col,
        x: object.x,
        y: object.y,
        width: object.width,
        height: object.height,
        state: plant_state_from(tail.state),
        state_countdown: tail.state_countdown,
        launch_counter: tail.launch_counter,
        shooting_counter: tail.shooting_counter,
        eaten_flash_countdown: tail.eaten_flash_countdown,
        dead: tail.dead,
        visible: object.visible,
        render_order: object.render_order,
        plant_health: tail.plant_health,
        plant_max_health: tail.plant_max_health,
        recently_eaten_countdown: tail.recently_eaten_countdown,
        is_asleep: tail.is_asleep,
        wake_up_counter: tail.wake_up_counter,
        // ref: SaveGame.cpp:854-903 -- SyncPlantTailPortable carries
        // mDoSpecialCountdown, so a mid-fuse cherry bomb reloads with the fuse
        // it had
        do_special_countdown: tail.do_special_countdown,
        squished: tail.squished,
        disappear_countdown: tail.disappear_countdown,
        // the roll accumulator is derived from the saved x, so a reloaded ball
        // picks up from its whole-pixel position
        roll_subpixel: 0.0,
        // ref: SyncPlantTailPortable SyncEnumU32(mTargetZombieID) -- 0 means
        // none, otherwise the zombie slot index + 1.
        target_zombie_index: if tail.target_zombie_id == 0 {
            None
        } else {
            Some(tail.target_zombie_id as usize - 1)
        },
        target_x: tail.target_x,
        target_y: tail.target_y,
        start_row: tail.start_row,
        // ref: SyncMagnetItemPortable (SaveGame.cpp:632-639) -- the five
        // magnet items travel in the plant tail; their raw discriminator is
        // mapped back to MagnetItemType with a NONE fallback.
        magnet_items: std::array::from_fn(|i| {
            let item = tail.magnet_items[i];
            crate::plant::PlantMagnetItem {
                pos_x: item.pos_x,
                pos_y: item.pos_y,
                dest_offset_x: item.dest_offset_x,
                dest_offset_y: item.dest_offset_y,
                item_type: crate::enums::MagnetItemType::try_from(item.item_type)
                    .unwrap_or_default(),
            }
        }),
        // ref: SaveGame.cpp:897 -- the plant tail carries the potted-plant link
        potted_plant_index: tail.potted_plant_index,
        // the reloaded plant has no live particle system; the shell owns it
        particle_attachment: None,
        // ref: ZenGarden::SetPlantAnimSpeed -- assigned at runtime, the rate
        // is recomputed by the zen garden once it updates the potted plant
        zen_anim_rate: 0.0,
        zen_pot_top_dark: false,
        pot_anim_frozen: false,
        pot_anim_rate: 0.0,
        // ref: SaveGame.cpp:903 SyncBool(thePlant.mHighlighted)
        highlighted: tail.highlighted,
    }
}

/// Copy a logic `Plant` back into its tail.
pub fn update_plant_tail_from(plant: &Plant, object: &GameObject, tail: &mut PlantTail) {
    tail.seed_type = plant.seed_type as i32;
    tail.imitater_type = plant.imitater_type as i32;
    tail.plant_col = plant.plant_col;
    tail.state = plant.state as i32;
    tail.plant_health = plant.plant_health;
    tail.plant_max_health = plant.plant_max_health;
    tail.recently_eaten_countdown = plant.recently_eaten_countdown;
    tail.is_asleep = plant.is_asleep;
    tail.wake_up_counter = plant.wake_up_counter;
    tail.state_countdown = plant.state_countdown;
    tail.launch_counter = plant.launch_counter;
    tail.shooting_counter = plant.shooting_counter;
    tail.eaten_flash_countdown = plant.eaten_flash_countdown;
    tail.do_special_countdown = plant.do_special_countdown;
    tail.squished = plant.squished;
    tail.disappear_countdown = plant.disappear_countdown;
    tail.dead = plant.dead;
    tail.target_x = plant.target_x;
    tail.target_y = plant.target_y;
    tail.start_row = plant.start_row;
    // ref: SyncMagnetItemPortable -- write the magnet items back as raw i32
    for (slot, item) in tail.magnet_items.iter_mut().zip(plant.magnet_items.iter()) {
        slot.pos_x = item.pos_x;
        slot.pos_y = item.pos_y;
        slot.dest_offset_x = item.dest_offset_x;
        slot.dest_offset_y = item.dest_offset_y;
        slot.item_type = item.item_type as i32;
    }
    tail.target_zombie_id = plant
        .target_zombie_index
        .map(|index| (index as u32).wrapping_add(1))
        .unwrap_or(0);
    tail.potted_plant_index = plant.potted_plant_index;
    tail.highlighted = plant.highlighted;
    let _ = object;
    // mPlantRect / mPlantAttackRect are cached copies of GetPlantRect and
    // GetPlantAttackRect, not the GameObject bounds — leave them untouched.
}

/// Build a logic `Projectile` from a tail record.
pub fn projectile_from_tail(tail: &ProjectileTail, object: &GameObject) -> Projectile {
    Projectile {
        pos_x: tail.pos_x,
        pos_y: tail.pos_y,
        pos_z: tail.pos_z,
        vel_x: tail.vel_x,
        vel_y: tail.vel_y,
        vel_z: tail.vel_z,
        acc_z: tail.acc_z,
        shadow_y: tail.shadow_y,
        dead: tail.dead,
        motion_type: enum_or(tail.motion_type, ProjectileMotion::MotionStraight),
        projectile_type: enum_or(tail.projectile_type, ProjectileType::ProjectilePea),
        projectile_age: tail.projectile_age,
        rotation: tail.rotation,
        rotation_speed: tail.rotation_speed,
        on_high_ground: tail.on_high_ground,
        damage_range_flags: tail.damage_range_flags,
        hit_torchwood_grid_x: tail.hit_torchwood_grid_x,
        cob_target_x: tail.cob_target_x,
        cob_target_row: tail.cob_target_row,
        // the wire format stores the raw DataArray id; the logic field is a slot
        // index, decoded by the caller that owns the zombie array
        target_zombie_index: None,
        row: object.row,
        width: object.width,
        height: object.height,
        x: object.x,
        y: object.y,
        // ref: mRenderOrder is a GameObject base field
        render_order: object.render_order,
    }
}

/// Copy a logic `Projectile` back into its tail.
pub fn update_projectile_tail_from(
    projectile: &Projectile,
    _object: &GameObject,
    tail: &mut ProjectileTail,
) {
    tail.pos_x = projectile.pos_x;
    tail.pos_y = projectile.pos_y;
    tail.pos_z = projectile.pos_z;
    tail.vel_x = projectile.vel_x;
    tail.vel_y = projectile.vel_y;
    tail.vel_z = projectile.vel_z;
    tail.acc_z = projectile.acc_z;
    tail.shadow_y = projectile.shadow_y;
    tail.dead = projectile.dead;
    tail.motion_type = projectile.motion_type as i32;
    tail.projectile_type = projectile.projectile_type as i32;
    tail.projectile_age = projectile.projectile_age;
    tail.rotation = projectile.rotation;
    tail.rotation_speed = projectile.rotation_speed;
    tail.on_high_ground = projectile.on_high_ground;
    tail.damage_range_flags = projectile.damage_range_flags;
    tail.hit_torchwood_grid_x = projectile.hit_torchwood_grid_x;
    tail.cob_target_x = projectile.cob_target_x;
    tail.cob_target_row = projectile.cob_target_row;
}

/// Build a logic `Coin` from a tail record.
pub fn coin_from_tail(tail: &CoinTail, object: &GameObject) -> Coin {
    Coin {
        pos_x: tail.pos_x,
        pos_y: tail.pos_y,
        vel_x: tail.vel_x,
        vel_y: tail.vel_y,
        scale: tail.scale,
        dead: tail.dead,
        fade_count: tail.fade_count,
        collect_x: tail.collect_x,
        collect_y: tail.collect_y,
        ground_y: tail.ground_y,
        coin_age: tail.coin_age,
        is_being_collected: tail.is_being_collected,
        disappear_counter: tail.disappear_counter,
        coin_type: enum_or(tail.coin_type, CoinType::CoinSun),
        coin_motion: enum_or(tail.coin_motion, CoinMotion::CoinMotionFromSky),
        collection_distance: tail.collection_distance,
        usable_seed_type: enum_or(tail.usable_seed_type, SeedType::SeedNone),
        width: object.width,
        height: object.height,
        needs_bouncy_arrow: tail.needs_bouncy_arrow,
        has_bouncy_arrow: tail.has_bouncy_arrow,
        hit_ground: tail.hit_ground,
        times_dropped: tail.times_dropped,
        // ref: mRenderOrder is a GameObject base field
        render_order: object.render_order,
        // runtime-only: the board stamps the handle when it drives the coin
        attachment_id: 0,
        arrow_detached: false,
    }
}

/// Copy a logic `Coin` back into its tail.
pub fn update_coin_tail_from(coin: &Coin, object: &GameObject, tail: &mut CoinTail) {
    tail.pos_x = coin.pos_x;
    tail.pos_y = coin.pos_y;
    tail.vel_x = coin.vel_x;
    tail.vel_y = coin.vel_y;
    tail.scale = coin.scale;
    tail.dead = coin.dead;
    tail.fade_count = coin.fade_count;
    tail.collect_x = coin.collect_x;
    tail.collect_y = coin.collect_y;
    tail.ground_y = coin.ground_y;
    tail.coin_age = coin.coin_age;
    tail.is_being_collected = coin.is_being_collected;
    tail.disappear_counter = coin.disappear_counter;
    tail.coin_type = coin.coin_type as i32;
    tail.coin_motion = coin.coin_motion as i32;
    tail.collection_distance = coin.collection_distance;
    tail.usable_seed_type = coin.usable_seed_type as i32;
    tail.needs_bouncy_arrow = coin.needs_bouncy_arrow;
    tail.has_bouncy_arrow = coin.has_bouncy_arrow;
    tail.hit_ground = coin.hit_ground;
    tail.times_dropped = coin.times_dropped;
    let _ = object;
}

/// Build a logic `LawnMower` from a tail record (no GameObject base).
pub fn lawn_mower_from_tail(tail: &LawnMowerTail) -> LawnMower {
    LawnMower {
        pos_x: tail.pos_x,
        pos_y: tail.pos_y,
        render_order: tail.render_order,
        row: tail.row,
        anim_ticks_per_frame: tail.anim_ticks_per_frame,
        chomp_counter: tail.chomp_counter,
        rolling_in_counter: tail.rolling_in_counter,
        squished_counter: tail.squished_counter,
        mower_state: enum_or(tail.mower_state, LawnMowerState::MowerRollingIn),
        dead: tail.dead,
        visible: tail.visible,
        mower_type: enum_or(tail.mower_type, LawnMowerType::LawnmowerLawn),
        altitude: tail.altitude,
        mower_height: enum_or(tail.mower_height, MowerHeight::MowerHeightLand),
        last_portal_x: tail.last_portal_x,
        // The reanim (and its animation state) is not part of the save: a
        // reloaded mower starts on the land pose, like the C++ rebuilding its
        // reanimation in LawnMowerInitialize.
        pool_anim: Default::default(),
        pool_suck_counter: 0,
    }
}

/// Copy a logic `LawnMower` back into its tail.
pub fn update_lawn_mower_tail_from(mower: &LawnMower, tail: &mut LawnMowerTail) {
    tail.pos_x = mower.pos_x;
    tail.pos_y = mower.pos_y;
    tail.render_order = mower.render_order;
    tail.row = mower.row;
    tail.anim_ticks_per_frame = mower.anim_ticks_per_frame;
    tail.chomp_counter = mower.chomp_counter;
    tail.rolling_in_counter = mower.rolling_in_counter;
    tail.squished_counter = mower.squished_counter;
    tail.mower_state = mower.mower_state as i32;
    tail.dead = mower.dead;
    tail.visible = mower.visible;
    tail.mower_type = mower.mower_type as i32;
    tail.altitude = mower.altitude;
    tail.mower_height = mower.mower_height as i32;
    tail.last_portal_x = mower.last_portal_x;
}

/// Build a logic `GridItem` from a tail record (no GameObject base).
pub fn grid_item_from_tail(tail: &GridItemTail) -> GridItem {
    let mut item = GridItem::default();
    item.grid_item_type = enum_or(
        tail.grid_item_type,
        crate::enums::GridItemType::GriditemNone,
    );
    item.grid_item_state = enum_or(
        tail.grid_item_state,
        crate::enums::GridItemState::GriditemStateNormal,
    );
    item.grid_x = tail.grid_x;
    item.grid_y = tail.grid_y;
    item.grid_item_counter = tail.grid_item_counter;
    item.render_order = tail.render_order;
    item.dead = tail.dead;
    item.pos_x = tail.pos_x;
    item.pos_y = tail.pos_y;
    item.goal_x = tail.goal_x;
    item.goal_y = tail.goal_y;
    item.zombie_type = ZombieType::try_from(tail.zombie_type).ok();
    item.seed_type = SeedType::try_from(tail.seed_type).ok();
    item.scary_pot_type = crate::enums::ScaryPotType::try_from(tail.scary_pot_type)
        .unwrap_or(crate::enums::ScaryPotType::ScarypotNone);
    item.highlighted = tail.highlighted;
    item.transparent_counter = tail.transparent_counter;
    item.sun_count = tail.sun_count;
    for (index, frame) in tail.motion_trail_frames.iter().enumerate() {
        item.motion_trail_frames[index].pos_x = frame.pos_x;
        item.motion_trail_frames[index].pos_y = frame.pos_y;
        item.motion_trail_frames[index].anim_time = frame.anim_time;
    }
    item.motion_trail_count = tail.motion_trail_count;
    item
}

/// Copy a logic `GridItem` back into its tail.
pub fn update_grid_item_tail_from(item: &GridItem, tail: &mut GridItemTail) {
    tail.grid_item_type = item.grid_item_type as i32;
    tail.grid_item_state = item.grid_item_state as i32;
    tail.grid_x = item.grid_x;
    tail.grid_y = item.grid_y;
    tail.grid_item_counter = item.grid_item_counter;
    tail.render_order = item.render_order;
    tail.dead = item.dead;
    tail.pos_x = item.pos_x;
    tail.pos_y = item.pos_y;
    tail.goal_x = item.goal_x;
    tail.goal_y = item.goal_y;
    if let Some(zombie_type) = item.zombie_type {
        tail.zombie_type = zombie_type as i32;
    }
    if let Some(seed_type) = item.seed_type {
        tail.seed_type = seed_type as i32;
    }
    tail.scary_pot_type = item.scary_pot_type as i32;
    tail.highlighted = item.highlighted;
    tail.transparent_counter = item.transparent_counter;
    tail.sun_count = item.sun_count;
    for (index, frame) in item.motion_trail_frames.iter().enumerate() {
        tail.motion_trail_frames[index].pos_x = frame.pos_x;
        tail.motion_trail_frames[index].pos_y = frame.pos_y;
        tail.motion_trail_frames[index].anim_time = frame.anim_time;
    }
    tail.motion_trail_count = item.motion_trail_count;
}
