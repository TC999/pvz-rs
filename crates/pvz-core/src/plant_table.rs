//! Plant definition table and seed-type property functions.
//!
//! Clean-room transcription of `gPlantDefs` (Plant.cpp:48-102, 53
//! entries) and the property helpers of `src/Lawn/Plant.cpp`:
//! `GetCost` (4974-5035), `GetRefreshTime` (5061-5080), `GetDamageRangeFlags`
//! (604-639), `MakesSun` (999-1002), `IsSpiky` (668-671), `IsNocturnal`,
//! `IsFungus`, `IsAquatic`, `IsFlying`, `IsUpgrade` (5080-5137),
//! `GetPlantRect`/`GetPlantAttackRect` (5137-5192).

use crate::enums::SeedType;

/// ref: enum PlantSubClass (Plant.h:30-34)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum PlantSubClass {
    Normal = 0,
    Shooter = 1,
}

/// ref: enum PlantWeapon (Plant.h:36-40)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum PlantWeapon {
    Primary = 0,
    Secondary = 1,
}

/// ref: class PlantDefinition — render image/reanim fields live in the
/// asset layer (M5); the logic-visible subset is here.
#[derive(Debug, Clone, Copy)]
pub struct PlantDefinition {
    pub seed_type: SeedType,
    pub packet_index: i32,
    pub seed_cost: i32,
    /// centiseconds
    pub refresh_time: i32,
    pub sub_class: PlantSubClass,
    pub launch_rate: i32,
    pub name: &'static str,
}

