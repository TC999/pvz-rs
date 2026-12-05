// SPDX-License-Identifier: LGPL-3.0-or-later
//! The challenge catalogue: which minigame / puzzle / survival mode lives on
//! which page, and what a player must do before the tile unlocks.
//!
//! Clean-room translation of the decision half of
//! `src/Lawn/Widget/ChallengeScreen.cpp` (the `gChallengeDefs` table at 39-112
//! and `MoreTrophiesNeeded` / `AccomplishmentsNeeded` at 254-391) together with
//! the `LawnApp` predicates those functions call (LawnApp.cpp:2003-2023,
//! 2420-2445, 3073-3097).
//!
//! The screen itself -- page tabs, tile hit rects, the unlock shake -- lives in
//! `pvz-ui::challenge_screen`; this module only answers "can this mode be
//! played yet", so the rules stay testable without a renderer.
//!
//! Every item cites its C++ line range.

use crate::constants::{SURVIVAL_HARD_FLAGS, SURVIVAL_NORMAL_FLAGS};
use crate::enums::{ChallengePage, GameMode};
use crate::save::player::PlayerInfo;

/// ref: NUM_CHALLENGE_MODES = NUM_GAME_MODES - 1 (ChallengeScreen.h:31) -- the
/// modes `GAMEMODE_SURVIVAL_NORMAL_STAGE_1`..`GAMEMODE_INTRO`
pub const NUM_CHALLENGE_MODES: usize = 72;

/// ref: `struct ChallengeDefinition` (ChallengeScreen.h:90-99)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChallengeDefinition {
    pub mode: GameMode,
    /// ref: `mChallengeIconIndex` -- the cel inside the thumbnail sheet
    pub icon: i32,
    pub page: ChallengePage,
    pub row: i32,
    pub col: i32,
    /// ref: `mChallengeName` -- a localization key, or literal text for the
    /// modes that never shipped a string ("Squirrel", "Intro", ...)
    pub name: &'static str,
}

