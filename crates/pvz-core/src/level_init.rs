//! Adventure level setup: background, plant rows, grid squares and the
//! zombie-wave plan.
//!
//! Clean-room translation of the level-initialization half of
//! `src/Lawn/Board.cpp`:
//!
//! * `PickBackground` (843-985) -- the mode/level -> background table and the
//!   per-background `mPlantRow` defaults plus the grid-square fill (987-1066),
//! * `InitZombieWaves` (1183-1220) and `InitZombieWavesForLevel` (1137-1149),
//! * `PickZombieWaves` (571-768) with `PutZombieInWave` (547-558),
//!   `PutInMissingZombies` (560-569), `PickZombieType` (2399-2484),
//!   `IsFlagWave` (525-532) and `GetNumWavesPerFlag` (520-523),
//! * `CanZombieSpawnOnLevel` (2336-2351) and `GetIntroducedZombieType`
//!   (2353-2369),
//! * `InitLevel`'s sun/seed-bank half (1323-1525) and `StartLevel` (1628-1657),
//! * `PickRowForNewZombie` (2546-2595), `RowCanHaveZombies` (5808-5814) and
//!   `RowCanHaveZombieType` (2491-2544).
//!
//! The two data tables (`gZombieWaves` and `gZombieAllowedLevels`) are
//! transcribed from `Challenge.h:259-485`; `gZombieWaves` is 50 entries and
//! `gZombieAllowedLevels` is one 50-bit row per zombie type.

use crate::board::{Board, MAX_GRID_SIZE_X, MAX_GRID_SIZE_Y};
use crate::challenge::weighted_pick_index;
use crate::constants::{LEVELS_PER_AREA, NUM_LEVELS};
use crate::enums::{BackgroundType, GameMode, GridSquareType, PlantRowType, SeedType, ZombieType};
use crate::rng::MTRand;
use crate::seed_bank::SeedBank;
use crate::zombie_defs::zombie_def;

/// ref: ZOMBIE_COUNTDOWN_FIRST_WAVE (Board.cpp:59)
pub const ZOMBIE_COUNTDOWN_FIRST_WAVE: i32 = 1800;
/// ref: ZOMBIE_COUNTDOWN (Board.cpp:60)
pub const ZOMBIE_COUNTDOWN: i32 = 2500;
/// ref: ZOMBIE_COUNTDOWN_RANGE (Board.cpp:61)
pub const ZOMBIE_COUNTDOWN_RANGE: i32 = 600;
/// ref: ZOMBIE_COUNTDOWN_BEFORE_FLAG (Board.cpp:62)
pub const ZOMBIE_COUNTDOWN_BEFORE_FLAG: i32 = 4500;
/// ref: ZOMBIE_COUNTDOWN_BEFORE_REPICK (Board.cpp:63)
pub const ZOMBIE_COUNTDOWN_BEFORE_REPICK: i32 = 5499;
/// ref: SUN_COUNTDOWN (Board.cpp:64)
pub const SUN_COUNTDOWN: i32 = 425;
/// ref: SUN_COUNTDOWN_RANGE (Board.cpp:65)
pub const SUN_COUNTDOWN_RANGE: i32 = 275;
/// ref: SUN_COUNTDOWN_MAX (Board.cpp:66)
pub const SUN_COUNTDOWN_MAX: i32 = 950;
/// ref: mSunMoney is clamped to this by AddSunMoney (Board.cpp:8436)
pub const MAX_SUN_MONEY: i32 = 9990;

/// ref: gZombieWaves (Challenge.h:259-265) -- waves per adventure level.
pub const ZOMBIE_WAVES: [i32; NUM_LEVELS as usize] = [
    4, 6, 8, 10, 8, 10, 20, 10, 20, 20, 10, 20, 10, 20, 10, 10, 20, 10, 20, 20, 10, 20, 20, 30, 20,
    20, 30, 20, 30, 30, 10, 20, 10, 20, 20, 10, 20, 10, 20, 20, 10, 20, 20, 30, 20, 20, 30, 20, 30,
    30,
];