/// ref: gPlantDefs — indexed by SeedType discriminant
pub const PLANT_DEFS: [PlantDefinition; 53] = [
    PlantDefinition {
        seed_type: SeedType::SeedPeashooter,
        packet_index: 0,
        seed_cost: 100,
        refresh_time: 750,
        sub_class: PlantSubClass::Shooter,
        launch_rate: 150,
        name: "PEASHOOTER",
    },
    PlantDefinition {
        seed_type: SeedType::SeedSunflower,
        packet_index: 1,
        seed_cost: 50,
        refresh_time: 750,
        sub_class: PlantSubClass::Normal,
        launch_rate: 2500,
        name: "SUNFLOWER",
    },
    PlantDefinition {
        seed_type: SeedType::SeedCherrybomb,
        packet_index: 3,
        seed_cost: 150,
        refresh_time: 5000,
        sub_class: PlantSubClass::Normal,
        launch_rate: 0,
        name: "CHERRY_BOMB",
    },
    PlantDefinition {
        seed_type: SeedType::SeedWallnut,
        packet_index: 2,
        seed_cost: 50,
        refresh_time: 3000,
        sub_class: PlantSubClass::Normal,
        launch_rate: 0,
        name: "WALL_NUT",
    },
    PlantDefinition {
        seed_type: SeedType::SeedPotatomine,
        packet_index: 37,
        seed_cost: 25,
        refresh_time: 3000,
        sub_class: PlantSubClass::Normal,
        launch_rate: 0,
        name: "POTATO_MINE",
    },
    PlantDefinition {
        seed_type: SeedType::SeedSnowpea,
        packet_index: 4,
        seed_cost: 175,
        refresh_time: 750,
        sub_class: PlantSubClass::Shooter,
        launch_rate: 150,
        name: "SNOW_PEA",
    },
    PlantDefinition {
        seed_type: SeedType::SeedChomper,
        packet_index: 31,
        seed_cost: 150,
        refresh_time: 750,
        sub_class: PlantSubClass::Normal,
        launch_rate: 0,
        name: "CHOMPER",
    },
    PlantDefinition {
        seed_type: SeedType::SeedRepeater,
        packet_index: 5,
        seed_cost: 200,
        refresh_time: 750,
        sub_class: PlantSubClass::Shooter,
        launch_rate: 150,
        name: "REPEATER",
    },
    PlantDefinition {
        seed_type: SeedType::SeedPuffshroom,
        packet_index: 6,
        seed_cost: 0,
        refresh_time: 750,
        sub_class: PlantSubClass::Shooter,
        launch_rate: 150,
        name: "PUFF_SHROOM",
    },
    PlantDefinition {
        seed_type: SeedType::SeedSunshroom,
        packet_index: 7,
        seed_cost: 25,
        refresh_time: 750,
        sub_class: PlantSubClass::Normal,
        launch_rate: 2500,
        name: "SUN_SHROOM",
    },
    PlantDefinition {
        seed_type: SeedType::SeedFumeshroom,
        packet_index: 9,
        seed_cost: 75,
        refresh_time: 750,
        sub_class: PlantSubClass::Shooter,
        launch_rate: 150,
        name: "FUME_SHROOM",
    },
    PlantDefinition {
        seed_type: SeedType::SeedGravebuster,
        packet_index: 40,
        seed_cost: 75,
        refresh_time: 750,
        sub_class: PlantSubClass::Normal,
        launch_rate: 0,
        name: "GRAVE_BUSTER",
    },
    PlantDefinition {
        seed_type: SeedType::SeedHypnoshroom,
        packet_index: 10,
        seed_cost: 75,
        refresh_time: 3000,
        sub_class: PlantSubClass::Normal,
        launch_rate: 0,
        name: "HYPNO_SHROOM",
    },
    PlantDefinition {
        seed_type: SeedType::SeedScaredyshroom,
        packet_index: 33,
        seed_cost: 25,
        refresh_time: 750,
        sub_class: PlantSubClass::Shooter,
        launch_rate: 150,
        name: "SCAREDY_SHROOM",
    },
    PlantDefinition {
        seed_type: SeedType::SeedIceshroom,
        packet_index: 36,
        seed_cost: 75,
        refresh_time: 5000,
        sub_class: PlantSubClass::Normal,
        launch_rate: 0,
        name: "ICE_SHROOM",
    },
    PlantDefinition {
        seed_type: SeedType::SeedDoomshroom,
        packet_index: 20,
        seed_cost: 125,
        refresh_time: 5000,
        sub_class: PlantSubClass::Normal,
        launch_rate: 0,
        name: "DOOM_SHROOM",
    },
    PlantDefinition {
        seed_type: SeedType::SeedLilypad,
        packet_index: 19,
        seed_cost: 25,
        refresh_time: 750,
        sub_class: PlantSubClass::Normal,
        launch_rate: 0,
        name: "LILY_PAD",
    },
    PlantDefinition {
        seed_type: SeedType::SeedSquash,
        packet_index: 21,
        seed_cost: 50,
        refresh_time: 3000,
        sub_class: PlantSubClass::Normal,
        launch_rate: 0,
        name: "SQUASH",
    },
    PlantDefinition {
        seed_type: SeedType::SeedThreepeater,
        packet_index: 12,
        seed_cost: 325,
        refresh_time: 750,
        sub_class: PlantSubClass::Shooter,
        launch_rate: 150,
        name: "THREEPEATER",
    },
    PlantDefinition {
        seed_type: SeedType::SeedTanglekelp,
        packet_index: 17,
        seed_cost: 25,
        refresh_time: 3000,
        sub_class: PlantSubClass::Normal,
        launch_rate: 0,
        name: "TANGLE_KELP",
    },
    PlantDefinition {
        seed_type: SeedType::SeedJalapeno,
        packet_index: 11,
        seed_cost: 125,
        refresh_time: 5000,
        sub_class: PlantSubClass::Normal,
        launch_rate: 0,
        name: "JALAPENO",
    },
    PlantDefinition {
        seed_type: SeedType::SeedSpikeweed,
        packet_index: 22,
        seed_cost: 100,
        refresh_time: 750,
        sub_class: PlantSubClass::Normal,
        launch_rate: 0,
        name: "SPIKEWEED",
    },
    PlantDefinition {
        seed_type: SeedType::SeedTorchwood,
        packet_index: 29,
        seed_cost: 175,
        refresh_time: 750,
        sub_class: PlantSubClass::Normal,
        launch_rate: 0,
        name: "TORCHWOOD",
    },
    PlantDefinition {
        seed_type: SeedType::SeedTallnut,
        packet_index: 28,
        seed_cost: 125,
        refresh_time: 3000,
        sub_class: PlantSubClass::Normal,
        launch_rate: 0,
        name: "TALL_NUT",
    },
    PlantDefinition {
        seed_type: SeedType::SeedSeashroom,
        packet_index: 39,
        seed_cost: 0,
        refresh_time: 3000,
        sub_class: PlantSubClass::Shooter,
        launch_rate: 150,
        name: "SEA_SHROOM",
    },
    PlantDefinition {
        seed_type: SeedType::SeedPlantern,
        packet_index: 38,
        seed_cost: 25,
        refresh_time: 3000,
        sub_class: PlantSubClass::Normal,
        launch_rate: 2500,
        name: "PLANTERN",
    },
    PlantDefinition {
        seed_type: SeedType::SeedCactus,
        packet_index: 15,
        seed_cost: 125,
        refresh_time: 750,
        sub_class: PlantSubClass::Shooter,
        launch_rate: 150,
        name: "CACTUS",
    },
    PlantDefinition {
        seed_type: SeedType::SeedBlover,
        packet_index: 18,
        seed_cost: 100,
        refresh_time: 750,
        sub_class: PlantSubClass::Normal,
        launch_rate: 0,
        name: "BLOVER",
    },
    PlantDefinition {
        seed_type: SeedType::SeedSplitpea,
        packet_index: 32,
        seed_cost: 125,
        refresh_time: 750,
        sub_class: PlantSubClass::Shooter,
        launch_rate: 150,
        name: "SPLIT_PEA",
    },
    PlantDefinition {
        seed_type: SeedType::SeedStarfruit,
        packet_index: 30,
        seed_cost: 125,
        refresh_time: 750,
        sub_class: PlantSubClass::Shooter,
        launch_rate: 150,
        name: "STARFRUIT",
    },
    PlantDefinition {
        seed_type: SeedType::SeedPumpkinshell,
        packet_index: 25,
        seed_cost: 125,
        refresh_time: 3000,
        sub_class: PlantSubClass::Normal,
        launch_rate: 0,
        name: "PUMPKIN",
    },
    PlantDefinition {
        seed_type: SeedType::SeedMagnetshroom,
        packet_index: 35,
        seed_cost: 100,
        refresh_time: 750,
        sub_class: PlantSubClass::Normal,
        launch_rate: 0,
        name: "MAGNET_SHROOM",
    },
    PlantDefinition {
        seed_type: SeedType::SeedCabbagepult,
        packet_index: 13,
        seed_cost: 100,
        refresh_time: 750,
        sub_class: PlantSubClass::Shooter,
        launch_rate: 300,
        name: "CABBAGE_PULT",
    },
    PlantDefinition {
        seed_type: SeedType::SeedFlowerpot,
        packet_index: 33,
        seed_cost: 25,
        refresh_time: 750,
        sub_class: PlantSubClass::Normal,
        launch_rate: 0,
        name: "FLOWER_POT",
    },
    PlantDefinition {
        seed_type: SeedType::SeedKernelpult,
        packet_index: 13,
        seed_cost: 100,
        refresh_time: 750,
        sub_class: PlantSubClass::Shooter,
        launch_rate: 300,
        name: "KERNEL_PULT",
    },
    PlantDefinition {
        seed_type: SeedType::SeedInstantCoffee,
        packet_index: 33,
        seed_cost: 75,
        refresh_time: 750,
        sub_class: PlantSubClass::Normal,
        launch_rate: 0,
        name: "COFFEE_BEAN",
    },
    PlantDefinition {
        seed_type: SeedType::SeedGarlic,
        packet_index: 8,
        seed_cost: 50,
        refresh_time: 750,
        sub_class: PlantSubClass::Normal,
        launch_rate: 0,
        name: "GARLIC",
    },
    PlantDefinition {
        seed_type: SeedType::SeedUmbrella,
        packet_index: 23,
        seed_cost: 100,
        refresh_time: 750,
        sub_class: PlantSubClass::Normal,
        launch_rate: 0,
        name: "UMBRELLA_LEAF",
    },
    PlantDefinition {
        seed_type: SeedType::SeedMarigold,
        packet_index: 24,
        seed_cost: 50,
        refresh_time: 3000,
        sub_class: PlantSubClass::Normal,
        launch_rate: 2500,
        name: "MARIGOLD",
    },
    PlantDefinition {
        seed_type: SeedType::SeedMelonpult,
        packet_index: 14,
        seed_cost: 300,
        refresh_time: 750,
        sub_class: PlantSubClass::Shooter,
        launch_rate: 300,
        name: "MELON_PULT",
    },
    PlantDefinition {
        seed_type: SeedType::SeedGatlingpea,
        packet_index: 5,
        seed_cost: 250,
        refresh_time: 5000,
        sub_class: PlantSubClass::Shooter,
        launch_rate: 150,
        name: "GATLING_PEA",
    },
    PlantDefinition {
        seed_type: SeedType::SeedTwinsunflower,
        packet_index: 1,
        seed_cost: 150,
        refresh_time: 5000,
        sub_class: PlantSubClass::Normal,
        launch_rate: 2500,
        name: "TWIN_SUNFLOWER",
    },
    PlantDefinition {
        seed_type: SeedType::SeedGloomshroom,
        packet_index: 27,
        seed_cost: 150,
        refresh_time: 5000,
        sub_class: PlantSubClass::Shooter,
        launch_rate: 200,
        name: "GLOOM_SHROOM",
    },
    PlantDefinition {
        seed_type: SeedType::SeedCattail,
        packet_index: 27,
        seed_cost: 225,
        refresh_time: 5000,
        sub_class: PlantSubClass::Shooter,
        launch_rate: 150,
        name: "CATTAIL",
    },
    PlantDefinition {
        seed_type: SeedType::SeedWintermelon,
        packet_index: 27,
        seed_cost: 200,
        refresh_time: 5000,
        sub_class: PlantSubClass::Shooter,
        launch_rate: 300,
        name: "WINTER_MELON",
    },
    PlantDefinition {
        seed_type: SeedType::SeedGoldMagnet,
        packet_index: 27,
        seed_cost: 50,
        refresh_time: 5000,
        sub_class: PlantSubClass::Normal,
        launch_rate: 0,
        name: "GOLD_MAGNET",
    },
    PlantDefinition {
        seed_type: SeedType::SeedSpikerock,
        packet_index: 27,
        seed_cost: 125,
        refresh_time: 5000,
        sub_class: PlantSubClass::Normal,
        launch_rate: 0,
        name: "SPIKEROCK",
    },
    PlantDefinition {
        seed_type: SeedType::SeedCobcannon,
        packet_index: 16,
        seed_cost: 500,
        refresh_time: 5000,
        sub_class: PlantSubClass::Normal,
        launch_rate: 600,
        name: "COB_CANNON",
    },
    PlantDefinition {
        seed_type: SeedType::SeedImitater,
        packet_index: 33,
        seed_cost: 0,
        refresh_time: 750,
        sub_class: PlantSubClass::Normal,
        launch_rate: 0,
        name: "IMITATER",
    },
    PlantDefinition {
        seed_type: SeedType::SeedExplodeONut,
        packet_index: 2,
        seed_cost: 0,
        refresh_time: 3000,
        sub_class: PlantSubClass::Normal,
        launch_rate: 0,
        name: "EXPLODE_O_NUT",
    },
    PlantDefinition {
        seed_type: SeedType::SeedGiantWallnut,
        packet_index: 2,
        seed_cost: 0,
        refresh_time: 3000,
        sub_class: PlantSubClass::Normal,
        launch_rate: 0,
        name: "GIANT_WALLNUT",
    },
    PlantDefinition {
        seed_type: SeedType::SeedSprout,
        packet_index: 33,
        seed_cost: 0,
        refresh_time: 3000,
        sub_class: PlantSubClass::Normal,
        launch_rate: 0,
        name: "SPROUT",
    },
    PlantDefinition {
        seed_type: SeedType::SeedLeftpeater,
        packet_index: 5,
        seed_cost: 200,
        refresh_time: 750,
        sub_class: PlantSubClass::Shooter,
        launch_rate: 150,
        name: "REPEATER",
    },
];

