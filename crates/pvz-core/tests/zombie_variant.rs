//! // ref: ZombieInitialize (Zombie.cpp:337-849) -- several zombie types force
//! `mVariant = false` in their setup branch (no tongue, no brains voice).

use pvz_core::board::Board;
use pvz_core::enums::{BackgroundType, GameMode, ZombieType};
use pvz_core::gameplay;

fn board() -> Board {
    Board::new(BackgroundType::Background1Day, GameMode::GamemodeAdventure)
}

#[test]
fn the_cpp_variant_forcing_types_clear_the_roll() {
    use ZombieType::*;
    for zombie_type in [
        ZombieBungee,
        ZombieFootball,
        ZombieDigger,
        ZombiePolevaulter,
        ZombieDolphinRider,
        ZombieGargantuar,
        ZombieRedeyeGargantuar,
        ZombieZamboni,
        ZombieCatapult,
        ZombieSnorkel,
        ZombieBobsled,
        ZombiePogo,
        ZombieNewspaper,
        ZombieBalloon,
        ZombieDancer,
        ZombieBackupDancer,
        ZombiePeaHead,
        ZombieWallnutHead,
        ZombieTallnutHead,
        ZombieJalapenoHead,
        ZombieGatlingHead,
        ZombieSquashHead,
    ] {
        let mut b = board();
        let zombie = gameplay::initialize_zombie(&mut b, zombie_type, 0, 1, true);
        assert!(!zombie.variant, "{zombie_type:?} forces mVariant = false");
    }
}

#[test]
fn the_plain_types_keep_the_variant_roll() {
    use ZombieType::*;
    for zombie_type in [
        ZombieNormal,
        ZombieFlag,
        ZombieTrafficCone,
        ZombiePail,
        ZombieDoor,
        ZombieDuckyTube,
        ZombieLadder,
        ZombieImp,
        ZombieYeti,
    ] {
        let mut b = board();
        let zombie = gameplay::initialize_zombie(&mut b, zombie_type, 0, 1, true);
        assert!(zombie.variant, "{zombie_type:?} keeps the variant roll");
    }
}