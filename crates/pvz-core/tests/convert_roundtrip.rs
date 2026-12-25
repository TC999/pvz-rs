//! The conversion layer must be lossless in the round trip that matters:
//! a real C++ save -> tail -> logic struct -> tail -> bytes must reproduce the
//! original file byte for byte.
//!
//! This is what makes `update_*_tail_from` safe to use on a save that the Rust
//! side has loaded and then partially edited: fields the logic struct does not
//! model (anim counters, reanim ids, boss state) are never overwritten with
//! defaults, because each conversion starts from the decoded tail.

use pvz_core::save::board_save::BoardSave;
use pvz_core::save::convert::{
    coin_from_tail, grid_item_from_tail, lawn_mower_from_tail, plant_from_tail,
    projectile_from_tail, update_coin_tail_from, update_grid_item_tail_from,
    update_lawn_mower_tail_from, update_plant_tail_from, update_projectile_tail_from,
    update_zombie_tail_from, zombie_from_tail,
};

fn load(name: &str) -> BoardSave {
    let path = format!("{}/tests/fixtures/{}", env!("CARGO_MANIFEST_DIR"), name);
    let raw = std::fs::read(&path).unwrap();
    BoardSave::from_bytes(&raw).unwrap()
}

fn fixture_names() -> Vec<String> {
    let dir = format!("{}/tests/fixtures", env!("CARGO_MANIFEST_DIR"));
    let mut names: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.ends_with(".v4"))
        .collect();
    names.sort();
    names
}

#[test]
fn zombie_tail_survives_a_logic_struct_round_trip() {
    for name in fixture_names() {
        let save = load(&name);
        let mut copy = save.clone();

        for slot in copy.zombies.slots.iter_mut() {
            let (Some(object), Some(tail)) = (slot.game_object, slot.tail) else {
                continue;
            };
            // tail -> logic -> tail, with no gameplay edit in between
            let zombie = zombie_from_tail(&tail, &object);
            let mut rebuilt = tail;
            update_zombie_tail_from(&zombie, &object, &mut rebuilt);
            assert_eq!(rebuilt, tail, "{name}: zombie tail changed");
            slot.tail = Some(rebuilt);
        }

        assert_eq!(copy.to_bytes(), save.to_bytes(), "{name}: file changed");
    }
}

#[test]
fn a_shrunken_zombie_keeps_its_scale_through_the_tail() {
    let save = load("game1_31.v4");
    let (object, tail) = save
        .zombies
        .slots
        .iter()
        .find_map(|slot| match (slot.game_object, slot.tail) {
            (Some(object), Some(tail)) => Some((object, tail)),
            _ => None,
        })
        .expect("a zombie in the fixture");
    let mut zombie = zombie_from_tail(&tail, &object);
    assert_eq!(zombie.scale_zombie, 1.0, "the fixture zombie draws at full scale");
    // Little Trouble's 0.5 must travel through the save tail (SaveGame.cpp:836)
    zombie.scale_zombie = 0.5;
    let mut rebuilt = tail;
    update_zombie_tail_from(&zombie, &object, &mut rebuilt);
    assert_eq!(rebuilt.scale_zombie, 0.5);
    assert_eq!(zombie_from_tail(&rebuilt, &object).scale_zombie, 0.5);
}

#[test]
fn plant_tail_survives_a_logic_struct_round_trip() {
    for name in fixture_names() {
        let save = load(&name);
        let mut copy = save.clone();

        for slot in copy.plants.slots.iter_mut() {
            let (Some(object), Some(tail)) = (slot.game_object, slot.tail) else {
                continue;
            };
            let plant = plant_from_tail(&tail, &object);
            let mut rebuilt = tail;
            update_plant_tail_from(&plant, &object, &mut rebuilt);
            assert_eq!(rebuilt, tail, "{name}: plant tail changed");
            slot.tail = Some(rebuilt);
        }

        assert_eq!(copy.to_bytes(), save.to_bytes(), "{name}: file changed");
    }
}

