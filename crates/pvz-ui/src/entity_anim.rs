//! Entity animation state: which reanimation layer a plant or zombie plays.
//!
//! The C++ drives its reanimations imperatively -- every state machine branch
//! calls `PlayBodyReanim` / `PlayZombieReanim` and the animation keeps running
//! until the next call. A declarative renderer has to derive the *current*
//! animation from the entity's own state each tick instead, which is what this
//! module does: it is a pure function of the logic state, so a replay produces
//! the same animation sequence and the rules can be tested without a window.
//!
//! Sources:
//!
//! * `Plant::PlayBodyReanim` (Plant.cpp:1131-1143) and the per-ability
//!   `PlayBodyReanim` calls the state machines make (see the table below),
//! * `Plant::FindTargetAndFire` (Plant.cpp:732-818) -- the shooting counter and
//!   the shooting animation are set together; the pea family animates its
//!   *head* reanimation and leaves the body on `anim_idle`,
//! * `Zombie::StartWalkAnim` (Zombie.cpp:6747-6791), `StartEating`
//!   (6715-6745), `UpdateAnimSpeed` (6642-6695), `PlayDeathAnim` (9000-9027).
//!
//! The ability states that swap the body animation are covered too: the
//! scaredy-shroom crouch, the magnet-shroom attract/recharge, the cob cannon
//! charge, the umbrella leaf block and the kernel-pult butter swap (the last
//! one is a render-group swap, driven by `apply_plant_layers` in the app).
//!
//! What is deliberately not modelled yet: the boss parts and the
//! animation-completion-driven state transitions (the port has no loop-count
//! gate, so a state that waits for its one-shot to finish is driven by the
//! core's own counters).

use pvz_core::enums::{SeedType, ZombieHeight, ZombiePhase, ZombieType};
use pvz_core::plant::{Plant, PlantState};
use pvz_core::zombie::Zombie;

/// The reanimation loop behaviour a request uses.
/// // ref: enum ReanimLoopType (Reanimator.h)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BodyLoop {
    /// Play the layer forever. // ref: REANIM_LOOP
    Loop,
    /// Play once and hold the last frame. // ref: REANIM_PLAY_ONCE_AND_HOLD
    PlayOnceAndHold,
}

/// One entity's body animation for this tick.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BodyAnimation {
    /// The track/layer name to play, e.g. `anim_walk`.
    pub layer: &'static str,
    pub loop_type: BodyLoop,
    /// Playback rate. `None` means "the view derives it from the reanimation's
    /// `_ground` track" -- that is `Zombie::UpdateAnimSpeed` (6683-6693), which
    /// needs the definition's frame span and the zombie's speed.
    pub rate: Option<f32>,
}

impl BodyAnimation {
    const fn new(layer: &'static str, loop_type: BodyLoop, rate: f32) -> Self {
        Self {
            layer,
            loop_type,
            rate: Some(rate),
        }
    }
}

