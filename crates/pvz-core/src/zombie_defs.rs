//! The zombie definition table.
//!
//! Clean-room transcription of gZombieDefs (Zombie.cpp:80-113): per-type
//! value, adventure debut level, first allowed wave, pick weight and the
//! localization key name. The renderer/reanimation columns stay on the C++
//! side; only the numbers the logic reads live here.

use crate::enums::ZombieType;

/// ref: struct ZombieDefinition (Zombie.h) -- the logic half.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ZombieDef {
    pub zombie_type: ZombieType,
    /// ref: mZombieValue -- loot weight
    pub zombie_value: i32,
    /// ref: mStartingLevel -- the adventure level the zombie debuts on
    pub starting_level: i32,
    /// ref: mFirstAllowedWave
    pub first_allowed_wave: i32,
    /// ref: mPickWeight
    pub pick_weight: i32,
    /// ref: mZombieName -- the localization key stem
    pub name: &'static str,
}

/// ref: gZombieDefs (Zombie.cpp:80-113), indexed by ZombieType discriminant.
pub const ZOMBIE_DEFS: [ZombieDef; 33] = [
    ZombieDef {
        zombie_type: ZombieType::ZombieNormal,
        zombie_value: 1,
        starting_level: 1,
        first_allowed_wave: 1,
        pick_weight: 4000,
        name: "ZOMBIE",
    },
    ZombieDef {
        zombie_type: ZombieType::ZombieFlag,
        zombie_value: 1,
        starting_level: 1,
        first_allowed_wave: 1,
        pick_weight: 0,
        name: "FLAG_ZOMBIE",
    },
    ZombieDef {
        zombie_type: ZombieType::ZombieTrafficCone,
        zombie_value: 2,
        starting_level: 3,
        first_allowed_wave: 1,
        pick_weight: 4000,
        name: "CONEHEAD_ZOMBIE",
    },
    ZombieDef {
        zombie_type: ZombieType::ZombiePolevaulter,
        zombie_value: 2,
        starting_level: 6,
        first_allowed_wave: 5,
        pick_weight: 2000,
        name: "POLE_VAULTING_ZOMBIE",
    },
    ZombieDef {
        zombie_type: ZombieType::ZombiePail,
        zombie_value: 4,
        starting_level: 8,
        first_allowed_wave: 1,
        pick_weight: 3000,
        name: "BUCKETHEAD_ZOMBIE",
    },
    ZombieDef {
        zombie_type: ZombieType::ZombieNewspaper,
        zombie_value: 2,
        starting_level: 11,
        first_allowed_wave: 1,
        pick_weight: 1000,
        name: "NEWSPAPER_ZOMBIE",
    },
    ZombieDef {
        zombie_type: ZombieType::ZombieDoor,
        zombie_value: 4,
        starting_level: 13,
        first_allowed_wave: 5,
        pick_weight: 3500,
        name: "SCREEN_DOOR_ZOMBIE",
    },
    ZombieDef {
        zombie_type: ZombieType::ZombieFootball,
        zombie_value: 7,
        starting_level: 16,
        first_allowed_wave: 5,
        pick_weight: 2000,
        name: "FOOTBALL_ZOMBIE",
    },
    ZombieDef {
        zombie_type: ZombieType::ZombieDancer,
        zombie_value: 5,
        starting_level: 18,
        first_allowed_wave: 5,
        pick_weight: 1000,
        name: "DANCING_ZOMBIE",
    },
    ZombieDef {
        zombie_type: ZombieType::ZombieBackupDancer,
        zombie_value: 1,
        starting_level: 18,
        first_allowed_wave: 1,
        pick_weight: 0,
        name: "BACKUP_DANCER",
    },
    ZombieDef {
        zombie_type: ZombieType::ZombieDuckyTube,
        zombie_value: 1,
        starting_level: 21,
        first_allowed_wave: 5,
        pick_weight: 0,
        name: "DUCKY_TUBE_ZOMBIE",
    },
    ZombieDef {
        zombie_type: ZombieType::ZombieSnorkel,
        zombie_value: 3,
        starting_level: 23,
        first_allowed_wave: 10,
        pick_weight: 2000,
        name: "SNORKEL_ZOMBIE",
    },
    ZombieDef {
        zombie_type: ZombieType::ZombieZamboni,
        zombie_value: 7,
        starting_level: 26,
        first_allowed_wave: 10,
        pick_weight: 2000,
        name: "ZOMBONI",
    },
    ZombieDef {
        zombie_type: ZombieType::ZombieBobsled,
        zombie_value: 3,
        starting_level: 26,
        first_allowed_wave: 10,
        pick_weight: 2000,
        name: "ZOMBIE_BOBSLED_TEAM",
    },
    ZombieDef {
        zombie_type: ZombieType::ZombieDolphinRider,
        zombie_value: 3,
        starting_level: 28,
        first_allowed_wave: 10,
        pick_weight: 1500,
        name: "DOLPHIN_RIDER_ZOMBIE",
    },
    ZombieDef {
        zombie_type: ZombieType::ZombieJackInTheBox,
        zombie_value: 3,
        starting_level: 31,
        first_allowed_wave: 10,
        pick_weight: 1000,
        name: "JACK_IN_THE_BOX_ZOMBIE",
    },
    ZombieDef {
        zombie_type: ZombieType::ZombieBalloon,
        zombie_value: 2,
        starting_level: 33,
        first_allowed_wave: 10,
        pick_weight: 2000,
        name: "BALLOON_ZOMBIE",
    },
    ZombieDef {
        zombie_type: ZombieType::ZombieDigger,
        zombie_value: 4,
        starting_level: 36,
        first_allowed_wave: 10,
        pick_weight: 1000,
        name: "DIGGER_ZOMBIE",
    },
    ZombieDef {
        zombie_type: ZombieType::ZombiePogo,
        zombie_value: 4,
        starting_level: 38,
        first_allowed_wave: 10,
        pick_weight: 1000,
        name: "POGO_ZOMBIE",
    },
    ZombieDef {
        zombie_type: ZombieType::ZombieYeti,
        zombie_value: 4,
        starting_level: 40,
        first_allowed_wave: 1,
        pick_weight: 1,
        name: "ZOMBIE_YETI",
    },
    ZombieDef {
        zombie_type: ZombieType::ZombieBungee,
        zombie_value: 3,
        starting_level: 41,
        first_allowed_wave: 10,
        pick_weight: 1000,
        name: "BUNGEE_ZOMBIE",
    },
    ZombieDef {
        zombie_type: ZombieType::ZombieLadder,
        zombie_value: 4,
        starting_level: 43,
        first_allowed_wave: 10,
        pick_weight: 1000,
        name: "LADDER_ZOMBIE",
    },
    ZombieDef {
        zombie_type: ZombieType::ZombieCatapult,
        zombie_value: 5,
        starting_level: 46,
        first_allowed_wave: 10,
        pick_weight: 1500,
        name: "CATAPULT_ZOMBIE",
    },
    ZombieDef {
        zombie_type: ZombieType::ZombieGargantuar,
        zombie_value: 10,
        starting_level: 48,
        first_allowed_wave: 15,
        pick_weight: 1500,
        name: "GARGANTUAR",
    },
    ZombieDef {
        zombie_type: ZombieType::ZombieImp,
        zombie_value: 10,
        starting_level: 48,
        first_allowed_wave: 1,
        pick_weight: 0,
        name: "IMP",
    },
    ZombieDef {
        zombie_type: ZombieType::ZombieBoss,
        zombie_value: 10,
        starting_level: 50,
        first_allowed_wave: 1,
        pick_weight: 0,
        name: "BOSS",
    },
    ZombieDef {
        zombie_type: ZombieType::ZombiePeaHead,
        zombie_value: 1,
        starting_level: 99,
        first_allowed_wave: 1,
        pick_weight: 4000,
        name: "ZOMBIE",
    },
    ZombieDef {
        zombie_type: ZombieType::ZombieWallnutHead,
        zombie_value: 4,
        starting_level: 99,
        first_allowed_wave: 1,
        pick_weight: 3000,
        name: "ZOMBIE",
    },
    ZombieDef {
        zombie_type: ZombieType::ZombieJalapenoHead,
        zombie_value: 3,
        starting_level: 99,
        first_allowed_wave: 10,
        pick_weight: 1000,
        name: "ZOMBIE",
    },
    ZombieDef {
        zombie_type: ZombieType::ZombieGatlingHead,
        zombie_value: 3,
        starting_level: 99,
        first_allowed_wave: 10,
        pick_weight: 2000,
        name: "ZOMBIE",
    },
    ZombieDef {
        zombie_type: ZombieType::ZombieSquashHead,
        zombie_value: 3,
        starting_level: 99,
        first_allowed_wave: 10,
        pick_weight: 2000,
        name: "ZOMBIE",
    },
    ZombieDef {
        zombie_type: ZombieType::ZombieTallnutHead,
        zombie_value: 4,
        starting_level: 99,
        first_allowed_wave: 10,
        pick_weight: 2000,
        name: "ZOMBIE",
    },
    ZombieDef {
        zombie_type: ZombieType::ZombieRedeyeGargantuar,
        zombie_value: 10,
        starting_level: 48,
        first_allowed_wave: 15,
        pick_weight: 6000,
        name: "REDEYED_GARGANTUAR",
    },
];