/// ref: gZombieAllowedLevels (Challenge.h:267-485) -- indexed by ZombieType,
/// one 50-entry row of "may this type appear on adventure level n+1".
pub const ZOMBIE_ALLOWED_LEVELS: [[bool; NUM_LEVELS as usize]; 33] = [
    // ZOMBIE_NORMAL
    [
        true, true, true, true, true, true, true, true, true, true, true, true, true, true, true,
        true, true, true, true, true, true, true, true, true, true, true, true, true, true, true,
        true, true, true, true, true, true, true, true, true, true, true, true, true, true, true,
        true, true, true, true, true,
    ],
    // ZOMBIE_FLAG
    [
        true, true, true, true, true, true, true, true, true, true, true, true, true, true, true,
        true, true, true, true, true, true, true, true, true, true, true, true, true, true, true,
        true, true, true, true, true, true, true, true, true, true, true, true, true, true, true,
        true, true, true, true, true,
    ],
    // ZOMBIE_TRAFFIC_CONE
    [
        false, false, true, true, true, true, true, true, true, true, false, true, true, true,
        true, true, true, true, true, true, true, true, true, true, true, true, true, true, true,
        true, true, true, true, true, true, true, true, true, true, true, true, true, true, true,
        true, true, true, true, true, true,
    ],
    // ZOMBIE_POLEVAULTER
    [
        false, false, false, false, false, true, true, false, true, true, false, false, false,
        true, true, false, false, false, false, false, false, false, false, true, false, false,
        false, false, true, false, false, false, false, false, false, false, false, false, false,
        false, false, true, false, false, false, false, false, false, false, false,
    ],
    // ZOMBIE_PAIL
    [
        false, false, false, false, false, false, false, true, true, true, false, true, false,
        false, true, false, false, false, false, false, false, true, false, true, false, false,
        true, false, true, true, false, false, false, false, false, false, true, false, true, true,
        false, true, false, false, true, false, false, false, true, true,
    ],
    // ZOMBIE_NEWSPAPER
    [
        false, false, false, false, false, false, false, false, false, false, true, true, false,
        false, true, false, false, false, false, false, false, true, false, true, false, false,
        false, false, false, false, false, false, false, false, false, false, false, false, false,
        false, false, false, false, false, false, false, false, false, false, false,
    ],
    // ZOMBIE_DOOR
    [
        false, false, false, false, false, false, false, false, false, false, false, false, true,
        true, false, false, true, false, true, true, false, false, false, false, false, false,
        false, false, false, false, false, false, false, false, false, false, false, false, false,
        false, false, false, false, false, false, false, false, false, false, false,
    ],
    // ZOMBIE_FOOTBALL
    [
        false, false, false, false, false, false, false, false, false, false, false, false, false,
        false, false, true, true, false, false, true, false, true, false, false, true, false,
        false, false, false, false, false, true, false, false, false, false, false, false, false,
        false, false, false, false, true, false, false, false, false, false, false,
    ],
    // ZOMBIE_DANCER
    [
        false, false, false, false, false, false, false, false, false, false, false, false, false,
        false, false, false, false, true, true, true, false, false, false, false, false, false,
        false, false, false, false, false, false, false, false, false, false, false, false, false,
        false, false, false, false, false, false, false, false, false, false, false,
    ],
    // ZOMBIE_BACKUP_DANCER
    [
        false, false, false, false, false, false, false, false, false, false, false, false, false,
        false, false, false, false, true, true, true, false, false, false, false, false, false,
        false, false, false, false, false, false, false, false, false, false, false, false, false,
        false, false, false, false, false, false, false, false, false, false, false,
    ],
    // ZOMBIE_DUCKY_TUBE
    [
        false, false, false, false, false, false, false, false, false, false, false, false, false,
        false, false, false, false, false, false, false, false, false, false, false, false, false,
        false, false, false, false, false, false, false, false, false, false, false, false, false,
        false, false, false, false, false, false, false, false, false, false, false,
    ],
    // ZOMBIE_SNORKEL
    [
        false, false, false, false, false, false, false, false, false, false, false, false, false,
        false, false, false, false, false, false, false, false, false, true, true, true, false,
        true, false, false, true, false, false, false, false, false, false, false, false, false,
        false, false, false, false, false, false, false, false, false, false, false,
    ],
    // ZOMBIE_ZAMBONI
    [
        false, false, false, false, false, false, false, false, false, false, false, false, false,
        false, false, false, false, false, false, false, false, false, false, false, false, true,
        true, false, true, true, false, false, false, false, false, false, false, false, false,
        false, false, false, false, false, false, false, false, false, false, false,
    ],
    // ZOMBIE_BOBSLED
    [
        false, false, false, false, false, false, false, false, false, false, false, false, false,
        false, false, false, false, false, false, false, false, false, false, false, false, true,
        true, false, true, true, false, false, false, false, false, false, false, false, false,
        false, false, false, false, false, false, false, false, false, false, false,
    ],
    // ZOMBIE_DOLPHIN_RIDER
    [
        false, false, false, false, false, false, false, false, false, false, false, false, false,
        false, false, false, false, false, false, false, false, false, false, false, false, false,
        false, true, true, true, false, false, false, true, false, false, false, false, false,
        false, false, false, false, false, false, false, false, false, false, false,
    ],
    // ZOMBIE_JACK_IN_THE_BOX
    [
        false, false, false, false, false, false, false, false, false, false, false, false, false,
        false, false, false, false, false, false, false, false, false, false, false, false, false,
        false, false, false, false, true, true, false, false, false, false, true, false, false,
        true, false, false, false, false, false, false, false, false, true, true,
    ],
    // ZOMBIE_BALLOON
    [
        false, false, false, false, false, false, false, false, false, false, false, false, false,
        false, false, false, false, false, false, false, false, false, false, false, false, false,
        false, false, false, false, false, false, true, true, false, false, false, false, true,
        true, false, false, false, false, false, false, false, false, false, false,
    ],
    // ZOMBIE_DIGGER
    [
        false, false, false, false, false, false, false, false, false, false, false, false, false,
        false, false, false, false, false, false, false, false, false, false, false, false, false,
        false, false, false, false, false, false, false, false, false, true, true, false, false,
        true, false, false, false, false, false, false, false, false, false, false,
    ],
    // ZOMBIE_POGO
    [
        false, false, false, false, false, false, false, false, false, false, false, false, false,
        false, false, false, false, false, false, false, false, false, false, false, false, false,
        false, false, false, false, false, false, false, false, false, false, false, true, true,
        true, false, false, false, true, false, false, false, false, false, false,
    ],
    // ZOMBIE_YETI
    [
        false, false, false, false, false, false, false, false, false, false, false, false, false,
        false, false, false, false, false, false, false, false, false, false, false, false, false,
        false, false, false, false, false, false, false, false, false, false, false, false, false,
        false, false, false, false, false, false, false, false, false, false, false,
    ],
    // ZOMBIE_BUNGEE
    [
        false, false, false, false, false, false, false, false, false, false, false, false, false,
        false, false, false, false, false, false, false, false, false, false, false, false, false,
        false, false, false, false, false, false, false, false, false, false, false, false, false,
        false, true, true, false, false, false, false, true, false, true, true,
    ],
    // ZOMBIE_LADDER
    [
        false, false, false, false, false, false, false, false, false, false, false, false, false,
        false, false, false, false, false, false, false, false, false, false, false, false, false,
        false, false, false, false, false, false, false, false, false, false, false, false, false,
        false, false, false, true, true, true, false, true, false, true, true,
    ],
    // ZOMBIE_CATAPULT
    [
        false, false, false, false, false, false, false, false, false, false, false, false, false,
        false, false, false, false, false, false, false, false, false, false, false, false, false,
        false, false, false, false, false, false, false, false, false, false, false, false, false,
        false, false, false, false, false, false, true, true, false, true, true,
    ],
    // ZOMBIE_GARGANTUAR
    [
        false, false, false, false, false, false, false, false, false, false, false, false, false,
        false, false, false, false, false, false, false, false, false, false, false, false, false,
        false, false, false, false, false, false, false, false, false, false, false, false, false,
        false, false, false, false, false, false, false, false, true, true, true,
    ],
    // ZOMBIE_IMP
    [
        false, false, false, false, false, false, false, false, false, false, false, false, false,
        false, false, false, false, false, false, false, false, false, false, false, false, false,
        false, false, false, false, false, false, false, false, false, false, false, false, false,
        false, false, false, false, false, false, false, false, true, true, true,
    ],
    // ZOMBIE_BOSS
    [
        false, false, false, false, false, false, false, false, false, false, false, false, false,
        false, false, false, false, false, false, false, false, false, false, false, false, false,
        false, false, false, false, false, false, false, false, false, false, false, false, false,
        false, false, false, false, false, false, false, false, false, false, false,
    ],
    // ZOMBIE_PEA_HEAD
    [
        false, false, false, false, false, false, false, false, false, false, false, false, false,
        false, false, false, false, false, false, false, false, false, false, false, false, false,
        false, false, false, false, false, false, false, false, false, false, false, false, false,
        false, false, false, false, false, false, false, false, false, false, false,
    ],
    // ZOMBIE_WALLNUT_HEAD
    [
        false, false, false, false, false, false, false, false, false, false, false, false, false,
        false, false, false, false, false, false, false, false, false, false, false, false, false,
        false, false, false, false, false, false, false, false, false, false, false, false, false,
        false, false, false, false, false, false, false, false, false, false, false,
    ],
    // ZOMBIE_JALAPENO_HEAD
    [
        false, false, false, false, false, false, false, false, false, false, false, false, false,
        false, false, false, false, false, false, false, false, false, false, false, false, false,
        false, false, false, false, false, false, false, false, false, false, false, false, false,
        false, false, false, false, false, false, false, false, false, false, false,
    ],
    // ZOMBIE_GATLING_HEAD
    [
        false, false, false, false, false, false, false, false, false, false, false, false, false,
        false, false, false, false, false, false, false, false, false, false, false, false, false,
        false, false, false, false, false, false, false, false, false, false, false, false, false,
        false, false, false, false, false, false, false, false, false, false, false,
    ],
    // ZOMBIE_SQUASH_HEAD
    [
        false, false, false, false, false, false, false, false, false, false, false, false, false,
        false, false, false, false, false, false, false, false, false, false, false, false, false,
        false, false, false, false, false, false, false, false, false, false, false, false, false,
        false, false, false, false, false, false, false, false, false, false, false,
    ],
    // ZOMBIE_TALLNUT_HEAD
    [
        false, false, false, false, false, false, false, false, false, false, false, false, false,
        false, false, false, false, false, false, false, false, false, false, false, false, false,
        false, false, false, false, false, false, false, false, false, false, false, false, false,
        false, false, false, false, false, false, false, false, false, false, false,
    ],
    // ZOMBIE_REDEYE_GARGANTUAR
    [
        false, false, false, false, false, false, false, false, false, false, false, false, false,
        false, false, false, false, false, false, false, false, false, false, false, false, false,
        false, false, false, false, false, false, false, false, false, false, false, false, false,
        false, false, false, false, false, false, false, false, false, false, false,
    ],
];

/// ref: ZOMBIE_WAVE_CUTSCENE (Zombie.h:80) -- a zombie the intro placed.
pub const ZOMBIE_WAVE_CUTSCENE: i32 = -2;
/// ref: ZOMBIE_WAVE_DEBUG (Zombie.h:79)
pub const ZOMBIE_WAVE_DEBUG: i32 = -1;
/// ref: ZOMBIE_INVALID (-1) as the u32 the wave arrays store.
pub const ZOMBIE_INVALID_WORD: u32 = u32::MAX;

/// The picker `PickZombieWaves` carries through one level.
/// // ref: struct ZombiePicker (Board.h)
#[derive(Debug, Clone)]
pub struct ZombiePicker {
    /// ref: mZombieCount
    pub zombie_count: i32,
    /// ref: mZombiePoints
    pub zombie_points: i32,
    /// ref: mZombieTypeCount[NUM_ZOMBIE_TYPES]
    pub zombie_type_count: [i32; 33],
    /// ref: mAllWavesZombieTypeCount[NUM_ZOMBIE_TYPES]
    pub all_waves_zombie_type_count: [i32; 33],
}