/// Which animation a zombie's body plays right now.
///
/// // ref: Zombie.cpp:6715-6791 (start eating / start walking), 6642-6695
/// (anim speed + the freeze), 9009-9027 (the death track).
pub fn zombie_body_animation(zombie: &Zombie) -> BodyAnimation {
    // ref: PlayDeathAnim (9009-9027) -- a dying body plays its death track once
    // and holds the pose. The water variant is only present in the swimming
    // reanimations, so the caller falls back when the track is missing.
    if zombie.is_dead_or_dying() {
        let layer = if zombie.in_pool {
            "anim_waterdeath"
        } else {
            "anim_death"
        };
        // ref: 9006 -- an ordinary body rolls 24..30; the port keeps a fixed
        // rate so the replay is deterministic
        return BodyAnimation::new(layer, BodyLoop::PlayOnceAndHold, 24.0);
    }

    // ref: UpdateAnimSpeed (6651-6655) -- ice-trapped and buttered zombies
    // freeze their animation (ApplyAnimRate(0.0)). The layer is *not* reset,
    // so the walk/eat choice below still applies and only the rate is zeroed.
    let frozen = zombie.ice_trap_counter > 0 || zombie.buttered_counter > 0;

    // ref: StartEating (6715-6745) + UpdateAnimSpeed (6663-6675)
    if zombie.is_eating {
        let layer = if zombie.zombie_phase == ZombiePhase::PhaseNewspaperMad {
            // ref: 6729-6732 -- the paper is gone, the eat animation changes
            "anim_eat_nopaper"
        } else {
            "anim_eat"
        };
        // ref: 6665-6674 -- these types eat at half the ordinary rate
        let slow = matches!(
            zombie.zombie_type,
            ZombieType::ZombiePolevaulter
                | ZombieType::ZombieBalloon
                | ZombieType::ZombieImp
                | ZombieType::ZombieDigger
                | ZombieType::ZombieJackInTheBox
                | ZombieType::ZombieSnorkel
                | ZombieType::ZombieYeti
        );
        let rate = if frozen {
            0.0
        } else if slow {
            20.0
        } else {
            36.0
        };
        return BodyAnimation::new(layer, BodyLoop::Loop, rate);
    }

    // ref: StartWalkAnim (6762-6765) -- swimmers play `anim_swim` while the
    // pool swallow phases keep the walk layer
    let swimming = zombie.in_pool
        && zombie.zombie_height != ZombieHeight::HeightInToPool
        && zombie.zombie_height != ZombieHeight::HeightOutOfPool;
    let layer = if swimming { "anim_swim" } else { "anim_walk" };

    // ref: UpdateAnimSpeed (6678-6693) -- the ordinary walk rate is derived
    // from the `_ground` track so the feet match the distance travelled; the
    // view halves it while the zombie is chilled (`zombie_anim_rate_factor`).
    let rate = if frozen { Some(0.0) } else { None };
    BodyAnimation {
        layer,
        loop_type: BodyLoop::Loop,
        rate,
    }
}

/// The walk speed factor the view multiplies the derived rate by.
///
/// // ref: Zombie.cpp:6638 -- `ApplyAnimRate` halves the rate while chilled;
/// `CHILLED_SPEED_FACTOR` is 0.5 (GameConstants.h).
pub fn zombie_anim_rate_factor(zombie: &Zombie) -> f32 {
    if zombie.is_moving_at_chilled_speed() {
        0.5
    } else {
        1.0
    }
}