/// ref: `gChallengeDefs` (ChallengeScreen.cpp:39-112), indexed by
/// `mode - GAMEMODE_SURVIVAL_NORMAL_STAGE_1`.
pub const CHALLENGE_DEFS: [ChallengeDefinition; NUM_CHALLENGE_MODES] = [
    def(
        GameMode::GamemodeSurvivalNormalStage1,
        0,
        ChallengePage::ChallengePageSurvival,
        0,
        0,
        "[SURVIVAL_DAY_NORMAL]",
    ),
    def(
        GameMode::GamemodeSurvivalNormalStage2,
        1,
        ChallengePage::ChallengePageSurvival,
        0,
        1,
        "[SURVIVAL_NIGHT_NORMAL]",
    ),
    def(
        GameMode::GamemodeSurvivalNormalStage3,
        2,
        ChallengePage::ChallengePageSurvival,
        0,
        2,
        "[SURVIVAL_POOL_NORMAL]",
    ),
    def(
        GameMode::GamemodeSurvivalNormalStage4,
        3,
        ChallengePage::ChallengePageSurvival,
        0,
        3,
        "[SURVIVAL_FOG_NORMAL]",
    ),
    def(
        GameMode::GamemodeSurvivalNormalStage5,
        4,
        ChallengePage::ChallengePageSurvival,
        0,
        4,
        "[SURVIVAL_ROOF_NORMAL]",
    ),
    def(
        GameMode::GamemodeSurvivalHardStage1,
        5,
        ChallengePage::ChallengePageSurvival,
        1,
        0,
        "[SURVIVAL_DAY_HARD]",
    ),
    def(
        GameMode::GamemodeSurvivalHardStage2,
        6,
        ChallengePage::ChallengePageSurvival,
        1,
        1,
        "[SURVIVAL_NIGHT_HARD]",
    ),
    def(
        GameMode::GamemodeSurvivalHardStage3,
        7,
        ChallengePage::ChallengePageSurvival,
        1,
        2,
        "[SURVIVAL_POOL_HARD]",
    ),
    def(
        GameMode::GamemodeSurvivalHardStage4,
        8,
        ChallengePage::ChallengePageSurvival,
        1,
        3,
        "[SURVIVAL_FOG_HARD]",
    ),
    def(
        GameMode::GamemodeSurvivalHardStage5,
        9,
        ChallengePage::ChallengePageSurvival,
        1,
        4,
        "[SURVIVAL_ROOF_HARD]",
    ),
    // ref: 50-54 -- the endless stages sit on the limbo page except stage 3
    def(
        GameMode::GamemodeSurvivalEndlessStage1,
        10,
        ChallengePage::ChallengePageLimbo,
        3,
        0,
        "[SURVIVAL_DAY_ENDLESS]",
    ),
    def(
        GameMode::GamemodeSurvivalEndlessStage2,
        10,
        ChallengePage::ChallengePageLimbo,
        3,
        1,
        "[SURVIVAL_NIGHT_ENDLESS]",
    ),
    def(
        GameMode::GamemodeSurvivalEndlessStage3,
        10,
        ChallengePage::ChallengePageSurvival,
        2,
        2,
        "[SURVIVAL_POOL_ENDLESS]",
    ),
    def(
        GameMode::GamemodeSurvivalEndlessStage4,
        10,
        ChallengePage::ChallengePageLimbo,
        3,
        2,
        "[SURVIVAL_FOG_ENDLESS]",
    ),
    def(
        GameMode::GamemodeSurvivalEndlessStage5,
        10,
        ChallengePage::ChallengePageLimbo,
        3,
        3,
        "[SURVIVAL_ROOF_ENDLESS]",
    ),
    def(
        GameMode::GamemodeChallengeWarAndPeas,
        0,
        ChallengePage::ChallengePageChallenge,
        0,
        0,
        "[WAR_AND_PEAS]",
    ),
    def(
        GameMode::GamemodeChallengeWallnutBowling,
        6,
        ChallengePage::ChallengePageChallenge,
        0,
        1,
        "[WALL_NUT_BOWLING]",
    ),
    def(
        GameMode::GamemodeChallengeSlotMachine,
        2,
        ChallengePage::ChallengePageChallenge,
        0,
        2,
        "[SLOT_MACHINE]",
    ),
    def(
        GameMode::GamemodeChallengeRainingSeeds,
        3,
        ChallengePage::ChallengePageChallenge,
        0,
        3,
        "[ITS_RAINING_SEEDS]",
    ),
    def(
        GameMode::GamemodeChallengeBeghouled,
        1,
        ChallengePage::ChallengePageChallenge,
        0,
        4,
        "[BEGHOULED]",
    ),
    def(
        GameMode::GamemodeChallengeInvisighoul,
        8,
        ChallengePage::ChallengePageChallenge,
        1,
        0,
        "[INVISIGHOUL]",
    ),
    def(
        GameMode::GamemodeChallengeSeeingStars,
        5,
        ChallengePage::ChallengePageChallenge,
        1,
        1,
        "[SEEING_STARS]",
    ),
    def(
        GameMode::GamemodeChallengeZombiquarium,
        7,
        ChallengePage::ChallengePageChallenge,
        1,
        2,
        "[ZOMBIQUARIUM]",
    ),
    def(
        GameMode::GamemodeChallengeBeghouledTwist,
        20,
        ChallengePage::ChallengePageChallenge,
        1,
        3,
        "[BEGHOULED_TWIST]",
    ),
    def(
        GameMode::GamemodeChallengeLittleTrouble,
        12,
        ChallengePage::ChallengePageChallenge,
        1,
        4,
        "[LITTLE_TROUBLE]",
    ),
    def(
        GameMode::GamemodeChallengePortalCombat,
        15,
        ChallengePage::ChallengePageChallenge,
        2,
        0,
        "[PORTAL_COMBAT]",
    ),
    def(
        GameMode::GamemodeChallengeColumn,
        4,
        ChallengePage::ChallengePageChallenge,
        2,
        1,
        "[COLUMN_AS_YOU_SEE_EM]",
    ),
    def(
        GameMode::GamemodeChallengeBobsledBonanza,
        17,
        ChallengePage::ChallengePageChallenge,
        2,
        2,
        "[BOBSLED_BONANZA]",
    ),
    def(
        GameMode::GamemodeChallengeSpeed,
        18,
        ChallengePage::ChallengePageChallenge,
        2,
        3,
        "[ZOMBIES_ON_SPEED]",
    ),
    def(
        GameMode::GamemodeChallengeWhackAZombie,
        16,
        ChallengePage::ChallengePageChallenge,
        2,
        4,
        "[WHACK_A_ZOMBIE]",
    ),
    def(
        GameMode::GamemodeChallengeLastStand,
        21,
        ChallengePage::ChallengePageChallenge,
        3,
        0,
        "[LAST_STAND]",
    ),
    def(
        GameMode::GamemodeChallengeWarAndPeas2,
        0,
        ChallengePage::ChallengePageChallenge,
        3,
        1,
        "[WAR_AND_PEAS_2]",
    ),
    def(
        GameMode::GamemodeChallengeWallnutBowling2,
        6,
        ChallengePage::ChallengePageChallenge,
        3,
        2,
        "[WALL_NUT_BOWLING_EXTREME]",
    ),
    def(
        GameMode::GamemodeChallengePogoParty,
        14,
        ChallengePage::ChallengePageChallenge,
        3,
        3,
        "[POGO_PARTY]",
    ),
    def(
        GameMode::GamemodeChallengeFinalBoss,
        19,
        ChallengePage::ChallengePageChallenge,
        3,
        4,
        "[FINAL_BOSS]",
    ),
    def(
        GameMode::GamemodeChallengeArtChallengeWallnut,
        0,
        ChallengePage::ChallengePageLimbo,
        0,
        0,
        "[ART_CHALLENGE_WALL_NUT]",
    ),
    def(
        GameMode::GamemodeChallengeSunnyDay,
        1,
        ChallengePage::ChallengePageLimbo,
        0,
        1,
        "[SUNNY_DAY]",
    ),
    def(
        GameMode::GamemodeChallengeResodded,
        2,
        ChallengePage::ChallengePageLimbo,
        0,
        2,
        "[UNSODDED]",
    ),
    def(
        GameMode::GamemodeChallengeBigTime,
        3,
        ChallengePage::ChallengePageLimbo,
        0,
        3,
        "[BIG_TIME]",
    ),
    def(
        GameMode::GamemodeChallengeArtChallengeSunflower,
        4,
        ChallengePage::ChallengePageLimbo,
        0,
        4,
        "[ART_CHALLENGE_SUNFLOWER]",
    ),
    def(
        GameMode::GamemodeChallengeAirRaid,
        5,
        ChallengePage::ChallengePageLimbo,
        1,
        0,
        "[AIR_RAID]",
    ),
    def(
        GameMode::GamemodeChallengeIce,
        6,
        ChallengePage::ChallengePageLimbo,
        1,
        1,
        "[ICE_LEVEL]",
    ),
    def(
        GameMode::GamemodeChallengeZenGarden,
        7,
        ChallengePage::ChallengePageLimbo,
        1,
        2,
        "[ZEN_GARDEN]",
    ),
    def(
        GameMode::GamemodeChallengeHighGravity,
        8,
        ChallengePage::ChallengePageLimbo,
        1,
        3,
        "[HIGH_GRAVITY]",
    ),
    def(
        GameMode::GamemodeChallengeGraveDanger,
        11,
        ChallengePage::ChallengePageLimbo,
        1,
        4,
        "[GRAVE_DANGER]",
    ),
    def(
        GameMode::GamemodeChallengeShovel,
        10,
        ChallengePage::ChallengePageLimbo,
        2,
        0,
        "[CAN_YOU_DIG_IT]",
    ),
    def(
        GameMode::GamemodeChallengeStormyNight,
        13,
        ChallengePage::ChallengePageLimbo,
        2,
        1,
        "[DARK_STORMY_NIGHT]",
    ),
    def(
        GameMode::GamemodeChallengeBungeeBlitz,
        9,
        ChallengePage::ChallengePageLimbo,
        2,
        2,
        "[BUNGEE_BLITZ]",
    ),
    def(
        GameMode::GamemodeChallengeSquirrel,
        10,
        ChallengePage::ChallengePageLimbo,
        2,
        3,
        "Squirrel",
    ),
    def(
        GameMode::GamemodeTreeOfWisdom,
        10,
        ChallengePage::ChallengePageLimbo,
        2,
        4,
        "Tree of Wisdom",
    ),
    def(
        GameMode::GamemodeScaryPotter1,
        10,
        ChallengePage::ChallengePagePuzzle,
        0,
        0,
        "[SCARY_POTTER_1]",
    ),
    def(
        GameMode::GamemodeScaryPotter2,
        10,
        ChallengePage::ChallengePagePuzzle,
        0,
        1,
        "[SCARY_POTTER_2]",
    ),
    def(
        GameMode::GamemodeScaryPotter3,
        10,
        ChallengePage::ChallengePagePuzzle,
        0,
        2,
        "[SCARY_POTTER_3]",
    ),
    def(
        GameMode::GamemodeScaryPotter4,
        10,
        ChallengePage::ChallengePagePuzzle,
        0,
        3,
        "[SCARY_POTTER_4]",
    ),
    def(
        GameMode::GamemodeScaryPotter5,
        10,
        ChallengePage::ChallengePagePuzzle,
        0,
        4,
        "[SCARY_POTTER_5]",
    ),
    def(
        GameMode::GamemodeScaryPotter6,
        10,
        ChallengePage::ChallengePagePuzzle,
        1,
        0,
        "[SCARY_POTTER_6]",
    ),
    def(
        GameMode::GamemodeScaryPotter7,
        10,
        ChallengePage::ChallengePagePuzzle,
        1,
        1,
        "[SCARY_POTTER_7]",
    ),
    def(
        GameMode::GamemodeScaryPotter8,
        10,
        ChallengePage::ChallengePagePuzzle,
        1,
        2,
        "[SCARY_POTTER_8]",
    ),
    def(
        GameMode::GamemodeScaryPotter9,
        10,
        ChallengePage::ChallengePagePuzzle,
        1,
        3,
        "[SCARY_POTTER_9]",
    ),
    def(
        GameMode::GamemodeScaryPotterEndless,
        10,
        ChallengePage::ChallengePagePuzzle,
        1,
        4,
        "[SCARY_POTTER_ENDLESS]",
    ),
    def(
        GameMode::GamemodePuzzleIZombie1,
        11,
        ChallengePage::ChallengePagePuzzle,
        2,
        0,
        "[I_ZOMBIE_1]",
    ),
    def(
        GameMode::GamemodePuzzleIZombie2,
        11,
        ChallengePage::ChallengePagePuzzle,
        2,
        1,
        "[I_ZOMBIE_2]",
    ),
    def(
        GameMode::GamemodePuzzleIZombie3,
        11,
        ChallengePage::ChallengePagePuzzle,
        2,
        2,
        "[I_ZOMBIE_3]",
    ),
    def(
        GameMode::GamemodePuzzleIZombie4,
        11,
        ChallengePage::ChallengePagePuzzle,
        2,
        3,
        "[I_ZOMBIE_4]",
    ),
    def(
        GameMode::GamemodePuzzleIZombie5,
        11,
        ChallengePage::ChallengePagePuzzle,
        2,
        4,
        "[I_ZOMBIE_5]",
    ),
    def(
        GameMode::GamemodePuzzleIZombie6,
        11,
        ChallengePage::ChallengePagePuzzle,
        3,
        0,
        "[I_ZOMBIE_6]",
    ),
    def(
        GameMode::GamemodePuzzleIZombie7,
        11,
        ChallengePage::ChallengePagePuzzle,
        3,
        1,
        "[I_ZOMBIE_7]",
    ),
    def(
        GameMode::GamemodePuzzleIZombie8,
        11,
        ChallengePage::ChallengePagePuzzle,
        3,
        2,
        "[I_ZOMBIE_8]",
    ),
    def(
        GameMode::GamemodePuzzleIZombie9,
        11,
        ChallengePage::ChallengePagePuzzle,
        3,
        3,
        "[I_ZOMBIE_9]",
    ),
    def(
        GameMode::GamemodePuzzleIZombieEndless,
        11,
        ChallengePage::ChallengePagePuzzle,
        3,
        4,
        "[I_ZOMBIE_ENDLESS]",
    ),
    def(
        GameMode::GamemodeUpsell,
        10,
        ChallengePage::ChallengePageLimbo,
        3,
        4,
        "Upsell",
    ),
    def(
        GameMode::GamemodeIntro,
        10,
        ChallengePage::ChallengePageLimbo,
        2,
        3,
        "Intro",
    ),
];