impl Default for ZombiePicker {
    fn default() -> Self {
        Self {
            zombie_count: 0,
            zombie_points: 0,
            zombie_type_count: [0; 33],
            all_waves_zombie_type_count: [0; 33],
        }
    }
}

impl ZombiePicker {
    /// ref: ZombiePickerInitForWave (534-539)
    pub fn init_for_wave(&mut self) {
        self.zombie_count = 0;
        self.zombie_points = 0;
        self.zombie_type_count = [0; 33];
    }

    /// ref: ZombiePickerInit (541-545)
    pub fn init(&mut self) {
        self.init_for_wave();
        self.all_waves_zombie_type_count = [0; 33];
    }
}
/// ref: PickBackground (843-985) -- the mode/level -> background table.
pub fn pick_background(mode: GameMode, level: i32, is_scary_potter: bool) -> BackgroundType {
    use GameMode::*;
    match mode {
        GamemodeAdventure => {
            if level <= LEVELS_PER_AREA {
                BackgroundType::Background1Day
            } else if level <= 2 * LEVELS_PER_AREA {
                BackgroundType::Background2Night
            } else if level <= 3 * LEVELS_PER_AREA {
                BackgroundType::Background3Pool
            } else if is_scary_potter {
                BackgroundType::Background2Night
            } else if level <= 4 * LEVELS_PER_AREA {
                BackgroundType::Background4Fog
            } else if level < NUM_LEVELS {
                BackgroundType::Background5Roof
            } else if level == NUM_LEVELS {
                BackgroundType::Background6Boss
            } else {
                BackgroundType::Background1Day
            }
        }
        // ref: 882-900 -- the day-lawn modes
        GamemodeSurvivalNormalStage1
        | GamemodeSurvivalHardStage1
        | GamemodeSurvivalEndlessStage1
        | GamemodeChallengeWarAndPeas
        | GamemodeChallengeWallnutBowling
        | GamemodeChallengeSlotMachine
        | GamemodeChallengeSeeingStars
        | GamemodeChallengeWallnutBowling2
        | GamemodeChallengeArtChallengeWallnut
        | GamemodeChallengeSunnyDay
        | GamemodeChallengeResodded
        | GamemodeChallengeBigTime
        | GamemodeChallengeArtChallengeSunflower
        | GamemodeChallengeIce
        | GamemodeChallengeShovel
        | GamemodeChallengeSquirrel => BackgroundType::Background1Day,
        // ref: 901-930 -- the night modes
        GamemodeSurvivalNormalStage2
        | GamemodeSurvivalHardStage2
        | GamemodeSurvivalEndlessStage2
        | GamemodeChallengeBeghouled
        | GamemodeChallengeBeghouledTwist
        | GamemodeChallengePortalCombat
        | GamemodeChallengeWhackAZombie
        | GamemodeChallengeGraveDanger => BackgroundType::Background2Night,
        // ref: 932-943 -- the pool modes
        GamemodeSurvivalNormalStage3
        | GamemodeSurvivalHardStage3
        | GamemodeSurvivalEndlessStage3
        | GamemodeChallengeLittleTrouble
        | GamemodeChallengeBobsledBonanza
        | GamemodeChallengeSpeed
        | GamemodeChallengeLastStand
        | GamemodeChallengeWarAndPeas2
        | GamemodeUpsell
        | GamemodeIntro => BackgroundType::Background3Pool,
        // ref: 945-953 -- the fog modes
        GamemodeSurvivalNormalStage4
        | GamemodeSurvivalHardStage4
        | GamemodeSurvivalEndlessStage4
        | GamemodeChallengeRainingSeeds
        | GamemodeChallengeInvisighoul
        | GamemodeChallengeAirRaid
        | GamemodeChallengeStormyNight => BackgroundType::Background4Fog,
        // ref: 955-963 -- the roof modes
        GamemodeSurvivalNormalStage5
        | GamemodeSurvivalHardStage5
        | GamemodeSurvivalEndlessStage5
        | GamemodeChallengeColumn
        | GamemodeChallengePogoParty
        | GamemodeChallengeHighGravity
        | GamemodeChallengeBungeeBlitz => BackgroundType::Background5Roof,
        GamemodeChallengeFinalBoss => BackgroundType::Background6Boss,
        GamemodeChallengeZombiquarium => BackgroundType::BackgroundZombiquarium,
        GamemodeChallengeZenGarden => BackgroundType::BackgroundGreenhouse,
        GamemodeTreeOfWisdom => BackgroundType::BackgroundTreeofwisdom,
        // ref: 981-984 -- the scary-potter / I-Zombie modes all run at night
        other => {
            let value = other as i32;
            if (GamemodeScaryPotter1 as i32..=GamemodeScaryPotterEndless as i32).contains(&value)
                || (GamemodePuzzleIZombie1 as i32..=GamemodePuzzleIZombieEndless as i32)
                    .contains(&value)
            {
                BackgroundType::Background2Night
            } else {
                BackgroundType::Background1Day
            }
        }
    }
}

/// ref: the `mPlantRow` block of PickBackground (987-1047).
pub fn default_plant_rows(background: BackgroundType) -> [PlantRowType; MAX_GRID_SIZE_Y] {
    use PlantRowType::*;
    match background {
        BackgroundType::Background3Pool
        | BackgroundType::BackgroundZombiquarium
        | BackgroundType::Background4Fog => [
            PlantrowNormal,
            PlantrowNormal,
            PlantrowPool,
            PlantrowPool,
            PlantrowNormal,
            PlantrowNormal,
        ],
        _ => [
            PlantrowNormal,
            PlantrowNormal,
            PlantrowNormal,
            PlantrowNormal,
            PlantrowNormal,
            PlantrowDirt,
        ],
    }
}

/// ref: 996-1010 -- the rows that are still dirt on a first-time level.
pub fn first_time_dirt_rows(level: i32) -> &'static [i32] {
    match level {
        1 => &[0, 1, 3, 4],
        2 | 3 => &[0, 4],
        _ => &[],
    }
}

/// ref: the grid-square fill of PickBackground (1049-1066).
pub fn fill_grid_squares(board: &mut Board) {
    for x in 0..MAX_GRID_SIZE_X {
        for y in 0..MAX_GRID_SIZE_Y {
            let row = board.plant_row(y as i32);
            let square = match row {
                PlantRowType::PlantrowDirt => GridSquareType::GridsquareDirt,
                PlantRowType::PlantrowPool => GridSquareType::GridsquarePool,
                PlantRowType::PlantrowHighGround if (4..=8).contains(&x) => {
                    GridSquareType::GridsquareHighGround
                }
                _ => GridSquareType::GridsquareGrass,
            };
            board.set_grid_square_type(x, y, square);
        }
    }
}