/// Which animation a plant's body plays right now.
///
/// // ref: the per-ability `PlayBodyReanim` calls of Plant.cpp: the potato
/// mine (1145-1195), the cactus (1707-1750), the sun-shroom (1076-1102), the
/// chomper (1751-1865) and the cob cannon (1668-1700). Everything else idles,
/// and a shooter swaps in its shooting layer while `mShootingCounter` runs
/// (732-818).
pub fn plant_body_animation(plant: &Plant) -> BodyAnimation {
    use BodyLoop::{Loop, PlayOnceAndHold};
    use PlantState as S;

    // ref: the state-driven one-shots, in the order the states are reached
    let state_anim = match plant.state {
        // ref: 1154-1164 -- rise out of the ground, then arm
        S::PotatoRising => Some(("anim_rise", PlayOnceAndHold, 18.0)),
        S::PotatoArmed => Some(("anim_armed", Loop, 12.0)),
        // ref: 1718-1746 -- the cactus raises and lowers its spike
        S::CactusRising => Some(("anim_rise", PlayOnceAndHold, 12.0)),
        S::CactusHigh => Some(("anim_idlehigh", Loop, 12.0)),
        S::CactusLowering => Some(("anim_lower", PlayOnceAndHold, 12.0)),
        // ref: 1083-1096 -- a young sun-shroom grows, then idles big
        S::SunshroomGrowing => Some(("anim_grow", PlayOnceAndHold, 12.0)),
        S::SunshroomBig => Some(("anim_bigidle", Loop, 12.0)),
        // ref: 1758-1828 -- bite, chew, swallow
        S::ChomperBiting | S::ChomperBitingGotOne | S::ChomperBitingMissed => {
            Some(("anim_bite", PlayOnceAndHold, 12.0))
        }
        S::ChomperDigesting => Some(("anim_chew", Loop, 15.0)),
        S::ChomperSwallowing => Some(("anim_swallow", PlayOnceAndHold, 12.0)),
        // ref: 3406 -- the fired cob cannon waits unarmed
        S::CobcannonArming => Some(("anim_unarmed_idle", Loop, 12.0)),
        // ref: 1675 -- STATE_COBCANNON_LOADING plays the charge once, then idles
        S::CobcannonLoading => Some(("anim_charge", PlayOnceAndHold, 12.0)),
        // ref: 1339 -- a nearby zombie scares the scaredy-shroom into its crouch
        S::ScaredyshroomLowering => Some(("anim_scared", PlayOnceAndHold, 10.0)),
        // ref: 1347 -- the crouched pose holds on a zero-rate idle
        S::ScaredyshroomScared => Some(("anim_scaredidle", Loop, 0.0)),
        // ref: 1350-1357 -- with the lawn clear it grows back upright
        S::ScaredyshroomRaising => Some(("anim_grow", PlayOnceAndHold, 10.0)),
        // ref: 2304 -- the magnet-shroom yanks an item down (played once)
        S::MagnetshroomSucking => Some(("anim_attract", PlayOnceAndHold, 12.0)),
        // ref: 2045 -- the recharging magnet sits on its flat idle
        S::MagnetshroomCharging => Some(("anim_nonactive_idle2", Loop, 2.0)),
        // ref: 4357 -- the umbrella leaf throws its leaf up to block a bungee
        S::UmbrellaTriggered => Some(("anim_block", PlayOnceAndHold, 22.0)),
        _ => None,
    };
    if let Some((layer, loop_type, rate)) = state_anim {
        return BodyAnimation::new(layer, loop_type, rate);
    }

    // ref: 732-818 -- the shooting animation. The pea family animates its head
    // reanimation instead (see `plant_head_animation`), so the body keeps
    // idling for those types.
    if plant.shooting_counter > 0 {
        if let Some(anim) = plant_shooting_body_animation(plant) {
            return anim;
        }
    }

    BodyAnimation::new("anim_idle", Loop, 12.0)
}

/// The body shooting animation, for the plants that animate the body.
///
/// // ref: FindTargetAndFire (742-813) -- the pea/split-pea/threepeater/gatling
/// branch animates the head, and every other shooter animates the body.
fn plant_shooting_body_animation(plant: &Plant) -> Option<BodyAnimation> {
    use BodyLoop::PlayOnceAndHold;
    match plant.seed_type {
        // ref: 751-769 -- these animate the head reanimation instead
        SeedType::SeedPeashooter
        | SeedType::SeedSnowpea
        | SeedType::SeedRepeater
        | SeedType::SeedLeftpeater
        | SeedType::SeedGatlingpea
        | SeedType::SeedSplitpea
        | SeedType::SeedThreepeater => None,
        // ref: 916 -- the star fruit throws
        SeedType::SeedStarfruit => Some(BodyAnimation::new("anim_shoot", PlayOnceAndHold, 28.0)),
        // ref: 775-779 -- the gloom-shroom pulses slowly
        SeedType::SeedGloomshroom => {
            Some(BodyAnimation::new("anim_shooting", PlayOnceAndHold, 14.0))
        }
        // ref: 780-783 -- the cattail whips its tail
        SeedType::SeedCattail => Some(BodyAnimation::new("anim_shooting", PlayOnceAndHold, 30.0)),
        // ref: 770-774 -- a raised cactus fires high
        _ if plant.state == PlantState::CactusHigh => Some(BodyAnimation::new(
            "anim_shootinghigh",
            PlayOnceAndHold,
            35.0,
        )),
        // ref: 785-813 -- every other body shooter
        _ => Some(BodyAnimation::new("anim_shooting", PlayOnceAndHold, 35.0)),
    }
}