const fn def(
    mode: GameMode,
    icon: i32,
    page: ChallengePage,
    row: i32,
    col: i32,
    name: &'static str,
) -> ChallengeDefinition {
    ChallengeDefinition {
        mode,
        icon,
        page,
        row,
        col,
        name,
    }
}

/// ref: `GetChallengeDefinition` (213-221) -- index 0 is
/// `GAMEMODE_SURVIVAL_NORMAL_STAGE_1`.
pub fn challenge_definition(index: usize) -> Option<&'static ChallengeDefinition> {
    CHALLENGE_DEFS.get(index)
}

/// The table index of a mode, i.e. `mode - GAMEMODE_SURVIVAL_NORMAL_STAGE_1`.
/// Returns `None` for the adventure mode and anything outside the table.
pub fn challenge_index(mode: GameMode) -> Option<usize> {
    let raw = mode as i32 - GameMode::GamemodeSurvivalNormalStage1 as i32;
    if raw >= 0 && (raw as usize) < NUM_CHALLENGE_MODES {
        Some(raw as usize)
    } else {
        None
    }
}

/// ref: `ChallengeScreen::IsScaryPotterLevel` (223-226)
pub fn is_scary_potter_level(mode: GameMode) -> bool {
    mode >= GameMode::GamemodeScaryPotter1 && mode <= GameMode::GamemodeScaryPotterEndless
}