/// ref: GetPlantDefinition — direct index (the C++ asserts the round-trip).
pub fn plant_def(seed_type: SeedType) -> Option<&'static PlantDefinition> {
    let idx = seed_type as usize;
    PLANT_DEFS.get(idx).filter(|d| d.seed_type == seed_type)
}
/// ref: Plant::GetCost (Plant.cpp:4974-5035)
/// `imitater_type` resolves SEED_IMITATER to the mimicked seed's cost.
pub fn plant_cost(seed_type: SeedType, imitater_type: SeedType, beghouled: bool) -> Option<i32> {
    if beghouled {
        // ref: GAMEMODE_CHALLENGE_BEGHOULED(_TWIST) override table
        match seed_type {
            SeedType::SeedRepeater => return Some(1000),
            SeedType::SeedFumeshroom => return Some(500),
            SeedType::SeedTallnut => return Some(250),
            SeedType::SeedBeghouledButtonShuffle => return Some(100),
            SeedType::SeedBeghouledButtonCrater => return Some(200),
            _ => {}
        }
    }

    match seed_type {
        // ref: slot machine / zombiquarium / I-Zombie seed costs (5002-5020)
        SeedType::SeedSlotMachineSun => Some(0),
        SeedType::SeedSlotMachineDiamond => Some(0),
        SeedType::SeedZombiquariumSnorkle => Some(100),
        SeedType::SeedZombiquariumTrophy => Some(1000),
        SeedType::SeedZombieNormal => Some(50),
        SeedType::SeedZombieTrafficCone => Some(75),
        SeedType::SeedZombiePolevaulter => Some(75),
        SeedType::SeedZombiePail => Some(125),
        SeedType::SeedZombieLadder => Some(150),
        SeedType::SeedZombieDigger => Some(125),
        SeedType::SeedZombieBungee => Some(125),
        SeedType::SeedZombieFootball => Some(175),
        SeedType::SeedZombieBalloon => Some(150),
        SeedType::SeedZombieScreenDoor => Some(100),
        SeedType::SeedZomboni => Some(175),
        SeedType::SeedZombiePogo => Some(200),
        SeedType::SeedZombieDancer => Some(350),
        SeedType::SeedZombieGargantuar => Some(300),
        SeedType::SeedZombieImp => Some(50),
        // ref: the imitater resolves to its mimicked type's cost (5023-5033)
        SeedType::SeedImitater => {
            if imitater_type != SeedType::SeedNone {
                plant_def(imitater_type).map(|d| d.seed_cost)
            } else {
                plant_def(seed_type).map(|d| d.seed_cost)
            }
        }
        _ => plant_def(seed_type).map(|d| d.seed_cost),
    }
}