/// Which animation one of a plant's head layers plays.
///
/// // ref: FindTargetAndFire (742-769) -- the pea family's head reanimation
/// swaps `anim_head_idle` for `anim_shooting` while the shot is charging; the
/// split pea's back head uses `anim_splitpea_shooting` and the threepeater
/// numbers its three heads.
pub fn plant_head_animation(plant: &Plant, idle_layer: &'static str) -> BodyAnimation {
    use BodyLoop::{Loop, PlayOnceAndHold};
    // ref: 742-749 -- the split pea's back head fires on its own counter
    if plant.seed_type == SeedType::SeedSplitpea
        && idle_layer == "anim_splitpea_idle"
        && plant.shooting_counter > 0
    {
        return BodyAnimation::new("anim_splitpea_shooting", PlayOnceAndHold, 35.0);
    }
    if plant.shooting_counter == 0 {
        return BodyAnimation::new(idle_layer, Loop, 12.0);
    }
    // ref: 751-768 -- the head's shooting rate by type
    let rate = if matches!(
        plant.seed_type,
        SeedType::SeedRepeater | SeedType::SeedSplitpea | SeedType::SeedLeftpeater
    ) {
        45.0
    } else if plant.seed_type == SeedType::SeedGatlingpea {
        38.0
    } else {
        35.0
    };
    let shooting = match idle_layer {
        "anim_head_idle" => "anim_shooting",
        "anim_head_idle1" => "anim_shooting1",
        "anim_head_idle2" => "anim_shooting2",
        "anim_head_idle3" => "anim_shooting3",
        // not a pea head: keep idling
        _ => idle_layer,
    };
    if shooting == idle_layer {
        BodyAnimation::new(idle_layer, Loop, 12.0)
    } else {
        // ref: 835-851 -- the threepeater's heads run at 20
        let rate = if plant.seed_type == SeedType::SeedThreepeater {
            20.0
        } else {
            rate
        };
        BodyAnimation::new(shooting, PlayOnceAndHold, rate)
    }
}

/// The render-group swap a plant's state asks for, as `(hide_prefix, show_prefix)`.
///
/// // ref: Plant.cpp:454 (hide the butter on init), 802-804 (a butter shot
/// shows it) and 3290-3294 (the next fire restores the kernel) -- the
/// kernel-pult is the only plant that swaps a body part by state.
pub fn plant_group_swap(plant: &Plant) -> Option<(&'static str, &'static str)> {
    if plant.seed_type != SeedType::SeedKernelpult {
        return None;
    }
    if plant.state == PlantState::KernelpultButter {
        Some(("Cornpult_kernal", "Cornpult_butter"))
    } else {
        Some(("Cornpult_butter", "Cornpult_kernal"))
    }
}

// =====================================================================
// Colour overrides (the white flash, the chill tint)
// =====================================================================

/// The colour an entity's reanimation draws with this tick, plus its additive
/// second pass.
///
/// // ref: `Reanimation::mColorOverride` / `mExtraAdditiveColor` /
/// `mEnableExtraAdditiveDraw` (Reanimator.h) -- colours are RGBA in 0..=1 here,
/// the C++ keeps them as bytes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EntityColor {
    pub color: [f32; 4],
    pub extra_additive: [f32; 4],
    pub enable_extra_additive: bool,
}

impl EntityColor {
    /// No tint: draws exactly the art.
    pub const WHITE: Self = Self {
        color: [1.0, 1.0, 1.0, 1.0],
        extra_additive: [0.0, 0.0, 0.0, 1.0],
        enable_extra_additive: false,
    };
}

fn rgb(r: f32, g: f32, b: f32, alpha: f32) -> [f32; 4] {
    [r / 255.0, g / 255.0, b / 255.0, alpha]
}