/// ref: the gravestone block of PickBackground (Board.cpp:1068-1134).
///
/// Night levels scatter stones over the right-hand columns:
///
/// * Grave Danger: columns 6-8, 1-3 stones each;
/// * Whack-a-Zombie: nine stones placed by `WhackAZombiePlaceGraves`
///   (preferring squares that already hold a plant);
/// * every other night level: a fixed per-level table of (column, count).
///
/// The draws come from a local level RNG (`MTRand(GetLevelRandSeed())`),
/// not the board's own generator, so a replay lands every stone on the same
/// square. `PickSpecialGraveStone` then marks one of them special.
///
/// The C++ gates the whole block on `StageHasGraveStones()`, which reads the
/// background the board already holds (set by `pick_background` at 961).
fn place_level_gravestones(board: &mut Board, facts: &InitLevelFacts) {
    // ref: 1068 -- MTRand aLevelRNG(GetLevelRandSeed())
    let seed = board.level_rand_seed(
        facts.player_id,
        board.finished_adventure as i32,
        board.challenge.survival_stage,
    );
    let mut level_rng = MTRand::with_seed(seed as u32);

    // ref: 1069 -- StageHasGraveStones()
    if !board.stage_has_grave_stones() {
        // The C++ still runs PickSpecialGraveStone at 1134; with no stones it
        // is a no-op.
        board.pick_special_grave_stone();
        return;
    }

    // ref: 1071-1076 -- GRAVE_DANGER
    if facts.mode == GameMode::GamemodeChallengeGraveDanger {
        for (column, range) in [(6, (1, 2)), (7, (1, 3)), (8, (2, 3))] {
            let count = rand_range_int(&mut level_rng, range.0, range.1);
            board.add_grave_stones(column, count, &mut level_rng);
        }
    } else if facts.is_whack_a_zombie {
        // ref: 1077-1080 -- WhackAZombiePlaceGraves(9)
        whack_a_zombie_place_graves_on_board(board, 9);
    } else if board.base.background == BackgroundType::Background2Night {
        // ref: 1081-1132 -- the per-level night table
        let level = facts.level;
        let is_survival_normal = matches!(
            facts.mode,
            GameMode::GamemodeSurvivalNormalStage1
                | GameMode::GamemodeSurvivalNormalStage2
                | GameMode::GamemodeSurvivalNormalStage3
                | GameMode::GamemodeSurvivalNormalStage4
                | GameMode::GamemodeSurvivalNormalStage5
        );
        let is_adventure_mode = facts.mode == GameMode::GamemodeAdventure;
        let table: &[(i32, i32)] = if is_survival_normal {
            &[(5, 1), (6, 1), (7, 1), (8, 2)]
        } else if !is_adventure_mode {
            &[(4, 1), (5, 1), (6, 2), (7, 2), (8, 3)]
        } else if matches!(level, 11..=13) {
            &[(6, 1), (7, 1), (8, 2)]
        } else if matches!(level, 14 | 16) {
            &[(5, 1), (6, 1), (7, 2), (8, 3)]
        } else if matches!(level, 17..=19) {
            &[(4, 1), (5, 2), (6, 2), (7, 3), (8, 3)]
        } else if level >= 20 {
            &[(3, 1), (4, 2), (5, 2), (6, 2), (7, 3), (8, 3)]
        } else {
            // ref: 1128-1131 -- PVZP_ASSERT(false)
            &[]
        };
        for (column, count) in table {
            board.add_grave_stones(*column, *count, &mut level_rng);
        }
    }

    // ref: 1134 -- PickSpecialGraveStone
    board.pick_special_grave_stone();
}

/// ref: Challenge::WhackAZombiePlaceGraves (Challenge.cpp:2491-2532) on a
/// live board: pick cells from columns 3..8 (weight 1 on a cell holding any
/// plant, 100000 otherwise), kill every plant on the picked cell and drop a
/// gravestone there.
pub(crate) fn whack_a_zombie_place_graves_on_board(board: &mut Board, grave_count: i32) {
    let mut picks: Vec<(i32, i32, i32)> = Vec::new();
    for col in 3..MAX_GRID_SIZE_X as i32 {
        for row in 0..MAX_GRID_SIZE_Y as i32 {
            if !board.can_add_grave_stone_at(col, row) {
                continue;
            }
            // ref: WhackAZombiePlaceGraves 2504 -- GetTopPlantAt(aCol, aRow,
            // TOPPLANT_ANY): any live plant in the cell (flying, normal,
            // pumpkin or the under plant).
            let on_lawn = board.plants_on_lawn(col, row);
            let has_plant = on_lawn.flying_plant.is_some()
                || on_lawn.normal_plant.is_some()
                || on_lawn.pumpkin_plant.is_some()
                || on_lawn.under_plant.is_some();
            picks.push((col, row, if has_plant { 1 } else { 100_000 }));
        }
    }
    let count = grave_count.min(picks.len() as i32);
    if picks.is_empty() || count <= 0 {
        return;
    }
    for _ in 0..count {
        // the pick draws from the board RNG (Sexy::Rand in the C++), and so
        // does AddAGraveStone's `-Rand(50)` right after it: keep that order
        let Some(index) = weighted_pick_index(&picks, &mut board.rand) else {
            break;
        };
        let (col, row, _) = picks[index];
        // ref: 2519-2527 -- the plants on that square die as the stone lands
        for index in 0..board.plants.max_used_count() {
            let kill = board
                .plants
                .get_at(index)
                .map(|p| !p.dead && p.plant_col == col && p.row == row)
                .unwrap_or(false);
            if kill {
                if let Some(plant) = board.plants.get_at_mut(index) {
                    plant.dead = true;
                }
            }
        }
        board.add_a_grave_stone(col, row);
        picks[index].2 = 0;
    }
}

/// ref: CanZombieSpawnOnLevel (2336-2351).
pub fn can_zombie_spawn_on_level(
    zombie_type: ZombieType,
    level: i32,
    can_spawn_yetis: bool,
) -> bool {
    if zombie_type == ZombieType::ZombieYeti {
        return can_spawn_yetis;
    }
    let Some(def) = zombie_def(zombie_type) else {
        return false;
    };
    if level < def.starting_level || def.pick_weight == 0 {
        return false;
    }
    let index = (level - 1).clamp(0, NUM_LEVELS - 1) as usize;
    ZOMBIE_ALLOWED_LEVELS
        .get(zombie_type as usize)
        .map(|row| row[index])
        .unwrap_or(false)
}

/// ref: GetIntroducedZombieType (2353-2369).
pub fn introduced_zombie_type(level: i32, can_spawn_yetis: bool) -> Option<ZombieType> {
    if level == 1 {
        return None;
    }
    for zombie_type in ZombieType::ALL {
        let Some(def) = zombie_def(zombie_type) else {
            continue;
        };
        if (zombie_type != ZombieType::ZombieYeti || can_spawn_yetis) && def.starting_level == level
        {
            return Some(zombie_type);
        }
    }
    None
}

/// ref: GetNumWavesPerFlag (520-523)
pub fn num_waves_per_flag(first_time_adventure: bool, num_waves: i32) -> i32 {
    if first_time_adventure && num_waves < 10 {
        num_waves
    } else {
        10
    }
}

/// ref: IsFlagWave (525-532)
pub fn is_flag_wave(first_time_adventure: bool, level: i32, num_waves: i32, wave: i32) -> bool {
    if first_time_adventure && level == 1 {
        return false;
    }
    let per_flag = num_waves_per_flag(first_time_adventure, num_waves).max(1);
    wave % per_flag == per_flag - 1
}

/// ref: Board::GetNumWavesPerSurvivalStage (9342-9356)
pub fn num_waves_per_survival_stage(mode: GameMode) -> i32 {
    use GameMode::*;
    match mode {
        GamemodeChallengeLastStand
        | GamemodeSurvivalNormalStage1
        | GamemodeSurvivalNormalStage2
        | GamemodeSurvivalNormalStage3
        | GamemodeSurvivalNormalStage4
        | GamemodeSurvivalNormalStage5 => 10,
        _ => 20,
    }
}
/// The facts `PickZombieWaves` reads off the app.
#[derive(Debug, Clone, Copy)]
pub struct WaveFacts {
    pub mode: GameMode,
    pub level: i32,
    pub first_time_adventure: bool,
    pub finished_adventure: bool,
    pub is_mini_boss: bool,
    pub is_whack_a_zombie: bool,
    pub is_bungee_blitz: bool,
    pub is_little_trouble: bool,
    pub is_wallnut_bowling: bool,
    pub is_stormy_night: bool,
    pub is_shovel: bool,
    pub can_spawn_yetis: bool,
    pub saw_yeti: bool,
    pub survival_stage: i32,
}

impl WaveFacts {
    fn is_adventure(&self) -> bool {
        self.mode == GameMode::GamemodeAdventure
    }
}