/// ref: GetZombieDefinition (Zombie.cpp)
///
/// Returns None for ZOMBIE_INVALID and any id outside the table.
pub fn zombie_def(zombie_type: ZombieType) -> Option<&'static ZombieDef> {
    let idx = zombie_type as usize;
    ZOMBIE_DEFS
        .get(idx)
        .filter(|d| d.zombie_type == zombie_type)
}

/// ref: Board::IsZombieTypeSpawnedOnly (Board.cpp:9496-9500) -- the three
/// zombies that only appear as summons, never as wave picks.
pub fn is_zombie_type_spawned_only(zombie_type: ZombieType) -> bool {
    matches!(
        zombie_type,
        ZombieType::ZombieBackupDancer | ZombieType::ZombieBobsled | ZombieType::ZombieImp
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_is_indexed_by_discriminant() {
        for (i, def) in ZOMBIE_DEFS.iter().enumerate() {
            assert_eq!(
                def.zombie_type as usize, i,
                "slot {i} holds {:?}",
                def.zombie_type
            );
        }
    }

    #[test]
    fn key_debut_levels_match_the_cpp() {
        assert_eq!(
            zombie_def(ZombieType::ZombieNormal).unwrap().starting_level,
            1
        );
        assert_eq!(
            zombie_def(ZombieType::ZombieTrafficCone)
                .unwrap()
                .starting_level,
            3
        );
        assert_eq!(
            zombie_def(ZombieType::ZombieSnorkel)
                .unwrap()
                .starting_level,
            23
        );
        assert_eq!(
            zombie_def(ZombieType::ZombieYeti).unwrap().starting_level,
            40
        );
        assert_eq!(
            zombie_def(ZombieType::ZombieBoss).unwrap().starting_level,
            50
        );
        assert_eq!(
            zombie_def(ZombieType::ZombieRedeyeGargantuar)
                .unwrap()
                .starting_level,
            48
        );
        assert!(zombie_def(ZombieType::ZombieInvalid).is_none());
    }

    #[test]
    fn spawned_only_matches_the_cpp_set() {
        assert!(is_zombie_type_spawned_only(ZombieType::ZombieBackupDancer));
        assert!(is_zombie_type_spawned_only(ZombieType::ZombieBobsled));
        assert!(is_zombie_type_spawned_only(ZombieType::ZombieImp));
        assert!(!is_zombie_type_spawned_only(ZombieType::ZombieNormal));
        assert!(!is_zombie_type_spawned_only(ZombieType::ZombieFlag));
    }

    #[test]
    fn pick_weights_sum_nonzero_for_wave_picking() {
        let total: i32 = ZOMBIE_DEFS.iter().map(|d| d.pick_weight).sum();
        assert!(total > 0);
    }
}