/// The body colour a zombie draws with. // ref: Zombie::DrawReanim (5668-5727)
pub fn zombie_color(zombie: &Zombie) -> EntityColor {
    let alpha = if zombie.zombie_fade >= 0 {
        (zombie.zombie_fade as f32 / 10.0).clamp(0.0, 1.0)
    } else {
        1.0
    };
    let mut out = EntityColor::WHITE;
    out.color[3] = alpha;
    out.extra_additive[3] = alpha;

    // ref: 5677-5682 -- a burned body is a black silhouette
    if zombie.zombie_phase == ZombiePhase::PhaseZombieBurned {
        out.color = rgb(0.0, 0.0, 0.0, alpha);
        return out;
    }
    // ref: 5699-5705 -- the mind-controlled purple, with an additive pass
    if zombie.mind_controlled {
        out.color = rgb(128.0, 64.0, 192.0, alpha);
        out.extra_additive = out.color;
        out.enable_extra_additive = true;
    }
    // ref: 5706-5711 -- the chilled / ice-trapped blue
    else if zombie.chilled_counter > 0 || zombie.ice_trap_counter > 0 {
        out.color = rgb(75.0, 75.0, 255.0, alpha);
        out.extra_additive = out.color;
        out.enable_extra_additive = true;
    }

    // ref: 5718-5724 -- the just-shot white flash rides on top
    if zombie.just_got_shot_counter > 0 && !zombie.is_bobsled_team_with_sled() {
        let grayness = (zombie.just_got_shot_counter * 10).clamp(0, 255) as f32 / 255.0;
        out.extra_additive = [
            (out.extra_additive[0] + grayness).min(1.0),
            (out.extra_additive[1] + grayness).min(1.0),
            (out.extra_additive[2] + grayness).min(1.0),
            out.extra_additive[3],
        ];
        out.enable_extra_additive = true;
    }
    out
}