/// ref: PickZombieWaves (571-768). Fills `mNumWaves` and `mZombiesInWave`.
pub fn pick_zombie_waves(board: &mut Board, facts: &WaveFacts) {
    // ---- the total wave count (573-609) ------------------------------
    let num_waves = if facts.is_adventure() {
        if facts.is_whack_a_zombie {
            8
        } else {
            let mut waves = ZOMBIE_WAVES[(facts.level - 1).clamp(0, NUM_LEVELS - 1) as usize];
            // ref: 583-586 -- a replay of a finished adventure gets more waves
            if !facts.first_time_adventure && !facts.is_mini_boss {
                waves = if waves < 10 { 20 } else { waves + 10 };
            }
            waves
        }
    } else {
        let mode = facts.mode;
        let is_survival = (GameMode::GamemodeSurvivalNormalStage1 as i32
            ..=GameMode::GamemodeSurvivalEndlessStage5 as i32)
            .contains(&(mode as i32));
        if is_survival || mode == GameMode::GamemodeChallengeLastStand {
            num_waves_per_survival_stage(mode)
        } else if mode == GameMode::GamemodeChallengeZenGarden
            || mode == GameMode::GamemodeTreeOfWisdom
            || mode == GameMode::GamemodeChallengeSquirrel
        {
            0
        } else if mode == GameMode::GamemodeChallengeWhackAZombie {
            12
        } else if matches!(
            mode,
            GameMode::GamemodeChallengeWallnutBowling
                | GameMode::GamemodeChallengeAirRaid
                | GameMode::GamemodeChallengeGraveDanger
                | GameMode::GamemodeChallengeHighGravity
                | GameMode::GamemodeChallengePortalCombat
                | GameMode::GamemodeChallengeWarAndPeas
                | GameMode::GamemodeChallengeInvisighoul
        ) {
            20
        } else if facts.is_stormy_night
            || facts.is_little_trouble
            || facts.is_bungee_blitz
            || matches!(
                mode,
                GameMode::GamemodeChallengeColumn
                    | GameMode::GamemodeChallengeShovel
                    | GameMode::GamemodeChallengeWarAndPeas2
                    | GameMode::GamemodeChallengeWallnutBowling2
                    | GameMode::GamemodeChallengePogoParty
            )
        {
            30
        } else {
            40
        }
    };
    board.base.num_waves = num_waves.min(crate::board::MAX_ZOMBIE_WAVES);

    // ---- the per-wave pick (611-767) ---------------------------------
    let mut picker = ZombiePicker::default();
    let intro_type = if facts.is_adventure() {
        introduced_zombie_type(facts.level, facts.can_spawn_yetis)
    } else {
        None
    };

    for wave in 0..board.base.num_waves {
        picker.init_for_wave();
        board.base.zombies_in_wave[wave as usize][0] = ZOMBIE_INVALID_WORD;

        let is_flag = is_flag_wave(
            facts.first_time_adventure,
            facts.level,
            board.base.num_waves,
            wave,
        );
        let is_final = wave == board.base.num_waves - 1;

        // ref: 624-631 -- Bungee Blitz flag waves are five bungees
        if facts.is_bungee_blitz && is_flag {
            for _ in 0..5 {
                put_zombie_in_wave(board, &mut picker, ZombieType::ZombieBungee, wave);
            }
            if !is_final {
                continue;
            }
        }

        // ref: 633-649 -- the wave's zombie budget
        picker.zombie_points = if facts.mode == GameMode::GamemodeChallengeLastStand {
            (facts.survival_stage * num_waves_per_survival_stage(facts.mode) + wave + 10) * 2 / 5
                + 1
        } else if facts.is_adventure() && facts.finished_adventure && facts.level != 5 {
            wave * 2 / 5 + 1
        } else {
            wave / 3 + 1
        };

        // ref: 651-664 -- a flag wave leads with plain zombies and the flag
        if is_flag {
            let plain = picker.zombie_points.min(8);
            picker.zombie_points = (picker.zombie_points as f32 * 2.5) as i32;
            if facts.mode != GameMode::GamemodeChallengeWarAndPeas
                && facts.mode != GameMode::GamemodeChallengeWarAndPeas2
            {
                for _ in 0..plain {
                    put_zombie_in_wave(board, &mut picker, ZombieType::ZombieNormal, wave);
                }
                put_zombie_in_wave(board, &mut picker, ZombieType::ZombieFlag, wave);
            }
        }

        // ref: 666-686 -- the level multipliers
        if facts.mode == GameMode::GamemodeChallengeColumn {
            picker.zombie_points *= 6;
        } else if facts.is_little_trouble || facts.is_wallnut_bowling {
            picker.zombie_points *= 4;
        } else if facts.is_mini_boss || (facts.is_stormy_night && facts.is_adventure()) {
            // ref: 675-682 -- the mini-boss and the adventure stormy night
            // both triple the budget
            picker.zombie_points *= 3;
        } else if facts.is_shovel
            || facts.is_bungee_blitz
            || facts.mode == GameMode::GamemodeChallengePortalCombat
            || facts.mode == GameMode::GamemodeChallengeInvisighoul
        {
            picker.zombie_points *= 2;
        }

        // ref: 688-715 -- the newly introduced zombie gets a fixed slot
        if let Some(intro) = intro_type {
            if intro != ZombieType::ZombieDuckyTube {
                let spawn_intro = match intro {
                    ZombieType::ZombieDigger | ZombieType::ZombieBalloon => {
                        wave + 1 == 7 || is_final
                    }
                    ZombieType::ZombieYeti => wave == board.base.num_waves / 2 && !facts.saw_yeti,
                    _ => wave == board.base.num_waves / 2 || is_final,
                };
                if spawn_intro {
                    put_zombie_in_wave(board, &mut picker, intro, wave);
                }
            }
        }

        // ref: 717-721 -- level 50's final wave brings a Gargantuar
        if facts.level == NUM_LEVELS && is_final {
            put_zombie_in_wave(board, &mut picker, ZombieType::ZombieGargantuar, wave);
        }
        // ref: 722-726 -- the final adventure wave holds every type of the level
        if facts.is_adventure() && is_final {
            put_in_missing_zombies(board, &mut picker, wave, facts);
        }
        // ref: 727-759 -- the Column challenge's fixed spawns
        if facts.mode == GameMode::GamemodeChallengeColumn {
            if wave % 10 == 5 {
                for _ in 0..10 {
                    put_zombie_in_wave(board, &mut picker, ZombieType::ZombieLadder, wave);
                }
            }
            if wave % 10 == 8 {
                for _ in 0..10 {
                    put_zombie_in_wave(board, &mut picker, ZombieType::ZombieJackInTheBox, wave);
                }
            }
            if wave == 19 {
                for _ in 0..3 {
                    put_zombie_in_wave(board, &mut picker, ZombieType::ZombieGargantuar, wave);
                }
            }
            if wave == 29 {
                for _ in 0..5 {
                    put_zombie_in_wave(board, &mut picker, ZombieType::ZombieGargantuar, wave);
                }
            }
        }

        // ref: 761-766 -- spend the rest of the budget on random picks
        while picker.zombie_points > 0 && picker.zombie_count < crate::board::MAX_ZOMBIES_IN_WAVE {
            let picked = pick_zombie_type(board, &picker, wave, facts);
            put_zombie_in_wave(board, &mut picker, picked, wave);
        }
    }
}

/// ref: PutZombieInWave (547-558)
fn put_zombie_in_wave(board: &mut Board, picker: &mut ZombiePicker, zombie: ZombieType, wave: i32) {
    let wave_index = wave as usize;
    let slot = picker.zombie_count as usize;
    if wave_index >= crate::board::MAX_ZOMBIE_WAVES as usize
        || slot >= crate::board::MAX_ZOMBIES_IN_WAVE as usize
    {
        return;
    }
    board.base.zombies_in_wave[wave_index][slot] = zombie as i32 as u32;
    picker.zombie_count += 1;
    // ref: 551-554 -- the next slot is marked invalid so the reader stops
    let next = picker.zombie_count as usize;
    if next < crate::board::MAX_ZOMBIES_IN_WAVE as usize {
        board.base.zombies_in_wave[wave_index][next] = ZOMBIE_INVALID_WORD;
    }
    let value = zombie_def(zombie).map(|d| d.zombie_value).unwrap_or(0);
    picker.zombie_points -= value;
    if let Some(slot) = picker.zombie_type_count.get_mut(zombie as usize) {
        *slot += 1;
    }
    if let Some(slot) = picker.all_waves_zombie_type_count.get_mut(zombie as usize) {
        *slot += 1;
    }
}

/// ref: PutInMissingZombies (560-569).
fn put_in_missing_zombies(
    board: &mut Board,
    picker: &mut ZombiePicker,
    wave: i32,
    facts: &WaveFacts,
) {
    for zombie in ZombieType::ALL {
        if zombie == ZombieType::ZombieInvalid || zombie == ZombieType::ZombieYeti {
            continue;
        }
        let index = zombie as usize;
        if index >= picker.zombie_type_count.len() {
            continue;
        }
        if picker.zombie_type_count[index] <= 0
            && can_zombie_spawn_on_level(zombie, facts.level, facts.can_spawn_yetis)
        {
            put_zombie_in_wave(board, picker, zombie, wave);
        }
    }
}

