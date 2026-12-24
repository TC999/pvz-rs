//! Squash planting state: a fresh squash starts NOTREADY so UpdateSquash can
//! begin its look-and-leap cycle (Plant.cpp:128, 1483-1499).

use pvz_core::board::Board;
use pvz_core::enums::{BackgroundType, GameMode, SeedType};
use pvz_core::plant::PlantState;

#[test]
fn a_planted_squash_starts_not_ready() {
    let mut board = Board::new(BackgroundType::Background1Day, GameMode::GamemodeAdventure);
    let index = pvz_core::gameplay::add_plant(
        &mut board,
        2,
        0,
        SeedType::SeedSquash,
        SeedType::SeedNone,
    )
    .expect("the squash is planted");
    let plant = board.plants.get_at(index as u32).expect("the squash");
    assert_eq!(plant.state, PlantState::Notready);
}