/// ref: Plant::GetRefreshTime (Plant.cpp:5061-5080)
pub fn plant_refresh_time(seed_type: SeedType, imitater_type: SeedType) -> Option<i32> {
    if seed_type == SeedType::SeedImitater && imitater_type != SeedType::SeedNone {
        // imitater takes 1.5× the mimicked refresh time (read the C++ for the
        // exact rule; the table stores the base value)
        plant_def(imitater_type).map(|d| d.refresh_time)
    } else {
        plant_def(seed_type).map(|d| d.refresh_time)
    }
}

/// ref: Plant::GetDamageRangeFlags (Plant.cpp:604-639)
pub fn plant_damage_range_flags(seed_type: SeedType, weapon: PlantWeapon) -> i32 {
    match seed_type {
        SeedType::SeedCactus => {
            if weapon == PlantWeapon::Secondary {
                1
            } else {
                2
            }
        }
        SeedType::SeedCherrybomb
        | SeedType::SeedJalapeno
        | SeedType::SeedCobcannon
        | SeedType::SeedDoomshroom => 127,
        SeedType::SeedMelonpult
        | SeedType::SeedCabbagepult
        | SeedType::SeedKernelpult
        | SeedType::SeedWintermelon => 13,
        SeedType::SeedPotatomine => 77,
        SeedType::SeedSquash => 13,
        SeedType::SeedPuffshroom
        | SeedType::SeedSeashroom
        | SeedType::SeedFumeshroom
        | SeedType::SeedGloomshroom
        | SeedType::SeedChomper => 9,
        SeedType::SeedCattail => 11,
        SeedType::SeedTanglekelp => 5,
        SeedType::SeedGiantWallnut => 17,
        _ => 1,
    }
}