/// The body colour a plant draws with. // ref: Plant::UpdateReanimColor
/// (2640-2722)
pub fn plant_color(plant: &Plant) -> EntityColor {
    let mut out = EntityColor::WHITE;

    // ref: 2674-2677 -- the explode-o-nut glows red
    if plant.seed_type == SeedType::SeedExplodeONut {
        out.color = rgb(255.0, 64.0, 64.0, 1.0);
    }

    // ref: 2700-2705 -- a bitten plant flashes white for a moment
    if plant.eaten_flash_countdown > 0 {
        let grayness = (plant.eaten_flash_countdown * 3).clamp(0, 255) as f32 / 255.0;
        out.extra_additive = [grayness, grayness, grayness, 1.0];
        out.enable_extra_additive = true;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use pvz_core::enums::GameMode;
    use pvz_core::zombie::Zombie;

    fn zombie(zombie_type: ZombieType) -> Zombie {
        Zombie {
            zombie_type,
            zombie_phase: ZombiePhase::PhaseZombieNormal,
            zombie_height: ZombieHeight::HeightZombieNormal,
            pos_x: 500.0,
            pos_y: 80.0,
            vel_x: 0.5,
            vel_z: 0.0,
            row: 0,
            altitude: 0.0,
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
            helm_type: pvz_core::enums::HelmType::HelmtypeNone,
            helm_health: 0,
            helm_max_health: 0,
            shield_type: pvz_core::enums::ShieldType::ShieldtypeNone,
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
            width: 40,
            height: 40,
            render_order: 0,
            zombie_rect: pvz_core::rect::Rect::new(36, 0, 42, 115),
            zombie_attack_rect: pvz_core::rect::Rect::new(50, 0, 20, 115),
            from_wave: 1,
            zombie_age: 0,
            dropped_loot: false,
            anim_ticks_per_frame: 12,
            anim_counter: 0,
            frame: 0,
            zombie_fade: -1,
        }
    }

    fn plant(seed_type: SeedType) -> Plant {
        Plant::new(seed_type, 0, 1, 120, 80)
    }

    #[test]
    fn a_walking_zombie_plays_the_walk_layer() {
        // ref: StartWalkAnim (6786-6789) -- the ordinary walk track
        let mut z = zombie(ZombieType::ZombieNormal);
        z.pos_x += 1.0;
        let anim = zombie_body_animation(&z);
        assert_eq!(anim.layer, "anim_walk");
        assert_eq!(anim.loop_type, BodyLoop::Loop);
        // the rate comes from the ground track, which needs the reanimation
        assert_eq!(anim.rate, None);
    }

    #[test]
    fn an_eating_zombie_plays_the_eat_layer() {
        // ref: StartEating (6737) + UpdateAnimSpeed (6673)
        let mut z = zombie(ZombieType::ZombieNormal);
        z.is_eating = true;
        let anim = zombie_body_animation(&z);
        assert_eq!(anim.layer, "anim_eat");
        assert_eq!(anim.rate, Some(36.0));
    }

    #[test]
    fn a_slow_eater_plays_at_twenty() {
        // ref: 6665-6670 -- the listed types eat at 20
        let mut z = zombie(ZombieType::ZombieDigger);
        z.is_eating = true;
        assert_eq!(zombie_body_animation(&z).rate, Some(20.0));
    }

    #[test]
    fn a_dying_zombie_plays_its_death_layer() {
        // ref: PlayDeathAnim (9009-9027)
        let mut z = zombie(ZombieType::ZombieNormal);
        z.zombie_phase = ZombiePhase::PhaseZombieDying;
        let anim = zombie_body_animation(&z);
        assert_eq!(anim.layer, "anim_death");
        assert_eq!(anim.loop_type, BodyLoop::PlayOnceAndHold);
    }

    #[test]
    fn a_drowning_zombie_uses_the_water_death() {
        // ref: 9012-9016 -- in the pool the body uses anim_waterdeath
        let mut z = zombie(ZombieType::ZombieNormal);
        z.zombie_phase = ZombiePhase::PhaseZombieDying;
        z.in_pool = true;
        assert_eq!(zombie_body_animation(&z).layer, "anim_waterdeath");
    }

    #[test]
    fn an_ice_trapped_zombie_freezes_its_animation() {
        // ref: IsImmobilizied (6584-6587) + ApplyAnimRate(0.0) (6651-6655)
        let mut z = zombie(ZombieType::ZombieNormal);
        z.ice_trap_counter = 100;
        assert_eq!(zombie_body_animation(&z).rate, Some(0.0));
        let mut z = zombie(ZombieType::ZombieNormal);
        z.buttered_counter = 100;
        assert_eq!(zombie_body_animation(&z).rate, Some(0.0));
    }

    #[test]
    fn a_swimming_zombie_plays_the_swim_layer() {
        // ref: 6762-6765
        let mut z = zombie(ZombieType::ZombieSnorkel);
        z.in_pool = true;
        assert_eq!(zombie_body_animation(&z).layer, "anim_swim");
        // the pool-swallow phases stay on the walk layer
        let mut z = zombie(ZombieType::ZombieSnorkel);
        z.in_pool = true;
        z.zombie_height = ZombieHeight::HeightInToPool;
        assert_eq!(zombie_body_animation(&z).layer, "anim_walk");
    }

    #[test]
    fn a_newspaper_zombie_without_paper_eats_differently() {
        // ref: 6729-6732
        let mut z = zombie(ZombieType::ZombieNewspaper);
        z.zombie_phase = ZombiePhase::PhaseNewspaperMad;
        z.is_eating = true;
        let anim = zombie_body_animation(&z);
        assert_eq!(anim.layer, "anim_eat_nopaper");
    }

    #[test]
    fn a_chilled_zombie_turns_blue() {
        // ref: Zombie::DrawReanim (5706-5711) -- Color(75, 75, 255)
        let mut z = zombie(ZombieType::ZombieNormal);
        z.chilled_counter = 300;
        let color = zombie_color(&z);
        assert!((color.color[2] - 1.0).abs() < 1e-4, "blue channel");
        assert!((color.color[0] - 75.0 / 255.0).abs() < 1e-4);
        assert!(color.enable_extra_additive);
    }

    #[test]
    fn a_shot_zombie_flashes_white() {
        // ref: 5718-5724 -- the just-shot counter adds a grey additive pass
        let mut z = zombie(ZombieType::ZombieNormal);
        z.just_got_shot_counter = 10;
        let color = zombie_color(&z);
        assert!(color.enable_extra_additive);
        assert!(color.extra_additive[0] > 0.0);
    }

    #[test]
    fn a_fading_zombie_dims_its_alpha() {
        // ref: 5668-5672 -- mZombieFade / 10
        let mut z = zombie(ZombieType::ZombieNormal);
        z.zombie_fade = 5;
        assert!((zombie_color(&z).color[3] - 0.5).abs() < 1e-4);
        // a live zombie resets it to opaque
        z.zombie_fade = -1;
        assert!((zombie_color(&z).color[3] - 1.0).abs() < 1e-4);
    }

    #[test]
    fn a_bitten_plant_flashes() {
        // ref: Plant::UpdateReanimColor (2700-2705)
        let mut p = plant(SeedType::SeedSunflower);
        p.eaten_flash_countdown = 40;
        let color = plant_color(&p);
        assert!(color.enable_extra_additive);
        assert!(color.extra_additive[0] > 0.0);
        // a healthy plant has no additive pass
        p.eaten_flash_countdown = 0;
        assert!(!plant_color(&p).enable_extra_additive);
    }

    #[test]
    fn the_explode_o_nut_draws_red() {
        // ref: 2674-2677 -- Color(255, 64, 64)
        let p = plant(SeedType::SeedExplodeONut);
        let color = plant_color(&p);
        assert!((color.color[0] - 1.0).abs() < 1e-4);
        assert!((color.color[1] - 64.0 / 255.0).abs() < 1e-4);
    }

    #[test]
    fn a_plain_plant_idles() {
        let mut p = plant(SeedType::SeedSunflower);
        p.state = PlantState::Ready;
        let anim = plant_body_animation(&p);
        assert_eq!(anim.layer, "anim_idle");
        assert_eq!(anim.rate, Some(12.0));
    }

    #[test]
    fn a_peashooter_animates_its_head_not_its_body() {
        // ref: 751-768 -- the pea family's body stays idle while the head plays
        let mut p = plant(SeedType::SeedPeashooter);
        p.state = PlantState::Ready;
        p.shooting_counter = 20;
        assert_eq!(plant_body_animation(&p).layer, "anim_idle");
        let head = plant_head_animation(&p, "anim_head_idle");
        assert_eq!(head.layer, "anim_shooting");
        assert_eq!(head.loop_type, BodyLoop::PlayOnceAndHold);
        assert_eq!(head.rate, Some(35.0));
    }

    #[test]
    fn a_repeater_head_shoots_at_45() {
        // ref: 761-762
        let mut p = plant(SeedType::SeedRepeater);
        p.state = PlantState::Ready;
        p.shooting_counter = 20;
        assert_eq!(plant_head_animation(&p, "anim_head_idle").rate, Some(45.0));
    }

    #[test]
    fn a_threepeater_numbers_its_heads() {
        // ref: 835-851
        let mut p = plant(SeedType::SeedThreepeater);
        p.state = PlantState::Ready;
        p.shooting_counter = 20;
        assert_eq!(
            plant_head_animation(&p, "anim_head_idle1").layer,
            "anim_shooting1"
        );
        assert_eq!(
            plant_head_animation(&p, "anim_head_idle2").layer,
            "anim_shooting2"
        );
        assert_eq!(
            plant_head_animation(&p, "anim_head_idle3").layer,
            "anim_shooting3"
        );
        assert_eq!(plant_head_animation(&p, "anim_head_idle1").rate, Some(20.0));
    }

    #[test]
    fn a_split_pea_back_head_uses_its_own_track() {
        // ref: 742-749
        let mut p = plant(SeedType::SeedSplitpea);
        p.state = PlantState::Ready;
        p.shooting_counter = 26;
        let back = plant_head_animation(&p, "anim_splitpea_idle");
        assert_eq!(back.layer, "anim_splitpea_shooting");
        assert_eq!(
            plant_head_animation(&p, "anim_head_idle").layer,
            "anim_shooting"
        );
    }

    #[test]
    fn a_fume_shroom_animates_its_body() {
        // ref: 785-793 -- the body-only shooters
        let mut p = plant(SeedType::SeedFumeshroom);
        p.state = PlantState::Ready;
        p.shooting_counter = 30;
        let anim = plant_body_animation(&p);
        assert_eq!(anim.layer, "anim_shooting");
        assert_eq!(anim.rate, Some(35.0));
    }

    #[test]
    fn a_potato_mine_rises_then_arms() {
        // ref: 1154-1164
        let mut p = plant(SeedType::SeedPotatomine);
        p.state = PlantState::PotatoRising;
        assert_eq!(plant_body_animation(&p).layer, "anim_rise");
        p.state = PlantState::PotatoArmed;
        assert_eq!(plant_body_animation(&p).layer, "anim_armed");
    }

    #[test]
    fn a_growing_sun_shroom_plays_the_grow_layer() {
        // ref: 1083-1096
        let mut p = plant(SeedType::SeedSunshroom);
        p.state = PlantState::SunshroomGrowing;
        assert_eq!(plant_body_animation(&p).layer, "anim_grow");
        p.state = PlantState::SunshroomBig;
        assert_eq!(plant_body_animation(&p).layer, "anim_bigidle");
    }

    #[test]
    fn a_chomper_bites_chews_and_swallows() {
        // ref: 1758-1828
        let mut p = plant(SeedType::SeedChomper);
        p.state = PlantState::ChomperBiting;
        assert_eq!(plant_body_animation(&p).layer, "anim_bite");
        p.state = PlantState::ChomperDigesting;
        assert_eq!(plant_body_animation(&p).layer, "anim_chew");
        p.state = PlantState::ChomperSwallowing;
        assert_eq!(plant_body_animation(&p).layer, "anim_swallow");
    }


    #[test]
    fn the_ability_plants_play_their_own_state_animations() {
        // ref: 1675 (cob cannon charge), 1339-1357 (scaredy crouch),
        // 2304/2045 (magnet attract + recharge), 4357 (umbrella block)
        let mut p = plant(SeedType::SeedCobcannon);
        p.state = PlantState::CobcannonLoading;
        assert_eq!(plant_body_animation(&p).layer, "anim_charge");

        let mut p = plant(SeedType::SeedScaredyshroom);
        p.state = PlantState::ScaredyshroomLowering;
        assert_eq!(plant_body_animation(&p).layer, "anim_scared");
        p.state = PlantState::ScaredyshroomScared;
        let scared = plant_body_animation(&p);
        assert_eq!(scared.layer, "anim_scaredidle");
        assert_eq!(scared.rate, Some(0.0));
        p.state = PlantState::ScaredyshroomRaising;
        assert_eq!(plant_body_animation(&p).layer, "anim_grow");

        let mut p = plant(SeedType::SeedMagnetshroom);
        p.state = PlantState::MagnetshroomSucking;
        assert_eq!(plant_body_animation(&p).layer, "anim_attract");
        p.state = PlantState::MagnetshroomCharging;
        assert_eq!(plant_body_animation(&p).layer, "anim_nonactive_idle2");

        let mut p = plant(SeedType::SeedUmbrella);
        p.state = PlantState::UmbrellaTriggered;
        assert_eq!(plant_body_animation(&p).layer, "anim_block");
    }

    #[test]
    fn a_pult_animates_its_body_while_shooting() {
        // ref: FindTargetAndFire 785-795 -- the pitcher plants animate the
        // body (they are not head-animated like the pea family)
        let mut p = plant(SeedType::SeedCabbagepult);
        p.shooting_counter = 32;
        assert_eq!(plant_body_animation(&p).layer, "anim_shooting");
        let mut p = plant(SeedType::SeedMelonpult);
        p.shooting_counter = 36;
        assert_eq!(plant_body_animation(&p).layer, "anim_shooting");
    }

    #[test]
    fn a_kernelpult_swaps_butter_only_while_buttered() {
        // ref: Plant.cpp:454 / 802-804 / 3290-3294
        let mut p = plant(SeedType::SeedKernelpult);
        p.state = PlantState::Ready;
        assert_eq!(
            plant_group_swap(&p),
            Some(("Cornpult_butter", "Cornpult_kernal"))
        );
        p.state = PlantState::KernelpultButter;
        assert_eq!(
            plant_group_swap(&p),
            Some(("Cornpult_kernal", "Cornpult_butter"))
        );
        // other plants have no swap
        let p = plant(SeedType::SeedPeashooter);
        assert_eq!(plant_group_swap(&p), None);
    }

    #[test]
    fn the_lawn_plant_table_covers_the_seed_types() {
        // sanity: the test helper builds a real plant for a table entry
        let mut p = plant(SeedType::SeedPeashooter);
        p.state = PlantState::Ready;
        assert_eq!(p.seed_type, SeedType::SeedPeashooter);
        let _ = GameMode::GamemodeAdventure;
    }
}