/// ref: `ChallengeScreen::IsIZombieLevel` (228-231)
pub fn is_izombie_level(mode: GameMode) -> bool {
    mode >= GameMode::GamemodePuzzleIZombie1 && mode <= GameMode::GamemodePuzzleIZombieEndless
}

/// ref: `LawnApp::IsSurvivalNormal` (1996-2001)
pub fn is_survival_normal(mode: GameMode) -> bool {
    mode >= GameMode::GamemodeSurvivalNormalStage1 && mode <= GameMode::GamemodeSurvivalNormalStage5
}

/// ref: `LawnApp::IsSurvivalHard` (2003-2007)
pub fn is_survival_hard(mode: GameMode) -> bool {
    mode >= GameMode::GamemodeSurvivalHardStage1 && mode <= GameMode::GamemodeSurvivalHardStage5
}

/// ref: `LawnApp::IsSurvivalEndless` (2009-2013)
pub fn is_survival_endless(mode: GameMode) -> bool {
    mode >= GameMode::GamemodeSurvivalEndlessStage1
        && mode <= GameMode::GamemodeSurvivalEndlessStage5
}

/// ref: `LawnApp::IsEndlessScaryPotter` (2015-2018)
pub fn is_endless_scary_potter(mode: GameMode) -> bool {
    mode == GameMode::GamemodeScaryPotterEndless
}