/// ref: PickZombieType (2399-2484) -- the weighted pick over the allowed set.
fn pick_zombie_type(
    board: &mut Board,
    picker: &ZombiePicker,
    wave: i32,
    facts: &WaveFacts,
) -> ZombieType {
    let mut weights: Vec<(i32, i32, i32)> = Vec::new();
    for zombie in ZombieType::ALL {
        if zombie == ZombieType::ZombieInvalid {
            continue;
        }
        let index = zombie as usize;
        if index >= board.base.zombie_allowed.len() || !board.base.zombie_allowed[index] {
            continue;
        }
        let Some(def) = zombie_def(zombie) else {
            continue;
        };
        // ref: 2412-2419 -- endless survival only lets bungees in flag waves
        if zombie == ZombieType::ZombieBungee
            && is_survival_endless(facts.mode)
            && !is_flag_wave(
                facts.first_time_adventure,
                facts.level,
                board.base.num_waves,
                wave,
            )
        {
            continue;
        }
        // ref: 2420-2434 -- the first allowed wave and the point cost
        if facts.mode != GameMode::GamemodeChallengePogoParty
            && facts.mode != GameMode::GamemodeChallengeBobsledBonanza
            && facts.mode != GameMode::GamemodeChallengeAirRaid
        {
            let mut first_allowed = def.first_allowed_wave;
            if is_survival_endless(facts.mode) {
                // ref: 2424-2429 -- endless pulls the debut wave earlier
                let flags = 0; // GetSurvivalFlagsCompleted is the survival batch
                let shift = crate::curve::animate_curve(
                    18,
                    50,
                    flags,
                    0,
                    15,
                    crate::enums::PvzpCurves::CurveLinear,
                );
                first_allowed = (first_allowed - shift).max(1);
            }
            if wave + 1 < first_allowed || picker.zombie_points < def.zombie_value {
                continue;
            }
        }
        weights.push((index as i32, 0, def.pick_weight));
    }
    match weighted_pick_index(&weights, &mut board.rand) {
        Some(i) => ZombieType::try_from(weights[i].0).unwrap_or(ZombieType::ZombieNormal),
        None => ZombieType::ZombieNormal,
    }
}

/// ref: LawnApp::IsSurvivalEndless -- the endless stages only.
fn is_survival_endless(mode: GameMode) -> bool {
    (GameMode::GamemodeSurvivalEndlessStage1 as i32
        ..=GameMode::GamemodeSurvivalEndlessStage5 as i32)
        .contains(&(mode as i32))
}
/// ref: InitZombieWavesForLevel (1137-1149)
pub fn init_zombie_waves_for_level(board: &mut Board, level: i32, can_spawn_yetis: bool) {
    board.base.zombie_allowed = [false; crate::save::board_base::MAX_ZOMBIE_ALLOWED];
    for zombie in ZombieType::ALL {
        if zombie == ZombieType::ZombieInvalid {
            continue;
        }
        let index = zombie as usize;
        if index >= board.base.zombie_allowed.len() {
            continue;
        }
        board.base.zombie_allowed[index] =
            can_zombie_spawn_on_level(zombie, level, can_spawn_yetis);
    }
}

/// ref: InitZombieWaves (1183-1220)
pub fn init_zombie_waves(board: &mut Board, facts: &WaveFacts) {
    if facts.is_whack_a_zombie {
        // ref: Board::InitZombieWavesForLevel (1139-1143) -> Challenge::InitZombieWaves
        // (Challenge.cpp:2380-2385) -- the whack-a-zombie roster is the three
        // grave risers, for adventure 2-5 and the challenge mode alike
        board.base.zombie_allowed.fill(false);
        for zombie in [
            ZombieType::ZombieNormal,
            ZombieType::ZombieTrafficCone,
            ZombieType::ZombiePail,
        ] {
            board.base.zombie_allowed[zombie as usize] = true;
        }
    } else {
        init_zombie_waves_for_level(board, facts.level, facts.can_spawn_yetis);
    }
    pick_zombie_waves(board, facts);

    board.base.current_wave = 0;
    board.base.total_spawned_waves = 0;
    board.base.zombie_countdown = if facts.first_time_adventure && facts.level == 2 {
        ZOMBIE_COUNTDOWN * 2
    } else if (GameMode::GamemodeSurvivalNormalStage1 as i32
        ..=GameMode::GamemodeSurvivalEndlessStage5 as i32)
        .contains(&(facts.mode as i32))
        && facts.survival_stage > 0
    {
        ZOMBIE_COUNTDOWN_RANGE
    } else {
        ZOMBIE_COUNTDOWN_FIRST_WAVE
    };
    board.base.zombie_health_wave_start = 0;
    board.base.last_bungee_wave = 0;
    board.base.progress_meter_width = 0;
    board.base.huge_wave_countdown = 0;
    board.base.level_award_spawned = false;
    board.base.zombie_countdown_start = board.base.zombie_countdown;
    board.base.zombie_health_to_next_wave = -1;
}

/// The facts `InitLevel` reads off the app.
#[derive(Debug, Clone, Copy)]
pub struct InitLevelFacts {
    pub mode: GameMode,
    pub level: i32,
    pub first_time_adventure: bool,
    /// `mApp->IsAdventureMode()` -- `mode == GAMEMODE_ADVENTURE` and nothing
    /// else.
    ///
    /// The opening cinematic runs in `GAMEMODE_INTRO` (GameSelector.cpp:771-774),
    /// which is *not* an adventure mode, so a first playthrough's 1-1 is not
    /// first-time adventure while its cinematic plays. `IsFirstTimeAdventureMode`
    /// is the `adventure_mode && !first_time_adventure` pair below, which is why
    /// the two facts travel separately: the cinematic's pool board takes the
    /// fixed bank and no first-time dirt, and the level that follows does the
    /// opposite.
    pub adventure_mode: bool,
    pub is_izombie: bool,
    pub is_scary_potter: bool,
    pub is_whack_a_zombie: bool,
    pub packet_upgrades: i32,
    pub seeds_available: i32,
    pub can_spawn_yetis: bool,
    /// ref: `mPlayerInfo->mId` -- Board::GetLevelRandSeed (Board.cpp:772)
    /// adds it to the seed, so the gravestone layout differs per profile.
    pub player_id: i32,
}

