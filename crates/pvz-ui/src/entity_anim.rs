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

use pvz_core::enums::{HelmType, SeedType, ShieldType, ZombieHeight, ZombiePhase, ZombieType};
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
    // ref: ZombieInitialize (Zombie.cpp:458-468) -- the zamboni plays
    // anim_drive at 12 fps while it is alive. A spike death (ZamboniDeath
    // 6508-6524) plays the one-shot wheelie instead; any other death sets
    // dead at once (Zombie::DieWithLoot) and never reaches this branch.
    if zombie.zombie_type == ZombieType::ZombieZamboni && !zombie.dead {
        if zombie.zombie_phase == ZombiePhase::PhaseZombieDying && zombie.flat_tires {
            let (layer, rate) = if zombie.zamboni_wheelie2 {
                ("anim_wheelie2", 10.0)
            } else {
                ("anim_wheelie1", 12.0)
            };
            return BodyAnimation::new(layer, BodyLoop::PlayOnceAndHold, rate);
        }
        return BodyAnimation::new("anim_drive", BodyLoop::Loop, 12.0);
    }
    // ref: PlayDeathAnim (9009-9027) -- a dying body plays its death track once
    // and holds the pose. The water variant is only present in the swimming
    // reanimations, so the caller falls back when the track is missing.
    // ref: 8705-8723 + 5677-5682 -- PHASE_ZOMBIE_BURNED freezes the *current*
    // body animation (`SetAnimRate(0)`) and draws it as a black silhouette;
    // it is not the death animation. Only the dying/mowered/dead bodies play
    // the death track.
    if zombie.dead
        || matches!(
            zombie.zombie_phase,
            ZombiePhase::PhaseZombieDying | ZombiePhase::PhaseZombieMowered
        )
    {
        let layer = if zombie.in_pool {
            "anim_waterdeath"
        } else {
            "anim_death"
        };
        // ref: 9006 -- an ordinary body rolls 24..30; the port keeps a fixed
        // rate so the replay is deterministic. ref: 8984-8987 -- the snorkel's
        // death animation runs at 14 fps.
        let rate = if zombie.zombie_type == ZombieType::ZombieSnorkel {
            14.0
        } else {
            24.0
        };
        return BodyAnimation::new(layer, BodyLoop::PlayOnceAndHold, rate);
    }

    // ref: UpdateAnimSpeed (6651-6655) -- ice-trapped and buttered zombies
    // freeze their animation (ApplyAnimRate(0.0)). The layer is *not* reset,
    // so the walk/eat choice below still applies and only the rate is zeroed.
    let frozen = zombie.ice_trap_counter > 0
        || zombie.buttered_counter > 0
        || zombie.zombie_phase == ZombiePhase::PhaseZombieBurned;

    // ref: ZombieInitialize (350-375) + UpdateZombieDigger (2712-2808) +
    // DiggerLoseAxe (2695-2710) -- every digger phase holds its own layer.
    // The C++ starts `anim_dig` at initialization (LOOP_FULL_LAST_FRAME 12 fps,
    // drawn here as a plain Loop), `anim_drill` at 20 fps while rising and
    // switches to `anim_landing` at phase_counter 30. Without this branch the
    // tunnelling digger fell through to `anim_walk` and showed its legs above
    // ground. The branch comes before the generic eating branch on purpose:
    // StartEating (6722-6723) returns early for a tunnelling digger, so an
    // underground digger eating an armed potato mine keeps `anim_dig`.
    if zombie.zombie_type == ZombieType::ZombieDigger {
        use ZombiePhase::*;
        let fixed = |base: f32| if frozen { Some(0.0) } else { Some(base) };
        match zombie.zombie_phase {
            PhaseDiggerTunneling => {
                // ref: 370 -- PlayZombieReanim("anim_dig", LOOP_FULL_LAST_FRAME,
                // 0, 12.0f)
                return BodyAnimation {
                    layer: "anim_dig",
                    loop_type: BodyLoop::Loop,
                    rate: fixed(12.0),
                };
            }
            PhaseDiggerRising => {
                // ref: 2721 -> anim_drill (LOOP 20 fps); 2746 -> anim_landing
                // once-and-hold at 12 fps from counter 30 down
                if zombie.phase_counter > 30 {
                    return BodyAnimation {
                        layer: "anim_drill",
                        loop_type: BodyLoop::Loop,
                        rate: fixed(20.0),
                    };
                }
                return BodyAnimation {
                    layer: "anim_landing",
                    loop_type: BodyLoop::PlayOnceAndHold,
                    rate: fixed(12.0),
                };
            }
            PhaseDiggerTunnelingPauseWithoutAxe => {
                // ref: 2701-2702 SetAnimRate(0); UpdateAnimSpeed keeps
                // mOriginalAnimRate (0) for a ZombieNotWalking phase, freezing
                // the current anim_dig layer
                return BodyAnimation {
                    layer: "anim_dig",
                    loop_type: BodyLoop::Loop,
                    rate: Some(0.0),
                };
            }
            PhaseDiggerRiseWithoutAxe => {
                // ref: 2768 PlayZombieReanim("anim_landing", PLAY_ONCE_AND_HOLD,
                // 0, 0.0f) holds the first frame (rate 0 keeps the previous 0);
                // 2789 restarts the layer at 12 fps on counter 30
                let rate = if frozen || zombie.phase_counter > 30 {
                    0.0
                } else {
                    12.0
                };
                return BodyAnimation {
                    layer: "anim_landing",
                    loop_type: BodyLoop::PlayOnceAndHold,
                    rate: Some(rate),
                };
            }
            PhaseDiggerStunned => {
                // ref: 2753 -- anim_dizzy (LOOP 12 fps)
                return BodyAnimation {
                    layer: "anim_dizzy",
                    loop_type: BodyLoop::Loop,
                    rate: fixed(12.0),
                };
            }
            PhaseDiggerCutscene => {
                // ref: LoadReanim (1041-1054) -- an off-board prop digger idles;
                // the C++ rolls 12..18 fps, the view uses the lower bound
                return BodyAnimation {
                    layer: "anim_idle",
                    loop_type: BodyLoop::Loop,
                    rate: fixed(12.0),
                };
            }
            // Walking / WalkingWithoutAxe keep the ordinary walk / eat layers,
            // and the axe-less death layer is picked by the charred corpse.
            _ => {}
        }
    }

    // ref: UpdateZombieJackInTheBox (Zombie.cpp:2031-2078) -- once the
    // countdown starts the zombie stops walking and plays `anim_pop`
    // (one-shot, 28 fps) while the box opens before the explosion. Without
    // this branch the popping zombie fell through to the walk/eat layer and
    // kept its ordinary pose for the whole 110-tick countdown.
    if zombie.zombie_type == ZombieType::ZombieJackInTheBox
        && zombie.zombie_phase == ZombiePhase::PhaseJackInTheBoxPopping
    {
        return BodyAnimation {
            layer: "anim_pop",
            loop_type: BodyLoop::PlayOnceAndHold,
            rate: if frozen { Some(0.0) } else { Some(28.0) },
        };
    }

    // ref: UpdateZombieDolphinRider (Zombie.cpp:1818-1930) -- every dolphin
    // phase holds its own body layer, with the PlayZombieReanim rate unless a
    // frozen body zeroes it (UpdateAnimSpeed 6651-6655).
    if zombie.zombie_type == ZombieType::ZombieDolphinRider {
        use ZombiePhase::*;
        let fixed = |base: f32| if frozen { Some(0.0) } else { Some(base) };
        match zombie.zombie_phase {
            PhaseDolphinWalking => {
                return BodyAnimation {
                    layer: "anim_walkdolphin",
                    loop_type: BodyLoop::Loop,
                    rate: if frozen { Some(0.0) } else { None },
                }
            }
            PhaseDolphinIntoPool => {
                // ref: 1823 -- anim_jumpinpool at 16 fps
                return BodyAnimation {
                    layer: "anim_jumpinpool",
                    loop_type: BodyLoop::PlayOnceAndHold,
                    rate: fixed(16.0),
                }
            }
            PhaseDolphinRiding => {
                // ref: 1843 -- anim_ride at 12 fps; UpdateAnimSpeed (6678-6681)
                // keeps the original rate for the riding phase
                return BodyAnimation {
                    layer: "anim_ride",
                    loop_type: BodyLoop::Loop,
                    rate: fixed(12.0),
                }
            }
            PhaseDolphinInJump => {
                // ref: 1871 -- anim_dolphinjump at 10 fps
                return BodyAnimation {
                    layer: "anim_dolphinjump",
                    loop_type: BodyLoop::PlayOnceAndHold,
                    rate: fixed(10.0),
                }
            }
            PhaseDolphinWalkingInPool if !zombie.is_eating => {
                // ref: 1915 StartWalkAnim(0) -- in_pool picks anim_swim; the
                // walk rate is derived from the _ground track (6683-6693)
                return BodyAnimation {
                    layer: "anim_swim",
                    loop_type: BodyLoop::Loop,
                    rate: if frozen { Some(0.0) } else { None },
                }
            }
            PhaseDolphinWalkingWithoutDolphin => {
                // ref: 1927 -- climbs out with anim_walk rather than swim;
                // in_pool stays true until HeightOutOfPool finishes (3264-3277)
                return BodyAnimation {
                    layer: "anim_walk",
                    loop_type: BodyLoop::Loop,
                    rate: if frozen { Some(0.0) } else { None },
                }
            }
            _ => {}
        }
    }

    // ref: UpdateZombieSnorkel (Zombie.cpp:1933-2029) -- dive, swim and the
    // surface-up-to-eat / dive-back pair.
    if zombie.zombie_type == ZombieType::ZombieSnorkel {
        use ZombiePhase::*;
        let fixed = |base: f32| if frozen { Some(0.0) } else { Some(base) };
        match zombie.zombie_phase {
            PhaseSnorkelIntoPool => {
                // ref: 1942 -- anim_jumpinpool at 16 fps
                return BodyAnimation {
                    layer: "anim_jumpinpool",
                    loop_type: BodyLoop::PlayOnceAndHold,
                    rate: fixed(16.0),
                }
            }
            PhaseSnorkelUpToEat => {
                // ref: 1994 -- anim_uptoeat at 24 fps; UpdateAnimSpeed
                // (6657-6661) applies mOriginalAnimRate for this phase
                return BodyAnimation {
                    layer: "anim_uptoeat",
                    loop_type: BodyLoop::PlayOnceAndHold,
                    rate: fixed(24.0),
                }
            }
            PhaseSnorkelDownFromEat => {
                // ref: 2003 / 2016 -- the same take plays backwards at -24
                return BodyAnimation {
                    layer: "anim_uptoeat",
                    loop_type: BodyLoop::PlayOnceAndHold,
                    rate: fixed(-24.0),
                }
            }
            PhaseSnorkelWalkingInPool if !zombie.is_eating => {
                // ref: 1962 -- anim_swim; UpdateAnimSpeed (6678-6681) keeps
                // the original 12 fps for the pool swimmer
                return BodyAnimation {
                    layer: "anim_swim",
                    loop_type: BodyLoop::Loop,
                    rate: fixed(12.0),
                }
            }
            _ => {}
        }
    }
    // ref: StartEating (6715-6745) + UpdateAnimSpeed (6663-6675)
    // ref: ZombieInitialize (599-608) + UpdateZombiePogo (1430-1456) -- the
    // pogo bounces on its anim_pogo layer at 40 fps. The C++ plays it as
    // PLAY_ONCE_AND_HOLD and restarts it at phase counter 7; the renderer
    // derives that restart from the counter. Once the stick snaps PogoBreak
    // puts the zombie back on PHASE_ZOMBIE_NORMAL, so the walk/eat layers
    // below apply again.
    if zombie.zombie_type == ZombieType::ZombiePogo && zombie.is_bouncing_pogo() {
        return BodyAnimation {
            layer: "anim_pogo",
            loop_type: BodyLoop::PlayOnceAndHold,
            rate: if frozen { Some(0.0) } else { Some(40.0) },
        };
    }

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

    // ref: ZombieInitialize (377-397) + UpdateZombiePolevaulter (1707-1795) --
    // the pole vaulter runs with its pole (`anim_run`); `anim_walk` has the
    // pole's tracks keyed to alpha 0, which is why a walking pole vaulter drew
    // an empty-handed zombie. The jump is a one-shot at 24 fps, and the
    // post-vault walk is the ordinary layer again.
    if zombie.zombie_type == ZombieType::ZombiePolevaulter {
        match zombie.zombie_phase {
            ZombiePhase::PhasePolevaulterPreVault => {
                return BodyAnimation {
                    layer: "anim_run",
                    loop_type: BodyLoop::Loop,
                    rate: if frozen { Some(0.0) } else { None },
                };
            }
            ZombiePhase::PhasePolevaulterInVault => {
                return BodyAnimation::new("anim_jump", BodyLoop::PlayOnceAndHold, 24.0);
            }
            _ => {}
        }
    }

    // ref: DropShield (7568) + UpdateZombieNewspaper (1690-1703) +
    // StartWalkAnim (6758-6761) -- with the paper torn off the zombie first
    // gasps (one shot at 8 fps), then walks/eats without the paper. The
    // eating branch above already swaps in `anim_eat_nopaper`.
    if zombie.zombie_type == ZombieType::ZombieNewspaper {
        match zombie.zombie_phase {
            ZombiePhase::PhaseNewspaperMaddening => {
                return BodyAnimation {
                    layer: "anim_gasp",
                    loop_type: BodyLoop::PlayOnceAndHold,
                    rate: if frozen { Some(0.0) } else { Some(8.0) },
                };
            }
            ZombiePhase::PhaseNewspaperMad => {
                return BodyAnimation {
                    layer: "anim_walk_nopaper",
                    loop_type: BodyLoop::Loop,
                    rate: if frozen { Some(0.0) } else { None },
                };
            }
            _ => {}
        }
    }

    // ref: ZombieInitialize (648-673) + UpdateZombieDancer (2952-3040) +
    // UpdateZombieBackupDancer (2907-2950) -- the dancer pair's phases drive
    // the moonwalk / finger-snap / arm-raise layers.
    if matches!(
        zombie.zombie_type,
        ZombieType::ZombieDancer | ZombieType::ZombieBackupDancer
    ) {
        use ZombiePhase::*;
        let rate = |base: f32| Some(if frozen { 0.0 } else { base });
        match zombie.zombie_phase {
            PhaseDancerDancingIn => {
                return BodyAnimation {
                    layer: "anim_moonwalk",
                    loop_type: BodyLoop::Loop,
                    rate: rate(24.0),
                };
            }
            PhaseDancerSnappingFingers
            | PhaseDancerSnappingFingersWithLight
            | PhaseDancerSnappingFingersHold => {
                return BodyAnimation {
                    layer: "anim_point",
                    loop_type: BodyLoop::PlayOnceAndHold,
                    rate: rate(24.0),
                };
            }
            PhaseDancerWalkToRaise
            | PhaseDancerRaiseLeft1
            | PhaseDancerRaiseRight1
            | PhaseDancerRaiseLeft2
            | PhaseDancerRaiseRight2 => {
                return BodyAnimation {
                    layer: "anim_armraise",
                    loop_type: BodyLoop::Loop,
                    rate: rate(18.0),
                };
            }
            PhaseDancerDancingLeft => {
                return BodyAnimation {
                    layer: "anim_walk",
                    loop_type: BodyLoop::Loop,
                    rate: if frozen { Some(0.0) } else { None },
                };
            }
            PhaseDancerRising => {
                return BodyAnimation {
                    layer: "anim_idle",
                    loop_type: BodyLoop::Loop,
                    rate: Some(0.0),
                };
            }
            _ => {}
        }
    }

    // ref: StartWalkAnim (6762-6765) -- swimmers play `anim_swim` while the
    // pool swallow phases keep the walk layer
    // ref: ZombieInitialize (Zombie.cpp:619-634), LandFlyer (1642-1649) and
    // UpdateZombieFlyer (1672-1680) -- the balloon zombie's real body layers
    // come from Zombie_balloon.reanim: the balloon (top/bottom/string) only
    // has frames on the `anim_idle` layer (0..=30), popping plays `anim_pop`
    // once at 24 fps (31..=58), and after the pop StartWalkAnim picks the
    // ordinary walk layer (84..=124) without the balloon. Flying used to
    // fall through to `anim_walk`, whose balloon tracks are blank, so the
    // balloon zombie was drawn without its balloon.
    if zombie.zombie_type == ZombieType::ZombieBalloon {
        match zombie.zombie_phase {
            ZombiePhase::PhaseBalloonFlying => {
                return BodyAnimation {
                    layer: "anim_idle",
                    loop_type: BodyLoop::Loop,
                    // ref: 628 -- PlayZombieReanim keeps the reanim's own rate
                    // (the definition's 12 fps); only immobilisation stops it.
                    rate: if frozen { Some(0.0) } else { Some(12.0) },
                };
            }
            ZombiePhase::PhaseBalloonPopping => {
                return BodyAnimation {
                    layer: "anim_pop",
                    loop_type: BodyLoop::PlayOnceAndHold,
                    // ref: 1648 -- anim_pop at 24 fps
                    rate: if frozen { Some(0.0) } else { Some(24.0) },
                };
            }
            _ => {}
        }
    }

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