/// ref: `LawnApp::IsEndlessIZombie` (2020-2023)
pub fn is_endless_izombie(mode: GameMode) -> bool {
    mode == GameMode::GamemodePuzzleIZombieEndless
}

// =====================================================================
// The player facts the unlock rules read
// =====================================================================

/// The `LawnApp` state `MoreTrophiesNeeded` / `AccomplishmentsNeeded` consult.
///
/// The C++ reads these off `mApp` and `mPlayerInfo`; naming them here keeps
/// the rules pure.
#[derive(Debug, Clone, Copy)]
pub struct ChallengeFacts<'a> {
    pub profile: Option<&'a PlayerInfo>,
    /// ref: `mApp->HasFinishedAdventure()` (2442-2445)
    pub has_finished_adventure: bool,
    /// ref: `mApp->IsTrialStageLocked()` (3106-3112)
    pub is_trial_stage_locked: bool,
    /// ref: `mApp->mGameMode` -- only the upsell screen cares
    pub game_mode: GameMode,
    /// ref: `mApp->mGameScene == SCENE_LEVEL_INTRO`
    pub in_level_intro: bool,
    /// ref: `ChallengeScreen::mCheatEnableChallenges`
    pub cheat_enable_challenges: bool,
}

impl Default for ChallengeFacts<'_> {
    fn default() -> Self {
        Self {
            profile: None,
            has_finished_adventure: false,
            is_trial_stage_locked: false,
            game_mode: GameMode::GamemodeAdventure,
            in_level_intro: false,
            cheat_enable_challenges: false,
        }
    }
}

impl<'a> ChallengeFacts<'a> {
    /// ref: `HasBeatenChallenge` (2420-2440)
    pub fn has_beaten(&self, mode: GameMode) -> bool {
        let Some(info) = self.profile else {
            return false;
        };
        let Some(index) = challenge_index(mode) else {
            return false;
        };
        let record = info.challenge_records[index];
        if is_survival_normal(mode) {
            return record as i32 >= SURVIVAL_NORMAL_FLAGS;
        }
        if is_survival_hard(mode) {
            return record as i32 >= SURVIVAL_HARD_FLAGS;
        }
        if is_survival_endless(mode) || is_endless_scary_potter(mode) || is_endless_izombie(mode) {
            return false;
        }
        record > 0
    }

    /// ref: `GetNumTrophies` (3073-3087)
    pub fn num_trophies(&self, page: ChallengePage) -> i32 {
        CHALLENGE_DEFS
            .iter()
            .filter(|def| def.page == page && self.has_beaten(def.mode))
            .count() as i32
    }

    /// ref: `LawnApp::IsSurvivalEndless` + the mode gate in `MoreTrophiesNeeded`
    fn page_index_in_row_major(def: &ChallengeDefinition) -> i32 {
        def.row * 5 + def.col
    }
}

