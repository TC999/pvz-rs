//! Shooter attack foley: every shot plays FOLEY_THROW, and the cold and
//! puff-shroom shooters layer their own foley on top.
//!
//! ref: Plant::Fire (Plant.cpp:4476-4550) -- the C++ plays FOLEY_THROW right
//! after picking the projectile type, then FOLEY_SNOW_PEA_SPARKLES for the
//! snow pea / winter melon and FOLEY_PUFF for the puff / scaredy / sea
//! shrooms. The fume shroom plays FOLEY_FUME and the gloom shroom is silent
//! because both return before the projectile path.

use pvz_core::board::Board;
use pvz_core::enums::{BackgroundType, GameMode, SeedType};
use pvz_core::gameplay::add_plant;
use pvz_core::plant::Plant;
use pvz_core::plant_table::PlantWeapon;
use pvz_core::zombie::Zombie;

fn lawn() -> Board {
    Board::new(BackgroundType::Background1Day, GameMode::GamemodeAdventure)
}

/// Fire one shot from a fresh plant on its own square and return what the
/// tick queued for the shell.
fn fired_sounds(seed_type: SeedType, weapon: PlantWeapon) -> Vec<&'static str> {
    let mut board = lawn();
    let mut plant = Plant::new(seed_type, 2, 2, 100, 80);
    plant.fire(&mut board, 2, weapon, None);
    board.pending_sounds
}

#[test]
fn every_shooter_plays_the_throw_foley() {
    // ref: 4542 -- FOLEY_THROW is queued once per projectile, before the
    // muzzle is worked out.
    for seed in [
        SeedType::SeedPeashooter,
        SeedType::SeedRepeater,
        SeedType::SeedGatlingpea,
        SeedType::SeedSplitpea,
        SeedType::SeedLeftpeater,
        SeedType::SeedThreepeater,
        SeedType::SeedSnowpea,
        SeedType::SeedPuffshroom,
        SeedType::SeedScaredyshroom,
        SeedType::SeedSeashroom,
        SeedType::SeedCactus,
        SeedType::SeedCattail,
        SeedType::SeedCabbagepult,
        SeedType::SeedKernelpult,
        SeedType::SeedMelonpult,
        SeedType::SeedWintermelon,
        SeedType::SeedStarfruit,
        SeedType::SeedCobcannon,
    ] {
        let sounds = fired_sounds(seed, PlantWeapon::Primary);
        assert_eq!(sounds.first().copied(), Some("FOLEY_THROW"), "{seed:?}");
    }
}

#[test]
fn plain_pea_shooters_only_throw() {
    // ref: 4542-4550 -- nothing is layered onto a plain pea.
    for seed in [
        SeedType::SeedPeashooter,
        SeedType::SeedRepeater,
        SeedType::SeedGatlingpea,
        SeedType::SeedThreepeater,
        SeedType::SeedCactus,
        SeedType::SeedCattail,
        SeedType::SeedCabbagepult,
    ] {
        assert_eq!(
            fired_sounds(seed, PlantWeapon::Primary),
            vec!["FOLEY_THROW"],
            "{seed:?}"
        );
    }
}

#[test]
fn split_pea_and_kernelpult_butter_also_throw() {
    // ref: 4537-4550 -- the secondary shot still goes through the same
    // FOLEY_THROW call (the projectile type differs, the foley does not).
    assert_eq!(
        fired_sounds(SeedType::SeedSplitpea, PlantWeapon::Secondary),
        vec!["FOLEY_THROW"]
    );
    assert_eq!(
        fired_sounds(SeedType::SeedLeftpeater, PlantWeapon::Primary),
        vec!["FOLEY_THROW"]
    );
    assert_eq!(
        fired_sounds(SeedType::SeedKernelpult, PlantWeapon::Secondary),
        vec!["FOLEY_THROW"]
    );
}

#[test]
fn threepeater_throws_three_peas() {
    // ref: 3257-3268 -- the C++ spawns one Fire(..) per active head, so the
    // foley is queued three times on the same tick.
    let mut board = lawn();
    let mut plant = Plant::new(SeedType::SeedThreepeater, 2, 2, 100, 180);
    board.pending_sounds.clear();
    // fire three rows the way LaunchThreepeater does
    for row in [1, 2, 3] {
        plant.fire(&mut board, row, PlantWeapon::Primary, None);
    }
    assert_eq!(
        board
            .pending_sounds
            .iter()
            .filter(|s| **s == "FOLEY_THROW")
            .count(),
        3
    );
}

#[test]
fn cold_shooters_also_sparkle() {
    // ref: 4543-4546 -- SNOWPEA and WINTERMELON layer the snow-pea sparkle.
    for seed in [SeedType::SeedSnowpea, SeedType::SeedWintermelon] {
        assert_eq!(
            fired_sounds(seed, PlantWeapon::Primary),
            vec!["FOLEY_THROW", "FOLEY_SNOW_PEA_SPARKLES"],
            "{seed:?}"
        );
    }
}

#[test]
fn puff_shroom_shooters_also_puff() {
    // ref: 4547-4550 -- PUFFSHROOM, SCAREDYSHROOM and SEASHROOM layer
    // FOLEY_PUFF on the throw.
    for seed in [
        SeedType::SeedPuffshroom,
        SeedType::SeedScaredyshroom,
        SeedType::SeedSeashroom,
    ] {
        assert_eq!(
            fired_sounds(seed, PlantWeapon::Primary),
            vec!["FOLEY_THROW", "FOLEY_PUFF"],
            "{seed:?}"
        );
    }
}

#[test]
fn fume_shroom_sprays_and_gloom_shroom_is_silent() {
    // ref: 4478-4488 -- both return before the projectile path: fume plays
    // FOLEY_FUME, gloom queues nothing.
    assert_eq!(
        fired_sounds(SeedType::SeedFumeshroom, PlantWeapon::Primary),
        vec!["FOLEY_FUME"]
    );
    assert!(fired_sounds(SeedType::SeedGloomshroom, PlantWeapon::Primary).is_empty());
}

#[test]
fn star_fruit_launch_throws_on_the_firing_tick() {
    // ref: 4489-4493 + 921-943 -- LaunchStarFruit -> StarFruitFire plays
    // FOLEY_THROW itself, outside the Fire projectile path.
    let mut board = lawn();
    let _ = add_plant(
        &mut board,
        2,
        2,
        SeedType::SeedStarfruit,
        SeedType::SeedNone,
    );
    let _ = board.zombies.alloc(Zombie {
        pos_x: 100.0,
        pos_y: (2 * 100 + 80) as f32,
        row: 2,
        ..Zombie::default()
    });
    let mut heard_throw = false;
    for _ in 0..200 {
        board.pending_sounds.clear();
        board.update(true);
        if board.pending_sounds.contains(&"FOLEY_THROW") {
            heard_throw = true;
            break;
        }
    }
    assert!(heard_throw, "the star fruit throw foley reached the board");
}