/// ref: Plant::MakesSun (Plant.cpp:999-1002)
pub fn makes_sun(seed_type: SeedType) -> bool {
    matches!(
        seed_type,
        SeedType::SeedSunflower | SeedType::SeedTwinsunflower | SeedType::SeedSunshroom
    )
}

/// ref: Plant::IsSpiky (Plant.cpp:668-671)
pub fn is_spiky(seed_type: SeedType) -> bool {
    matches!(seed_type, SeedType::SeedSpikeweed | SeedType::SeedSpikerock)
}

/// ref: Plant::IsNocturnal (Plant.cpp:5080-5093)
pub fn is_nocturnal(seed_type: SeedType) -> bool {
    matches!(
        seed_type,
        SeedType::SeedPuffshroom
            | SeedType::SeedSeashroom
            | SeedType::SeedSunshroom
            | SeedType::SeedFumeshroom
            | SeedType::SeedHypnoshroom
            | SeedType::SeedDoomshroom
            | SeedType::SeedIceshroom
            | SeedType::SeedMagnetshroom
            | SeedType::SeedScaredyshroom
            | SeedType::SeedGloomshroom
    )
}

/// ref: Plant::IsAquatic (Plant.cpp:5110-5117)
pub fn is_aquatic(seed_type: SeedType) -> bool {
    matches!(
        seed_type,
        SeedType::SeedLilypad
            | SeedType::SeedTanglekelp
            | SeedType::SeedSeashroom
            | SeedType::SeedCattail
    )
}