/// ref: `ChallengeScreen::MoreTrophiesNeeded` (254-353)
pub fn more_trophies_needed(
    facts: &ChallengeFacts<'_>,
    page: ChallengePage,
    mode: GameMode,
) -> i32 {
    let Some(index) = challenge_index(mode) else {
        return 0;
    };
    let def = &CHALLENGE_DEFS[index];

    // ref: 257-260 -- the upsell screen only gates the final boss
    if facts.game_mode == GameMode::GamemodeUpsell && facts.in_level_intro {
        return if def.mode == GameMode::GamemodeChallengeFinalBoss {
            1
        } else {
            0
        };
    }

    // ref: 262-276 -- the trial build stops at the fourth tile of each page
    if facts.is_trial_stage_locked {
        if page == ChallengePage::ChallengePagePuzzle && def.mode >= GameMode::GamemodeScaryPotter4
        {
            return if def.mode == GameMode::GamemodeScaryPotter4 {
                1
            } else {
                2
            };
        } else if page == ChallengePage::ChallengePageChallenge
            && def.mode >= GameMode::GamemodeChallengeRainingSeeds
        {
            return if def.mode == GameMode::GamemodeChallengeRainingSeeds {
                1
            } else {
                2
            };
        } else if page == ChallengePage::ChallengePageSurvival
            && def.mode >= GameMode::GamemodeSurvivalNormalStage4
        {
            return if def.mode == GameMode::GamemodeSurvivalNormalStage4 {
                1
            } else {
                2
            };
        }
    }

    if def.page == ChallengePage::ChallengePagePuzzle {
        if is_scary_potter_level(def.mode) {
            // ref: 282-299 -- each beaten pot level opens the next
            let completed = CHALLENGE_DEFS
                .iter()
                .filter(|d| is_scary_potter_level(d.mode) && facts.has_beaten(d.mode))
                .count() as i32;
            if def.mode < GameMode::GamemodeScaryPotter4
                || facts.has_finished_adventure
                || completed < 3
            {
                return (def.mode as i32 - GameMode::GamemodeScaryPotter1 as i32 - completed)
                    .clamp(0, 9);
            }
            return if def.mode == GameMode::GamemodeScaryPotter4 {
                1
            } else {
                2
            };
        } else if is_izombie_level(def.mode) {
            // ref: 300-319 -- the same walk for I, Zombie
            let completed = CHALLENGE_DEFS
                .iter()
                .filter(|d| is_izombie_level(d.mode) && facts.has_beaten(d.mode))
                .count() as i32;
            if def.mode < GameMode::GamemodePuzzleIZombie4
                || facts.has_finished_adventure
                || completed < 3
            {
                return (def.mode as i32 - GameMode::GamemodePuzzleIZombie1 as i32 - completed)
                    .clamp(0, 9);
            }
            return if def.mode == GameMode::GamemodePuzzleIZombie4 {
                1
            } else {
                2
            };
        }
        return 0;
    }

    // ref: 321-350 -- the linear pages
    let index_in_page = ChallengeFacts::page_index_in_row_major(def);
    if (def.page == ChallengePage::ChallengePageChallenge
        || def.page == ChallengePage::ChallengePageSurvival)
        && !facts.has_finished_adventure
    {
        return if index_in_page < 3 {
            0
        } else if index_in_page == 3 {
            1
        } else {
            2
        };
    }

    let mut num_trophies = facts.num_trophies(def.page);
    if def.page == ChallengePage::ChallengePageLimbo {
        return 0;
    }
    if is_survival_endless(def.mode) {
        return 10 - num_trophies;
    }
    // ref: 339-342 -- survival and challenge each start three tiles in
    if def.page == ChallengePage::ChallengePageSurvival
        || def.page == ChallengePage::ChallengePageChallenge
    {
        num_trophies += 3;
    }
    if index_in_page >= num_trophies {
        index_in_page - num_trophies + 1
    } else {
        0
    }
}

