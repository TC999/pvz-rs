//! The per-entity zombie reanimation slot is reused, so its layer state has
//! to be rebuilt from the definition every frame.
//!
//! // ref: Zombie::SetupReanimForLostHead (Zombie.cpp:3502-3507) +
//! Zombie::SetupReanimLayers (927-966) -- the C++ builds a fresh Reanimation
//! for every zombie, so a hidden head / hair / tongue or an image override
//! never outlives its owner. The port keeps one instance per entity slot
//! (`zombie:{index}`) across zombies and even across levels, so the previous
//! occupant's hidden head would make the next zombie draw without one.

use std::path::{Path, PathBuf};

use pvz_app::assets::AssetStore;
use pvz_app::render;
use pvz_core::enums::ZombieType;
use pvz_core::zombie::Zombie;
use pvz_reanim::ReanimLoopType;

fn pak() -> Option<PathBuf> {
    ["main.pak", "../../main.pak", "../../../main.pak"]
        .iter()
        .map(Path::new)
        .find(|p| p.is_file())
        .map(|p| p.to_path_buf())
}

const TAG: &str = "zombie:0";

/// Draw the slot's body layer list with the zombie's current damage state.
fn arm_slot(store: &mut AssetStore, path: &str, zombie: &Zombie) -> Vec<pvz_reanim::DrawCommand> {
    let reanim = store
        .reanim_instance(path, TAG, "anim_walk", ReanimLoopType::Loop, 12.0)
        .expect("the zombie slot instance");
    render::apply_zombie_layers(reanim, zombie, &[], false);
    reanim.draw_commands(pvz_reanim::RENDER_GROUP_NORMAL)
}

fn has_track(commands: &[pvz_reanim::DrawCommand], track: &str) -> bool {
    commands.iter().any(|c| c.track_name == track)
}

/// A slot that once held a headless zombie must still draw the next zombie's
/// head. // ref: SetupReanimForLostHead (3502-3507)
#[test]
fn a_reused_slot_gets_its_head_back() {
    let Some(pak) = pak() else {
        return;
    };
    let mut store = AssetStore::open(Some(&pak));
    let path = pvz_core::reanim_defs::reanim_file(pvz_core::reanim_defs::zombie_reanim(
        ZombieType::ZombieNormal,
    ))
    .expect("the zombie reanimation");

    let living = Zombie {
        zombie_type: ZombieType::ZombieNormal,
        ..Default::default()
    };
    let commands = arm_slot(&mut store, path, &living);
    assert!(has_track(&commands, "anim_head1"), "a living zombie draws its head");

    // the zombie loses its head
    let mut headless = living.clone();
    headless.has_head = false;
    let commands = arm_slot(&mut store, path, &headless);
    assert!(
        !has_track(&commands, "anim_head1"),
        "a headless zombie hides its head"
    );

    // the same slot is handed to the next zombie
    let commands = arm_slot(&mut store, path, &living);
    assert!(
        has_track(&commands, "anim_head1"),
        "the next zombie in the slot must draw a head again, got {:?}",
        commands.iter().map(|c| c.track_name.as_str()).collect::<Vec<_>>()
    );
}

/// An image override written for one zombie must not stick to the next
/// occupant of the same slot. // ref: ShowYuckyFace / UpdateZombieNewspaper
#[test]
fn a_reused_slot_clears_the_previous_image_override() {
    let Some(pak) = pak() else {
        return;
    };
    let mut store = AssetStore::open(Some(&pak));
    let path = pvz_core::reanim_defs::reanim_file(pvz_core::reanim_defs::zombie_reanim(
        ZombieType::ZombieNewspaper,
    ))
    .expect("the newspaper zombie reanimation");

    const MAD: &str = "IMAGE_REANIM_ZOMBIE_PAPER_MADHEAD";
    let newspaper = Zombie {
        zombie_type: ZombieType::ZombieNewspaper,
        zombie_phase: pvz_core::enums::ZombiePhase::PhaseNewspaperMad,
        ..Default::default()
    };
    {
        let reanim = store
            .reanim_instance(path, TAG, "anim_walk", ReanimLoopType::Loop, 12.0)
            .expect("the newspaper slot");
        render::apply_zombie_layers(reanim, &newspaper, &[MAD], false);
        assert_eq!(reanim.image_override("anim_head1"), Some(MAD));
    }

    let plain = Zombie {
        zombie_type: ZombieType::ZombieNormal,
        ..Default::default()
    };
    let commands = arm_slot(&mut store, path, &plain);
    assert!(
        !commands.iter().any(|c| c.image.as_deref() == Some(MAD)),
        "the mad-head override leaked onto the next zombie"
    );
}

/// A variant zombie wears its tongue (`anim_tongue`) while it has a head.
/// // ref: ZombieInitialize (Zombie.cpp:881-884) -- `if (mVariant)
/// ReanimShowPrefix("anim_tongue", RENDER_GROUP_NORMAL)`
#[test]
fn a_variant_zombie_shows_its_tongue() {
    let Some(pak) = pak() else {
        return;
    };
    let mut store = AssetStore::open(Some(&pak));
    let path = pvz_core::reanim_defs::reanim_file(pvz_core::reanim_defs::zombie_reanim(
        ZombieType::ZombieNormal,
    ))
    .expect("the zombie reanimation");

    let mut variant = Zombie {
        zombie_type: ZombieType::ZombieNormal,
        variant: true,
        ..Default::default()
    };
    let commands = arm_slot(&mut store, path, &variant);
    assert!(
        has_track(&commands, "anim_tongue"),
        "a variant zombie wears its tongue: {:?}",
        commands.iter().map(|c| c.track_name.as_str()).collect::<Vec<_>>()
    );

    let plain = Zombie::default();
    let commands = arm_slot(&mut store, path, &plain);
    assert!(!has_track(&commands, "anim_tongue"), "a plain zombie keeps it hidden");

    variant.has_head = false;
    let commands = arm_slot(&mut store, path, &variant);
    assert!(
        !has_track(&commands, "anim_tongue"),
        "a headless zombie has no tongue either"
    );
}