/// Whether a dying zombie should seed its ordinary death fade once the body
/// animation has completed one loop.
///
/// // ref: UpdateDeath (Zombie.cpp:9251-9283). The zamboni's flat-tyre branch
/// runs while its `mPhaseCounter > 0` (the 280-tick wheelie); it owns the
/// explosion when the counter reaches zero and must not take the ordinary
/// `mZombieFade` path, or the car would be reaped after 100 ticks before it
/// ever explodes. A body whose fade already started (`zombie_fade >= 0`) or a
/// live/non-dying zombie never seeds it either.
pub fn zombie_seeds_death_fade(zombie: &Zombie) -> bool {
    if zombie.dead || zombie.zombie_phase != ZombiePhase::PhaseZombieDying {
        return false;
    }
    if zombie.zombie_fade >= 0 {
        return false;
    }
    if zombie.zombie_type == ZombieType::ZombieZamboni && zombie.phase_counter > 0 {
        return false;
    }
    true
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
        // ref: 362-363 -- the grave buster drops onto its grave with
        // `anim_land` (once-and-hold, 12 fps); UpdateGraveBuster then plays
        // `anim_idle` in a loop (1110).
        S::GravebusterLanding => Some(("anim_land", PlayOnceAndHold, 12.0)),
        S::GravebusterEating => Some(("anim_idle", Loop, 12.0)),
        // ref: 1758-1828 -- bite, chew, swallow. The bite plays at 24 fps
        // (1758) and the three bite states share the layer: the logic waits
        // on the track's own loop count through CHOMPER_BITE_TICKS.
        S::ChomperBiting | S::ChomperBitingGotOne | S::ChomperBitingMissed => {
            Some(("anim_bite", PlayOnceAndHold, 24.0))
        }
        S::ChomperDigesting => Some(("anim_chew", Loop, 15.0)),
        S::ChomperSwallowing => Some(("anim_swallow", PlayOnceAndHold, 12.0)),
        // ref: 1497-1537 -- the squash looks toward its target (the first
        // frame picks left/right from mTargetX < mX), crouches (anim_jumpup,
        // held through the rise), then slams down with anim_jumpdown at
        // 60 fps.
        S::SquashLook => Some((
            if plant.target_x < plant.x {
                "anim_lookleft"
            } else {
                "anim_lookright"
            },
            PlayOnceAndHold,
            24.0,
        )),
        S::SquashPreLaunch | S::SquashRising => Some(("anim_jumpup", PlayOnceAndHold, 24.0)),
        S::SquashFalling | S::SquashDoneFalling => Some(("anim_jumpdown", PlayOnceAndHold, 60.0)),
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
        // ref: 2304 -- the gold magnet yanks a coin in with anim_attract ...
        S::MagnetshroomSucking if plant.seed_type == SeedType::SeedGoldMagnet => {
            Some(("anim_attract", PlayOnceAndHold, 12.0))
        }
        // ... while the magnet-shroom itself plays anim_shooting (1861)
        S::MagnetshroomSucking => Some(("anim_shooting", PlayOnceAndHold, 12.0)),
        // ref: 2045 -- the recharging magnet sits on its flat idle ...
        S::MagnetshroomCharging if plant.seed_type == SeedType::SeedGoldMagnet => {
            Some(("anim_idle", Loop, 14.0))
        }
        // ... for the gold magnet PlayIdleAnim(14.0f) at 2295
        S::MagnetshroomCharging => Some(("anim_nonactive_idle2", Loop, 2.0)),
        // ref: 4436-4458 -- the imitater's morph waits on anim_explode (26 fps)
        S::ImitaterMorphing => Some(("anim_explode", PlayOnceAndHold, 26.0)),
        // ref: 4357 + 1646-1666 -- the umbrella leaf blocks (TRIGGERED) and
        // keeps the block animation playing into REFLECTING until it loops
        S::UmbrellaTriggered | S::UmbrellaReflecting => Some(("anim_block", PlayOnceAndHold, 22.0)),
        // ref: SpikeweedAttack (Plant.cpp:1271-1278) -- the spikes snap at
        // anim_attack at 18 fps for the 100-tick attack state
        S::SpikeweedAttacking => Some(("anim_attack", PlayOnceAndHold, 18.0)),
        _ => None,
    };
    if let Some((layer, loop_type, rate)) = state_anim {
        return BodyAnimation::new(layer, loop_type, rate);
    }

    // ref: PlantInitialize 201-217 + UpdateBlover 1612-1620 -- the blower
    // plays anim_blow once at 20 fps while its fuse runs, then settles on
    // anim_loop after DoSpecial (which sets STATE_DOINGSPECIAL).
    if plant.seed_type == SeedType::SeedBlover {
        return if plant.state == S::DoingSpecial {
            BodyAnimation::new("anim_loop", Loop, 20.0)
        } else {
            BodyAnimation::new("anim_blow", PlayOnceAndHold, 20.0)
        };
    }

    // ref: PlantInitialize 315-319 -- the waiting imitater idles at 25-30 fps
    // (the port uses the midpoint; the morph state is covered above)
    if plant.seed_type == SeedType::SeedImitater {
        return BodyAnimation::new("anim_idle", Loop, 27.0);
    }

    // ref: 320-336 -- the cherry bomb and the jalapeno play their explosion
    // track from the moment they are planted; the fuse in the logic
    // (`do_special_countdown`) decides when the blast lands.
    if plant.do_special_countdown > 0
        && matches!(
            plant.seed_type,
            SeedType::SeedCherrybomb | SeedType::SeedJalapeno
        )
    {
        return BodyAnimation::new("anim_explode", PlayOnceAndHold, 12.0);
    }

    // ref: UpdateDoomShroom (1583-1601) -- the awake doom shroom lights its
    // fuse from its own update and switches to anim_explode at 23 fps.
    if plant.do_special_countdown > 0 && plant.seed_type == SeedType::SeedDoomshroom {
        return BodyAnimation::new("anim_explode", PlayOnceAndHold, 23.0);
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

/// Which animation a lawn mower's body plays right now.
///
/// // ref: LawnMower.cpp:63-79 -- the pool cleaner starts on `anim_land`; the
/// wheeled mower starts on `anim_normal`. StartMower (390-399) sets the reanim
/// rate to 35 fps for the pool cleaner and 70 for the others; the reanim is
/// parked at rate 0 until then (LawnMowerInitialize leaves mAnimRate = 0).
/// UpdatePool (110-111 / 118-124) swaps the layer to `anim_water` on
/// submerge and back to `anim_land` on leaving the pool.
/// MowZombie (155-167) plays `anim_suck` (submerged) or `anim_landsuck`
/// (on land) as PLAY_ONCE_AND_HOLD; the pool branch falls back to `anim_water`
/// when that one-shot completes (137-140).
pub fn mower_body_animation(mower: &pvz_core::lawn_mower::LawnMower) -> BodyAnimation {
    use pvz_core::enums::{LawnMowerState, LawnMowerType};
    use pvz_core::lawn_mower::PoolCleanerAnim;
    use BodyLoop::{Loop, PlayOnceAndHold};

    // ref: 390-399 -- the pool cleaner rolls at 35 fps, the wheeled mower at 70
    let (layer, loop_type, rate) = match mower.mower_type {
        LawnMowerType::LawnmowerPool => {
            let (layer, loop_type) = match mower.pool_anim {
                PoolCleanerAnim::Land => ("anim_land", Loop),
                PoolCleanerAnim::Water => ("anim_water", Loop),
                PoolCleanerAnim::Suck => ("anim_suck", PlayOnceAndHold),
                PoolCleanerAnim::LandSuck => ("anim_landsuck", PlayOnceAndHold),
            };
            (layer, loop_type, 35.0)
        }
        LawnMowerType::LawnmowerSuperMower => ("anim_tricked", Loop, 70.0),
        // ref: LawnMowerInitialize 70-73 -- the wheeled mower is set to
        // anim_normal; the roof cleaner has no named layer (it loops its whole
        // definition, which the port's layer-based path cannot express yet).
        LawnMowerType::LawnmowerLawn => ("anim_normal", Loop, 70.0),
        LawnMowerType::LawnmowerRoof => ("anim_idle", Loop, 70.0),
    };
    // ref: LawnMowerInitialize 64 -- mAnimRate = 0 until StartMower (392/397).
    // A squished mower keeps whatever rate it had; the port only knows the
    // current state, so a squished one keeps rolling (it still moves in Update).
    let rate = match mower.mower_state {
        LawnMowerState::MowerTriggered | LawnMowerState::MowerSquished => rate,
        _ => 0.0,
    };
    BodyAnimation {
        layer,
        loop_type,
        rate: Some(rate),
    }
}

/// ref: Plant.cpp:172-179 -- the bowling wall-nut's body reanimation plays its
/// `_ground` roll track from the moment it lands (`SetFramesForLayer`, which
/// the render layer mirrors through `play_reanim("_ground", ..)`). Unlike the
/// other body animations this is not state-driven: the C++ wall-nut stays
/// NOTREADY until it first knocks a zombie into a new lane, yet still tumbles
/// the whole way, so the caller keys it off the board's bowling level. The rate
/// follows the C++ random range pinned to its midpoint (wall-nut 12-18 fps,
/// giant 6-10 fps), the same values the logic's BOWLING_ROLL_SPEED(/GIANT) use.
pub fn bowling_ground_animation(plant: &Plant) -> Option<BodyAnimation> {
    use BodyLoop::Loop;
    let rate = match plant.seed_type {
        SeedType::SeedGiantWallnut => 8.0,
        SeedType::SeedWallnut | SeedType::SeedExplodeONut => 15.0,
        _ => return None,
    };
    Some(BodyAnimation::new("_ground", Loop, rate))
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
        // ref: 4466 -- the fired cob cannon's shot plays at 12 fps
        SeedType::SeedCobcannon => Some(BodyAnimation::new("anim_shooting", PlayOnceAndHold, 12.0)),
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


/// The zen-garden layer and rate overrides for a potted plant and its flower
/// pot.
///
/// // ref: ZenGarden::PlacePottedPlant (ZenGarden.cpp:220-263): the pot plays
/// `anim_zengarden` (or `anim_waterplants` under an aquatic plant), a sprout
/// whose record is not a marigold plays `anim_idle_noflower`, and the
/// aquarium's tangle kelp / sea-shroom play `anim_idle_aquarium`. The
/// `mDrawVariation` variants route the layer through
/// ReanimatorCache::UpdateReanimationForVariation (ReanimationLawn.cpp:63-74).
/// `SetPlantAnimSpeed` (ZenGarden.cpp:2163-2215) supplies the rate the
/// garden stored on `Plant::zen_anim_rate`.
pub fn zen_garden_plant_animation(
    board: &pvz_core::board::Board,
    plant: &Plant,
    mut anim: BodyAnimation,
) -> BodyAnimation {
    use pvz_core::enums::{DrawVariation, GardenType, GameMode};
    if board.game_mode != GameMode::GamemodeChallengeZenGarden {
        return anim;
    }
    let layer = if plant.seed_type == SeedType::SeedFlowerpot {
        // ref: PlacePottedPlant 226-234 -- a pot under an aquatic plant plays
        // the water layer
        let aquatic = board.plants.iter().any(|(_, p)| {
            !p.dead
                && p.potted_plant_index >= 0
                && p.plant_col == plant.plant_col
                && p.row == plant.row
                && pvz_core::plant_table::is_aquatic(p.seed_type)
        });
        Some(if aquatic {
            "anim_waterplants"
        } else {
            "anim_zengarden"
        })
    } else if plant.potted_plant_index >= 0 {
        match board.zen.plants.get(plant.potted_plant_index as usize) {
            Some(potted) => {
                if plant.seed_type == SeedType::SeedSprout {
                    // ref: 245-251 -- a sprout without a marigold flower
                    (potted.seed_type != SeedType::SeedMarigold)
                        .then_some("anim_idle_noflower")
                } else if matches!(
                    plant.seed_type,
                    SeedType::SeedTanglekelp | SeedType::SeedSeashroom
                ) && board.zen.garden_type == GardenType::GardenAquarium
                {
                    // ref: 252-255
                    Some("anim_idle_aquarium")
                } else {
                    // ref: UpdateReanimationForVariation 63-74
                    match potted.draw_variation {
                        DrawVariation::VariationZenGarden => Some("anim_zengarden"),
                        DrawVariation::VariationZenGardenWater => Some("anim_waterplants"),
                        DrawVariation::VariationSproutNoFlower => Some("anim_idle_noflower"),
                        DrawVariation::VariationAquarium => Some("anim_idle_aquarium"),
                        _ => None,
                    }
                }
            }
            None => None,
        }
    } else {
        None
    };
    if let Some(layer) = layer {
        anim.layer = layer;
    }
    if plant.zen_anim_rate > 0.0 {
        anim.rate = Some(plant.zen_anim_rate);
    }
    anim
}

/// ref: SetPlantAnimSpeed (ZenGarden.cpp:2197-2214) -- the head
/// reanimations copy the body's rate (and time), so the garden's chocolate
/// speed applies to the pea heads too.
pub fn zen_garden_head_animation(plant: &Plant, mut anim: BodyAnimation) -> BodyAnimation {
    if plant.zen_anim_rate > 0.0 {
        anim.rate = Some(plant.zen_anim_rate);
    }
    anim
}

/// ref: ReanimatorCache::UpdateReanimationForVariation (ReanimationLawn.cpp:36-51)
/// -- the marigold petal colours by draw variation (RGB 0..=255).

/// ref: Plant::PlantInitialize (Plant.cpp:494-500) / Plant::Die (4954-4963)
/// -- the flower pot's body reanimation rate: 0 while a plant stands on it,
/// then the rate rolled when the occupant dies (RandRangeFloat(10, 15)).
/// `None` leaves the normal per-layer rate alone.
pub fn pot_animation_override(plant: &Plant) -> Option<f32> {
    if plant.seed_type != SeedType::SeedFlowerpot {
        return None;
    }
    if plant.pot_anim_frozen {
        Some(0.0)
    } else if plant.pot_anim_rate > 0.0 {
        Some(plant.pot_anim_rate)
    } else {
        None
    }
}

pub fn marigold_variation_color(variation: pvz_core::enums::DrawVariation) -> Option<[f32; 4]> {
    use pvz_core::enums::DrawVariation;
    // ref: MARIGOLD_VARIATIONS (ReanimationLawn.cpp:36-48)
    const MARIGOLD_VARIATIONS: [[u8; 3]; 11] = [
        [255, 255, 255],
        [230, 30, 195],
        [250, 125, 5],
        [255, 145, 215],
        [160, 255, 245],
        [230, 30, 30],
        [5, 130, 255],
        [195, 55, 235],
        [235, 210, 255],
        [255, 245, 55],
        [180, 255, 105],
    ];
    let index = variation as i32 - DrawVariation::VariationMarigoldWhite as i32;
    if !(0..MARIGOLD_VARIATIONS.len() as i32).contains(&index) {
        return None;
    }
    let [r, g, b] = MARIGOLD_VARIATIONS[index as usize];
    Some([r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, 1.0])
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
// Damage visuals (the cracked armour, the lost limbs)
// =====================================================================

/// The render-group edits and image overrides a zombie needs this tick.
///
/// // ref: the C++ writes these the moment a hit lands -- `TakeHelmDamage`
/// (Zombie.cpp:7738-7799), `TakeShieldDamage` (7627-7661), `DropHelm`
/// (7666-7715), `SetupReanimForLostArm` (3695-3818) and
/// `SetupReanimForLostHead` (3502-3507). The port has no per-entity view state
/// to keep, and a `zombie:{slot}` reanimation instance is reused across levels,
/// so the current look is recomputed from the logic fields every frame: the
/// same end state, and a fresh zombie can never inherit a dead one's damage.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ZombieDamageVisuals {
    /// Track prefixes to hide this frame.
    pub hidden: Vec<&'static str>,
    /// Track prefixes to show again this frame.
    pub shown: Vec<&'static str>,
    /// `(track name, image id)` overrides, applied after the group edits.
    pub overrides: Vec<(&'static str, &'static str)>,
}

/// Every image id `zombie_damage_visuals` can ask for, so the asset layer can
/// resolve them before the frame is built. An override whose image is missing
/// would draw nothing at all (the track's own art is replaced, not added), so
/// the app only writes an override it actually resolved.
pub const ZOMBIE_DAMAGE_IMAGES: [&str; 32] = [
    // the traffic cone, the pail, the hard hat, the football helmet
    "IMAGE_REANIM_ZOMBIE_CONE2",
    "IMAGE_REANIM_ZOMBIE_CONE3",
    "IMAGE_REANIM_ZOMBIE_BUCKET2",
    "IMAGE_REANIM_ZOMBIE_BUCKET3",
    "IMAGE_REANIM_ZOMBIE_DIGGER_HARDHAT2",
    "IMAGE_REANIM_ZOMBIE_DIGGER_HARDHAT3",
    "IMAGE_REANIM_ZOMBIE_FOOTBALL_HELMET2",
    "IMAGE_REANIM_ZOMBIE_FOOTBALL_HELMET3",
    // the screen door, the newspaper, the ladder
    "IMAGE_REANIM_ZOMBIE_SCREENDOOR2",
    "IMAGE_REANIM_ZOMBIE_SCREENDOOR3",
    "IMAGE_REANIM_ZOMBIE_PAPER_PAPER2",
    "IMAGE_REANIM_ZOMBIE_PAPER_PAPER3",
    "IMAGE_REANIM_ZOMBIE_LADDER_1_DAMAGE1",
    "IMAGE_REANIM_ZOMBIE_LADDER_1_DAMAGE2",
    // the lost-arm stumps
    "IMAGE_REANIM_ZOMBIE_OUTERARM_UPPER2",
    "IMAGE_REANIM_ZOMBIE_FOOTBALL_LEFTARM_UPPER2",
    "IMAGE_REANIM_ZOMBIE_PAPER_LEFTARM_UPPER2",
    "IMAGE_REANIM_ZOMBIE_POLEVAULTER_OUTERARM_UPPER2",
    "IMAGE_REANIM_ZOMBIE_DISCO_OUTERARM_UPPER2",
    "IMAGE_REANIM_ZOMBIE_BACKUP_OUTERARM_UPPER2",
    "IMAGE_REANIM_ZOMBIE_IMP_ARM1_BONE",
    // ref: SetupReanimForLostArm (3771-3778) -- the snorkel and dolphin rider
    // have their own upper-arm stub tracks
    "IMAGE_REANIM_ZOMBIE_SNORKLE_OUTERARM_UPPER2",
    "IMAGE_REANIM_ZOMBIE_DOLPHINRIDER_OUTERARM_UPPER2",
    // ref: SetupReanimForLostArm (3779-3784) -- the pogo's own arm stub and
    // the damaged stick + gripping hands
    "IMAGE_REANIM_ZOMBIE_POGO_OUTERARM_UPPER2",
    "IMAGE_REANIM_ZOMBIE_POGO_STICKHANDS2",
    "IMAGE_REANIM_ZOMBIE_POGO_STICKDAMAGE2",
    "IMAGE_REANIM_ZOMBIE_POGO_STICK2DAMAGE2",
    // ref: UpdateZombieNewspaper (1702) -- the paper-less zombie's mad head
    "IMAGE_REANIM_ZOMBIE_PAPER_MADHEAD",
    // ref: TakeBodyDamage (7845-7868) -- the zamboni's dented body art
    "IMAGE_REANIM_ZOMBIE_ZAMBONI_1_DAMAGE1",
    "IMAGE_REANIM_ZOMBIE_ZAMBONI_2_DAMAGE1",
    "IMAGE_REANIM_ZOMBIE_ZAMBONI_1_DAMAGE2",
    "IMAGE_REANIM_ZOMBIE_ZAMBONI_2_DAMAGE2",
];

/// The damaged-armour / lost-limb look of one zombie.
pub fn zombie_damage_visuals(zombie: &Zombie) -> ZombieDamageVisuals {
    let mut out = ZombieDamageVisuals::default();

    // ref: TakeHelmDamage (7738-7799) -- the accessory's cracked stages. The
    // map is keyed by the helm the zombie *still* wears: once it drops, the
    // group is hidden (DropHelm) and there is nothing left to dent.
    let helm = match zombie.helm_type {
        HelmType::HelmtypeTrafficCone => Some((
            "anim_cone",
            "IMAGE_REANIM_ZOMBIE_CONE2",
            "IMAGE_REANIM_ZOMBIE_CONE3",
        )),
        HelmType::HelmtypePail => Some((
            "anim_bucket",
            "IMAGE_REANIM_ZOMBIE_BUCKET2",
            "IMAGE_REANIM_ZOMBIE_BUCKET3",
        )),
        HelmType::HelmtypeDigger => Some((
            "Zombie_digger_hardhat",
            "IMAGE_REANIM_ZOMBIE_DIGGER_HARDHAT2",
            "IMAGE_REANIM_ZOMBIE_DIGGER_HARDHAT3",
        )),
        HelmType::HelmtypeFootball => Some((
            "zombie_football_helmet",
            "IMAGE_REANIM_ZOMBIE_FOOTBALL_HELMET2",
            "IMAGE_REANIM_ZOMBIE_FOOTBALL_HELMET3",
        )),
        // the wall-nut / tall-nut helmets live on a second "special head"
        // reanimation the port does not model
        _ => None,
    };
    if let Some((track, stage1, stage2)) = helm {
        match zombie.helm_damage_index() {
            1 => out.overrides.push((track, stage1)),
            2 => out.overrides.push((track, stage2)),
            _ => {}
        }
    }

    // ref: TakeShieldDamage (7627-7661) -- the same for the held shield
    let shield = match zombie.shield_type {
        ShieldType::ShieldtypeDoor => Some((
            "anim_screendoor",
            "IMAGE_REANIM_ZOMBIE_SCREENDOOR2",
            "IMAGE_REANIM_ZOMBIE_SCREENDOOR3",
        )),
        ShieldType::ShieldtypeNewspaper => Some((
            "Zombie_paper_paper",
            "IMAGE_REANIM_ZOMBIE_PAPER_PAPER2",
            "IMAGE_REANIM_ZOMBIE_PAPER_PAPER3",
        )),
        ShieldType::ShieldtypeLadder => Some((
            "Zombie_ladder_1",
            "IMAGE_REANIM_ZOMBIE_LADDER_1_DAMAGE1",
            "IMAGE_REANIM_ZOMBIE_LADDER_1_DAMAGE2",
        )),
        _ => None,
    };
    if let Some((track, stage1, stage2)) = shield {
        match zombie.shield_damage_index() {
            1 => out.overrides.push((track, stage1)),
            2 => out.overrides.push((track, stage2)),
            _ => {}
        }
    }

    // ref: TakeBodyDamage (Zombie.cpp:7845-7868) -- the zamboni's damaged
    // sprites: a flat-tyred car always shows the damage2 art, otherwise the
    // stage follows body_damage_index (1 -> damage1, 2 -> damage2).
    if zombie.zombie_type == ZombieType::ZombieZamboni {
        let stage = if zombie.flat_tires {
            2
        } else {
            zombie.body_damage_index()
        };
        let (one, two) = match stage {
            1 => (
                "IMAGE_REANIM_ZOMBIE_ZAMBONI_1_DAMAGE1",
                "IMAGE_REANIM_ZOMBIE_ZAMBONI_2_DAMAGE1",
            ),
            2 => (
                "IMAGE_REANIM_ZOMBIE_ZAMBONI_1_DAMAGE2",
                "IMAGE_REANIM_ZOMBIE_ZAMBONI_2_DAMAGE2",
            ),
            _ => ("", ""),
        };
        if !one.is_empty() {
            out.overrides.push(("Zombie_zamboni_1", one));
            out.overrides.push(("Zombie_zamboni_2", two));
        }
    }

    // ref: UpdateZombieNewspaper (1702) -- once the paper is gone the shocked
    // head art replaces the ordinary head.
    if zombie.zombie_type == ZombieType::ZombieNewspaper
        && zombie.zombie_phase == ZombiePhase::PhaseNewspaperMad
    {
        out.overrides
            .push(("anim_head1", "IMAGE_REANIM_ZOMBIE_PAPER_MADHEAD"));
    }

    // ref: DropHelm (7666-7715) -- once the accessory drops, its group is
    // hidden and the hair underneath comes back
    let dropped_accessory = match zombie.zombie_type {
        ZombieType::ZombieTrafficCone => Some("anim_cone"),
        ZombieType::ZombiePail => Some("anim_bucket"),
        ZombieType::ZombieFootball => Some("zombie_football_helmet"),
        ZombieType::ZombieDigger => Some("Zombie_digger_hardhat"),
        _ => None,
    };
    if let Some(accessory) = dropped_accessory {
        if zombie.helm_type == HelmType::HelmtypeNone {
            out.hidden.push(accessory);
            // a headless zombie has no hair to show // ref: 3505
            if zombie.has_head {
                out.shown.push("anim_hair");
            }
        }
    }

    // ref: DiggerLoseAxe (Zombie.cpp:2707-2709) -- ReanimShowTrack hides the
    // lost pickaxe and its dirt on the body reanimation.
    if zombie.zombie_type == ZombieType::ZombieDigger && !zombie.has_object {
        out.hidden
            .extend(["Zombie_digger_pickaxe", "Zombie_digger_dirt"]);
    }

    // ref: SetupReanimForLostHead (3502-3507) -- a headless zombie draws no
    // head, hair or tongue
    if !zombie.has_head {
        out.hidden.extend(["anim_head", "anim_hair", "anim_tongue"]);
        // ref: DropHead (Zombie.cpp:3566-3571) -- the balloon zombie's
        // propeller hat hangs off the head; it disappears with it.
        if zombie.zombie_type == ZombieType::ZombieBalloon {
            out.hidden.extend(["anim_hat", "hat"]);
        }
    }

    // ref: SetupReanimForLostArm (3695-3818) -- the lower arm is hidden and the
    // upper arm switches to its stump art
    if !zombie.has_arm {
        use ZombieType as Z;
        let (lower, upper, image): (&[&'static str], &'static str, &'static str) =
            match zombie.zombie_type {
                Z::ZombieFootball => (
                    &["Zombie_football_leftarm_lower", "Zombie_football_leftarm_hand"],
                    "Zombie_football_leftarm_upper",
                    "IMAGE_REANIM_ZOMBIE_FOOTBALL_LEFTARM_UPPER2",
                ),
                Z::ZombieNewspaper => (
                    &["Zombie_paper_hands", "Zombie_paper_leftarm_lower"],
                    "Zombie_paper_leftarm_upper",
                    "IMAGE_REANIM_ZOMBIE_PAPER_LEFTARM_UPPER2",
                ),
                Z::ZombiePolevaulter => (
                    &["Zombie_polevaulter_outerarm_lower", "Zombie_outerarm_hand"],
                    "Zombie_polevaulter_outerarm_upper",
                    "IMAGE_REANIM_ZOMBIE_POLEVAULTER_OUTERARM_UPPER2",
                ),
                Z::ZombieBalloon => (
                    &["Zombie_outerarm_lower", "Zombie_outerarm_hand"],
                    "Zombie_outerarm_upper",
                    "IMAGE_REANIM_ZOMBIE_BALLOON_OUTERARM_UPPER2",
                ),
                Z::ZombieDigger => (
                    &["Zombie_outerarm_lower", "Zombie_outerarm_hand"],
                    "Zombie_digger_outerarm_upper",
                    "IMAGE_REANIM_ZOMBIE_DIGGER_OUTERARM_UPPER2",
                ),
                Z::ZombieDancer => (
                    &["Zombie_disco_outerarm_lower", "Zombie_disco_outerhand_point"],
                    "Zombie_disco_outerarm_upper",
                    "IMAGE_REANIM_ZOMBIE_DISCO_OUTERARM_UPPER2",
                ),
                Z::ZombieBackupDancer => (
                    &["Zombie_disco_outerarm_lower", "Zombie_disco_outerhand"],
                    "Zombie_disco_outerarm_upper",
                    "IMAGE_REANIM_ZOMBIE_BACKUP_OUTERARM_UPPER2",
                ),
                Z::ZombieImp => (
                    &["Zombie_outerarm_lower", "Zombie_outerarm_hand"],
                    "Zombie_imp_outerarm_upper",
                    "IMAGE_REANIM_ZOMBIE_IMP_ARM1_BONE",
                ),
                Z::ZombieSnorkel => (
                    &["Zombie_outerarm_lower", "Zombie_outerarm_hand"],
                    "Zombie_snorkle_outerarm_upper",
                    "IMAGE_REANIM_ZOMBIE_SNORKLE_OUTERARM_UPPER2",
                ),
                Z::ZombieDolphinRider => (
                    &["Zombie_outerarm_lower", "Zombie_outerarm_hand"],
                    "Zombie_dolphinrider_outerarm_upper",
                    "IMAGE_REANIM_ZOMBIE_DOLPHINRIDER_OUTERARM_UPPER2",
                ),
                Z::ZombiePogo => (
                    &["Zombie_outerarm_lower", "Zombie_outerarm_hand"],
                    "Zombie_outerarm_upper",
                    "IMAGE_REANIM_ZOMBIE_POGO_OUTERARM_UPPER2",
                ),
                _ => (
                    &["Zombie_outerarm_lower", "Zombie_outerarm_hand"],
                    "Zombie_outerarm_upper",
                    "IMAGE_REANIM_ZOMBIE_OUTERARM_UPPER2",
                ),
            };
        out.hidden.extend(lower);
        out.overrides.push((upper, image));
        // ref: SetupReanimForLostArm (3782-3784) -- the pogo's gripping hands
        // and both stick cels switch to their damaged art as well
        if zombie.zombie_type == ZombieType::ZombiePogo {
            out.overrides.extend([
                (
                    "Zombie_pogo_stickhands",
                    "IMAGE_REANIM_ZOMBIE_POGO_STICKHANDS2",
                ),
                (
                    "Zombie_pogo_stick",
                    "IMAGE_REANIM_ZOMBIE_POGO_STICKDAMAGE2",
                ),
                (
                    "Zombie_pogo_stick2",
                    "IMAGE_REANIM_ZOMBIE_POGO_STICK2DAMAGE2",
                ),
            ]);
        }
    }

    out
}

/// Every image id the plant-layer overrides can ask for: the nut-wall
/// damage art and the zen garden flower pot's dark top
/// (IMAGE_REANIM_POT_TOP_DARK, ZenGarden.cpp:716).
pub const PLANT_DAMAGE_IMAGES: [&str; 5] = [
    "IMAGE_REANIM_WALLNUT_CRACKED1",
    "IMAGE_REANIM_WALLNUT_CRACKED2",
    "IMAGE_REANIM_TALLNUT_CRACKED1",
    "IMAGE_REANIM_TALLNUT_CRACKED2",
    "IMAGE_REANIM_POT_TOP_DARK",
];

/// The track a nut wall's damage art replaces, or `None` for every other
/// plant. // ref: Plant::AnimateNuts (3098-3110) -- the wall-nut cracks on its
/// face track, the tall-nut on its idle track.
pub fn plant_damage_track(seed_type: SeedType) -> Option<&'static str> {
    match seed_type {
        SeedType::SeedWallnut => Some("anim_face"),
        SeedType::SeedTallnut => Some("anim_idle"),
        _ => None,
    }
}

/// The cracked look of a nut wall. // ref: Plant::AnimateNuts (3090-3145)
pub fn plant_damage_visuals(plant: &Plant) -> Option<(&'static str, &'static str)> {
    let track = plant_damage_track(plant.seed_type)?;
    let (cracked1, cracked2) = match plant.seed_type {
        SeedType::SeedWallnut => (
            "IMAGE_REANIM_WALLNUT_CRACKED1",
            "IMAGE_REANIM_WALLNUT_CRACKED2",
        ),
        SeedType::SeedTallnut => (
            "IMAGE_REANIM_TALLNUT_CRACKED1",
            "IMAGE_REANIM_TALLNUT_CRACKED2",
        ),
        _ => return None,
    };
    if plant.plant_max_health <= 0 {
        return None;
    }
    if plant.plant_health < plant.plant_max_health / 3 {
        Some((track, cracked2))
    } else if plant.plant_health < plant.plant_max_health * 2 / 3 {
        Some((track, cracked1))
    } else {
        None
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

    // ref: 2685-2693 -- a highlighted plant (the hover / tool target) draws a
    // white additive pass: alpha 196, or 92 for the imitater
    if plant.highlighted {
        let alpha = if plant.imitater_type == SeedType::SeedImitater {
            92.0 / 255.0
        } else {
            196.0 / 255.0
        };
        out.extra_additive = [1.0, 1.0, 1.0, alpha];
        out.enable_extra_additive = true;
    } else if plant.eaten_flash_countdown > 0 {
        // ref: 2700-2705 -- a bitten plant flashes white for a moment; the
        // imitater's flash is clamped to 128
        let cap = if plant.imitater_type == SeedType::SeedImitater {
            128
        } else {
            255
        };
        let grayness = (plant.eaten_flash_countdown * 3).clamp(0, cap) as f32 / 255.0;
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
            related_zombie_id: 0,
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
            phase_counter: 0,
            flat_tires: false,
            zamboni_wheelie2: false,
            groan_counter: 0,
            variant: false,
            summon_counter: 0,
            follower_zombie_id: [0; 4],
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
    fn a_bouncing_pogo_plays_the_pogo_layer() {
        // ref: ZombieInitialize (599-608) + UpdateZombiePogo (1451-1456)
        let mut z = zombie(ZombieType::ZombiePogo);
        z.zombie_phase = ZombiePhase::PhasePogoBouncing;
        let anim = zombie_body_animation(&z);
        assert_eq!(anim.layer, "anim_pogo");
        assert_eq!(anim.loop_type, BodyLoop::PlayOnceAndHold);
        assert_eq!(anim.rate, Some(40.0));

        // every bounce phase through the forward bounce plays the same take
        z.zombie_phase = ZombiePhase::PhasePogoForwardBounce7;
        assert_eq!(zombie_body_animation(&z).layer, "anim_pogo");

        // once the stick snaps, PogoBreak sets PHASE_ZOMBIE_NORMAL and the
        // ordinary walk layer applies again
        z.zombie_phase = ZombiePhase::PhaseZombieNormal;
        assert_eq!(zombie_body_animation(&z).layer, "anim_walk");
    }

    #[test]
    fn an_armless_pogo_swaps_its_stick_and_arm_art() {
        // ref: SetupReanimForLostArm (Zombie.cpp:3779-3784)
        let mut z = zombie(ZombieType::ZombiePogo);
        z.has_arm = false;
        let visuals = zombie_damage_visuals(&z);
        assert!(visuals
            .overrides
            .contains(&("Zombie_outerarm_upper", "IMAGE_REANIM_ZOMBIE_POGO_OUTERARM_UPPER2")));
        assert!(visuals.overrides.contains(&(
            "Zombie_pogo_stickhands",
            "IMAGE_REANIM_ZOMBIE_POGO_STICKHANDS2"
        )));
        assert!(visuals
            .overrides
            .contains(&("Zombie_pogo_stick", "IMAGE_REANIM_ZOMBIE_POGO_STICKDAMAGE2")));
        assert!(visuals
            .overrides
            .contains(&("Zombie_pogo_stick2", "IMAGE_REANIM_ZOMBIE_POGO_STICK2DAMAGE2")));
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
    fn the_pole_vaulter_runs_with_its_pole_then_jumps() {
        // ref: ZombieInitialize 377-397 -- the carried-pole loop is anim_run
        let mut z = zombie(ZombieType::ZombiePolevaulter);
        z.zombie_phase = ZombiePhase::PhasePolevaulterPreVault;
        let anim = zombie_body_animation(&z);
        assert_eq!(anim.layer, "anim_run");
        assert_eq!(anim.loop_type, BodyLoop::Loop);

        // ref: UpdateZombiePolevaulter 1725-1726 -- the jump plays once at 24
        z.zombie_phase = ZombiePhase::PhasePolevaulterInVault;
        let anim = zombie_body_animation(&z);
        assert_eq!(anim.layer, "anim_jump");
        assert_eq!(anim.loop_type, BodyLoop::PlayOnceAndHold);
        assert_eq!(anim.rate, Some(24.0));

        // ref: 1785 -- StartWalkAnim(0) puts the ordinary walk back
        z.zombie_phase = ZombiePhase::PhasePolevaulterPostVault;
        assert_eq!(zombie_body_animation(&z).layer, "anim_walk");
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
    fn a_balloon_zombie_flies_with_its_balloon_then_walks_without_it() {
        // ref: ZombieInitialize 619-634 -- flying plays anim_idle, the only
        // layer whose balloon tracks (frames 0..=30) are not blank
        let mut z = zombie(ZombieType::ZombieBalloon);
        z.zombie_phase = ZombiePhase::PhaseBalloonFlying;
        let anim = zombie_body_animation(&z);
        assert_eq!(anim.layer, "anim_idle");
        assert_eq!(anim.loop_type, BodyLoop::Loop);
        assert_eq!(anim.rate, Some(12.0));

        // ref: LandFlyer 1648 -- the balloon pop is a 24 fps one-shot
        z.zombie_phase = ZombiePhase::PhaseBalloonPopping;
        let anim = zombie_body_animation(&z);
        assert_eq!(anim.layer, "anim_pop");
        assert_eq!(anim.loop_type, BodyLoop::PlayOnceAndHold);
        assert_eq!(anim.rate, Some(24.0));

        // ref: UpdateZombieFlyer 1672-1680 + StartWalkAnim -- after the pop
        // it walks without the balloon (the type stays ZombieBalloon)
        z.zombie_phase = ZombiePhase::PhaseBalloonWalking;
        let anim = zombie_body_animation(&z);
        assert_eq!(anim.layer, "anim_walk");
        assert_eq!(anim.loop_type, BodyLoop::Loop);

        // the balloon zombie landed still eats with its slow 20 fps layer
        z.is_eating = true;
        assert_eq!(zombie_body_animation(&z).layer, "anim_eat");
        assert_eq!(zombie_body_animation(&z).rate, Some(20.0));
    }

    #[test]
    fn a_balloon_zombie_loses_its_hat_and_uses_its_stump_art() {
        // ref: DropHead 3566-3571 -- the hat track hides when the head is gone
        let mut z = zombie(ZombieType::ZombieBalloon);
        z.has_head = false;
        let visuals = zombie_damage_visuals(&z);
        assert!(visuals.hidden.contains(&"hat"));
        assert!(visuals.hidden.contains(&"anim_hat"));

        // ref: SetupReanimForLostArm 3751-3753 -- balloon stump art
        let mut z = zombie(ZombieType::ZombieBalloon);
        z.has_arm = false;
        let visuals = zombie_damage_visuals(&z);
        assert!(visuals.overrides.contains(&(
            "Zombie_outerarm_upper",
            "IMAGE_REANIM_ZOMBIE_BALLOON_OUTERARM_UPPER2"
        )));
    }

    #[test]
    fn a_jack_in_the_box_pops_its_box_before_exploding() {
        // ref: UpdateZombieJackInTheBox (Zombie.cpp:2038-2042) -- entering
        // the popping phase plays anim_pop once-and-hold at 28 fps
        let mut z = zombie(ZombieType::ZombieJackInTheBox);
        z.zombie_phase = ZombiePhase::PhaseJackInTheBoxPopping;
        let anim = zombie_body_animation(&z);
        assert_eq!(anim.layer, "anim_pop");
        assert_eq!(anim.loop_type, BodyLoop::PlayOnceAndHold);
        assert_eq!(anim.rate, Some(28.0));

        // ref: the running phase still uses the ordinary walk layer
        z.zombie_phase = ZombiePhase::PhaseJackInTheBoxRunning;
        let anim = zombie_body_animation(&z);
        assert_eq!(anim.layer, "anim_walk");
        assert_eq!(anim.loop_type, BodyLoop::Loop);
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
    fn a_newspaper_zombie_gasps_then_walks_without_the_paper() {
        // ref: DropShield (7568) plays anim_gasp once-and-hold at 8 fps
        let mut z = zombie(ZombieType::ZombieNewspaper);
        z.zombie_phase = ZombiePhase::PhaseNewspaperMaddening;
        let gasp = zombie_body_animation(&z);
        assert_eq!(gasp.layer, "anim_gasp");
        assert_eq!(gasp.loop_type, BodyLoop::PlayOnceAndHold);
        assert_eq!(gasp.rate, Some(8.0));

        // ref: StartWalkAnim (6758-6761) -- the paper-less walk layer
        z.zombie_phase = ZombiePhase::PhaseNewspaperMad;
        let walk = zombie_body_animation(&z);
        assert_eq!(walk.layer, "anim_walk_nopaper");
        assert_eq!(walk.loop_type, BodyLoop::Loop);

        // ref: UpdateZombieNewspaper (1702) -- the mad head art
        let visuals = zombie_damage_visuals(&z);
        assert!(visuals
            .overrides
            .contains(&("anim_head1", "IMAGE_REANIM_ZOMBIE_PAPER_MADHEAD")));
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
    fn a_burned_zombie_keeps_its_layer_frozen_black() {
        // ref: 8705-8723 + 5677-5682 -- PHASE_ZOMBIE_BURNED calls
        // SetAnimRate(0) on the current body animation and paints it black;
        // it does not switch to the death layer.
        let mut z = zombie(ZombieType::ZombieNormal);
        z.zombie_phase = ZombiePhase::PhaseZombieBurned;
        let anim = zombie_body_animation(&z);
        assert_eq!(anim.layer, "anim_walk");
        assert_eq!(anim.rate, Some(0.0), "the burned body is frozen");
        let color = zombie_color(&z);
        assert_eq!(color.color, [0.0, 0.0, 0.0, 1.0]);
        // ... and the death layer stays the dying body's business
        z.zombie_phase = ZombiePhase::PhaseZombieDying;
        assert_eq!(zombie_body_animation(&z).layer, "anim_death");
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
    fn a_bowling_wallnut_plays_the_ground_roll() {
        // ref: Plant.cpp:172-179 -- on a bowling board the wall-nut family
        // plays its `_ground` roll track (keyed off the board by the caller).
        let wallnut = plant(SeedType::SeedWallnut);
        let anim = bowling_ground_animation(&wallnut).expect("a wall-nut bowls");
        assert_eq!(anim.layer, "_ground");
        assert_eq!(anim.rate, Some(15.0));
        let giant = plant(SeedType::SeedGiantWallnut);
        assert_eq!(
            bowling_ground_animation(&giant).unwrap().rate,
            Some(8.0),
            "the giant tumbles at its slower rate"
        );
        // a non-bowling plant has no roll track to play
        assert_eq!(bowling_ground_animation(&plant(SeedType::SeedSunflower)), None);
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
        // ref: Plant.cpp:169-170 (a new plant starts on anim_idle) and
        // 1154-1164 (rise, then armed)
        let mut p = plant(SeedType::SeedPotatomine);
        p.state = PlantState::Notready;
        assert_eq!(plant_body_animation(&p).layer, "anim_idle");
        p.state = PlantState::PotatoRising;
        assert_eq!(plant_body_animation(&p).layer, "anim_rise");
        assert_eq!(plant_body_animation(&p).rate, Some(18.0));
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
    fn a_squash_looks_jumps_and_slams() {
        // ref: UpdateSquash (Plant.cpp:1497-1537) -- lookleft/lookright,
        // anim_jumpup held through the rise, anim_jumpdown at 60 fps.
        let mut p = plant(SeedType::SeedSquash);
        p.x = 200;
        p.target_x = 150;
        p.state = PlantState::SquashLook;
        assert_eq!(plant_body_animation(&p).layer, "anim_lookleft");
        p.target_x = 250;
        assert_eq!(plant_body_animation(&p).layer, "anim_lookright");
        assert_eq!(plant_body_animation(&p).rate, Some(24.0));
        p.state = PlantState::SquashPreLaunch;
        assert_eq!(plant_body_animation(&p).layer, "anim_jumpup");
        p.state = PlantState::SquashRising;
        assert_eq!(plant_body_animation(&p).layer, "anim_jumpup");
        p.state = PlantState::SquashFalling;
        let falling = plant_body_animation(&p);
        assert_eq!(falling.layer, "anim_jumpdown");
        assert_eq!(falling.rate, Some(60.0));
        p.state = PlantState::SquashDoneFalling;
        assert_eq!(plant_body_animation(&p).layer, "anim_jumpdown");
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

        // ref: 1861 -- the magnet-shroom's suck is anim_shooting; anim_attract
        // belongs to the gold magnet (2304)
        let mut p = plant(SeedType::SeedMagnetshroom);
        p.state = PlantState::MagnetshroomSucking;
        assert_eq!(plant_body_animation(&p).layer, "anim_shooting");
        let mut gold = plant(SeedType::SeedGoldMagnet);
        gold.state = PlantState::MagnetshroomSucking;
        assert_eq!(plant_body_animation(&gold).layer, "anim_attract");
        gold.state = PlantState::MagnetshroomCharging;
        let gold_charge = plant_body_animation(&gold);
        assert_eq!(gold_charge.layer, "anim_idle");
        assert_eq!(gold_charge.rate, Some(14.0));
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

    // ==================================================================
    // Damage visuals
    // ==================================================================

    #[test]
    fn a_cone_dents_in_two_stages() {
        // ref: TakeHelmDamage 7742-7749 + GetHelmDamageIndex 5797-5810 --
        // 370 health changes art below 246 and below 123.
        use pvz_core::enums::HelmType;
        let mut z = zombie(ZombieType::ZombieTrafficCone);
        z.helm_type = HelmType::HelmtypeTrafficCone;
        z.helm_health = 370;
        z.helm_max_health = 370;
        assert!(zombie_damage_visuals(&z).overrides.is_empty());

        z.helm_health = 245;
        assert_eq!(
            zombie_damage_visuals(&z).overrides,
            vec![("anim_cone", "IMAGE_REANIM_ZOMBIE_CONE2")]
        );
        z.helm_health = 122;
        assert_eq!(
            zombie_damage_visuals(&z).overrides,
            vec![("anim_cone", "IMAGE_REANIM_ZOMBIE_CONE3")]
        );

        // a pail dents the same way
        let mut pail = zombie(ZombieType::ZombiePail);
        pail.helm_type = HelmType::HelmtypePail;
        pail.helm_health = 1100;
        pail.helm_max_health = 1100;
        pail.helm_health = 500;
        assert_eq!(
            zombie_damage_visuals(&pail).overrides,
            vec![("anim_bucket", "IMAGE_REANIM_ZOMBIE_BUCKET2")]
        );
    }

    #[test]
    fn a_dropped_helm_dents_nothing() {
        // ref: DropHelm 7714 -- mHelmType goes to NONE, so the accessory is
        // gone and the damage art has nothing to replace
        use pvz_core::enums::HelmType;
        let mut z = zombie(ZombieType::ZombieTrafficCone);
        z.helm_type = HelmType::HelmtypeNone;
        z.helm_health = 0;
        z.helm_max_health = 370;
        let visuals = zombie_damage_visuals(&z);
        assert!(visuals.overrides.is_empty());
        // the accessory is hidden and the hair comes back // ref: 7679-7680
        assert!(visuals.hidden.contains(&"anim_cone"));
        assert!(visuals.shown.contains(&"anim_hair"));
    }

    #[test]
    fn a_lost_head_hides_the_head_tracks_and_a_lost_arm_the_lower_arm() {
        // ref: SetupReanimForLostHead 3502-3507 + SetupReanimForLostArm
        // 3719-3723 (the default arm)
        let mut z = zombie(ZombieType::ZombieNormal);
        z.has_head = false;
        let visuals = zombie_damage_visuals(&z);
        assert!(visuals.hidden.contains(&"anim_head"));
        assert!(visuals.hidden.contains(&"anim_hair"));
        assert!(visuals.hidden.contains(&"anim_tongue"));

        let mut z = zombie(ZombieType::ZombieNormal);
        z.has_arm = false;
        let visuals = zombie_damage_visuals(&z);
        assert!(visuals.hidden.contains(&"Zombie_outerarm_lower"));
        assert!(visuals.hidden.contains(&"Zombie_outerarm_hand"));
        assert_eq!(
            visuals.overrides,
            vec![("Zombie_outerarm_upper", "IMAGE_REANIM_ZOMBIE_OUTERARM_UPPER2")]
        );
    }

    #[test]
    fn a_wall_nut_cracks_at_two_thirds_and_one_third() {
        // ref: Plant::AnimateNuts 3120-3140
        let mut nut = plant(SeedType::SeedWallnut);
        nut.plant_health = 4000;
        nut.plant_max_health = 4000;
        assert_eq!(plant_damage_visuals(&nut), None);
        nut.plant_health = 2665; // 4000 * 2 / 3 truncates to 2666
        assert_eq!(
            plant_damage_visuals(&nut),
            Some(("anim_face", "IMAGE_REANIM_WALLNUT_CRACKED1"))
        );
        nut.plant_health = 1332; // 4000 / 3 truncates to 1333
        assert_eq!(
            plant_damage_visuals(&nut),
            Some(("anim_face", "IMAGE_REANIM_WALLNUT_CRACKED2"))
        );
        // the tall-nut cracks on its idle track instead
        let mut tall = plant(SeedType::SeedTallnut);
        tall.plant_health = 1000;
        tall.plant_max_health = 8000;
        assert_eq!(
            plant_damage_visuals(&tall),
            Some(("anim_idle", "IMAGE_REANIM_TALLNUT_CRACKED2"))
        );
    }

    #[test]
    fn a_cherry_bomb_plays_its_fuse_animation() {
        // ref: PlantInitialize 320-333 -- SetFramesForLayer("anim_explode")
        let mut bomb = plant(SeedType::SeedCherrybomb);
        bomb.do_special_countdown = 100;
        assert_eq!(plant_body_animation(&bomb).layer, "anim_explode");
        bomb.do_special_countdown = 0;
        assert_eq!(plant_body_animation(&bomb).layer, "anim_idle");
    }

    #[test]
    fn a_doom_shroom_plays_its_explosion_animation_at_23_fps() {
        // ref: UpdateDoomShroom (Plant.cpp:1594-1596) -- SetFramesForLayer
        // ("anim_explode"), rate 23, REANIM_PLAY_ONCE_AND_HOLD.
        let mut doom = plant(SeedType::SeedDoomshroom);
        assert_eq!(plant_body_animation(&doom).layer, "anim_idle");
        doom.do_special_countdown = 100;
        let anim = plant_body_animation(&doom);
        assert_eq!(anim.layer, "anim_explode");
        assert_eq!(anim.rate, Some(23.0));
        assert_eq!(anim.loop_type, BodyLoop::PlayOnceAndHold);
    }

    #[test]
    fn the_dancer_pair_plays_its_dance_layers() {
        use pvz_core::enums::ZombiePhase as P;
        let mut z = zombie(ZombieType::ZombieDancer);
        z.zombie_phase = P::PhaseDancerDancingIn;
        assert_eq!(zombie_body_animation(&z).layer, "anim_moonwalk");
        z.zombie_phase = P::PhaseDancerSnappingFingers;
        let snap = zombie_body_animation(&z);
        assert_eq!(snap.layer, "anim_point");
        assert!(matches!(snap.loop_type, BodyLoop::PlayOnceAndHold));
        assert_eq!(snap.rate, Some(24.0));
        z.zombie_phase = P::PhaseDancerSnappingFingersHold;
        assert_eq!(zombie_body_animation(&z).layer, "anim_point");
        z.zombie_phase = P::PhaseDancerRaiseLeft1;
        assert_eq!(zombie_body_animation(&z).layer, "anim_armraise");
        z.zombie_phase = P::PhaseDancerDancingLeft;
        assert_eq!(zombie_body_animation(&z).layer, "anim_walk");
        z.zombie_type = ZombieType::ZombieBackupDancer;
        z.zombie_phase = P::PhaseDancerRising;
        assert_eq!(zombie_body_animation(&z).layer, "anim_idle");
        z.zombie_phase = P::PhaseDancerWalkToRaise;
        assert_eq!(zombie_body_animation(&z).layer, "anim_armraise");
    }

    #[test]
    fn the_zamboni_drives_and_plays_its_wheelie_when_the_tyres_pop() {
        // ref: ZombieInitialize (458-468) -- anim_drive at 12 fps
        let mut z = zombie(ZombieType::ZombieZamboni);
        let drive = zombie_body_animation(&z);
        assert_eq!(drive.layer, "anim_drive");
        assert_eq!(drive.loop_type, BodyLoop::Loop);
        assert_eq!(drive.rate, Some(12.0));

        // ref: ZamboniDeath (6508-6524) -- a spike kill plays the wheelie
        z.flat_tires = true;
        z.zombie_phase = ZombiePhase::PhaseZombieDying;
        let wheelie1 = zombie_body_animation(&z);
        assert_eq!(wheelie1.layer, "anim_wheelie1");
        assert_eq!(wheelie1.loop_type, BodyLoop::PlayOnceAndHold);
        assert_eq!(wheelie1.rate, Some(12.0));
        z.zamboni_wheelie2 = true;
        let wheelie2 = zombie_body_animation(&z);
        assert_eq!(wheelie2.layer, "anim_wheelie2");
        assert_eq!(wheelie2.rate, Some(10.0));

        // ref: TakeBodyDamage (7845-7868) -- the flat-tyred car shows the
        // damage2 art on both body tracks
        let visuals = zombie_damage_visuals(&z);
        assert!(visuals
            .overrides
            .contains(&("Zombie_zamboni_1", "IMAGE_REANIM_ZOMBIE_ZAMBONI_1_DAMAGE2")));
        assert!(visuals
            .overrides
            .contains(&("Zombie_zamboni_2", "IMAGE_REANIM_ZOMBIE_ZAMBONI_2_DAMAGE2")));

        // ref: UpdateDeath (9251-9283) -- while the wheelie counter runs, the
        // zamboni never seeds the ordinary 100-tick death fade
        z.phase_counter = 280;
        assert!(!zombie_seeds_death_fade(&z));
        z.phase_counter = 0;
        assert!(zombie_seeds_death_fade(&z));
        let mut plain = zombie(ZombieType::ZombieNormal);
        plain.zombie_phase = ZombiePhase::PhaseZombieDying;
        assert!(zombie_seeds_death_fade(&plain));
    }
    #[test]
    fn the_dolphin_rider_switches_layers_by_phase() {
        // ref: UpdateZombieDolphinRider 1818-1930
        let mut z = zombie(ZombieType::ZombieDolphinRider);

        z.zombie_phase = ZombiePhase::PhaseDolphinWalking;
        let anim = zombie_body_animation(&z);
        assert_eq!(anim.layer, "anim_walkdolphin");
        assert_eq!(anim.loop_type, BodyLoop::Loop);
        assert_eq!(anim.rate, None, "the walk speed drives the rate");

        z.zombie_phase = ZombiePhase::PhaseDolphinIntoPool;
        let anim = zombie_body_animation(&z);
        assert_eq!(anim.layer, "anim_jumpinpool");
        assert_eq!(anim.loop_type, BodyLoop::PlayOnceAndHold);
        assert_eq!(anim.rate, Some(16.0));

        z.in_pool = true;
        z.zombie_phase = ZombiePhase::PhaseDolphinRiding;
        let anim = zombie_body_animation(&z);
        assert_eq!(anim.layer, "anim_ride");
        assert_eq!(anim.rate, Some(12.0));

        z.zombie_phase = ZombiePhase::PhaseDolphinInJump;
        let anim = zombie_body_animation(&z);
        assert_eq!(anim.layer, "anim_dolphinjump");
        assert_eq!(anim.loop_type, BodyLoop::PlayOnceAndHold);
        assert_eq!(anim.rate, Some(10.0));

        z.zombie_phase = ZombiePhase::PhaseDolphinWalkingInPool;
        let anim = zombie_body_animation(&z);
        assert_eq!(anim.layer, "anim_swim");
        assert_eq!(anim.rate, None);

        // ref: 1927 -- climbs out with anim_walk while in_pool is still true
        z.zombie_phase = ZombiePhase::PhaseDolphinWalkingWithoutDolphin;
        let anim = zombie_body_animation(&z);
        assert_eq!(anim.layer, "anim_walk");
        assert_eq!(anim.loop_type, BodyLoop::Loop);
    }

    #[test]
    fn the_snorkel_dives_swims_and_surfaces_to_eat() {
        // ref: UpdateZombieSnorkel 1933-2029
        let mut z = zombie(ZombieType::ZombieSnorkel);
        z.zombie_phase = ZombiePhase::PhaseSnorkelWalking;
        assert_eq!(zombie_body_animation(&z).layer, "anim_walk");

        z.zombie_phase = ZombiePhase::PhaseSnorkelIntoPool;
        let anim = zombie_body_animation(&z);
        assert_eq!(anim.layer, "anim_jumpinpool");
        assert_eq!(anim.rate, Some(16.0));

        z.in_pool = true;
        z.zombie_phase = ZombiePhase::PhaseSnorkelWalkingInPool;
        let anim = zombie_body_animation(&z);
        assert_eq!(anim.layer, "anim_swim");
        assert_eq!(anim.rate, Some(12.0));

        z.zombie_phase = ZombiePhase::PhaseSnorkelUpToEat;
        z.is_eating = true;
        let anim = zombie_body_animation(&z);
        assert_eq!(anim.layer, "anim_uptoeat");
        assert_eq!(anim.loop_type, BodyLoop::PlayOnceAndHold);
        assert_eq!(anim.rate, Some(24.0));

        z.zombie_phase = ZombiePhase::PhaseSnorkelEatingInPool;
        let anim = zombie_body_animation(&z);
        assert_eq!(anim.layer, "anim_eat");
        assert_eq!(anim.rate, Some(20.0), "the snorkel eats at half rate");

        z.is_eating = false;
        z.zombie_phase = ZombiePhase::PhaseSnorkelDownFromEat;
        let anim = zombie_body_animation(&z);
        assert_eq!(anim.layer, "anim_uptoeat");
        assert_eq!(anim.loop_type, BodyLoop::PlayOnceAndHold);
        assert_eq!(anim.rate, Some(-24.0), "the take plays back down");
    }

    #[test]
    fn a_dead_snorkel_plays_its_death_at_fourteen() {
        // ref: PlayDeathAnim 8984-8987
        let mut z = zombie(ZombieType::ZombieSnorkel);
        z.zombie_phase = ZombiePhase::PhaseZombieDying;
        let anim = zombie_body_animation(&z);
        assert_eq!(anim.layer, "anim_death");
        assert_eq!(anim.rate, Some(14.0));
    }

    #[test]
    fn the_dolphin_and_snorkel_lost_arms_use_their_own_stump_art() {
        // ref: SetupReanimForLostArm 3771-3778
        let mut z = zombie(ZombieType::ZombieSnorkel);
        z.has_arm = false;
        let visuals = zombie_damage_visuals(&z);
        assert!(visuals.hidden.contains(&"Zombie_outerarm_lower"));
        assert!(visuals.overrides.contains(&(
            "Zombie_snorkle_outerarm_upper",
            "IMAGE_REANIM_ZOMBIE_SNORKLE_OUTERARM_UPPER2"
        )));

        let mut z = zombie(ZombieType::ZombieDolphinRider);
        z.has_arm = false;
        let visuals = zombie_damage_visuals(&z);
        assert!(visuals.overrides.contains(&(
            "Zombie_dolphinrider_outerarm_upper",
            "IMAGE_REANIM_ZOMBIE_DOLPHINRIDER_OUTERARM_UPPER2"
        )));
    }

    #[test]
    fn pool_cleaner_animation_follows_its_pool_state() {
        use pvz_core::enums::{LawnMowerState, LawnMowerType};
        use pvz_core::lawn_mower::{LawnMower, PoolCleanerAnim};

        let mut mower = LawnMower {
            mower_type: LawnMowerType::LawnmowerPool,
            ..Default::default()
        };
        // ref: LawnMowerInitialize 64, 74-79 -- land loop, parked at rate 0
        let anim = mower_body_animation(&mower);
        assert_eq!(anim.layer, "anim_land");
        assert_eq!(anim.loop_type, BodyLoop::Loop);
        assert_eq!(anim.rate, Some(0.0));

        // ref: StartMower 390-393 -- the pool cleaner rolls at 35 fps
        mower.mower_state = LawnMowerState::MowerTriggered;
        assert_eq!(mower_body_animation(&mower).rate, Some(35.0));

        // ref: UpdatePool 110-111 -- submerged plays anim_water
        mower.pool_anim = PoolCleanerAnim::Water;
        let anim = mower_body_animation(&mower);
        assert_eq!(anim.layer, "anim_water");
        assert_eq!(anim.rate, Some(35.0));

        // ref: MowZombie 155-167 -- the vacuum one-shots
        mower.pool_anim = PoolCleanerAnim::Suck;
        let anim = mower_body_animation(&mower);
        assert_eq!(anim.layer, "anim_suck");
        assert_eq!(anim.loop_type, BodyLoop::PlayOnceAndHold);
        mower.pool_anim = PoolCleanerAnim::LandSuck;
        let anim = mower_body_animation(&mower);
        assert_eq!(anim.layer, "anim_landsuck");
        assert_eq!(anim.loop_type, BodyLoop::PlayOnceAndHold);

        // ref: UpdatePool 118-124 -- leaving the pool restores anim_land
        mower.pool_anim = PoolCleanerAnim::Land;
        assert_eq!(mower_body_animation(&mower).layer, "anim_land");
    }

    #[test]
    fn a_triggered_lawn_mower_rolls_anim_normal() {
        use pvz_core::enums::{LawnMowerState, LawnMowerType};
        use pvz_core::lawn_mower::LawnMower;

        let mut mower = LawnMower {
            mower_type: LawnMowerType::LawnmowerLawn,
            mower_state: LawnMowerState::MowerTriggered,
            ..Default::default()
        };
        // ref: LawnMower.cpp:70-73 -- the wheeled mower is set to anim_normal
        let anim = mower_body_animation(&mower);
        assert_eq!(anim.layer, "anim_normal");
        assert_eq!(anim.rate, Some(70.0));
        mower.mower_state = LawnMowerState::MowerReady;
        assert_eq!(mower_body_animation(&mower).rate, Some(0.0));

        // ref: 422-427 -- the super mower swaps to anim_tricked
        mower.mower_type = LawnMowerType::LawnmowerSuperMower;
        mower.mower_state = LawnMowerState::MowerTriggered;
        assert_eq!(mower_body_animation(&mower).layer, "anim_tricked");
    }

    #[test]
    fn the_digger_phases_play_their_own_layers() {
        // ref: ZombieInitialize (350-375) + UpdateZombieDigger (2712-2808)
        let mut z = zombie(ZombieType::ZombieDigger);
        z.zombie_phase = ZombiePhase::PhaseDiggerTunneling;
        let dig = zombie_body_animation(&z);
        assert_eq!(dig.layer, "anim_dig");
        assert_eq!(dig.loop_type, BodyLoop::Loop);
        assert_eq!(dig.rate, Some(12.0));

        // ref: 2721 -- anim_drill at 20 fps while rising above counter 30
        z.zombie_phase = ZombiePhase::PhaseDiggerRising;
        z.phase_counter = 31;
        let drill = zombie_body_animation(&z);
        assert_eq!(drill.layer, "anim_drill");
        assert_eq!(drill.loop_type, BodyLoop::Loop);
        assert_eq!(drill.rate, Some(20.0));

        // ref: 2744-2747 -- the landing one-shot from counter 30
        z.phase_counter = 30;
        let landing = zombie_body_animation(&z);
        assert_eq!(landing.layer, "anim_landing");
        assert_eq!(landing.loop_type, BodyLoop::PlayOnceAndHold);
        assert_eq!(landing.rate, Some(12.0));

        // ref: 2753 -- anim_dizzy
        z.zombie_phase = ZombiePhase::PhaseDiggerStunned;
        let dizzy = zombie_body_animation(&z);
        assert_eq!(dizzy.layer, "anim_dizzy");
        assert_eq!(dizzy.loop_type, BodyLoop::Loop);
        assert_eq!(dizzy.rate, Some(12.0));

        // ref: 2701-2702 -- DiggerLoseAxe freezes anim_dig at rate 0
        z.zombie_phase = ZombiePhase::PhaseDiggerTunnelingPauseWithoutAxe;
        let paused = zombie_body_animation(&z);
        assert_eq!(paused.layer, "anim_dig");
        assert_eq!(paused.rate, Some(0.0));

        // ref: 2768 / 2789 -- the no-axe rise holds anim_landing at 0 until
        // counter 30, then plays it at 12 fps
        z.zombie_phase = ZombiePhase::PhaseDiggerRiseWithoutAxe;
        z.phase_counter = 31;
        assert_eq!(zombie_body_animation(&z).rate, Some(0.0));
        z.phase_counter = 30;
        assert_eq!(zombie_body_animation(&z).rate, Some(12.0));

        // ref: StartWalkAnim (6786-6789) -- both walk phases use anim_walk
        z.zombie_phase = ZombiePhase::PhaseDiggerWalking;
        let walk = zombie_body_animation(&z);
        assert_eq!(walk.layer, "anim_walk");
        assert_eq!(walk.rate, None);
        z.zombie_phase = ZombiePhase::PhaseDiggerWalkingWithoutAxe;
        assert_eq!(zombie_body_animation(&z).layer, "anim_walk");

        // ref: LoadReanim (1041-1054) -- an off-board prop idles
        z.zombie_phase = ZombiePhase::PhaseDiggerCutscene;
        assert_eq!(zombie_body_animation(&z).layer, "anim_idle");
    }

    #[test]
    fn a_tunnelling_digger_eating_keeps_its_dig_layer() {
        // ref: StartEating (6722-6723) returns early for the tunnelling digger;
        // eating an armed potato mine must not switch to anim_eat.
        let mut z = zombie(ZombieType::ZombieDigger);
        z.zombie_phase = ZombiePhase::PhaseDiggerTunneling;
        z.is_eating = true;
        let anim = zombie_body_animation(&z);
        assert_eq!(anim.layer, "anim_dig");
        assert_eq!(anim.rate, Some(12.0));
    }

    #[test]
    fn losing_the_axe_hides_the_pickaxe_and_dirt_tracks() {
        // ref: DiggerLoseAxe (Zombie.cpp:2707-2709)
        let mut z = zombie(ZombieType::ZombieDigger);
        z.has_object = true;
        let with_axe = zombie_damage_visuals(&z);
        assert!(!with_axe.hidden.contains(&"Zombie_digger_pickaxe"));
        assert!(!with_axe.hidden.contains(&"Zombie_digger_dirt"));
        z.has_object = false;
        let without_axe = zombie_damage_visuals(&z);
        assert!(without_axe.hidden.contains(&"Zombie_digger_pickaxe"));
        assert!(without_axe.hidden.contains(&"Zombie_digger_dirt"));
    }

    #[test]
    fn a_digger_lost_arm_uses_the_digger_stump_art() {
        // ref: SetupReanimForLostArm (Zombie.cpp:3759-3761)
        let mut z = zombie(ZombieType::ZombieDigger);
        z.has_arm = false;
        let visuals = zombie_damage_visuals(&z);
        assert!(visuals.hidden.contains(&"Zombie_outerarm_lower"));
        assert!(visuals.overrides.contains(&(
            "Zombie_digger_outerarm_upper",
            "IMAGE_REANIM_ZOMBIE_DIGGER_OUTERARM_UPPER2"
        )));
    }

    // ------------------------------------------------------------------
    // Zen garden pot / potted plant layers and rates
    // ------------------------------------------------------------------

    fn zen_board() -> pvz_core::board::Board {
        use pvz_core::enums::{BackgroundType, GameMode};
        pvz_core::board::Board::new(
            BackgroundType::BackgroundGreenhouse,
            GameMode::GamemodeChallengeZenGarden,
        )
    }

    fn idle() -> BodyAnimation {
        BodyAnimation::new("anim_idle", BodyLoop::Loop, 12.0)
    }

    #[test]
    fn the_zen_pot_plays_the_garden_layer_and_the_water_layer_under_an_aquatic() {
        // ref: PlacePottedPlant (ZenGarden.cpp:226-234)
        let mut board = zen_board();
        let mut pot = Plant::new(SeedType::SeedFlowerpot, 1, 1, 314, 175);
        board.add_plant(pot.clone()).unwrap();
        let anim = zen_garden_plant_animation(&board, &pot, idle());
        assert_eq!(anim.layer, "anim_zengarden");

        let mut lily = Plant::new(SeedType::SeedLilypad, 1, 1, 314, 175);
        lily.potted_plant_index = 0;
        board.add_plant(lily).unwrap();
        pot.potted_plant_index = -1;
        let anim = zen_garden_plant_animation(&board, &pot, idle());
        assert_eq!(anim.layer, "anim_waterplants");
    }

    #[test]
    fn a_sprout_without_a_marigold_idles_without_the_flower() {
        // ref: PlacePottedPlant 245-251
        use pvz_core::enums::{GardenType, PottedPlantAge};
        let mut board = zen_board();
        let mut record = pvz_core::save::player::PottedPlant::default();
        record.seed_type = SeedType::SeedSunflower;
        record.plant_age = PottedPlantAge::PlantageSprout;
        record.which_zen_garden = GardenType::GardenMain;
        board.zen.plants.push(record);

        let mut sprout = Plant::new(SeedType::SeedSprout, 1, 1, 314, 175);
        sprout.potted_plant_index = 0;
        let anim = zen_garden_plant_animation(&board, &sprout, idle());
        assert_eq!(anim.layer, "anim_idle_noflower");

        // ref: 247 -- a marigold sprout keeps its flower layer
        board.zen.plants[0].seed_type = SeedType::SeedMarigold;
        let anim = zen_garden_plant_animation(&board, &sprout, idle());
        assert_eq!(anim.layer, "anim_idle");
    }

    #[test]
    fn the_aquarium_plants_play_the_aquarium_idle_layer() {
        // ref: PlacePottedPlant 252-255
        use pvz_core::enums::{GardenType, PottedPlantAge};
        let mut board = zen_board();
        board.zen.garden_type = GardenType::GardenAquarium;
        let mut record = pvz_core::save::player::PottedPlant::default();
        record.seed_type = SeedType::SeedSeashroom;
        record.plant_age = PottedPlantAge::PlantageFull;
        record.which_zen_garden = GardenType::GardenAquarium;
        board.zen.plants.push(record);

        let mut seashroom = Plant::new(SeedType::SeedSeashroom, 1, 1, 314, 175);
        seashroom.potted_plant_index = 0;
        let anim = zen_garden_plant_animation(&board, &seashroom, idle());
        assert_eq!(anim.layer, "anim_idle_aquarium");
    }

    #[test]
    fn the_zen_anim_rate_overrides_the_body_and_head_rate() {
        // ref: SetPlantAnimSpeed (ZenGarden.cpp:2163-2215) -- body and head share
        // the garden's rate
        let mut plant = plant(SeedType::SeedPeashooter);
        plant.zen_anim_rate = 30.0;
        assert_eq!(zen_garden_head_animation(&plant, idle()).rate, Some(30.0));
        assert_eq!(
            zen_garden_head_animation(
                &plant,
                plant_head_animation(&plant, "anim_head_idle")
            )
            .rate,
            Some(30.0)
        );
        assert_eq!(plant_head_animation(&plant, "anim_head_idle").rate, Some(12.0));
    }


    #[test]
    fn an_occupied_pot_holds_its_animation_and_resumes_at_the_die_rate() {
        // ref: PlantInitialize (Plant.cpp:494-500) and Plant::Die (4954-4963)
        let mut pot = plant(SeedType::SeedFlowerpot);
        assert_eq!(pot_animation_override(&pot), None);
        pot.pot_anim_frozen = true;
        assert_eq!(pot_animation_override(&pot), Some(0.0));
        pot.pot_anim_frozen = false;
        pot.pot_anim_rate = 12.5;
        assert_eq!(pot_animation_override(&pot), Some(12.5));
        let plain = plant(SeedType::SeedPeashooter);
        assert_eq!(pot_animation_override(&plain), None);
    }


    #[test]
    fn a_highlighted_plant_gets_the_white_additive_flash() {
        // ref: Plant::UpdateReanimColor (2685-2693): 196 alpha, 92 on imitater
        let mut p = plant(SeedType::SeedPeashooter);
        assert!(!plant_color(&p).enable_extra_additive);
        p.highlighted = true;
        let color = plant_color(&p);
        assert!(color.enable_extra_additive);
        assert_eq!(color.extra_additive[..3], [1.0, 1.0, 1.0]);
        assert!((color.extra_additive[3] - 196.0 / 255.0).abs() < 1e-5);
        p.imitater_type = SeedType::SeedImitater;
        assert!((plant_color(&p).extra_additive[3] - 92.0 / 255.0).abs() < 1e-5);
    }

    #[test]
    fn marigold_variation_color_maps_to_the_petal_colours() {
        // ref: ReanimationLawn.cpp:36-51
        use pvz_core::enums::DrawVariation;
        assert_eq!(
            marigold_variation_color(DrawVariation::VariationNormal),
            None
        );
        let white = marigold_variation_color(DrawVariation::VariationMarigoldWhite).unwrap();
        assert_eq!(white, [1.0, 1.0, 1.0, 1.0]);
        let red = marigold_variation_color(DrawVariation::VariationMarigoldRed).unwrap();
        assert_eq!(red, [230.0 / 255.0, 30.0 / 255.0, 30.0 / 255.0, 1.0]);
        assert_eq!(
            marigold_variation_color(DrawVariation::VariationMarigoldLightGreen).unwrap(),
            [180.0 / 255.0, 1.0, 105.0 / 255.0, 1.0]
        );
    }
}