/// ref: `ChallengeScreen::AccomplishmentsNeeded` (384-391)
pub fn accomplishments_needed(
    facts: &ChallengeFacts<'_>,
    page: ChallengePage,
    mode: GameMode,
) -> i32 {
    let mut trophies_needed = more_trophies_needed(facts, page, mode);
    if is_survival_endless(mode)
        && trophies_needed <= 3
        && facts.num_trophies(ChallengePage::ChallengePageSurvival) < 10
        && facts.has_finished_adventure
        && !facts.is_trial_stage_locked
    {
        trophies_needed = 1;
    }
    if facts.cheat_enable_challenges {
        0
    } else {
        trophies_needed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn profile() -> PlayerInfo {
        PlayerInfo::new()
    }

    fn facts<'a>(profile: &'a PlayerInfo) -> ChallengeFacts<'a> {
        ChallengeFacts {
            profile: Some(profile),
            ..Default::default()
        }
    }

    #[test]
    fn the_table_covers_every_challenge_mode_in_order() {
        // ref: 218 -- the table index is mode - SURVIVAL_NORMAL_STAGE_1
        assert_eq!(CHALLENGE_DEFS.len(), NUM_CHALLENGE_MODES);
        for (index, def) in CHALLENGE_DEFS.iter().enumerate() {
            assert_eq!(
                def.mode as i32,
                index as i32 + GameMode::GamemodeSurvivalNormalStage1 as i32,
                "def {index} ({:?}) is out of order",
                def.mode
            );
        }
    }

    #[test]
    fn every_page_has_the_expected_tile_count() {
        let count = |page| CHALLENGE_DEFS.iter().filter(|d| d.page == page).count();
        assert_eq!(count(ChallengePage::ChallengePageSurvival), 11);
        assert_eq!(count(ChallengePage::ChallengePageChallenge), 20);
        assert_eq!(count(ChallengePage::ChallengePagePuzzle), 20);
        assert_eq!(count(ChallengePage::ChallengePageLimbo), 21);
    }

    #[test]
    fn the_endless_pool_stage_is_the_only_endless_one_on_survival() {
        // ref: 52 -- SURVIVAL_ENDLESS_STAGE_3 stays on the survival page
        let pool =
            &CHALLENGE_DEFS[challenge_index(GameMode::GamemodeSurvivalEndlessStage3).unwrap()];
        assert_eq!(pool.page, ChallengePage::ChallengePageSurvival);
        for mode in [
            GameMode::GamemodeSurvivalEndlessStage1,
            GameMode::GamemodeSurvivalEndlessStage2,
            GameMode::GamemodeSurvivalEndlessStage4,
            GameMode::GamemodeSurvivalEndlessStage5,
        ] {
            let def = &CHALLENGE_DEFS[challenge_index(mode).unwrap()];
            assert_eq!(def.page, ChallengePage::ChallengePageLimbo, "{mode:?}");
        }
    }

    #[test]
    fn the_first_three_tiles_of_a_linear_page_are_open_before_adventure_ends() {
        // ref: 324-327
        let profile = profile();
        let facts = facts(&profile);
        for mode in [
            GameMode::GamemodeChallengeWarAndPeas,
            GameMode::GamemodeChallengeWallnutBowling,
            GameMode::GamemodeChallengeSlotMachine,
        ] {
            assert_eq!(
                more_trophies_needed(&facts, ChallengePage::ChallengePageChallenge, mode),
                0,
                "{mode:?}"
            );
        }
        assert_eq!(
            more_trophies_needed(
                &facts,
                ChallengePage::ChallengePageChallenge,
                GameMode::GamemodeChallengeRainingSeeds
            ),
            1
        );
        assert_eq!(
            more_trophies_needed(
                &facts,
                ChallengePage::ChallengePageChallenge,
                GameMode::GamemodeChallengeBeghouled
            ),
            2
        );
    }

    #[test]
    fn finishing_adventure_switches_a_linear_page_to_the_trophy_walk() {
        // ref: 329-349 -- with the adventure done, three trophies are assumed
        let profile = profile();
        let facts = ChallengeFacts {
            profile: Some(&profile),
            has_finished_adventure: true,
            ..Default::default()
        };
        // no trophies beaten yet: index 0 needs 0-3+1 -> clamped at 0
        assert_eq!(
            more_trophies_needed(
                &facts,
                ChallengePage::ChallengePageChallenge,
                GameMode::GamemodeChallengeWarAndPeas
            ),
            0
        );
        // the fifth tile sits at index 4, three assumed trophies -> 2
        assert_eq!(
            more_trophies_needed(
                &facts,
                ChallengePage::ChallengePageChallenge,
                GameMode::GamemodeChallengeBeghouled
            ),
            2
        );
    }

    #[test]
    fn a_beaten_tile_opens_the_next_one() {
        let mut profile = profile();
        // ref: 282-294 -- three completed pot levels open the fourth
        for mode in [
            GameMode::GamemodeScaryPotter1,
            GameMode::GamemodeScaryPotter2,
            GameMode::GamemodeScaryPotter3,
        ] {
            let index = challenge_index(mode).unwrap();
            profile.challenge_records[index] = 1;
        }
        let facts = facts(&profile);
        assert!(facts.has_beaten(GameMode::GamemodeScaryPotter1));
        assert_eq!(
            more_trophies_needed(
                &facts,
                ChallengePage::ChallengePagePuzzle,
                GameMode::GamemodeScaryPotter4
            ),
            1,
            "the fourth pot needs one more after three wins"
        );
    }

    #[test]
    fn survival_needs_five_flags_and_hard_needs_ten() {
        // ref: 2427-2434
        let mut profile = profile();
        let normal = challenge_index(GameMode::GamemodeSurvivalNormalStage1).unwrap();
        let hard = challenge_index(GameMode::GamemodeSurvivalHardStage1).unwrap();
        profile.challenge_records[normal] = SURVIVAL_NORMAL_FLAGS as u32 - 1;
        profile.challenge_records[hard] = SURVIVAL_HARD_FLAGS as u32 - 1;
        let before = facts(&profile);
        assert!(!before.has_beaten(GameMode::GamemodeSurvivalNormalStage1));
        assert!(!before.has_beaten(GameMode::GamemodeSurvivalHardStage1));

        profile.challenge_records[normal] = SURVIVAL_NORMAL_FLAGS as u32;
        profile.challenge_records[hard] = SURVIVAL_HARD_FLAGS as u32;
        let after = facts(&profile);
        assert!(after.has_beaten(GameMode::GamemodeSurvivalNormalStage1));
        assert!(after.has_beaten(GameMode::GamemodeSurvivalHardStage1));
    }

    #[test]
    fn endless_modes_are_never_beaten() {
        // ref: 2435-2438
        let mut profile = profile();
        for mode in [
            GameMode::GamemodeSurvivalEndlessStage1,
            GameMode::GamemodeScaryPotterEndless,
            GameMode::GamemodePuzzleIZombieEndless,
        ] {
            profile.challenge_records[challenge_index(mode).unwrap()] = 999;
        }
        let facts = facts(&profile);
        assert!(!facts.has_beaten(GameMode::GamemodeSurvivalEndlessStage1));
        assert!(!facts.has_beaten(GameMode::GamemodeScaryPotterEndless));
        assert!(!facts.has_beaten(GameMode::GamemodePuzzleIZombieEndless));
    }

    #[test]
    fn the_trial_build_stops_at_the_fourth_tile() {
        // ref: 262-276
        let profile = profile();
        let facts = ChallengeFacts {
            profile: Some(&profile),
            is_trial_stage_locked: true,
            ..Default::default()
        };
        assert_eq!(
            more_trophies_needed(
                &facts,
                ChallengePage::ChallengePageChallenge,
                GameMode::GamemodeChallengeRainingSeeds
            ),
            1
        );
        assert_eq!(
            more_trophies_needed(
                &facts,
                ChallengePage::ChallengePageChallenge,
                GameMode::GamemodeChallengeBeghouled
            ),
            2
        );
    }

    #[test]
    fn the_cheat_opens_every_tile() {
        // ref: 390 -- mCheatEnableChallenges short-circuits
        let profile = profile();
        let facts = ChallengeFacts {
            profile: Some(&profile),
            cheat_enable_challenges: true,
            is_trial_stage_locked: true,
            ..Default::default()
        };
        for def in CHALLENGE_DEFS.iter() {
            assert_eq!(
                accomplishments_needed(&facts, def.page, def.mode),
                0,
                "{:?}",
                def.mode
            );
        }
    }

    #[test]
    fn the_limbo_page_is_always_open() {
        // ref: 331-334
        let profile = profile();
        let facts = facts(&profile);
        for def in CHALLENGE_DEFS
            .iter()
            .filter(|d| d.page == ChallengePage::ChallengePageLimbo)
        {
            assert_eq!(
                more_trophies_needed(&facts, def.page, def.mode),
                0,
                "{:?}",
                def.mode
            );
        }
    }

    #[test]
    fn an_endless_survival_tile_needs_ten_trophies() {
        // ref: 335-338
        let profile = profile();
        let facts = ChallengeFacts {
            profile: Some(&profile),
            has_finished_adventure: true,
            ..Default::default()
        };
        // the pool endless stage is on the survival page and is not gated by
        // the limbo early return
        assert_eq!(
            more_trophies_needed(
                &facts,
                ChallengePage::ChallengePageSurvival,
                GameMode::GamemodeSurvivalEndlessStage3
            ),
            10
        );
    }

    #[test]
    fn the_upsell_screen_only_gates_the_final_boss() {
        // ref: 257-260
        let profile = profile();
        let facts = ChallengeFacts {
            profile: Some(&profile),
            game_mode: GameMode::GamemodeUpsell,
            in_level_intro: true,
            ..Default::default()
        };
        assert_eq!(
            more_trophies_needed(
                &facts,
                ChallengePage::ChallengePageChallenge,
                GameMode::GamemodeChallengeFinalBoss
            ),
            1
        );
        assert_eq!(
            more_trophies_needed(
                &facts,
                ChallengePage::ChallengePageChallenge,
                GameMode::GamemodeChallengeWarAndPeas
            ),
            0
        );
    }

    #[test]
    fn the_trophy_count_walks_the_table() {
        // ref: 3073-3087
        let mut profile = profile();
        profile.challenge_records
            [challenge_index(GameMode::GamemodeChallengeWarAndPeas).unwrap()] = 1;
        profile.challenge_records
            [challenge_index(GameMode::GamemodeSurvivalNormalStage1).unwrap()] =
            SURVIVAL_NORMAL_FLAGS as u32;
        let facts = facts(&profile);
        assert_eq!(facts.num_trophies(ChallengePage::ChallengePageChallenge), 1);
        assert_eq!(facts.num_trophies(ChallengePage::ChallengePageSurvival), 1);
        assert_eq!(facts.num_trophies(ChallengePage::ChallengePagePuzzle), 0);
    }

    #[test]
    fn a_missing_profile_has_beaten_nothing() {
        let facts = ChallengeFacts::default();
        assert!(!facts.has_beaten(GameMode::GamemodeChallengeWarAndPeas));
        assert_eq!(facts.num_trophies(ChallengePage::ChallengePageChallenge), 0);
    }
}