#[test]
fn projectile_and_coin_tails_survive_a_logic_struct_round_trip() {
    for name in fixture_names() {
        let save = load(&name);
        let mut copy = save.clone();

        for slot in copy.projectiles.slots.iter_mut() {
            let (Some(object), Some(tail)) = (slot.game_object, slot.tail) else {
                continue;
            };
            let projectile = projectile_from_tail(&tail, &object);
            let mut rebuilt = tail;
            update_projectile_tail_from(&projectile, &object, &mut rebuilt);
            assert_eq!(rebuilt, tail, "{name}: projectile tail changed");
            slot.tail = Some(rebuilt);
        }

        for slot in copy.coins.slots.iter_mut() {
            let (Some(object), Some(tail)) = (slot.game_object, slot.tail) else {
                continue;
            };
            let coin = coin_from_tail(&tail, &object);
            let mut rebuilt = tail;
            update_coin_tail_from(&coin, &object, &mut rebuilt);
            assert_eq!(rebuilt, tail, "{name}: coin tail changed");
            slot.tail = Some(rebuilt);
        }

        assert_eq!(copy.to_bytes(), save.to_bytes(), "{name}: file changed");
    }
}

#[test]
fn mower_and_grid_item_tails_survive_a_logic_struct_round_trip() {
    for name in fixture_names() {
        let save = load(&name);
        let mut copy = save.clone();

        for slot in copy.mowers.slots.iter_mut() {
            let Some(tail) = slot.tail else { continue };
            let mower = lawn_mower_from_tail(&tail);
            let mut rebuilt = tail;
            update_lawn_mower_tail_from(&mower, &mut rebuilt);
            assert_eq!(rebuilt, tail, "{name}: mower tail changed");
            slot.tail = Some(rebuilt);
        }

        for slot in copy.grid_items.slots.iter_mut() {
            let Some(tail) = slot.tail else { continue };
            let item = grid_item_from_tail(&tail);
            let mut rebuilt = tail;
            update_grid_item_tail_from(&item, &mut rebuilt);
            assert_eq!(rebuilt, tail, "{name}: grid item tail changed");
            slot.tail = Some(rebuilt);
        }

        assert_eq!(copy.to_bytes(), save.to_bytes(), "{name}: file changed");
    }
}

#[test]
fn a_damaged_zombie_survives_serialisation_with_its_other_fields_intact() {
    let save = load("game1_31.v4");
    let mut edited = save.clone();

    let mut changed = 0usize;
    for slot in edited.zombies.slots.iter_mut() {
        let (Some(object), Some(tail)) = (slot.game_object, slot.tail) else {
            continue;
        };
        if !slot.is_live() {
            continue;
        }
        let mut zombie = zombie_from_tail(&tail, &object);
        if zombie.body_health == 0 {
            continue;
        }
        zombie.body_health -= 1;
        let mut rebuilt = tail;
        update_zombie_tail_from(&zombie, &object, &mut rebuilt);
        // only the health the logic struct owns may have moved
        assert_eq!(rebuilt.body_health, tail.body_health - 1);
        assert_eq!(rebuilt.body_reanim_id, tail.body_reanim_id);
        assert_eq!(rebuilt.boss_mode, tail.boss_mode);
        assert_eq!(rebuilt.groan_counter, tail.groan_counter);
        assert_eq!(
            rebuilt.zombatar_head_reanim_id,
            tail.zombatar_head_reanim_id
        );
        slot.tail = Some(rebuilt);
        changed += 1;
    }
    assert!(changed > 0, "expected at least one live zombie");

    let before = save.to_bytes();
    let after = edited.to_bytes();
    assert_eq!(before.len(), after.len(), "record width must not change");
    assert_ne!(before, after, "the health edit must reach the file");
}