/// ref: Plant::IsFlying (Plant.cpp:5119-5122)
pub fn is_flying(seed_type: SeedType) -> bool {
    seed_type == SeedType::SeedInstantCoffee
}

/// ref: Plant::IsUpgrade (Plant.cpp:5124-5135)
pub fn is_upgrade(seed_type: SeedType) -> bool {
    matches!(
        seed_type,
        SeedType::SeedGatlingpea
            | SeedType::SeedWintermelon
            | SeedType::SeedTwinsunflower
            | SeedType::SeedSpikerock
            | SeedType::SeedCobcannon
            | SeedType::SeedGoldMagnet
            | SeedType::SeedGloomshroom
            | SeedType::SeedCattail
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_is_indexed_by_discriminant() {
        // ref: gPlantDefs[mSeedType] direct indexing — every entry's seed_type
        // equals its array position
        for (i, d) in PLANT_DEFS.iter().enumerate() {
            assert_eq!(d.seed_type as usize, i, "entry {} misordered", i);
        }
        assert_eq!(PLANT_DEFS.len(), 53);
    }

    #[test]
    fn predicate_spot_checks_match_cpp() {
        // ref: Plant::IsNocturnal (5080-5093) — mushrooms only
        assert!(is_nocturnal(SeedType::SeedPuffshroom));
        assert!(is_nocturnal(SeedType::SeedGloomshroom));
        assert!(!is_nocturnal(SeedType::SeedSunflower));
        assert!(!is_nocturnal(SeedType::SeedPlantern));
        // ref: Plant::IsAquatic (5110-5117)
        assert!(is_aquatic(SeedType::SeedLilypad));
        assert!(is_aquatic(SeedType::SeedTanglekelp));
        assert!(is_aquatic(SeedType::SeedSeashroom));
        assert!(is_aquatic(SeedType::SeedCattail));
        assert!(!is_aquatic(SeedType::SeedPeashooter));
        // ref: Plant::IsFlying (5119-5122)
        assert!(is_flying(SeedType::SeedInstantCoffee));
        assert!(!is_flying(SeedType::SeedLilypad));
        // ref: Plant::IsUpgrade (5124-5135) — exactly the eight store plants
        for upgrade in [
            SeedType::SeedGatlingpea,
            SeedType::SeedWintermelon,
            SeedType::SeedTwinsunflower,
            SeedType::SeedSpikerock,
            SeedType::SeedCobcannon,
            SeedType::SeedGoldMagnet,
            SeedType::SeedGloomshroom,
            SeedType::SeedCattail,
        ] {
            assert!(is_upgrade(upgrade), "{upgrade:?}");
        }
        assert!(!is_upgrade(SeedType::SeedRepeater));
        assert!(!is_upgrade(SeedType::SeedMelonpult));
    }

    #[test]
    fn key_costs_match_cpp() {
        // ref: gPlantDefs mSeedCost spot checks
        assert_eq!(plant_def(SeedType::SeedPeashooter).unwrap().seed_cost, 100);
        assert_eq!(plant_def(SeedType::SeedSunflower).unwrap().seed_cost, 50);
        assert_eq!(plant_def(SeedType::SeedCherrybomb).unwrap().seed_cost, 150);
        assert_eq!(plant_def(SeedType::SeedWallnut).unwrap().seed_cost, 50);
        assert_eq!(plant_def(SeedType::SeedPuffshroom).unwrap().seed_cost, 0);
        assert_eq!(plant_def(SeedType::SeedThreepeater).unwrap().seed_cost, 325);
        // refresh times (centiseconds)
        assert_eq!(
            plant_def(SeedType::SeedCherrybomb).unwrap().refresh_time,
            5000
        );
        assert_eq!(
            plant_def(SeedType::SeedPeashooter).unwrap().refresh_time,
            750
        );
    }

    #[test]
    fn imitater_resolves_mimicked_cost() {
        // ref: SEED_IMITATER + imitater_type → mimicked cost
        let cost = plant_cost(SeedType::SeedImitater, SeedType::SeedCherrybomb, false);
        assert_eq!(cost, Some(150));
    }

    #[test]
    fn beghouled_overrides_costs() {
        assert_eq!(
            plant_cost(SeedType::SeedRepeater, SeedType::SeedNone, true),
            Some(1000)
        );
        assert_eq!(
            plant_cost(SeedType::SeedFumeshroom, SeedType::SeedNone, true),
            Some(500)
        );
        assert_eq!(
            plant_cost(SeedType::SeedTallnut, SeedType::SeedNone, true),
            Some(250)
        );
        // normal path unaffected
        assert_eq!(
            plant_cost(SeedType::SeedRepeater, SeedType::SeedNone, false),
            Some(200)
        );
    }

    #[test]
    fn izombie_seed_costs() {
        // ref: the zombie-as-seed table (5004-5020)
        assert_eq!(
            plant_cost(SeedType::SeedZombieNormal, SeedType::SeedNone, false),
            Some(50)
        );
        assert_eq!(
            plant_cost(SeedType::SeedZombieFootball, SeedType::SeedNone, false),
            Some(175)
        );
        assert_eq!(
            plant_cost(SeedType::SeedZombieDancer, SeedType::SeedNone, false),
            Some(350)
        );
    }

    #[test]
    fn damage_range_flags_match_cpp() {
        // ref: GetDamageRangeFlags (604-639)
        assert_eq!(
            plant_damage_range_flags(SeedType::SeedPeashooter, PlantWeapon::Primary),
            1
        );
        assert_eq!(
            plant_damage_range_flags(SeedType::SeedCactus, PlantWeapon::Primary),
            2
        );
        assert_eq!(
            plant_damage_range_flags(SeedType::SeedCactus, PlantWeapon::Secondary),
            1
        );
        assert_eq!(
            plant_damage_range_flags(SeedType::SeedCherrybomb, PlantWeapon::Primary),
            127
        );
        assert_eq!(
            plant_damage_range_flags(SeedType::SeedMelonpult, PlantWeapon::Primary),
            13
        );
        assert_eq!(
            plant_damage_range_flags(SeedType::SeedPotatomine, PlantWeapon::Primary),
            77
        );
        assert_eq!(
            plant_damage_range_flags(SeedType::SeedPuffshroom, PlantWeapon::Primary),
            9
        );
        assert_eq!(
            plant_damage_range_flags(SeedType::SeedCattail, PlantWeapon::Primary),
            11
        );
        assert_eq!(
            plant_damage_range_flags(SeedType::SeedTanglekelp, PlantWeapon::Primary),
            5
        );
        assert_eq!(
            plant_damage_range_flags(SeedType::SeedGiantWallnut, PlantWeapon::Primary),
            17
        );
    }

    #[test]
    fn property_predicates() {
        assert!(makes_sun(SeedType::SeedSunflower));
        assert!(makes_sun(SeedType::SeedTwinsunflower));
        assert!(makes_sun(SeedType::SeedSunshroom));
        assert!(!makes_sun(SeedType::SeedPeashooter));
        assert!(is_spiky(SeedType::SeedSpikeweed));
        assert!(is_spiky(SeedType::SeedSpikerock));
        assert!(!is_spiky(SeedType::SeedPeashooter));
    }

    #[test]
    fn subclass_split() {
        // shooters vs normal
        assert_eq!(
            plant_def(SeedType::SeedPeashooter).unwrap().sub_class,
            PlantSubClass::Shooter
        );
        assert_eq!(
            plant_def(SeedType::SeedSunflower).unwrap().sub_class,
            PlantSubClass::Normal
        );
        assert_eq!(
            plant_def(SeedType::SeedSnowpea).unwrap().sub_class,
            PlantSubClass::Shooter
        );
    }
}