/// ref: Board::InitLevel (1323-1525) -- the parts the port models.
///
/// The gravestone placement (1068-1134) and the challenge hooks (1524) land
/// with their own batches; everything that decides the lawn, the sun meter,
/// the seed bank and the wave plan is here.
pub fn init_level(board: &mut Board, facts: &InitLevelFacts) {
    board.base.main_counter = 0;
    // ref: Board::InitLevel (Board.cpp:1325-1326) -- both counters restart
    board.board_update_counter = 0;
    board.base.enable_gravestones = false;
    board.base.sod_position = 0;

    // ref: 1337 -- PickBackground
    let background = pick_background(facts.mode, facts.level, facts.is_scary_potter);
    board.base.background = background;
    board.stage = crate::board::StageFlags::from_background(background);
    board.game_mode = facts.mode;
    board.base.level = facts.level;
    // ref: mApp->IsFirstTimeAdventureMode() -- IsFlagWave reads it every tick
    board.first_time_adventure = facts.first_time_adventure;

    // ref: 987-1010 -- the plant rows, then the first-time adventure dirt
    let mut rows = default_plant_rows(background);
    if matches!(
        background,
        BackgroundType::Background1Day
            | BackgroundType::BackgroundGreenhouse
            | BackgroundType::BackgroundTreeofwisdom
    ) && facts.first_time_adventure
        && facts.adventure_mode
    {
        for row in first_time_dirt_rows(facts.level) {
            rows[*row as usize] = PlantRowType::PlantrowDirt;
        }
    } else if facts.mode == GameMode::GamemodeChallengeResodded {
        rows[0] = PlantRowType::PlantrowDirt;
        rows[4] = PlantRowType::PlantrowDirt;
    }
    for (row, kind) in rows.iter().enumerate() {
        board.set_plant_row(row as i32, *kind);
    }
    fill_grid_squares(board);
    // ref: 1068-1134 -- the gravestone layout of the night (and night-mode)
    // levels, drawn from the level's own RNG so a replay lands them in the
    // same squares, then one of them is marked "special".
    place_level_gravestones(board, facts);

    // ref: 1338 -- InitZombieWaves
    let wave_facts = WaveFacts {
        mode: facts.mode,
        level: facts.level,
        first_time_adventure: facts.first_time_adventure,
        finished_adventure: !facts.first_time_adventure,
        is_mini_boss: facts.mode == GameMode::GamemodeAdventure
            && matches!(facts.level, 10 | 20 | 30),
        is_whack_a_zombie: facts.is_whack_a_zombie,
        is_bungee_blitz: facts.mode == GameMode::GamemodeChallengeBungeeBlitz
            || (facts.mode == GameMode::GamemodeAdventure && facts.level == 45),
        is_little_trouble: facts.mode == GameMode::GamemodeChallengeLittleTrouble
            || (facts.mode == GameMode::GamemodeAdventure && facts.level == 25),
        is_wallnut_bowling: facts.mode == GameMode::GamemodeChallengeWallnutBowling
            || facts.mode == GameMode::GamemodeChallengeWallnutBowling2
            || (facts.mode == GameMode::GamemodeAdventure && facts.level == 5),
        is_stormy_night: facts.mode == GameMode::GamemodeChallengeStormyNight
            || (facts.mode == GameMode::GamemodeAdventure && facts.level == 40),
        is_shovel: facts.mode == GameMode::GamemodeChallengeShovel,
        can_spawn_yetis: facts.can_spawn_yetis,
        saw_yeti: false,
        survival_stage: 0,
    };
    init_zombie_waves(board, &wave_facts);

    // ref: 1339-1359 -- the opening sun
    board.base.sun_money = if matches!(
        facts.mode,
        GameMode::GamemodeChallengeBeghouled
            | GameMode::GamemodeChallengeBeghouledTwist
    ) || facts.is_scary_potter
        // ref: 1340 -- IsWhackAZombieLevel covers adventure 2-5 as well as the
        // challenge mode
        || facts.is_whack_a_zombie
    {
        0
    } else if facts.mode == GameMode::GamemodeChallengeLastStand {
        5000
    } else if facts.is_izombie || (facts.first_time_adventure && facts.level == 1) {
        // ref: 1348-1355 -- I-Zombie and the first level both open at 150
        150
    } else {
        50
    };

    // ref: 1361-1374 -- the row picking history and the first sun
    board.base.wave_row_got_lawn_mowered = [-100; MAX_GRID_SIZE_Y];
    board.base.ice_min_x = [crate::constants::BOARD_ICE_START; MAX_GRID_SIZE_Y];
    board.base.ice_timer = [0; MAX_GRID_SIZE_Y];
    board.base.ice_particle_id = [0; MAX_GRID_SIZE_Y];
    for (row, entry) in board.base.row_picking_array.iter_mut().enumerate() {
        *entry = crate::save::board_base::SmoothArray {
            item: row as i32,
            ..Default::default()
        };
    }
    // ref: InitLevel 1375 -- every level starts with a clean advice history,
    // which is what lets DisplayAdvice's one-shot hints fire again on a replay.
    board.base.help_displayed = [false; crate::save::board_base::NUM_ADVICE_TYPES];
    board.base.num_suns_fallen = 0;
    if !board.stage.is_night {
        // ref: 1373 -- RandRangeInt(425, 700)
        board.base.sun_countdown = rand_range_int(&mut board.rand, SUN_COUNTDOWN, 700);
    }

    // ref: 1376-1385 -- the seed bank's slot count and packet positions
    let num_packets = board.num_seeds_in_bank(facts.packet_upgrades, facts.seeds_available);
    board.seed_bank.update_width(num_packets);
    let conveyor = board.has_conveyor_belt_seed_bank();
    for index in 0..crate::constants::SEEDBANK_MAX {
        let packet = &mut board.seed_packets[index as usize];
        packet.x = SeedBank::packet_position_x(index, num_packets, false, conveyor);
        packet.y = 8;
        packet.packet_type = SeedType::SeedNone;
        packet.active = false;
        packet.refreshing = false;
        packet.refresh_counter = 0;
    }
    board.seed_bank.num_packets = num_packets;

    // ref: 1386-1514 -- the modes whose bank is fixed
    fill_fixed_seed_bank(board, facts, num_packets);

    // ref: 1517-1518
    board.base.paused = false;
    board.base.out_of_money_counter = 0;

    // ref: 1519-1523 -- fog levels start with the fog pushed right and a
    // 200-tick blow-back countdown, so the fog rolls in once the level plays.
    if board.stage_has_fog() {
        board.base.fog_blown_countdown = 200;
        // ref: mFogOffset = 1065 - LeftFogColumn() * 80 (int, stored as float)
        board.base.fog_offset = (1065 - board.left_fog_column() * 80) as f32;
    }
}

/// ref: the fixed-bank branches of InitLevel (1386-1514).
fn fill_fixed_seed_bank(board: &mut Board, facts: &InitLevelFacts, num_packets: i32) {
    use SeedType::*;
    fn set(board: &mut Board, num_packets: i32, index: i32, seed: SeedType) {
        if index < num_packets && index < crate::constants::SEEDBANK_MAX {
            board.seed_packets[index as usize].set_packet_type(
                seed,
                SeedType::SeedNone,
                false,
                false,
            );
        }
    }
    match facts.mode {
        GameMode::GamemodeChallengeSlotMachine => {
            set(board, num_packets, 0, SeedSunflower);
            set(board, num_packets, 1, SeedPeashooter);
            set(board, num_packets, 2, SeedSnowpea);
        }
        GameMode::GamemodeChallengeIce => {
            for (index, seed) in [
                SeedPeashooter,
                SeedCherrybomb,
                SeedWallnut,
                SeedRepeater,
                SeedSnowpea,
                SeedChomper,
            ]
            .into_iter()
            .enumerate()
            {
                set(board, num_packets, index as i32, seed);
            }
        }
        GameMode::GamemodeChallengeZombiquarium => {
            set(board, num_packets, 0, SeedZombiquariumSnorkle);
            set(board, num_packets, 1, SeedZombiquariumTrophy);
        }
        _ if facts.is_scary_potter => set(board, num_packets, 0, SeedCherrybomb),
        _ if facts.is_whack_a_zombie => {
            set(board, num_packets, 0, SeedPotatomine);
            set(board, num_packets, 1, SeedGravebuster);
            set(
                board,
                num_packets,
                2,
                if facts.mode == GameMode::GamemodeAdventure {
                    SeedCherrybomb
                } else {
                    SeedIceshroom
                },
            );
        }
        // ref: 1506-1514 -- no chooser and no conveyor: the bank holds the
        // first N seed types in order
        _ => {
            // ref: ChooseSeedsOnCurrentLevel -- the first-time tutorial levels
            // (1-7) are filled by the seed chooser, not here. `IsFirstTime
            // AdventureMode()` is `IsAdventureMode() && !HasFinishedAdventure()`,
            // so the cinematic's GAMEMODE_INTRO board is *not* first-time
            // adventure and falls through to the fill below, exactly as the
            // C++ does.
            let first_time_adventure = facts.adventure_mode && !facts.first_time_adventure;
            if board.choose_seeds_on_current_level(first_time_adventure)
                || board.has_conveyor_belt_seed_bank()
            {
                return;
            }
            for index in 0..num_packets {
                if index >= crate::constants::SEEDBANK_MAX {
                    break;
                }
                let seed = SeedType::try_from(index).unwrap_or(SeedNone);
                board.seed_packets[index as usize].set_packet_type(
                    seed,
                    SeedType::SeedNone,
                    false,
                    false,
                );
            }
        }
    }
}

/// ref: RandRangeInt -- `min + Rand(max - min + 1)`
pub fn rand_range_int(rng: &mut MTRand, min: i32, max: i32) -> i32 {
    let span = (max - min + 1).max(1);
    min + rng.next_bounded(span as u32) as i32
}
/// ref: Board::RowCanHaveZombies (5808-5814)
pub fn row_can_have_zombies(board: &Board, row: i32) -> bool {
    if !(0..MAX_GRID_SIZE_Y as i32).contains(&row) {
        return false;
    }
    (board.game_mode == GameMode::GamemodeChallengeResodded && row <= 4)
        || board.plant_row(row) != PlantRowType::PlantrowDirt
}

/// ref: Zombie::ZombieTypeCanGoInPool (Zombie.cpp:8270-8291)
pub fn zombie_type_can_go_in_pool(zombie_type: ZombieType) -> bool {
    matches!(
        zombie_type,
        ZombieType::ZombieNormal
            | ZombieType::ZombieTrafficCone
            | ZombieType::ZombiePail
            | ZombieType::ZombieFlag
            | ZombieType::ZombieSnorkel
            | ZombieType::ZombieDolphinRider
            | ZombieType::ZombiePeaHead
            | ZombieType::ZombieWallnutHead
            | ZombieType::ZombieJalapenoHead
            | ZombieType::ZombieGatlingHead
            | ZombieType::ZombieTallnutHead
    )
}

/// ref: Zombie::ZombieTypeCanGoOnHighGround (Zombie.cpp:8293-8296)
pub fn zombie_type_can_go_on_high_ground(zombie_type: ZombieType) -> bool {
    zombie_type != ZombieType::ZombieZamboni && zombie_type != ZombieType::ZombieBobsled
}

/// ref: Board::IsZombieTypePoolOnly (2486-2489)
pub fn is_zombie_type_pool_only(zombie_type: ZombieType) -> bool {
    matches!(
        zombie_type,
        ZombieType::ZombieSnorkel | ZombieType::ZombieDolphinRider
    )
}

/// ref: RowCanHaveZombieType (2491-2544)
pub fn row_can_have_zombie_type(board: &Board, row: i32, zombie_type: ZombieType) -> bool {
    if !row_can_have_zombies(board, row) {
        return false;
    }
    let row_type = board.plant_row(row);
    if board.game_mode == GameMode::GamemodeChallengeResodded
        && row_type == PlantRowType::PlantrowDirt
        && board.base.current_wave < 5
    {
        return false;
    }
    if row_type == PlantRowType::PlantrowPool
        && !zombie_type_can_go_in_pool(zombie_type)
        && zombie_type != ZombieType::ZombieBalloon
    {
        return false;
    }
    if row_type == PlantRowType::PlantrowHighGround
        && !zombie_type_can_go_on_high_ground(zombie_type)
    {
        return false;
    }

    let current_wave = board.base.current_wave;
    if row_type == PlantRowType::PlantrowPool {
        if current_wave < 5 && !is_zombie_type_pool_only(zombie_type) {
            return false;
        }
    } else if is_zombie_type_pool_only(zombie_type) {
        return false;
    }
    if zombie_type == ZombieType::ZombieBobsled && board.base.ice_timer[row as usize] == 0 {
        return false;
    }
    // ref: 2531-2537 -- the top row never takes a Gargantuar outside survival
    if row == 0
        && !board.is_survival_mode()
        && matches!(
            zombie_type,
            ZombieType::ZombieGargantuar | ZombieType::ZombieRedeyeGargantuar
        )
    {
        return false;
    }
    if zombie_type != ZombieType::ZombieDancer || board.stage.has_pool() {
        return true;
    }
    // ref: 2542-2543 -- outside pool levels a dancer needs both neighbours
    row_can_have_zombies(board, row - 1) && row_can_have_zombies(board, row + 1)
}

/// ref: PvzpCalcSmoothWeight (PvzpCommon.cpp:175-190)
fn calc_smooth_weight(weight: f32, last_picked: f32, second_last_picked: f32) -> f32 {
    if weight < 1e-6 {
        return 0.0;
    }
    let expected1 = 1.0 / weight;
    let expected2 = expected1 * 2.0;
    let advanced1 = last_picked + 1.0 - expected1;
    let advanced2 = second_last_picked + 1.0 - expected2;
    let factor1 = 1.0 + advanced1 / expected1 * 2.0;
    let factor2 = 1.0 + advanced2 / expected2 * 2.0;
    let factor_final = (factor1 * 0.75 + factor2 * 0.25).clamp(0.01, 100.0);
    weight * factor_final
}

/// ref: PvzpPickFromSmoothArray (PvzpCommon.cpp:192-223) -- the row picker.
pub fn pick_from_smooth_array(
    entries: &mut [crate::save::board_base::SmoothArray],
    rng: &mut MTRand,
) -> Option<i32> {
    let count = entries.len();
    if count == 0 {
        return None;
    }
    let total: f32 = entries.iter().map(|e| e.weight).sum();
    if total <= 0.0 {
        return None;
    }
    let normalize = 1.0 / total;
    let adjusted: Vec<f32> = entries
        .iter()
        .map(|e| calc_smooth_weight(e.weight * normalize, e.last_picked, e.second_last_picked))
        .collect();
    let total_adjusted: f32 = adjusted.iter().sum();
    if total_adjusted <= 0.0 {
        return None;
    }
    let roll = rng.next_f32(total_adjusted);
    let mut accumulated = 0.0f32;
    let mut picked = count - 1;
    for (index, value) in adjusted.iter().enumerate().take(count - 1) {
        accumulated += *value;
        if roll <= accumulated {
            picked = index;
            break;
        }
    }
    update_smooth_array_pick(entries, picked);
    Some(entries[picked].item)
}

/// ref: PvzpUpdateSmoothArrayPick (PvzpCommon.cpp:225-238)
pub fn update_smooth_array_pick(
    entries: &mut [crate::save::board_base::SmoothArray],
    pick_index: usize,
) {
    for entry in entries.iter_mut() {
        if entry.weight > 0.0 {
            entry.last_picked += 1.0;
            entry.second_last_picked += 1.0;
        }
    }
    if let Some(entry) = entries.get_mut(pick_index) {
        entry.second_last_picked = entry.last_picked;
        entry.last_picked = 0.0;
    }
}

/// ref: Board::PickRowForNewZombie (2546-2595).
pub fn pick_row_for_new_zombie(board: &mut Board, zombie_type: ZombieType) -> i32 {
    use crate::enums::{GridItemState, GridItemType};
    // ref: 2548-2555 -- a rake that is attracting a zombie pulls the next
    // zombie into its row and switches to waiting for the actual victim
    let rake_row = board.grid_items.iter().find_map(|(_, item)| {
        (!item.dead
            && item.grid_item_type == GridItemType::GriditemRake
            && item.grid_item_state == GridItemState::GriditemStateRakeAttracting)
            .then_some(item.grid_y)
    });
    if let Some(rake_row) = rake_row {
        if row_can_have_zombie_type(board, rake_row, zombie_type) {
            for (_, item) in board.grid_items.iter_mut() {
                if !item.dead && item.grid_item_type == GridItemType::GriditemRake {
                    item.grid_item_state = GridItemState::GriditemStateRakeWaiting;
                }
            }
            let mut entries = board.base.row_picking_array;
            update_smooth_array_pick(&mut entries, rake_row as usize);
            board.base.row_picking_array = entries;
            return rake_row;
        }
    }
    let continuous = board.is_continuous_challenge();
    let current_wave = board.base.current_wave;
    let num_waves = board.base.num_waves;
    for row in 0..MAX_GRID_SIZE_Y as i32 {
        let allowed = row_can_have_zombie_type(board, row, zombie_type);
        let waves_mowered = current_wave - board.base.wave_row_got_lawn_mowered[row as usize];
        let entry = &mut board.base.row_picking_array[row as usize];
        if !allowed {
            entry.weight = 0.0;
        } else {
            // ref: 2571-2591 -- the lawn-mower loss protection
            let waves_mowered = if continuous && current_wave == num_waves - 1 {
                100
            } else {
                waves_mowered
            };
            entry.weight = if waves_mowered <= 1 {
                0.01
            } else if waves_mowered <= 2 {
                0.5
            } else {
                1.0
            };
        }
    }
    let mut entries = board.base.row_picking_array;
    let picked = pick_from_smooth_array(&mut entries, &mut board.rand);
    board.base.row_picking_array = entries;
    picked.unwrap_or(0)
}
