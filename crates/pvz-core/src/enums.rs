//! All game enums from `src/ConstEnums.h` (59 enums, 1033 variants).
//!
//! Clean-room transcription: every variant keeps its C++ discriminant
//! value (save-file and replay visible). `NUM_*` sentinels become
//! associated constants. Each enum gets `TryFrom<i32>` for save loading.

/// ref: enum AdviceType
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(i32)]
pub enum AdviceType {
    AdviceNone = -1,
    AdviceClickOnSun = 0,
    AdviceClickedOnSun = 1,
    AdviceClickedOnCoin = 2,
    AdviceSeedRefresh = 3,
    AdviceCantAffordPlant = 4,
    AdvicePlantGravebustersOnGraves = 5,
    AdvicePlantLilypadOnWater = 6,
    AdvicePlantTanglekelpOnWater = 7,
    AdvicePlantSeashroomOnWater = 8,
    AdvicePlantPotatoeMineOnLily = 9,
    AdvicePlantWrongArtType = 10,
    AdvicePlantNeedPot = 11,
    AdvicePlantNotOnGrave = 12,
    AdvicePlantNotOnCrater = 13,
    AdviceCantPlantThere = 14,
    AdvicePlantNotOnWater = 15,
    AdvicePlantingNeedsGround = 16,
    AdviceBeghouledDragToMatch3 = 17,
    AdviceBeghouledMatch3 = 18,
    AdviceBeghouledMatch4 = 19,
    AdviceBeghouledSaveSun = 20,
    AdviceBeghouledUseCrater1 = 21,
    AdviceBeghouledUseCrater2 = 22,
    AdvicePlantNotPassedLine = 23,
    AdvicePlantOnlyOnRepeaters = 24,
    AdvicePlantOnlyOnMelonpult = 25,
    AdvicePlantOnlyOnSunflower = 26,
    AdvicePlantOnlyOnSpikeweed = 27,
    AdvicePlantOnlyOnKernelpult = 28,
    AdvicePlantOnlyOnMagnetshroom = 29,
    AdvicePlantOnlyOnFumeshroom = 30,
    AdvicePlantOnlyOnLilypad = 31,
    AdvicePlantNeedsRepeater = 32,
    AdvicePlantNeedsMelonpult = 33,
    AdvicePlantNeedsSunflower = 34,
    AdvicePlantNeedsSpikeweed = 35,
    AdvicePlantNeedsKernelpult = 36,
    AdvicePlantNeedsMagnetshroom = 37,
    AdvicePlantNeedsFumeshroom = 38,
    AdvicePlantNeedsLilypad = 39,
    AdviceSlotMachinePull = 40,
    AdviceHugeWave = 41,
    AdviceShovelRefresh = 42,
    AdvicePortalRelocating = 43,
    AdviceSlotMachineCollectSun = 44,
    AdviceDestoryPotsToFinisihLevel = 45,
    AdviceUseShovelOnPots = 46,
    AdviceAlmostThere = 47,
    AdviceZombiquariumClickTrophy = 48,
    AdviceZombiquariumCollectSun = 49,
    AdviceZombiquariumClickToFeed = 50,
    AdviceZombiquariumBuySnorkel = 51,
    AdviceIZombiePlantsNotReal = 52,
    AdviceIZombieNotPassedLine = 53,
    AdviceIZombieLeftOfLine = 54,
    AdviceSlotMachineSpinAgain = 55,
    AdviceIZombieEatAllBrains = 56,
    AdvicePeashooterDied = 57,
    AdviceStinkySleeping = 58,
    AdviceBeghouledNoMoves = 59,
    AdvicePlantSunflower5 = 60,
    AdvicePlantingNeedSleeping = 61,
    AdviceClickToContinue = 62,
    AdviceSurviveFlags = 63,
    AdviceUnlockedMode = 64,
    AdviceNeedWheelbarrow = 65,
}

impl AdviceType {
    /// ref: NUM_ADVICE_TYPES
    pub const NUM_ADVICE_TYPES: i32 = 66;

    /// All real variants (NUM_ sentinels excluded).
    pub const ALL: [AdviceType; 67] = [
        AdviceType::AdviceNone,
        AdviceType::AdviceClickOnSun,
        AdviceType::AdviceClickedOnSun,
        AdviceType::AdviceClickedOnCoin,
        AdviceType::AdviceSeedRefresh,
        AdviceType::AdviceCantAffordPlant,
        AdviceType::AdvicePlantGravebustersOnGraves,
        AdviceType::AdvicePlantLilypadOnWater,
        AdviceType::AdvicePlantTanglekelpOnWater,
        AdviceType::AdvicePlantSeashroomOnWater,
        AdviceType::AdvicePlantPotatoeMineOnLily,
        AdviceType::AdvicePlantWrongArtType,
        AdviceType::AdvicePlantNeedPot,
        AdviceType::AdvicePlantNotOnGrave,
        AdviceType::AdvicePlantNotOnCrater,
        AdviceType::AdviceCantPlantThere,
        AdviceType::AdvicePlantNotOnWater,
        AdviceType::AdvicePlantingNeedsGround,
        AdviceType::AdviceBeghouledDragToMatch3,
        AdviceType::AdviceBeghouledMatch3,
        AdviceType::AdviceBeghouledMatch4,
        AdviceType::AdviceBeghouledSaveSun,
        AdviceType::AdviceBeghouledUseCrater1,
        AdviceType::AdviceBeghouledUseCrater2,
        AdviceType::AdvicePlantNotPassedLine,
        AdviceType::AdvicePlantOnlyOnRepeaters,
        AdviceType::AdvicePlantOnlyOnMelonpult,
        AdviceType::AdvicePlantOnlyOnSunflower,
        AdviceType::AdvicePlantOnlyOnSpikeweed,
        AdviceType::AdvicePlantOnlyOnKernelpult,
        AdviceType::AdvicePlantOnlyOnMagnetshroom,
        AdviceType::AdvicePlantOnlyOnFumeshroom,
        AdviceType::AdvicePlantOnlyOnLilypad,
        AdviceType::AdvicePlantNeedsRepeater,
        AdviceType::AdvicePlantNeedsMelonpult,
        AdviceType::AdvicePlantNeedsSunflower,
        AdviceType::AdvicePlantNeedsSpikeweed,
        AdviceType::AdvicePlantNeedsKernelpult,
        AdviceType::AdvicePlantNeedsMagnetshroom,
        AdviceType::AdvicePlantNeedsFumeshroom,
        AdviceType::AdvicePlantNeedsLilypad,
        AdviceType::AdviceSlotMachinePull,
        AdviceType::AdviceHugeWave,
        AdviceType::AdviceShovelRefresh,
        AdviceType::AdvicePortalRelocating,
        AdviceType::AdviceSlotMachineCollectSun,
        AdviceType::AdviceDestoryPotsToFinisihLevel,
        AdviceType::AdviceUseShovelOnPots,
        AdviceType::AdviceAlmostThere,
        AdviceType::AdviceZombiquariumClickTrophy,
        AdviceType::AdviceZombiquariumCollectSun,
        AdviceType::AdviceZombiquariumClickToFeed,
        AdviceType::AdviceZombiquariumBuySnorkel,
        AdviceType::AdviceIZombiePlantsNotReal,
        AdviceType::AdviceIZombieNotPassedLine,
        AdviceType::AdviceIZombieLeftOfLine,
        AdviceType::AdviceSlotMachineSpinAgain,
        AdviceType::AdviceIZombieEatAllBrains,
        AdviceType::AdvicePeashooterDied,
        AdviceType::AdviceStinkySleeping,
        AdviceType::AdviceBeghouledNoMoves,
        AdviceType::AdvicePlantSunflower5,
        AdviceType::AdvicePlantingNeedSleeping,
        AdviceType::AdviceClickToContinue,
        AdviceType::AdviceSurviveFlags,
        AdviceType::AdviceUnlockedMode,
        AdviceType::AdviceNeedWheelbarrow,
    ];
}

impl TryFrom<i32> for AdviceType {
    type Error = i32;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            -1 => Ok(AdviceType::AdviceNone),
            0 => Ok(AdviceType::AdviceClickOnSun),
            1 => Ok(AdviceType::AdviceClickedOnSun),
            2 => Ok(AdviceType::AdviceClickedOnCoin),
            3 => Ok(AdviceType::AdviceSeedRefresh),
            4 => Ok(AdviceType::AdviceCantAffordPlant),
            5 => Ok(AdviceType::AdvicePlantGravebustersOnGraves),
            6 => Ok(AdviceType::AdvicePlantLilypadOnWater),
            7 => Ok(AdviceType::AdvicePlantTanglekelpOnWater),
            8 => Ok(AdviceType::AdvicePlantSeashroomOnWater),
            9 => Ok(AdviceType::AdvicePlantPotatoeMineOnLily),
            10 => Ok(AdviceType::AdvicePlantWrongArtType),
            11 => Ok(AdviceType::AdvicePlantNeedPot),
            12 => Ok(AdviceType::AdvicePlantNotOnGrave),
            13 => Ok(AdviceType::AdvicePlantNotOnCrater),
            14 => Ok(AdviceType::AdviceCantPlantThere),
            15 => Ok(AdviceType::AdvicePlantNotOnWater),
            16 => Ok(AdviceType::AdvicePlantingNeedsGround),
            17 => Ok(AdviceType::AdviceBeghouledDragToMatch3),
            18 => Ok(AdviceType::AdviceBeghouledMatch3),
            19 => Ok(AdviceType::AdviceBeghouledMatch4),
            20 => Ok(AdviceType::AdviceBeghouledSaveSun),
            21 => Ok(AdviceType::AdviceBeghouledUseCrater1),
            22 => Ok(AdviceType::AdviceBeghouledUseCrater2),
            23 => Ok(AdviceType::AdvicePlantNotPassedLine),
            24 => Ok(AdviceType::AdvicePlantOnlyOnRepeaters),
            25 => Ok(AdviceType::AdvicePlantOnlyOnMelonpult),
            26 => Ok(AdviceType::AdvicePlantOnlyOnSunflower),
            27 => Ok(AdviceType::AdvicePlantOnlyOnSpikeweed),
            28 => Ok(AdviceType::AdvicePlantOnlyOnKernelpult),
            29 => Ok(AdviceType::AdvicePlantOnlyOnMagnetshroom),
            30 => Ok(AdviceType::AdvicePlantOnlyOnFumeshroom),
            31 => Ok(AdviceType::AdvicePlantOnlyOnLilypad),
            32 => Ok(AdviceType::AdvicePlantNeedsRepeater),
            33 => Ok(AdviceType::AdvicePlantNeedsMelonpult),
            34 => Ok(AdviceType::AdvicePlantNeedsSunflower),
            35 => Ok(AdviceType::AdvicePlantNeedsSpikeweed),
            36 => Ok(AdviceType::AdvicePlantNeedsKernelpult),
            37 => Ok(AdviceType::AdvicePlantNeedsMagnetshroom),
            38 => Ok(AdviceType::AdvicePlantNeedsFumeshroom),
            39 => Ok(AdviceType::AdvicePlantNeedsLilypad),
            40 => Ok(AdviceType::AdviceSlotMachinePull),
            41 => Ok(AdviceType::AdviceHugeWave),
            42 => Ok(AdviceType::AdviceShovelRefresh),
            43 => Ok(AdviceType::AdvicePortalRelocating),
            44 => Ok(AdviceType::AdviceSlotMachineCollectSun),
            45 => Ok(AdviceType::AdviceDestoryPotsToFinisihLevel),
            46 => Ok(AdviceType::AdviceUseShovelOnPots),
            47 => Ok(AdviceType::AdviceAlmostThere),
            48 => Ok(AdviceType::AdviceZombiquariumClickTrophy),
            49 => Ok(AdviceType::AdviceZombiquariumCollectSun),
            50 => Ok(AdviceType::AdviceZombiquariumClickToFeed),
            51 => Ok(AdviceType::AdviceZombiquariumBuySnorkel),
            52 => Ok(AdviceType::AdviceIZombiePlantsNotReal),
            53 => Ok(AdviceType::AdviceIZombieNotPassedLine),
            54 => Ok(AdviceType::AdviceIZombieLeftOfLine),
            55 => Ok(AdviceType::AdviceSlotMachineSpinAgain),
            56 => Ok(AdviceType::AdviceIZombieEatAllBrains),
            57 => Ok(AdviceType::AdvicePeashooterDied),
            58 => Ok(AdviceType::AdviceStinkySleeping),
            59 => Ok(AdviceType::AdviceBeghouledNoMoves),
            60 => Ok(AdviceType::AdvicePlantSunflower5),
            61 => Ok(AdviceType::AdvicePlantingNeedSleeping),
            62 => Ok(AdviceType::AdviceClickToContinue),
            63 => Ok(AdviceType::AdviceSurviveFlags),
            64 => Ok(AdviceType::AdviceUnlockedMode),
            65 => Ok(AdviceType::AdviceNeedWheelbarrow),
            _ => Err(value),
        }
    }
}

/// ref: enum AlmanacPage
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(i32)]
pub enum AlmanacPage {
    AlmanacPageIndex = 0,
    AlmanacPagePlants = 1,
    AlmanacPageZombies = 2,
}

impl AlmanacPage {
    /// All real variants (NUM_ sentinels excluded).
    pub const ALL: [AlmanacPage; 3] = [
        AlmanacPage::AlmanacPageIndex,
        AlmanacPage::AlmanacPagePlants,
        AlmanacPage::AlmanacPageZombies,
    ];
}

impl TryFrom<i32> for AlmanacPage {
    type Error = i32;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(AlmanacPage::AlmanacPageIndex),
            1 => Ok(AlmanacPage::AlmanacPagePlants),
            2 => Ok(AlmanacPage::AlmanacPageZombies),
            _ => Err(value),
        }
    }
}

/// ref: enum AwardType
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(i32)]
pub enum AwardType {
    AwardForlevel = 0,
    AwardCreditsZombienote = 1,
    AwardHelpZombienote = 2,
    AwardAchievementonly = 3,
    AwardPrecreditsZombienote = 4,
}

impl AwardType {
    /// All real variants (NUM_ sentinels excluded).
    pub const ALL: [AwardType; 5] = [
        AwardType::AwardForlevel,
        AwardType::AwardCreditsZombienote,
        AwardType::AwardHelpZombienote,
        AwardType::AwardAchievementonly,
        AwardType::AwardPrecreditsZombienote,
    ];
}

impl TryFrom<i32> for AwardType {
    type Error = i32;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(AwardType::AwardForlevel),
            1 => Ok(AwardType::AwardCreditsZombienote),
            2 => Ok(AwardType::AwardHelpZombienote),
            3 => Ok(AwardType::AwardAchievementonly),
            4 => Ok(AwardType::AwardPrecreditsZombienote),
            _ => Err(value),
        }
    }
}

/// ref: enum BackgroundType
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(i32)]
pub enum BackgroundType {
    Background1Day = 0,
    Background2Night = 1,
    Background3Pool = 2,
    Background4Fog = 3,
    Background5Roof = 4,
    Background6Boss = 5,
    BackgroundMushroomGarden = 6,
    BackgroundGreenhouse = 7,
    BackgroundZombiquarium = 8,
    BackgroundTreeofwisdom = 9,
}

impl BackgroundType {
    /// All real variants (NUM_ sentinels excluded).
    pub const ALL: [BackgroundType; 10] = [
        BackgroundType::Background1Day,
        BackgroundType::Background2Night,
        BackgroundType::Background3Pool,
        BackgroundType::Background4Fog,
        BackgroundType::Background5Roof,
        BackgroundType::Background6Boss,
        BackgroundType::BackgroundMushroomGarden,
        BackgroundType::BackgroundGreenhouse,
        BackgroundType::BackgroundZombiquarium,
        BackgroundType::BackgroundTreeofwisdom,
    ];
}

impl TryFrom<i32> for BackgroundType {
    type Error = i32;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(BackgroundType::Background1Day),
            1 => Ok(BackgroundType::Background2Night),
            2 => Ok(BackgroundType::Background3Pool),
            3 => Ok(BackgroundType::Background4Fog),
            4 => Ok(BackgroundType::Background5Roof),
            5 => Ok(BackgroundType::Background6Boss),
            6 => Ok(BackgroundType::BackgroundMushroomGarden),
            7 => Ok(BackgroundType::BackgroundGreenhouse),
            8 => Ok(BackgroundType::BackgroundZombiquarium),
            9 => Ok(BackgroundType::BackgroundTreeofwisdom),
            _ => Err(value),
        }
    }
}

/// ref: enum BoardResult
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(i32)]
pub enum BoardResult {
    BoardresultNone = 0,
    BoardresultWon = 1,
    BoardresultLost = 2,
    BoardresultRestart = 3,
    BoardresultQuit = 4,
    BoardresultQuitApp = 5,
    BoardresultCheat = 6,
}

impl BoardResult {
    /// All real variants (NUM_ sentinels excluded).
    pub const ALL: [BoardResult; 7] = [
        BoardResult::BoardresultNone,
        BoardResult::BoardresultWon,
        BoardResult::BoardresultLost,
        BoardResult::BoardresultRestart,
        BoardResult::BoardresultQuit,
        BoardResult::BoardresultQuitApp,
        BoardResult::BoardresultCheat,
    ];
}

impl TryFrom<i32> for BoardResult {
    type Error = i32;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(BoardResult::BoardresultNone),
            1 => Ok(BoardResult::BoardresultWon),
            2 => Ok(BoardResult::BoardresultLost),
            3 => Ok(BoardResult::BoardresultRestart),
            4 => Ok(BoardResult::BoardresultQuit),
            5 => Ok(BoardResult::BoardresultQuitApp),
            6 => Ok(BoardResult::BoardresultCheat),
            _ => Err(value),
        }
    }
}

/// ref: enum BossPart
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(i32)]
pub enum BossPart {
    BossPartBackLeg = 0,
    BossPartFrontLeg = 1,
    BossPartMain = 2,
    BossPartBackArm = 3,
    BossPartFireball = 4,
}

impl BossPart {
    /// All real variants (NUM_ sentinels excluded).
    pub const ALL: [BossPart; 5] = [
        BossPart::BossPartBackLeg,
        BossPart::BossPartFrontLeg,
        BossPart::BossPartMain,
        BossPart::BossPartBackArm,
        BossPart::BossPartFireball,
    ];
}

impl TryFrom<i32> for BossPart {
    type Error = i32;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(BossPart::BossPartBackLeg),
            1 => Ok(BossPart::BossPartFrontLeg),
            2 => Ok(BossPart::BossPartMain),
            3 => Ok(BossPart::BossPartBackArm),
            4 => Ok(BossPart::BossPartFireball),
            _ => Err(value),
        }
    }
}

/// ref: enum ChallengePage
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(i32)]
pub enum ChallengePage {
    ChallengePageSurvival = 0,
    ChallengePageChallenge = 1,
    ChallengePageLimbo = 2,
    ChallengePagePuzzle = 3,
    MaxChallangePages = 4,
}

impl ChallengePage {
    /// All real variants (NUM_ sentinels excluded).
    pub const ALL: [ChallengePage; 5] = [
        ChallengePage::ChallengePageSurvival,
        ChallengePage::ChallengePageChallenge,
        ChallengePage::ChallengePageLimbo,
        ChallengePage::ChallengePagePuzzle,
        ChallengePage::MaxChallangePages,
    ];
}

impl TryFrom<i32> for ChallengePage {
    type Error = i32;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(ChallengePage::ChallengePageSurvival),
            1 => Ok(ChallengePage::ChallengePageChallenge),
            2 => Ok(ChallengePage::ChallengePageLimbo),
            3 => Ok(ChallengePage::ChallengePagePuzzle),
            4 => Ok(ChallengePage::MaxChallangePages),
            _ => Err(value),
        }
    }
}

/// ref: enum ChallengeState
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(i32)]
pub enum ChallengeState {
    StatechallengeNormal = 0,
    StatechallengeBeghouledMoving = 1,
    StatechallengeBeghouledFalling = 2,
    StatechallengeBeghouledNoMatches = 3,
    StatechallengeSlotMachineRolling = 4,
    StatechallengeStormFlash1 = 5,
    StatechallengeStormFlash2 = 6,
    StatechallengeStormFlash3 = 7,
    StatechallengeZenFading = 8,
    StatechallengeScaryPotterMalleting = 9,
    StatechallengeLastStandOnslaught = 10,
    StatechallengeTreeJustGrew = 11,
    StatechallengeTreeGiveWisdom = 12,
    StatechallengeTreeWaitingToBabble = 13,
    StatechallengeTreeBabbling = 14,
}

impl ChallengeState {
    /// All real variants (NUM_ sentinels excluded).
    pub const ALL: [ChallengeState; 15] = [
        ChallengeState::StatechallengeNormal,
        ChallengeState::StatechallengeBeghouledMoving,
        ChallengeState::StatechallengeBeghouledFalling,
        ChallengeState::StatechallengeBeghouledNoMatches,
        ChallengeState::StatechallengeSlotMachineRolling,
        ChallengeState::StatechallengeStormFlash1,
        ChallengeState::StatechallengeStormFlash2,
        ChallengeState::StatechallengeStormFlash3,
        ChallengeState::StatechallengeZenFading,
        ChallengeState::StatechallengeScaryPotterMalleting,
        ChallengeState::StatechallengeLastStandOnslaught,
        ChallengeState::StatechallengeTreeJustGrew,
        ChallengeState::StatechallengeTreeGiveWisdom,
        ChallengeState::StatechallengeTreeWaitingToBabble,
        ChallengeState::StatechallengeTreeBabbling,
    ];
}

impl TryFrom<i32> for ChallengeState {
    type Error = i32;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(ChallengeState::StatechallengeNormal),
            1 => Ok(ChallengeState::StatechallengeBeghouledMoving),
            2 => Ok(ChallengeState::StatechallengeBeghouledFalling),
            3 => Ok(ChallengeState::StatechallengeBeghouledNoMatches),
            4 => Ok(ChallengeState::StatechallengeSlotMachineRolling),
            5 => Ok(ChallengeState::StatechallengeStormFlash1),
            6 => Ok(ChallengeState::StatechallengeStormFlash2),
            7 => Ok(ChallengeState::StatechallengeStormFlash3),
            8 => Ok(ChallengeState::StatechallengeZenFading),
            9 => Ok(ChallengeState::StatechallengeScaryPotterMalleting),
            10 => Ok(ChallengeState::StatechallengeLastStandOnslaught),
            11 => Ok(ChallengeState::StatechallengeTreeJustGrew),
            12 => Ok(ChallengeState::StatechallengeTreeGiveWisdom),
            13 => Ok(ChallengeState::StatechallengeTreeWaitingToBabble),
            14 => Ok(ChallengeState::StatechallengeTreeBabbling),
            _ => Err(value),
        }
    }
}

/// ref: enum ChosenSeedState
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(i32)]
pub enum ChosenSeedState {
    SeedFlyingToBank = 0,
    SeedInBank = 1,
    SeedFlyingToChooser = 2,
    SeedInChooser = 3,
    SeedPacketHidden = 4,
}

impl ChosenSeedState {
    /// All real variants (NUM_ sentinels excluded).
    pub const ALL: [ChosenSeedState; 5] = [
        ChosenSeedState::SeedFlyingToBank,
        ChosenSeedState::SeedInBank,
        ChosenSeedState::SeedFlyingToChooser,
        ChosenSeedState::SeedInChooser,
        ChosenSeedState::SeedPacketHidden,
    ];
}

impl TryFrom<i32> for ChosenSeedState {
    type Error = i32;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(ChosenSeedState::SeedFlyingToBank),
            1 => Ok(ChosenSeedState::SeedInBank),
            2 => Ok(ChosenSeedState::SeedFlyingToChooser),
            3 => Ok(ChosenSeedState::SeedInChooser),
            4 => Ok(ChosenSeedState::SeedPacketHidden),
            _ => Err(value),
        }
    }
}

/// ref: enum CoinMotion
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(i32)]
pub enum CoinMotion {
    CoinMotionFromSky = 0,
    CoinMotionFromSkySlow = 1,
    CoinMotionFromPlant = 2,
    CoinMotionCoin = 3,
    CoinMotionLawnmowerCoin = 4,
    CoinMotionFromPresent = 5,
    CoinMotionFromBoss = 6,
}

impl CoinMotion {
    /// All real variants (NUM_ sentinels excluded).
    pub const ALL: [CoinMotion; 7] = [
        CoinMotion::CoinMotionFromSky,
        CoinMotion::CoinMotionFromSkySlow,
        CoinMotion::CoinMotionFromPlant,
        CoinMotion::CoinMotionCoin,
        CoinMotion::CoinMotionLawnmowerCoin,
        CoinMotion::CoinMotionFromPresent,
        CoinMotion::CoinMotionFromBoss,
    ];
}

impl TryFrom<i32> for CoinMotion {
    type Error = i32;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(CoinMotion::CoinMotionFromSky),
            1 => Ok(CoinMotion::CoinMotionFromSkySlow),
            2 => Ok(CoinMotion::CoinMotionFromPlant),
            3 => Ok(CoinMotion::CoinMotionCoin),
            4 => Ok(CoinMotion::CoinMotionLawnmowerCoin),
            5 => Ok(CoinMotion::CoinMotionFromPresent),
            6 => Ok(CoinMotion::CoinMotionFromBoss),
            _ => Err(value),
        }
    }
}

/// ref: enum CoinType
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(i32)]
pub enum CoinType {
    CoinNone = 0,
    CoinSilver = 1,
    CoinGold = 2,
    CoinDiamond = 3,
    CoinSun = 4,
    CoinSmallsun = 5,
    CoinLargesun = 6,
    CoinFinalSeedPacket = 7,
    CoinTrophy = 8,
    CoinShovel = 9,
    CoinAlmanac = 10,
    CoinCarkeys = 11,
    CoinVase = 12,
    CoinWateringCan = 13,
    CoinTaco = 14,
    CoinNote = 15,
    CoinUsableSeedPacket = 16,
    CoinPresentPlant = 17,
    CoinAwardMoneyBag = 18,
    CoinAwardPresent = 19,
    CoinAwardBagDiamond = 20,
    CoinAwardSilverSunflower = 21,
    CoinAwardGoldSunflower = 22,
    CoinChocolate = 23,
    CoinAwardChocolate = 24,
    CoinPresentMinigames = 25,
    CoinPresentPuzzleMode = 26,
    CoinPresentSurvivalMode = 27,
}

impl CoinType {
    /// All real variants (NUM_ sentinels excluded).
    pub const ALL: [CoinType; 28] = [
        CoinType::CoinNone,
        CoinType::CoinSilver,
        CoinType::CoinGold,
        CoinType::CoinDiamond,
        CoinType::CoinSun,
        CoinType::CoinSmallsun,
        CoinType::CoinLargesun,
        CoinType::CoinFinalSeedPacket,
        CoinType::CoinTrophy,
        CoinType::CoinShovel,
        CoinType::CoinAlmanac,
        CoinType::CoinCarkeys,
        CoinType::CoinVase,
        CoinType::CoinWateringCan,
        CoinType::CoinTaco,
        CoinType::CoinNote,
        CoinType::CoinUsableSeedPacket,
        CoinType::CoinPresentPlant,
        CoinType::CoinAwardMoneyBag,
        CoinType::CoinAwardPresent,
        CoinType::CoinAwardBagDiamond,
        CoinType::CoinAwardSilverSunflower,
        CoinType::CoinAwardGoldSunflower,
        CoinType::CoinChocolate,
        CoinType::CoinAwardChocolate,
        CoinType::CoinPresentMinigames,
        CoinType::CoinPresentPuzzleMode,
        CoinType::CoinPresentSurvivalMode,
    ];
}

impl TryFrom<i32> for CoinType {
    type Error = i32;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(CoinType::CoinNone),
            1 => Ok(CoinType::CoinSilver),
            2 => Ok(CoinType::CoinGold),
            3 => Ok(CoinType::CoinDiamond),
            4 => Ok(CoinType::CoinSun),
            5 => Ok(CoinType::CoinSmallsun),
            6 => Ok(CoinType::CoinLargesun),
            7 => Ok(CoinType::CoinFinalSeedPacket),
            8 => Ok(CoinType::CoinTrophy),
            9 => Ok(CoinType::CoinShovel),
            10 => Ok(CoinType::CoinAlmanac),
            11 => Ok(CoinType::CoinCarkeys),
            12 => Ok(CoinType::CoinVase),
            13 => Ok(CoinType::CoinWateringCan),
            14 => Ok(CoinType::CoinTaco),
            15 => Ok(CoinType::CoinNote),
            16 => Ok(CoinType::CoinUsableSeedPacket),
            17 => Ok(CoinType::CoinPresentPlant),
            18 => Ok(CoinType::CoinAwardMoneyBag),
            19 => Ok(CoinType::CoinAwardPresent),
            20 => Ok(CoinType::CoinAwardBagDiamond),
            21 => Ok(CoinType::CoinAwardSilverSunflower),
            22 => Ok(CoinType::CoinAwardGoldSunflower),
            23 => Ok(CoinType::CoinChocolate),
            24 => Ok(CoinType::CoinAwardChocolate),
            25 => Ok(CoinType::CoinPresentMinigames),
            26 => Ok(CoinType::CoinPresentPuzzleMode),
            27 => Ok(CoinType::CoinPresentSurvivalMode),
            _ => Err(value),
        }
    }
}

/// ref: enum CrazyDaveState
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(i32)]
pub enum CrazyDaveState {
    CrazyDaveOff = 0,
    CrazyDaveEntering = 1,
    CrazyDaveLeaving = 2,
    CrazyDaveIdling = 3,
    CrazyDaveTalking = 4,
    CrazyDaveHandingTalking = 5,
    CrazyDaveHandingIdling = 6,
}

impl CrazyDaveState {
    /// All real variants (NUM_ sentinels excluded).
    pub const ALL: [CrazyDaveState; 7] = [
        CrazyDaveState::CrazyDaveOff,
        CrazyDaveState::CrazyDaveEntering,
        CrazyDaveState::CrazyDaveLeaving,
        CrazyDaveState::CrazyDaveIdling,
        CrazyDaveState::CrazyDaveTalking,
        CrazyDaveState::CrazyDaveHandingTalking,
        CrazyDaveState::CrazyDaveHandingIdling,
    ];
}

impl TryFrom<i32> for CrazyDaveState {
    type Error = i32;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(CrazyDaveState::CrazyDaveOff),
            1 => Ok(CrazyDaveState::CrazyDaveEntering),
            2 => Ok(CrazyDaveState::CrazyDaveLeaving),
            3 => Ok(CrazyDaveState::CrazyDaveIdling),
            4 => Ok(CrazyDaveState::CrazyDaveTalking),
            5 => Ok(CrazyDaveState::CrazyDaveHandingTalking),
            6 => Ok(CrazyDaveState::CrazyDaveHandingIdling),
            _ => Err(value),
        }
    }
}

/// ref: enum CursorType
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(i32)]
pub enum CursorType {
    CursorTypeNormal = 0,
    CursorTypePlantFromBank = 1,
    CursorTypePlantFromUsableCoin = 2,
    CursorTypePlantFromGlove = 3,
    CursorTypePlantFromDuplicator = 4,
    CursorTypePlantFromWheelBarrow = 5,
    CursorTypeShovel = 6,
    CursorTypeHammer = 7,
    CursorTypeCobcannonTarget = 8,
    CursorTypeWateringCan = 9,
    CursorTypeFertilizer = 10,
    CursorTypeBugSpray = 11,
    CursorTypePhonograph = 12,
    CursorTypeChocolate = 13,
    CursorTypeGlove = 14,
    CursorTypeMoneySign = 15,
    CursorTypeWheeelbarrow = 16,
    CursorTypeTreeFood = 17,
}

impl CursorType {
    /// All real variants (NUM_ sentinels excluded).
    pub const ALL: [CursorType; 18] = [
        CursorType::CursorTypeNormal,
        CursorType::CursorTypePlantFromBank,
        CursorType::CursorTypePlantFromUsableCoin,
        CursorType::CursorTypePlantFromGlove,
        CursorType::CursorTypePlantFromDuplicator,
        CursorType::CursorTypePlantFromWheelBarrow,
        CursorType::CursorTypeShovel,
        CursorType::CursorTypeHammer,
        CursorType::CursorTypeCobcannonTarget,
        CursorType::CursorTypeWateringCan,
        CursorType::CursorTypeFertilizer,
        CursorType::CursorTypeBugSpray,
        CursorType::CursorTypePhonograph,
        CursorType::CursorTypeChocolate,
        CursorType::CursorTypeGlove,
        CursorType::CursorTypeMoneySign,
        CursorType::CursorTypeWheeelbarrow,
        CursorType::CursorTypeTreeFood,
    ];
}

impl TryFrom<i32> for CursorType {
    type Error = i32;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(CursorType::CursorTypeNormal),
            1 => Ok(CursorType::CursorTypePlantFromBank),
            2 => Ok(CursorType::CursorTypePlantFromUsableCoin),
            3 => Ok(CursorType::CursorTypePlantFromGlove),
            4 => Ok(CursorType::CursorTypePlantFromDuplicator),
            5 => Ok(CursorType::CursorTypePlantFromWheelBarrow),
            6 => Ok(CursorType::CursorTypeShovel),
            7 => Ok(CursorType::CursorTypeHammer),
            8 => Ok(CursorType::CursorTypeCobcannonTarget),
            9 => Ok(CursorType::CursorTypeWateringCan),
            10 => Ok(CursorType::CursorTypeFertilizer),
            11 => Ok(CursorType::CursorTypeBugSpray),
            12 => Ok(CursorType::CursorTypePhonograph),
            13 => Ok(CursorType::CursorTypeChocolate),
            14 => Ok(CursorType::CursorTypeGlove),
            15 => Ok(CursorType::CursorTypeMoneySign),
            16 => Ok(CursorType::CursorTypeWheeelbarrow),
            17 => Ok(CursorType::CursorTypeTreeFood),
            _ => Err(value),
        }
    }
}

/// ref: enum DamageFlags
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(i32)]
pub enum DamageFlags {
    DamageBypassesShield = 0,
    DamageHitsShieldAndBody = 1,
    DamageFreeze = 2,
    DamageDoesntCauseFlash = 3,
    DamageDoesntLeaveBody = 4,
    DamageSpike = 5,
}

impl DamageFlags {
    /// All real variants (NUM_ sentinels excluded).
    pub const ALL: [DamageFlags; 6] = [
        DamageFlags::DamageBypassesShield,
        DamageFlags::DamageHitsShieldAndBody,
        DamageFlags::DamageFreeze,
        DamageFlags::DamageDoesntCauseFlash,
        DamageFlags::DamageDoesntLeaveBody,
        DamageFlags::DamageSpike,
    ];
}

impl TryFrom<i32> for DamageFlags {
    type Error = i32;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(DamageFlags::DamageBypassesShield),
            1 => Ok(DamageFlags::DamageHitsShieldAndBody),
            2 => Ok(DamageFlags::DamageFreeze),
            3 => Ok(DamageFlags::DamageDoesntCauseFlash),
            4 => Ok(DamageFlags::DamageDoesntLeaveBody),
            5 => Ok(DamageFlags::DamageSpike),
            _ => Err(value),
        }
    }
}

/// ref: enum DamageRangeFlags
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(i32)]
pub enum DamageRangeFlags {
    DamagesGround = 0,
    DamagesFlying = 1,
    DamagesSubmerged = 2,
    DamagesDog = 3,
    DamagesOffGround = 4,
    DamagesDying = 5,
    DamagesUnderground = 6,
    DamagesOnlyMindcontrolled = 7,
}

impl DamageRangeFlags {
    /// All real variants (NUM_ sentinels excluded).
    pub const ALL: [DamageRangeFlags; 8] = [
        DamageRangeFlags::DamagesGround,
        DamageRangeFlags::DamagesFlying,
        DamageRangeFlags::DamagesSubmerged,
        DamageRangeFlags::DamagesDog,
        DamageRangeFlags::DamagesOffGround,
        DamageRangeFlags::DamagesDying,
        DamageRangeFlags::DamagesUnderground,
        DamageRangeFlags::DamagesOnlyMindcontrolled,
    ];
}

impl TryFrom<i32> for DamageRangeFlags {
    type Error = i32;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(DamageRangeFlags::DamagesGround),
            1 => Ok(DamageRangeFlags::DamagesFlying),
            2 => Ok(DamageRangeFlags::DamagesSubmerged),
            3 => Ok(DamageRangeFlags::DamagesDog),
            4 => Ok(DamageRangeFlags::DamagesOffGround),
            5 => Ok(DamageRangeFlags::DamagesDying),
            6 => Ok(DamageRangeFlags::DamagesUnderground),
            7 => Ok(DamageRangeFlags::DamagesOnlyMindcontrolled),
            _ => Err(value),
        }
    }
}

/// ref: enum Dialogs
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(i32)]
pub enum Dialogs {
    DialogNewGame = 0,
    DialogOptions = 1,
    DialogNewoptions = 2,
    DialogAlmanac = 3,
    DialogStore = 4,
    DialogPregameNag = 5,
    DialogLoadGame = 6,
    DialogConfirmUpdateCheck = 7,
    DialogCheckingUpdates = 8,
    DialogRegisterError = 9,
    DialogColordepthExp = 10,
    DialogOpenurlWait = 11,
    DialogOpenurlFail = 12,
    DialogQuit = 13,
    DialogHighScores = 14,
    DialogNag = 15,
    DialogInfo = 16,
    DialogGameOver = 17,
    DialogLevelComplete = 18,
    DialogPaused = 19,
    DialogNoMoreMoney = 20,
    DialogBonus = 21,
    DialogConfirmBackToMain = 22,
    DialogConfirmRestart = 23,
    DialogThanksForRegistering = 24,
    DialogNotEnoughMoney = 25,
    DialogUpgraded = 26,
    DialogNoUpgrade = 27,
    DialogChooserWarning = 28,
    DialogUserdialog = 29,
    DialogCreateuser = 30,
    DialogConfirmdeleteuser = 31,
    DialogRenameuser = 32,
    DialogCreateusererror = 33,
    DialogRenameusererror = 34,
    DialogCheat = 35,
    DialogCheaterror = 36,
    DialogContinue = 37,
    DialogGetready = 38,
    DialogRestartconfirm = 39,
    DialogConfirmpurchase = 40,
    DialogConfirmsell = 41,
    DialogTimesup = 42,
    DialogVirtualhelp = 43,
    DialogJumpahead = 44,
    DialogCrazyDave = 45,
    DialogStorePurchase = 46,
    DialogZenSell = 47,
    DialogMessage = 48,
    DialogImitater = 49,
    DialogPurchasePacketSlot = 50,
    DialogZombatarTos = 51,
    DialogZombatarDelete = 52,
}

impl Dialogs {
    /// ref: NUM_DIALOGS
    pub const NUM_DIALOGS: i32 = 53;

    /// All real variants (NUM_ sentinels excluded).
    pub const ALL: [Dialogs; 53] = [
        Dialogs::DialogNewGame,
        Dialogs::DialogOptions,
        Dialogs::DialogNewoptions,
        Dialogs::DialogAlmanac,
        Dialogs::DialogStore,
        Dialogs::DialogPregameNag,
        Dialogs::DialogLoadGame,
        Dialogs::DialogConfirmUpdateCheck,
        Dialogs::DialogCheckingUpdates,
        Dialogs::DialogRegisterError,
        Dialogs::DialogColordepthExp,
        Dialogs::DialogOpenurlWait,
        Dialogs::DialogOpenurlFail,
        Dialogs::DialogQuit,
        Dialogs::DialogHighScores,
        Dialogs::DialogNag,
        Dialogs::DialogInfo,
        Dialogs::DialogGameOver,
        Dialogs::DialogLevelComplete,
        Dialogs::DialogPaused,
        Dialogs::DialogNoMoreMoney,
        Dialogs::DialogBonus,
        Dialogs::DialogConfirmBackToMain,
        Dialogs::DialogConfirmRestart,
        Dialogs::DialogThanksForRegistering,
        Dialogs::DialogNotEnoughMoney,
        Dialogs::DialogUpgraded,
        Dialogs::DialogNoUpgrade,
        Dialogs::DialogChooserWarning,
        Dialogs::DialogUserdialog,
        Dialogs::DialogCreateuser,
        Dialogs::DialogConfirmdeleteuser,
        Dialogs::DialogRenameuser,
        Dialogs::DialogCreateusererror,
        Dialogs::DialogRenameusererror,
        Dialogs::DialogCheat,
        Dialogs::DialogCheaterror,
        Dialogs::DialogContinue,
        Dialogs::DialogGetready,
        Dialogs::DialogRestartconfirm,
        Dialogs::DialogConfirmpurchase,
        Dialogs::DialogConfirmsell,
        Dialogs::DialogTimesup,
        Dialogs::DialogVirtualhelp,
        Dialogs::DialogJumpahead,
        Dialogs::DialogCrazyDave,
        Dialogs::DialogStorePurchase,
        Dialogs::DialogZenSell,
        Dialogs::DialogMessage,
        Dialogs::DialogImitater,
        Dialogs::DialogPurchasePacketSlot,
        Dialogs::DialogZombatarTos,
        Dialogs::DialogZombatarDelete,
    ];
}

impl TryFrom<i32> for Dialogs {
    type Error = i32;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(Dialogs::DialogNewGame),
            1 => Ok(Dialogs::DialogOptions),
            2 => Ok(Dialogs::DialogNewoptions),
            3 => Ok(Dialogs::DialogAlmanac),
            4 => Ok(Dialogs::DialogStore),
            5 => Ok(Dialogs::DialogPregameNag),
            6 => Ok(Dialogs::DialogLoadGame),
            7 => Ok(Dialogs::DialogConfirmUpdateCheck),
            8 => Ok(Dialogs::DialogCheckingUpdates),
            9 => Ok(Dialogs::DialogRegisterError),
            10 => Ok(Dialogs::DialogColordepthExp),
            11 => Ok(Dialogs::DialogOpenurlWait),
            12 => Ok(Dialogs::DialogOpenurlFail),
            13 => Ok(Dialogs::DialogQuit),
            14 => Ok(Dialogs::DialogHighScores),
            15 => Ok(Dialogs::DialogNag),
            16 => Ok(Dialogs::DialogInfo),
            17 => Ok(Dialogs::DialogGameOver),
            18 => Ok(Dialogs::DialogLevelComplete),
            19 => Ok(Dialogs::DialogPaused),
            20 => Ok(Dialogs::DialogNoMoreMoney),
            21 => Ok(Dialogs::DialogBonus),
            22 => Ok(Dialogs::DialogConfirmBackToMain),
            23 => Ok(Dialogs::DialogConfirmRestart),
            24 => Ok(Dialogs::DialogThanksForRegistering),
            25 => Ok(Dialogs::DialogNotEnoughMoney),
            26 => Ok(Dialogs::DialogUpgraded),
            27 => Ok(Dialogs::DialogNoUpgrade),
            28 => Ok(Dialogs::DialogChooserWarning),
            29 => Ok(Dialogs::DialogUserdialog),
            30 => Ok(Dialogs::DialogCreateuser),
            31 => Ok(Dialogs::DialogConfirmdeleteuser),
            32 => Ok(Dialogs::DialogRenameuser),
            33 => Ok(Dialogs::DialogCreateusererror),
            34 => Ok(Dialogs::DialogRenameusererror),
            35 => Ok(Dialogs::DialogCheat),
            36 => Ok(Dialogs::DialogCheaterror),
            37 => Ok(Dialogs::DialogContinue),
            38 => Ok(Dialogs::DialogGetready),
            39 => Ok(Dialogs::DialogRestartconfirm),
            40 => Ok(Dialogs::DialogConfirmpurchase),
            41 => Ok(Dialogs::DialogConfirmsell),
            42 => Ok(Dialogs::DialogTimesup),
            43 => Ok(Dialogs::DialogVirtualhelp),
            44 => Ok(Dialogs::DialogJumpahead),
            45 => Ok(Dialogs::DialogCrazyDave),
            46 => Ok(Dialogs::DialogStorePurchase),
            47 => Ok(Dialogs::DialogZenSell),
            48 => Ok(Dialogs::DialogMessage),
            49 => Ok(Dialogs::DialogImitater),
            50 => Ok(Dialogs::DialogPurchasePacketSlot),
            51 => Ok(Dialogs::DialogZombatarTos),
            52 => Ok(Dialogs::DialogZombatarDelete),
            _ => Err(value),
        }
    }
}

/// ref: enum DebugTextMode
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(i32)]
pub enum DebugTextMode {
    DebugTextNone = 0,
    DebugTextZombieSpawn = 1,
    DebugTextMusic = 2,
    DebugTextMemory = 3,
    DebugTextCollision = 4,
}

impl DebugTextMode {
    /// All real variants (NUM_ sentinels excluded).
    pub const ALL: [DebugTextMode; 5] = [
        DebugTextMode::DebugTextNone,
        DebugTextMode::DebugTextZombieSpawn,
        DebugTextMode::DebugTextMusic,
        DebugTextMode::DebugTextMemory,
        DebugTextMode::DebugTextCollision,
    ];
}

impl TryFrom<i32> for DebugTextMode {
    type Error = i32;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(DebugTextMode::DebugTextNone),
            1 => Ok(DebugTextMode::DebugTextZombieSpawn),
            2 => Ok(DebugTextMode::DebugTextMusic),
            3 => Ok(DebugTextMode::DebugTextMemory),
            4 => Ok(DebugTextMode::DebugTextCollision),
            _ => Err(value),
        }
    }
}

/// ref: enum DrawStringJustification
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(i32)]
pub enum DrawStringJustification {
    DsAlignLeft = 0,
    DsAlignRight = 1,
    DsAlignCenter = 2,
    DsAlignLeftVerticalMiddle = 3,
    DsAlignRightVerticalMiddle = 4,
    DsAlignCenterVerticalMiddle = 5,
}

impl DrawStringJustification {
    /// All real variants (NUM_ sentinels excluded).
    pub const ALL: [DrawStringJustification; 6] = [
        DrawStringJustification::DsAlignLeft,
        DrawStringJustification::DsAlignRight,
        DrawStringJustification::DsAlignCenter,
        DrawStringJustification::DsAlignLeftVerticalMiddle,
        DrawStringJustification::DsAlignRightVerticalMiddle,
        DrawStringJustification::DsAlignCenterVerticalMiddle,
    ];
}

impl TryFrom<i32> for DrawStringJustification {
    type Error = i32;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(DrawStringJustification::DsAlignLeft),
            1 => Ok(DrawStringJustification::DsAlignRight),
            2 => Ok(DrawStringJustification::DsAlignCenter),
            3 => Ok(DrawStringJustification::DsAlignLeftVerticalMiddle),
            4 => Ok(DrawStringJustification::DsAlignRightVerticalMiddle),
            5 => Ok(DrawStringJustification::DsAlignCenterVerticalMiddle),
            _ => Err(value),
        }
    }
}

/// ref: enum DrawVariation
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(i32)]
pub enum DrawVariation {
    VariationNormal = 0,
    VariationImitater = 1,
    VariationMarigoldWhite = 2,
    VariationMarigoldMagenta = 3,
    VariationMarigoldOrange = 4,
    VariationMarigoldPink = 5,
    VariationMarigoldLightBlue = 6,
    VariationMarigoldRed = 7,
    VariationMarigoldBlue = 8,
    VariationMarigoldViolet = 9,
    VariationMarigoldLavender = 10,
    VariationMarigoldYellow = 11,
    VariationMarigoldLightGreen = 12,
    VariationZenGarden = 13,
    VariationZenGardenWater = 14,
    VariationSproutNoFlower = 15,
    VariationImitaterLess = 16,
    VariationAquarium = 17,
}

impl DrawVariation {
    /// All real variants (NUM_ sentinels excluded).
    pub const ALL: [DrawVariation; 18] = [
        DrawVariation::VariationNormal,
        DrawVariation::VariationImitater,
        DrawVariation::VariationMarigoldWhite,
        DrawVariation::VariationMarigoldMagenta,
        DrawVariation::VariationMarigoldOrange,
        DrawVariation::VariationMarigoldPink,
        DrawVariation::VariationMarigoldLightBlue,
        DrawVariation::VariationMarigoldRed,
        DrawVariation::VariationMarigoldBlue,
        DrawVariation::VariationMarigoldViolet,
        DrawVariation::VariationMarigoldLavender,
        DrawVariation::VariationMarigoldYellow,
        DrawVariation::VariationMarigoldLightGreen,
        DrawVariation::VariationZenGarden,
        DrawVariation::VariationZenGardenWater,
        DrawVariation::VariationSproutNoFlower,
        DrawVariation::VariationImitaterLess,
        DrawVariation::VariationAquarium,
    ];
}

impl TryFrom<i32> for DrawVariation {
    type Error = i32;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(DrawVariation::VariationNormal),
            1 => Ok(DrawVariation::VariationImitater),
            2 => Ok(DrawVariation::VariationMarigoldWhite),
            3 => Ok(DrawVariation::VariationMarigoldMagenta),
            4 => Ok(DrawVariation::VariationMarigoldOrange),
            5 => Ok(DrawVariation::VariationMarigoldPink),
            6 => Ok(DrawVariation::VariationMarigoldLightBlue),
            7 => Ok(DrawVariation::VariationMarigoldRed),
            8 => Ok(DrawVariation::VariationMarigoldBlue),
            9 => Ok(DrawVariation::VariationMarigoldViolet),
            10 => Ok(DrawVariation::VariationMarigoldLavender),
            11 => Ok(DrawVariation::VariationMarigoldYellow),
            12 => Ok(DrawVariation::VariationMarigoldLightGreen),
            13 => Ok(DrawVariation::VariationZenGarden),
            14 => Ok(DrawVariation::VariationZenGardenWater),
            15 => Ok(DrawVariation::VariationSproutNoFlower),
            16 => Ok(DrawVariation::VariationImitaterLess),
            17 => Ok(DrawVariation::VariationAquarium),
            _ => Err(value),
        }
    }
}

/// ref: enum EffectType
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(i32)]
pub enum EffectType {
    EffectParticle = 0,
    EffectTrail = 1,
    EffectReanim = 2,
    EffectAttachment = 3,
    EffectOther = 4,
}

impl EffectType {
    /// All real variants (NUM_ sentinels excluded).
    pub const ALL: [EffectType; 5] = [
        EffectType::EffectParticle,
        EffectType::EffectTrail,
        EffectType::EffectReanim,
        EffectType::EffectAttachment,
        EffectType::EffectOther,
    ];
}

impl TryFrom<i32> for EffectType {
    type Error = i32;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(EffectType::EffectParticle),
            1 => Ok(EffectType::EffectTrail),
            2 => Ok(EffectType::EffectReanim),
            3 => Ok(EffectType::EffectAttachment),
            4 => Ok(EffectType::EffectOther),
            _ => Err(value),
        }
    }
}

/// ref: enum EmitterType
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(i32)]
pub enum EmitterType {
    EmitterCircle = 0,
    EmitterBox = 1,
    EmitterBoxPath = 2,
    EmitterCirclePath = 3,
    EmitterCircleEvenSpacing = 4,
}

impl EmitterType {
    /// All real variants (NUM_ sentinels excluded).
    pub const ALL: [EmitterType; 5] = [
        EmitterType::EmitterCircle,
        EmitterType::EmitterBox,
        EmitterType::EmitterBoxPath,
        EmitterType::EmitterCirclePath,
        EmitterType::EmitterCircleEvenSpacing,
    ];
}

impl TryFrom<i32> for EmitterType {
    type Error = i32;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(EmitterType::EmitterCircle),
            1 => Ok(EmitterType::EmitterBox),
            2 => Ok(EmitterType::EmitterBoxPath),
            3 => Ok(EmitterType::EmitterCirclePath),
            4 => Ok(EmitterType::EmitterCircleEvenSpacing),
            _ => Err(value),
        }
    }
}

/// ref: enum MagnetItemType (Plant.h:122-147) -- the metal objects the
/// magnet shroom can pull off a zombie, the variants are the wear stages of
/// the pail / football helmet / door / ladder, plus the gold magnet's coins.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[repr(i32)]
pub enum MagnetItemType {
    #[default]
    MagnetItemNone = 0,
    MagnetItemPail1 = 1,
    MagnetItemPail2 = 2,
    MagnetItemPail3 = 3,
    MagnetItemFootballHelmet1 = 4,
    MagnetItemFootballHelmet2 = 5,
    MagnetItemFootballHelmet3 = 6,
    MagnetItemDoor1 = 7,
    MagnetItemDoor2 = 8,
    MagnetItemDoor3 = 9,
    MagnetItemPogo1 = 10,
    MagnetItemPogo2 = 11,
    MagnetItemPogo3 = 12,
    MagnetItemJackInTheBox = 13,
    MagnetItemLadder1 = 14,
    MagnetItemLadder2 = 15,
    MagnetItemLadder3 = 16,
    MagnetItemLadderPlaced = 17,
    MagnetItemSilverCoin = 18,
    MagnetItemGoldCoin = 19,
    MagnetItemDiamond = 20,
    MagnetItemPickAxe = 21,
}

impl MagnetItemType {
    pub const ALL: [MagnetItemType; 22] = [
        MagnetItemType::MagnetItemNone,
        MagnetItemType::MagnetItemPail1,
        MagnetItemType::MagnetItemPail2,
        MagnetItemType::MagnetItemPail3,
        MagnetItemType::MagnetItemFootballHelmet1,
        MagnetItemType::MagnetItemFootballHelmet2,
        MagnetItemType::MagnetItemFootballHelmet3,
        MagnetItemType::MagnetItemDoor1,
        MagnetItemType::MagnetItemDoor2,
        MagnetItemType::MagnetItemDoor3,
        MagnetItemType::MagnetItemPogo1,
        MagnetItemType::MagnetItemPogo2,
        MagnetItemType::MagnetItemPogo3,
        MagnetItemType::MagnetItemJackInTheBox,
        MagnetItemType::MagnetItemLadder1,
        MagnetItemType::MagnetItemLadder2,
        MagnetItemType::MagnetItemLadder3,
        MagnetItemType::MagnetItemLadderPlaced,
        MagnetItemType::MagnetItemSilverCoin,
        MagnetItemType::MagnetItemGoldCoin,
        MagnetItemType::MagnetItemDiamond,
        MagnetItemType::MagnetItemPickAxe,
    ];
}

impl TryFrom<i32> for MagnetItemType {
    type Error = i32;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(MagnetItemType::MagnetItemNone),
            1 => Ok(MagnetItemType::MagnetItemPail1),
            2 => Ok(MagnetItemType::MagnetItemPail2),
            3 => Ok(MagnetItemType::MagnetItemPail3),
            4 => Ok(MagnetItemType::MagnetItemFootballHelmet1),
            5 => Ok(MagnetItemType::MagnetItemFootballHelmet2),
            6 => Ok(MagnetItemType::MagnetItemFootballHelmet3),
            7 => Ok(MagnetItemType::MagnetItemDoor1),
            8 => Ok(MagnetItemType::MagnetItemDoor2),
            9 => Ok(MagnetItemType::MagnetItemDoor3),
            10 => Ok(MagnetItemType::MagnetItemPogo1),
            11 => Ok(MagnetItemType::MagnetItemPogo2),
            12 => Ok(MagnetItemType::MagnetItemPogo3),
            13 => Ok(MagnetItemType::MagnetItemJackInTheBox),
            14 => Ok(MagnetItemType::MagnetItemLadder1),
            15 => Ok(MagnetItemType::MagnetItemLadder2),
            16 => Ok(MagnetItemType::MagnetItemLadder3),
            17 => Ok(MagnetItemType::MagnetItemLadderPlaced),
            18 => Ok(MagnetItemType::MagnetItemSilverCoin),
            19 => Ok(MagnetItemType::MagnetItemGoldCoin),
            20 => Ok(MagnetItemType::MagnetItemDiamond),
            21 => Ok(MagnetItemType::MagnetItemPickAxe),
            _ => Err(value),
        }
    }
}

/// ref: enum GameMode
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(i32)]
pub enum GameMode {
    GamemodeAdventure = 0,
    GamemodeSurvivalNormalStage1 = 1,
    GamemodeSurvivalNormalStage2 = 2,
    GamemodeSurvivalNormalStage3 = 3,
    GamemodeSurvivalNormalStage4 = 4,
    GamemodeSurvivalNormalStage5 = 5,
    GamemodeSurvivalHardStage1 = 6,
    GamemodeSurvivalHardStage2 = 7,
    GamemodeSurvivalHardStage3 = 8,
    GamemodeSurvivalHardStage4 = 9,
    GamemodeSurvivalHardStage5 = 10,
    GamemodeSurvivalEndlessStage1 = 11,
    GamemodeSurvivalEndlessStage2 = 12,
    GamemodeSurvivalEndlessStage3 = 13,
    GamemodeSurvivalEndlessStage4 = 14,
    GamemodeSurvivalEndlessStage5 = 15,
    GamemodeChallengeWarAndPeas = 16,
    GamemodeChallengeWallnutBowling = 17,
    GamemodeChallengeSlotMachine = 18,
    GamemodeChallengeRainingSeeds = 19,
    GamemodeChallengeBeghouled = 20,
    GamemodeChallengeInvisighoul = 21,
    GamemodeChallengeSeeingStars = 22,
    GamemodeChallengeZombiquarium = 23,
    GamemodeChallengeBeghouledTwist = 24,
    GamemodeChallengeLittleTrouble = 25,
    GamemodeChallengePortalCombat = 26,
    GamemodeChallengeColumn = 27,
    GamemodeChallengeBobsledBonanza = 28,
    GamemodeChallengeSpeed = 29,
    GamemodeChallengeWhackAZombie = 30,
    GamemodeChallengeLastStand = 31,
    GamemodeChallengeWarAndPeas2 = 32,
    GamemodeChallengeWallnutBowling2 = 33,
    GamemodeChallengePogoParty = 34,
    GamemodeChallengeFinalBoss = 35,
    GamemodeChallengeArtChallengeWallnut = 36,
    GamemodeChallengeSunnyDay = 37,
    GamemodeChallengeResodded = 38,
    GamemodeChallengeBigTime = 39,
    GamemodeChallengeArtChallengeSunflower = 40,
    GamemodeChallengeAirRaid = 41,
    GamemodeChallengeIce = 42,
    GamemodeChallengeZenGarden = 43,
    GamemodeChallengeHighGravity = 44,
    GamemodeChallengeGraveDanger = 45,
    GamemodeChallengeShovel = 46,
    GamemodeChallengeStormyNight = 47,
    GamemodeChallengeBungeeBlitz = 48,
    GamemodeChallengeSquirrel = 49,
    GamemodeTreeOfWisdom = 50,
    GamemodeScaryPotter1 = 51,
    GamemodeScaryPotter2 = 52,
    GamemodeScaryPotter3 = 53,
    GamemodeScaryPotter4 = 54,
    GamemodeScaryPotter5 = 55,
    GamemodeScaryPotter6 = 56,
    GamemodeScaryPotter7 = 57,
    GamemodeScaryPotter8 = 58,
    GamemodeScaryPotter9 = 59,
    GamemodeScaryPotterEndless = 60,
    GamemodePuzzleIZombie1 = 61,
    GamemodePuzzleIZombie2 = 62,
    GamemodePuzzleIZombie3 = 63,
    GamemodePuzzleIZombie4 = 64,
    GamemodePuzzleIZombie5 = 65,
    GamemodePuzzleIZombie6 = 66,
    GamemodePuzzleIZombie7 = 67,
    GamemodePuzzleIZombie8 = 68,
    GamemodePuzzleIZombie9 = 69,
    GamemodePuzzleIZombieEndless = 70,
    GamemodeUpsell = 71,
    GamemodeIntro = 72,
}

impl GameMode {
    /// ref: NUM_GAME_MODES
    pub const NUM_GAME_MODES: i32 = 73;

    /// All real variants (NUM_ sentinels excluded).
    pub const ALL: [GameMode; 73] = [
        GameMode::GamemodeAdventure,
        GameMode::GamemodeSurvivalNormalStage1,
        GameMode::GamemodeSurvivalNormalStage2,
        GameMode::GamemodeSurvivalNormalStage3,
        GameMode::GamemodeSurvivalNormalStage4,
        GameMode::GamemodeSurvivalNormalStage5,
        GameMode::GamemodeSurvivalHardStage1,
        GameMode::GamemodeSurvivalHardStage2,
        GameMode::GamemodeSurvivalHardStage3,
        GameMode::GamemodeSurvivalHardStage4,
        GameMode::GamemodeSurvivalHardStage5,
        GameMode::GamemodeSurvivalEndlessStage1,
        GameMode::GamemodeSurvivalEndlessStage2,
        GameMode::GamemodeSurvivalEndlessStage3,
        GameMode::GamemodeSurvivalEndlessStage4,
        GameMode::GamemodeSurvivalEndlessStage5,
        GameMode::GamemodeChallengeWarAndPeas,
        GameMode::GamemodeChallengeWallnutBowling,
        GameMode::GamemodeChallengeSlotMachine,
        GameMode::GamemodeChallengeRainingSeeds,
        GameMode::GamemodeChallengeBeghouled,
        GameMode::GamemodeChallengeInvisighoul,
        GameMode::GamemodeChallengeSeeingStars,
        GameMode::GamemodeChallengeZombiquarium,
        GameMode::GamemodeChallengeBeghouledTwist,
        GameMode::GamemodeChallengeLittleTrouble,
        GameMode::GamemodeChallengePortalCombat,
        GameMode::GamemodeChallengeColumn,
        GameMode::GamemodeChallengeBobsledBonanza,
        GameMode::GamemodeChallengeSpeed,
        GameMode::GamemodeChallengeWhackAZombie,
        GameMode::GamemodeChallengeLastStand,
        GameMode::GamemodeChallengeWarAndPeas2,
        GameMode::GamemodeChallengeWallnutBowling2,
        GameMode::GamemodeChallengePogoParty,
        GameMode::GamemodeChallengeFinalBoss,
        GameMode::GamemodeChallengeArtChallengeWallnut,
        GameMode::GamemodeChallengeSunnyDay,
        GameMode::GamemodeChallengeResodded,
        GameMode::GamemodeChallengeBigTime,
        GameMode::GamemodeChallengeArtChallengeSunflower,
        GameMode::GamemodeChallengeAirRaid,
        GameMode::GamemodeChallengeIce,
        GameMode::GamemodeChallengeZenGarden,
        GameMode::GamemodeChallengeHighGravity,
        GameMode::GamemodeChallengeGraveDanger,
        GameMode::GamemodeChallengeShovel,
        GameMode::GamemodeChallengeStormyNight,
        GameMode::GamemodeChallengeBungeeBlitz,
        GameMode::GamemodeChallengeSquirrel,
        GameMode::GamemodeTreeOfWisdom,
        GameMode::GamemodeScaryPotter1,
        GameMode::GamemodeScaryPotter2,
        GameMode::GamemodeScaryPotter3,
        GameMode::GamemodeScaryPotter4,
        GameMode::GamemodeScaryPotter5,
        GameMode::GamemodeScaryPotter6,
        GameMode::GamemodeScaryPotter7,
        GameMode::GamemodeScaryPotter8,
        GameMode::GamemodeScaryPotter9,
        GameMode::GamemodeScaryPotterEndless,
        GameMode::GamemodePuzzleIZombie1,
        GameMode::GamemodePuzzleIZombie2,
        GameMode::GamemodePuzzleIZombie3,
        GameMode::GamemodePuzzleIZombie4,
        GameMode::GamemodePuzzleIZombie5,
        GameMode::GamemodePuzzleIZombie6,
        GameMode::GamemodePuzzleIZombie7,
        GameMode::GamemodePuzzleIZombie8,
        GameMode::GamemodePuzzleIZombie9,
        GameMode::GamemodePuzzleIZombieEndless,
        GameMode::GamemodeUpsell,
        GameMode::GamemodeIntro,
    ];
}

impl TryFrom<i32> for GameMode {
    type Error = i32;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(GameMode::GamemodeAdventure),
            1 => Ok(GameMode::GamemodeSurvivalNormalStage1),
            2 => Ok(GameMode::GamemodeSurvivalNormalStage2),
            3 => Ok(GameMode::GamemodeSurvivalNormalStage3),
            4 => Ok(GameMode::GamemodeSurvivalNormalStage4),
            5 => Ok(GameMode::GamemodeSurvivalNormalStage5),
            6 => Ok(GameMode::GamemodeSurvivalHardStage1),
            7 => Ok(GameMode::GamemodeSurvivalHardStage2),
            8 => Ok(GameMode::GamemodeSurvivalHardStage3),
            9 => Ok(GameMode::GamemodeSurvivalHardStage4),
            10 => Ok(GameMode::GamemodeSurvivalHardStage5),
            11 => Ok(GameMode::GamemodeSurvivalEndlessStage1),
            12 => Ok(GameMode::GamemodeSurvivalEndlessStage2),
            13 => Ok(GameMode::GamemodeSurvivalEndlessStage3),
            14 => Ok(GameMode::GamemodeSurvivalEndlessStage4),
            15 => Ok(GameMode::GamemodeSurvivalEndlessStage5),
            16 => Ok(GameMode::GamemodeChallengeWarAndPeas),
            17 => Ok(GameMode::GamemodeChallengeWallnutBowling),
            18 => Ok(GameMode::GamemodeChallengeSlotMachine),
            19 => Ok(GameMode::GamemodeChallengeRainingSeeds),
            20 => Ok(GameMode::GamemodeChallengeBeghouled),
            21 => Ok(GameMode::GamemodeChallengeInvisighoul),
            22 => Ok(GameMode::GamemodeChallengeSeeingStars),
            23 => Ok(GameMode::GamemodeChallengeZombiquarium),
            24 => Ok(GameMode::GamemodeChallengeBeghouledTwist),
            25 => Ok(GameMode::GamemodeChallengeLittleTrouble),
            26 => Ok(GameMode::GamemodeChallengePortalCombat),
            27 => Ok(GameMode::GamemodeChallengeColumn),
            28 => Ok(GameMode::GamemodeChallengeBobsledBonanza),
            29 => Ok(GameMode::GamemodeChallengeSpeed),
            30 => Ok(GameMode::GamemodeChallengeWhackAZombie),
            31 => Ok(GameMode::GamemodeChallengeLastStand),
            32 => Ok(GameMode::GamemodeChallengeWarAndPeas2),
            33 => Ok(GameMode::GamemodeChallengeWallnutBowling2),
            34 => Ok(GameMode::GamemodeChallengePogoParty),
            35 => Ok(GameMode::GamemodeChallengeFinalBoss),
            36 => Ok(GameMode::GamemodeChallengeArtChallengeWallnut),
            37 => Ok(GameMode::GamemodeChallengeSunnyDay),
            38 => Ok(GameMode::GamemodeChallengeResodded),
            39 => Ok(GameMode::GamemodeChallengeBigTime),
            40 => Ok(GameMode::GamemodeChallengeArtChallengeSunflower),
            41 => Ok(GameMode::GamemodeChallengeAirRaid),
            42 => Ok(GameMode::GamemodeChallengeIce),
            43 => Ok(GameMode::GamemodeChallengeZenGarden),
            44 => Ok(GameMode::GamemodeChallengeHighGravity),
            45 => Ok(GameMode::GamemodeChallengeGraveDanger),
            46 => Ok(GameMode::GamemodeChallengeShovel),
            47 => Ok(GameMode::GamemodeChallengeStormyNight),
            48 => Ok(GameMode::GamemodeChallengeBungeeBlitz),
            49 => Ok(GameMode::GamemodeChallengeSquirrel),
            50 => Ok(GameMode::GamemodeTreeOfWisdom),
            51 => Ok(GameMode::GamemodeScaryPotter1),
            52 => Ok(GameMode::GamemodeScaryPotter2),
            53 => Ok(GameMode::GamemodeScaryPotter3),
            54 => Ok(GameMode::GamemodeScaryPotter4),
            55 => Ok(GameMode::GamemodeScaryPotter5),
            56 => Ok(GameMode::GamemodeScaryPotter6),
            57 => Ok(GameMode::GamemodeScaryPotter7),
            58 => Ok(GameMode::GamemodeScaryPotter8),
            59 => Ok(GameMode::GamemodeScaryPotter9),
            60 => Ok(GameMode::GamemodeScaryPotterEndless),
            61 => Ok(GameMode::GamemodePuzzleIZombie1),
            62 => Ok(GameMode::GamemodePuzzleIZombie2),
            63 => Ok(GameMode::GamemodePuzzleIZombie3),
            64 => Ok(GameMode::GamemodePuzzleIZombie4),
            65 => Ok(GameMode::GamemodePuzzleIZombie5),
            66 => Ok(GameMode::GamemodePuzzleIZombie6),
            67 => Ok(GameMode::GamemodePuzzleIZombie7),
            68 => Ok(GameMode::GamemodePuzzleIZombie8),
            69 => Ok(GameMode::GamemodePuzzleIZombie9),
            70 => Ok(GameMode::GamemodePuzzleIZombieEndless),
            71 => Ok(GameMode::GamemodeUpsell),
            72 => Ok(GameMode::GamemodeIntro),
            _ => Err(value),
        }
    }
}

/// ref: enum GameObjectType
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(i32)]
pub enum GameObjectType {
    ObjectTypeNone = 0,
    ObjectTypePlant = 1,
    ObjectTypeProjectile = 2,
    ObjectTypeCoin = 3,
    ObjectTypeSeedpacket = 4,
    ObjectTypeShovel = 5,
    ObjectTypeWateringCan = 6,
    ObjectTypeFertilizer = 7,
    ObjectTypeBugSpray = 8,
    ObjectTypePhonograph = 9,
    ObjectTypeChocolate = 10,
    ObjectTypeGlove = 11,
    ObjectTypeMoneySign = 12,
    ObjectTypeWheelbarrow = 13,
    ObjectTypeTreeFood = 14,
    ObjectTypeNextGarden = 15,
    ObjectTypeMenuButton = 16,
    ObjectTypeStoreButton = 17,
    ObjectTypeSlotMachineHandle = 18,
    ObjectTypeScaryPot = 19,
    ObjectTypeStinky = 20,
    ObjectTypeTreeOfWisdom = 21,
}

impl GameObjectType {
    /// All real variants (NUM_ sentinels excluded).
    pub const ALL: [GameObjectType; 22] = [
        GameObjectType::ObjectTypeNone,
        GameObjectType::ObjectTypePlant,
        GameObjectType::ObjectTypeProjectile,
        GameObjectType::ObjectTypeCoin,
        GameObjectType::ObjectTypeSeedpacket,
        GameObjectType::ObjectTypeShovel,
        GameObjectType::ObjectTypeWateringCan,
        GameObjectType::ObjectTypeFertilizer,
        GameObjectType::ObjectTypeBugSpray,
        GameObjectType::ObjectTypePhonograph,
        GameObjectType::ObjectTypeChocolate,
        GameObjectType::ObjectTypeGlove,
        GameObjectType::ObjectTypeMoneySign,
        GameObjectType::ObjectTypeWheelbarrow,
        GameObjectType::ObjectTypeTreeFood,
        GameObjectType::ObjectTypeNextGarden,
        GameObjectType::ObjectTypeMenuButton,
        GameObjectType::ObjectTypeStoreButton,
        GameObjectType::ObjectTypeSlotMachineHandle,
        GameObjectType::ObjectTypeScaryPot,
        GameObjectType::ObjectTypeStinky,
        GameObjectType::ObjectTypeTreeOfWisdom,
    ];
}

impl TryFrom<i32> for GameObjectType {
    type Error = i32;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(GameObjectType::ObjectTypeNone),
            1 => Ok(GameObjectType::ObjectTypePlant),
            2 => Ok(GameObjectType::ObjectTypeProjectile),
            3 => Ok(GameObjectType::ObjectTypeCoin),
            4 => Ok(GameObjectType::ObjectTypeSeedpacket),
            5 => Ok(GameObjectType::ObjectTypeShovel),
            6 => Ok(GameObjectType::ObjectTypeWateringCan),
            7 => Ok(GameObjectType::ObjectTypeFertilizer),
            8 => Ok(GameObjectType::ObjectTypeBugSpray),
            9 => Ok(GameObjectType::ObjectTypePhonograph),
            10 => Ok(GameObjectType::ObjectTypeChocolate),
            11 => Ok(GameObjectType::ObjectTypeGlove),
            12 => Ok(GameObjectType::ObjectTypeMoneySign),
            13 => Ok(GameObjectType::ObjectTypeWheelbarrow),
            14 => Ok(GameObjectType::ObjectTypeTreeFood),
            15 => Ok(GameObjectType::ObjectTypeNextGarden),
            16 => Ok(GameObjectType::ObjectTypeMenuButton),
            17 => Ok(GameObjectType::ObjectTypeStoreButton),
            18 => Ok(GameObjectType::ObjectTypeSlotMachineHandle),
            19 => Ok(GameObjectType::ObjectTypeScaryPot),
            20 => Ok(GameObjectType::ObjectTypeStinky),
            21 => Ok(GameObjectType::ObjectTypeTreeOfWisdom),
            _ => Err(value),
        }
    }
}

/// ref: enum GameScenes
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(i32)]
pub enum GameScenes {
    SceneLoading = 0,
    SceneMenu = 1,
    SceneLevelIntro = 2,
    ScenePlaying = 3,
    SceneZombiesWon = 4,
    SceneAward = 5,
    SceneCredit = 6,
    SceneChallenge = 7,
}

impl GameScenes {
    /// All real variants (NUM_ sentinels excluded).
    pub const ALL: [GameScenes; 8] = [
        GameScenes::SceneLoading,
        GameScenes::SceneMenu,
        GameScenes::SceneLevelIntro,
        GameScenes::ScenePlaying,
        GameScenes::SceneZombiesWon,
        GameScenes::SceneAward,
        GameScenes::SceneCredit,
        GameScenes::SceneChallenge,
    ];
}

impl TryFrom<i32> for GameScenes {
    type Error = i32;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(GameScenes::SceneLoading),
            1 => Ok(GameScenes::SceneMenu),
            2 => Ok(GameScenes::SceneLevelIntro),
            3 => Ok(GameScenes::ScenePlaying),
            4 => Ok(GameScenes::SceneZombiesWon),
            5 => Ok(GameScenes::SceneAward),
            6 => Ok(GameScenes::SceneCredit),
            7 => Ok(GameScenes::SceneChallenge),
            _ => Err(value),
        }
    }
}

/// ref: enum GardenType
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(i32)]
pub enum GardenType {
    GardenMain = 0,
    GardenMushroom = 1,
    GardenWheelbarrow = 2,
    GardenAquarium = 3,
}

impl GardenType {
    /// All real variants (NUM_ sentinels excluded).
    pub const ALL: [GardenType; 4] = [
        GardenType::GardenMain,
        GardenType::GardenMushroom,
        GardenType::GardenWheelbarrow,
        GardenType::GardenAquarium,
    ];
}

impl TryFrom<i32> for GardenType {
    type Error = i32;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(GardenType::GardenMain),
            1 => Ok(GardenType::GardenMushroom),
            2 => Ok(GardenType::GardenWheelbarrow),
            3 => Ok(GardenType::GardenAquarium),
            _ => Err(value),
        }
    }
}

/// ref: enum GridItemType
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(i32)]
pub enum GridItemType {
    GriditemNone = 0,
    GriditemGravestone = 1,
    GriditemCrater = 2,
    GriditemLadder = 3,
    GriditemPortalCircle = 4,
    GriditemPortalSquare = 5,
    GriditemBrain = 6,
    GriditemScaryPot = 7,
    GriditemSquirrel = 8,
    GriditemZenTool = 9,
    GriditemStinky = 10,
    GriditemRake = 11,
    GriditemIzombieBrain = 12,
}

impl GridItemType {
    /// All real variants (NUM_ sentinels excluded).
    pub const ALL: [GridItemType; 13] = [
        GridItemType::GriditemNone,
        GridItemType::GriditemGravestone,
        GridItemType::GriditemCrater,
        GridItemType::GriditemLadder,
        GridItemType::GriditemPortalCircle,
        GridItemType::GriditemPortalSquare,
        GridItemType::GriditemBrain,
        GridItemType::GriditemScaryPot,
        GridItemType::GriditemSquirrel,
        GridItemType::GriditemZenTool,
        GridItemType::GriditemStinky,
        GridItemType::GriditemRake,
        GridItemType::GriditemIzombieBrain,
    ];
}

impl TryFrom<i32> for GridItemType {
    type Error = i32;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(GridItemType::GriditemNone),
            1 => Ok(GridItemType::GriditemGravestone),
            2 => Ok(GridItemType::GriditemCrater),
            3 => Ok(GridItemType::GriditemLadder),
            4 => Ok(GridItemType::GriditemPortalCircle),
            5 => Ok(GridItemType::GriditemPortalSquare),
            6 => Ok(GridItemType::GriditemBrain),
            7 => Ok(GridItemType::GriditemScaryPot),
            8 => Ok(GridItemType::GriditemSquirrel),
            9 => Ok(GridItemType::GriditemZenTool),
            10 => Ok(GridItemType::GriditemStinky),
            11 => Ok(GridItemType::GriditemRake),
            12 => Ok(GridItemType::GriditemIzombieBrain),
            _ => Err(value),
        }
    }
}

/// ref: enum GridItemState
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(i32)]
pub enum GridItemState {
    GriditemStateNormal = 0,
    GriditemStateGravestoneSpecial = 1,
    GriditemStatePortalClosed = 2,
    GriditemStateScaryPotQuestion = 3,
    GriditemStateScaryPotLeaf = 4,
    GriditemStateScaryPotZombie = 5,
    GriditemStateSquirrelWaiting = 6,
    GriditemStateSquirrelPeeking = 7,
    GriditemStateSquirrelRunningUp = 8,
    GriditemStateSquirrelRunningDown = 9,
    GriditemStateSquirrelRunningLeft = 10,
    GriditemStateSquirrelRunningRight = 11,
    GriditemStateSquirrelCaught = 12,
    GriditemStateSquirrelZombie = 13,
    GriditemStateZenToolWateringCan = 14,
    GriditemStateZenToolFertilizer = 15,
    GriditemStateZenToolBugSpray = 16,
    GriditemStateZenToolPhonograph = 17,
    GriditemStateZenToolGoldWateringCan = 18,
    GriditemStinkyWalkingLeft = 19,
    GriditemStinkyTurningLeft = 20,
    GriditemStinkyWalkingRight = 21,
    GriditemStinkyTurningRight = 22,
    GriditemStinkySleeping = 23,
    GriditemStinkyFallingAsleep = 24,
    GriditemStinkyWakingUp = 25,
    GriditemStateRakeAttracting = 26,
    GriditemStateRakeWaiting = 27,
    GriditemStateRakeTriggered = 28,
    GriditemStateBrainSquished = 29,
}

impl GridItemState {
    /// All real variants (NUM_ sentinels excluded).
    pub const ALL: [GridItemState; 30] = [
        GridItemState::GriditemStateNormal,
        GridItemState::GriditemStateGravestoneSpecial,
        GridItemState::GriditemStatePortalClosed,
        GridItemState::GriditemStateScaryPotQuestion,
        GridItemState::GriditemStateScaryPotLeaf,
        GridItemState::GriditemStateScaryPotZombie,
        GridItemState::GriditemStateSquirrelWaiting,
        GridItemState::GriditemStateSquirrelPeeking,
        GridItemState::GriditemStateSquirrelRunningUp,
        GridItemState::GriditemStateSquirrelRunningDown,
        GridItemState::GriditemStateSquirrelRunningLeft,
        GridItemState::GriditemStateSquirrelRunningRight,
        GridItemState::GriditemStateSquirrelCaught,
        GridItemState::GriditemStateSquirrelZombie,
        GridItemState::GriditemStateZenToolWateringCan,
        GridItemState::GriditemStateZenToolFertilizer,
        GridItemState::GriditemStateZenToolBugSpray,
        GridItemState::GriditemStateZenToolPhonograph,
        GridItemState::GriditemStateZenToolGoldWateringCan,
        GridItemState::GriditemStinkyWalkingLeft,
        GridItemState::GriditemStinkyTurningLeft,
        GridItemState::GriditemStinkyWalkingRight,
        GridItemState::GriditemStinkyTurningRight,
        GridItemState::GriditemStinkySleeping,
        GridItemState::GriditemStinkyFallingAsleep,
        GridItemState::GriditemStinkyWakingUp,
        GridItemState::GriditemStateRakeAttracting,
        GridItemState::GriditemStateRakeWaiting,
        GridItemState::GriditemStateRakeTriggered,
        GridItemState::GriditemStateBrainSquished,
    ];
}

impl TryFrom<i32> for GridItemState {
    type Error = i32;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(GridItemState::GriditemStateNormal),
            1 => Ok(GridItemState::GriditemStateGravestoneSpecial),
            2 => Ok(GridItemState::GriditemStatePortalClosed),
            3 => Ok(GridItemState::GriditemStateScaryPotQuestion),
            4 => Ok(GridItemState::GriditemStateScaryPotLeaf),
            5 => Ok(GridItemState::GriditemStateScaryPotZombie),
            6 => Ok(GridItemState::GriditemStateSquirrelWaiting),
            7 => Ok(GridItemState::GriditemStateSquirrelPeeking),
            8 => Ok(GridItemState::GriditemStateSquirrelRunningUp),
            9 => Ok(GridItemState::GriditemStateSquirrelRunningDown),
            10 => Ok(GridItemState::GriditemStateSquirrelRunningLeft),
            11 => Ok(GridItemState::GriditemStateSquirrelRunningRight),
            12 => Ok(GridItemState::GriditemStateSquirrelCaught),
            13 => Ok(GridItemState::GriditemStateSquirrelZombie),
            14 => Ok(GridItemState::GriditemStateZenToolWateringCan),
            15 => Ok(GridItemState::GriditemStateZenToolFertilizer),
            16 => Ok(GridItemState::GriditemStateZenToolBugSpray),
            17 => Ok(GridItemState::GriditemStateZenToolPhonograph),
            18 => Ok(GridItemState::GriditemStateZenToolGoldWateringCan),
            19 => Ok(GridItemState::GriditemStinkyWalkingLeft),
            20 => Ok(GridItemState::GriditemStinkyTurningLeft),
            21 => Ok(GridItemState::GriditemStinkyWalkingRight),
            22 => Ok(GridItemState::GriditemStinkyTurningRight),
            23 => Ok(GridItemState::GriditemStinkySleeping),
            24 => Ok(GridItemState::GriditemStinkyFallingAsleep),
            25 => Ok(GridItemState::GriditemStinkyWakingUp),
            26 => Ok(GridItemState::GriditemStateRakeAttracting),
            27 => Ok(GridItemState::GriditemStateRakeWaiting),
            28 => Ok(GridItemState::GriditemStateRakeTriggered),
            29 => Ok(GridItemState::GriditemStateBrainSquished),
            _ => Err(value),
        }
    }
}

/// ref: enum GridSquareType
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(i32)]
pub enum GridSquareType {
    GridsquareNone = 0,
    GridsquareGrass = 1,
    GridsquareDirt = 2,
    GridsquarePool = 3,
    GridsquareHighGround = 4,
}

impl GridSquareType {
    /// All real variants (NUM_ sentinels excluded).
    pub const ALL: [GridSquareType; 5] = [
        GridSquareType::GridsquareNone,
        GridSquareType::GridsquareGrass,
        GridSquareType::GridsquareDirt,
        GridSquareType::GridsquarePool,
        GridSquareType::GridsquareHighGround,
    ];
}

impl TryFrom<i32> for GridSquareType {
    type Error = i32;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(GridSquareType::GridsquareNone),
            1 => Ok(GridSquareType::GridsquareGrass),
            2 => Ok(GridSquareType::GridsquareDirt),
            3 => Ok(GridSquareType::GridsquarePool),
            4 => Ok(GridSquareType::GridsquareHighGround),
            _ => Err(value),
        }
    }
}

/// ref: enum HelmType
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(i32)]
pub enum HelmType {
    HelmtypeNone = 0,
    HelmtypeTrafficCone = 1,
    HelmtypePail = 2,
    HelmtypeFootball = 3,
    HelmtypeDigger = 4,
    HelmtypeRedeyes = 5,
    HelmtypeHeadband = 6,
    HelmtypeBobsled = 7,
    HelmtypeWallnut = 8,
    HelmtypeTallnut = 9,
}

impl HelmType {
    /// All real variants (NUM_ sentinels excluded).
    pub const ALL: [HelmType; 10] = [
        HelmType::HelmtypeNone,
        HelmType::HelmtypeTrafficCone,
        HelmType::HelmtypePail,
        HelmType::HelmtypeFootball,
        HelmType::HelmtypeDigger,
        HelmType::HelmtypeRedeyes,
        HelmType::HelmtypeHeadband,
        HelmType::HelmtypeBobsled,
        HelmType::HelmtypeWallnut,
        HelmType::HelmtypeTallnut,
    ];
}

impl TryFrom<i32> for HelmType {
    type Error = i32;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(HelmType::HelmtypeNone),
            1 => Ok(HelmType::HelmtypeTrafficCone),
            2 => Ok(HelmType::HelmtypePail),
            3 => Ok(HelmType::HelmtypeFootball),
            4 => Ok(HelmType::HelmtypeDigger),
            5 => Ok(HelmType::HelmtypeRedeyes),
            6 => Ok(HelmType::HelmtypeHeadband),
            7 => Ok(HelmType::HelmtypeBobsled),
            8 => Ok(HelmType::HelmtypeWallnut),
            9 => Ok(HelmType::HelmtypeTallnut),
            _ => Err(value),
        }
    }
}

/// ref: enum LawnMowerState
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(i32)]
pub enum LawnMowerState {
    MowerRollingIn = 0,
    MowerReady = 1,
    MowerTriggered = 2,
    MowerSquished = 3,
}

impl LawnMowerState {
    /// All real variants (NUM_ sentinels excluded).
    pub const ALL: [LawnMowerState; 4] = [
        LawnMowerState::MowerRollingIn,
        LawnMowerState::MowerReady,
        LawnMowerState::MowerTriggered,
        LawnMowerState::MowerSquished,
    ];
}

impl TryFrom<i32> for LawnMowerState {
    type Error = i32;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(LawnMowerState::MowerRollingIn),
            1 => Ok(LawnMowerState::MowerReady),
            2 => Ok(LawnMowerState::MowerTriggered),
            3 => Ok(LawnMowerState::MowerSquished),
            _ => Err(value),
        }
    }
}

/// ref: enum LawnMowerType
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(i32)]
pub enum LawnMowerType {
    LawnmowerLawn = 0,
    LawnmowerPool = 1,
    LawnmowerRoof = 2,
    LawnmowerSuperMower = 3,
}

impl LawnMowerType {
    /// ref: NUM_MOWER_TYPES
    pub const NUM_MOWER_TYPES: i32 = 4;

    /// All real variants (NUM_ sentinels excluded).
    pub const ALL: [LawnMowerType; 4] = [
        LawnMowerType::LawnmowerLawn,
        LawnMowerType::LawnmowerPool,
        LawnMowerType::LawnmowerRoof,
        LawnMowerType::LawnmowerSuperMower,
    ];
}

impl TryFrom<i32> for LawnMowerType {
    type Error = i32;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(LawnMowerType::LawnmowerLawn),
            1 => Ok(LawnMowerType::LawnmowerPool),
            2 => Ok(LawnMowerType::LawnmowerRoof),
            3 => Ok(LawnMowerType::LawnmowerSuperMower),
            _ => Err(value),
        }
    }
}

/// ref: enum MessageStyle
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(i32)]
pub enum MessageStyle {
    MessageStyleOff = 0,
    MessageStyleTutorialLevel1 = 1,
    MessageStyleTutorialLevel1Stay = 2,
    MessageStyleTutorialLevel2 = 3,
    MessageStyleTutorialLater = 4,
    MessageStyleTutorialLaterStay = 5,
    MessageStyleHintLong = 6,
    MessageStyleHintFast = 7,
    MessageStyleHintStay = 8,
    MessageStyleHintTallFast = 9,
    MessageStyleHintTallUnlockmessage = 10,
    MessageStyleHintTallLong = 11,
    MessageStyleBigMiddle = 12,
    MessageStyleBigMiddleFast = 13,
    MessageStyleHouseName = 14,
    MessageStyleHugeWave = 15,
    MessageStyleSlotMachine = 16,
    MessageStyleZenGardenLong = 17,
    MessageStyleAchievement = 18,
}

impl MessageStyle {
    /// All real variants (NUM_ sentinels excluded).
    pub const ALL: [MessageStyle; 19] = [
        MessageStyle::MessageStyleOff,
        MessageStyle::MessageStyleTutorialLevel1,
        MessageStyle::MessageStyleTutorialLevel1Stay,
        MessageStyle::MessageStyleTutorialLevel2,
        MessageStyle::MessageStyleTutorialLater,
        MessageStyle::MessageStyleTutorialLaterStay,
        MessageStyle::MessageStyleHintLong,
        MessageStyle::MessageStyleHintFast,
        MessageStyle::MessageStyleHintStay,
        MessageStyle::MessageStyleHintTallFast,
        MessageStyle::MessageStyleHintTallUnlockmessage,
        MessageStyle::MessageStyleHintTallLong,
        MessageStyle::MessageStyleBigMiddle,
        MessageStyle::MessageStyleBigMiddleFast,
        MessageStyle::MessageStyleHouseName,
        MessageStyle::MessageStyleHugeWave,
        MessageStyle::MessageStyleSlotMachine,
        MessageStyle::MessageStyleZenGardenLong,
        MessageStyle::MessageStyleAchievement,
    ];
}

impl TryFrom<i32> for MessageStyle {
    type Error = i32;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(MessageStyle::MessageStyleOff),
            1 => Ok(MessageStyle::MessageStyleTutorialLevel1),
            2 => Ok(MessageStyle::MessageStyleTutorialLevel1Stay),
            3 => Ok(MessageStyle::MessageStyleTutorialLevel2),
            4 => Ok(MessageStyle::MessageStyleTutorialLater),
            5 => Ok(MessageStyle::MessageStyleTutorialLaterStay),
            6 => Ok(MessageStyle::MessageStyleHintLong),
            7 => Ok(MessageStyle::MessageStyleHintFast),
            8 => Ok(MessageStyle::MessageStyleHintStay),
            9 => Ok(MessageStyle::MessageStyleHintTallFast),
            10 => Ok(MessageStyle::MessageStyleHintTallUnlockmessage),
            11 => Ok(MessageStyle::MessageStyleHintTallLong),
            12 => Ok(MessageStyle::MessageStyleBigMiddle),
            13 => Ok(MessageStyle::MessageStyleBigMiddleFast),
            14 => Ok(MessageStyle::MessageStyleHouseName),
            15 => Ok(MessageStyle::MessageStyleHugeWave),
            16 => Ok(MessageStyle::MessageStyleSlotMachine),
            17 => Ok(MessageStyle::MessageStyleZenGardenLong),
            18 => Ok(MessageStyle::MessageStyleAchievement),
            _ => Err(value),
        }
    }
}

/// ref: enum MowerHeight
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(i32)]
pub enum MowerHeight {
    MowerHeightLand = 0,
    MowerHeightDownToPool = 1,
    MowerHeightInPool = 2,
    MowerHeightUpToLand = 3,
}

impl MowerHeight {
    /// All real variants (NUM_ sentinels excluded).
    pub const ALL: [MowerHeight; 4] = [
        MowerHeight::MowerHeightLand,
        MowerHeight::MowerHeightDownToPool,
        MowerHeight::MowerHeightInPool,
        MowerHeight::MowerHeightUpToLand,
    ];
}

impl TryFrom<i32> for MowerHeight {
    type Error = i32;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(MowerHeight::MowerHeightLand),
            1 => Ok(MowerHeight::MowerHeightDownToPool),
            2 => Ok(MowerHeight::MowerHeightInPool),
            3 => Ok(MowerHeight::MowerHeightUpToLand),
            _ => Err(value),
        }
    }
}

/// ref: enum NotRecommend
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(i32)]
pub enum NotRecommend {
    NotRecommendedNocturnal = 0,
    NotRecommendedNeedsPool = 1,
    NotRecommendedNeedsGraves = 2,
    NotRecommendedNeedsFog = 3,
    NotRecommendedNeedsRoof = 4,
    NotRecommendedOnRoof = 5,
    NotRecommendedForChallenge = 6,
    NotRecommendedAtNight = 7,
}

impl NotRecommend {
    /// All real variants (NUM_ sentinels excluded).
    pub const ALL: [NotRecommend; 8] = [
        NotRecommend::NotRecommendedNocturnal,
        NotRecommend::NotRecommendedNeedsPool,
        NotRecommend::NotRecommendedNeedsGraves,
        NotRecommend::NotRecommendedNeedsFog,
        NotRecommend::NotRecommendedNeedsRoof,
        NotRecommend::NotRecommendedOnRoof,
        NotRecommend::NotRecommendedForChallenge,
        NotRecommend::NotRecommendedAtNight,
    ];
}

impl TryFrom<i32> for NotRecommend {
    type Error = i32;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(NotRecommend::NotRecommendedNocturnal),
            1 => Ok(NotRecommend::NotRecommendedNeedsPool),
            2 => Ok(NotRecommend::NotRecommendedNeedsGraves),
            3 => Ok(NotRecommend::NotRecommendedNeedsFog),
            4 => Ok(NotRecommend::NotRecommendedNeedsRoof),
            5 => Ok(NotRecommend::NotRecommendedOnRoof),
            6 => Ok(NotRecommend::NotRecommendedForChallenge),
            7 => Ok(NotRecommend::NotRecommendedAtNight),
            _ => Err(value),
        }
    }
}

/// ref: enum ParticleEffect
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(i32)]
pub enum ParticleEffect {
    ParticleNone = -1,
    ParticleMelonsplash = 0,
    ParticleWintermelon = 1,
    ParticleFumecloud = 2,
    ParticlePopcornsplash = 3,
    ParticlePowie = 4,
    ParticleJackexplode = 5,
    ParticleZombieHead = 6,
    ParticleZombieArm = 7,
    ParticleZombieTrafficCone = 8,
    ParticleZombiePail = 9,
    ParticleZombieHelmet = 10,
    ParticleZombieFlag = 11,
    ParticleZombieDoor = 12,
    ParticleZombieNewspaper = 13,
    ParticleZombieHeadlight = 14,
    ParticlePow = 15,
    ParticleZombiePogo = 16,
    ParticleZombieNewspaperHead = 17,
    ParticleZombieBalloonHead = 18,
    ParticleSodRoll = 19,
    ParticleGraveStoneRise = 20,
    ParticlePlanting = 21,
    ParticlePlantingPool = 22,
    ParticleZombieRise = 23,
    ParticleGraveBuster = 24,
    ParticleGraveBusterDie = 25,
    ParticlePoolSplash = 26,
    ParticleIceSparkle = 27,
    ParticleSeedPacket = 28,
    ParticleTallNutBlock = 29,
    ParticleDoom = 30,
    ParticleDiggerRise = 31,
    ParticleDiggerTunnel = 32,
    ParticleDancerRise = 33,
    ParticlePoolSparkly = 34,
    ParticleWallnutEatSmall = 35,
    ParticleWallnutEatLarge = 36,
    ParticlePeaSplat = 37,
    ParticleButterSplat = 38,
    ParticleCabbageSplat = 39,
    ParticlePuffSplat = 40,
    ParticleStarSplat = 41,
    ParticleIceTrap = 42,
    ParticleSnowpeaSplat = 43,
    ParticleSnowpeaPuff = 44,
    ParticleSnowpeaTrail = 45,
    ParticleLanternShine = 46,
    ParticleSeedPacketPickup = 47,
    ParticlePotatoMine = 48,
    ParticlePotatoMineRise = 49,
    ParticlePuffshroomTrail = 50,
    ParticlePuffshroomMuzzle = 51,
    ParticleSeedPacketFlash = 52,
    ParticleWhackAZombieRise = 53,
    ParticleZombieLadder = 54,
    ParticleUmbrellaReflect = 55,
    ParticleSeedPacketPick = 56,
    ParticleIceTrapZombie = 57,
    ParticleIceTrapRelease = 58,
    ParticleZamboniSmoke = 59,
    ParticleGloomcloud = 60,
    ParticleZombiePogoHead = 61,
    ParticleZamboniTire = 62,
    ParticleZamboniExplosion = 63,
    ParticleZamboniExplosion2 = 64,
    ParticleCatapultExplosion = 65,
    ParticleMowerCloud = 66,
    ParticleBossIceBall = 67,
    ParticleBlastmark = 68,
    ParticleCoinPickupArrow = 69,
    ParticlePresentPickup = 70,
    ParticleImitaterMorph = 71,
    ParticleMoweredZombieHead = 72,
    ParticleMoweredZombieArm = 73,
    ParticleZombieHeadPool = 74,
    ParticleZombieBossFireball = 75,
    ParticleFireballDeath = 76,
    ParticleIceballDeath = 77,
    ParticleIceballTrail = 78,
    ParticleFireballTrail = 79,
    ParticleBossExplosion = 80,
    ParticleScreenFlash = 81,
    ParticleTrophySparkle = 82,
    ParticlePortalCircle = 83,
    ParticlePortalSquare = 84,
    ParticlePottedPlantGlow = 85,
    ParticlePottedWaterPlantGlow = 86,
    ParticlePottedZenGlow = 87,
    ParticleMindControl = 88,
    ParticleVaseShatter = 89,
    ParticleVaseShatterLeaf = 90,
    ParticleVaseShatterZombie = 91,
    ParticleAwardPickupArrow = 92,
    ParticleZombieSeaweed = 93,
    ParticleZombieMustache = 94,
    ParticleZombieSunglass = 95,
    ParticleZombiePinata = 96,
    ParticleDustSquash = 97,
    ParticleDustFoot = 98,
    ParticleZombieDaisies = 99,
    ParticleCreditStrobe = 100,
    ParticleCreditsRayswipe = 101,
    ParticleCreditsZombieheadwipe = 102,
    ParticleStarburst = 103,
    ParticleCreditsFog = 104,
    ParticlePersentPickUpArrow = 105,
}

impl ParticleEffect {
    /// ref: NUM_PARTICLES
    pub const NUM_PARTICLES: i32 = 106;

    /// All real variants (NUM_ sentinels excluded).
    pub const ALL: [ParticleEffect; 107] = [
        ParticleEffect::ParticleNone,
        ParticleEffect::ParticleMelonsplash,
        ParticleEffect::ParticleWintermelon,
        ParticleEffect::ParticleFumecloud,
        ParticleEffect::ParticlePopcornsplash,
        ParticleEffect::ParticlePowie,
        ParticleEffect::ParticleJackexplode,
        ParticleEffect::ParticleZombieHead,
        ParticleEffect::ParticleZombieArm,
        ParticleEffect::ParticleZombieTrafficCone,
        ParticleEffect::ParticleZombiePail,
        ParticleEffect::ParticleZombieHelmet,
        ParticleEffect::ParticleZombieFlag,
        ParticleEffect::ParticleZombieDoor,
        ParticleEffect::ParticleZombieNewspaper,
        ParticleEffect::ParticleZombieHeadlight,
        ParticleEffect::ParticlePow,
        ParticleEffect::ParticleZombiePogo,
        ParticleEffect::ParticleZombieNewspaperHead,
        ParticleEffect::ParticleZombieBalloonHead,
        ParticleEffect::ParticleSodRoll,
        ParticleEffect::ParticleGraveStoneRise,
        ParticleEffect::ParticlePlanting,
        ParticleEffect::ParticlePlantingPool,
        ParticleEffect::ParticleZombieRise,
        ParticleEffect::ParticleGraveBuster,
        ParticleEffect::ParticleGraveBusterDie,
        ParticleEffect::ParticlePoolSplash,
        ParticleEffect::ParticleIceSparkle,
        ParticleEffect::ParticleSeedPacket,
        ParticleEffect::ParticleTallNutBlock,
        ParticleEffect::ParticleDoom,
        ParticleEffect::ParticleDiggerRise,
        ParticleEffect::ParticleDiggerTunnel,
        ParticleEffect::ParticleDancerRise,
        ParticleEffect::ParticlePoolSparkly,
        ParticleEffect::ParticleWallnutEatSmall,
        ParticleEffect::ParticleWallnutEatLarge,
        ParticleEffect::ParticlePeaSplat,
        ParticleEffect::ParticleButterSplat,
        ParticleEffect::ParticleCabbageSplat,
        ParticleEffect::ParticlePuffSplat,
        ParticleEffect::ParticleStarSplat,
        ParticleEffect::ParticleIceTrap,
        ParticleEffect::ParticleSnowpeaSplat,
        ParticleEffect::ParticleSnowpeaPuff,
        ParticleEffect::ParticleSnowpeaTrail,
        ParticleEffect::ParticleLanternShine,
        ParticleEffect::ParticleSeedPacketPickup,
        ParticleEffect::ParticlePotatoMine,
        ParticleEffect::ParticlePotatoMineRise,
        ParticleEffect::ParticlePuffshroomTrail,
        ParticleEffect::ParticlePuffshroomMuzzle,
        ParticleEffect::ParticleSeedPacketFlash,
        ParticleEffect::ParticleWhackAZombieRise,
        ParticleEffect::ParticleZombieLadder,
        ParticleEffect::ParticleUmbrellaReflect,
        ParticleEffect::ParticleSeedPacketPick,
        ParticleEffect::ParticleIceTrapZombie,
        ParticleEffect::ParticleIceTrapRelease,
        ParticleEffect::ParticleZamboniSmoke,
        ParticleEffect::ParticleGloomcloud,
        ParticleEffect::ParticleZombiePogoHead,
        ParticleEffect::ParticleZamboniTire,
        ParticleEffect::ParticleZamboniExplosion,
        ParticleEffect::ParticleZamboniExplosion2,
        ParticleEffect::ParticleCatapultExplosion,
        ParticleEffect::ParticleMowerCloud,
        ParticleEffect::ParticleBossIceBall,
        ParticleEffect::ParticleBlastmark,
        ParticleEffect::ParticleCoinPickupArrow,
        ParticleEffect::ParticlePresentPickup,
        ParticleEffect::ParticleImitaterMorph,
        ParticleEffect::ParticleMoweredZombieHead,
        ParticleEffect::ParticleMoweredZombieArm,
        ParticleEffect::ParticleZombieHeadPool,
        ParticleEffect::ParticleZombieBossFireball,
        ParticleEffect::ParticleFireballDeath,
        ParticleEffect::ParticleIceballDeath,
        ParticleEffect::ParticleIceballTrail,
        ParticleEffect::ParticleFireballTrail,
        ParticleEffect::ParticleBossExplosion,
        ParticleEffect::ParticleScreenFlash,
        ParticleEffect::ParticleTrophySparkle,
        ParticleEffect::ParticlePortalCircle,
        ParticleEffect::ParticlePortalSquare,
        ParticleEffect::ParticlePottedPlantGlow,
        ParticleEffect::ParticlePottedWaterPlantGlow,
        ParticleEffect::ParticlePottedZenGlow,
        ParticleEffect::ParticleMindControl,
        ParticleEffect::ParticleVaseShatter,
        ParticleEffect::ParticleVaseShatterLeaf,
        ParticleEffect::ParticleVaseShatterZombie,
        ParticleEffect::ParticleAwardPickupArrow,
        ParticleEffect::ParticleZombieSeaweed,
        ParticleEffect::ParticleZombieMustache,
        ParticleEffect::ParticleZombieSunglass,
        ParticleEffect::ParticleZombiePinata,
        ParticleEffect::ParticleDustSquash,
        ParticleEffect::ParticleDustFoot,
        ParticleEffect::ParticleZombieDaisies,
        ParticleEffect::ParticleCreditStrobe,
        ParticleEffect::ParticleCreditsRayswipe,
        ParticleEffect::ParticleCreditsZombieheadwipe,
        ParticleEffect::ParticleStarburst,
        ParticleEffect::ParticleCreditsFog,
        ParticleEffect::ParticlePersentPickUpArrow,
    ];
}

impl TryFrom<i32> for ParticleEffect {
    type Error = i32;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            -1 => Ok(ParticleEffect::ParticleNone),
            0 => Ok(ParticleEffect::ParticleMelonsplash),
            1 => Ok(ParticleEffect::ParticleWintermelon),
            2 => Ok(ParticleEffect::ParticleFumecloud),
            3 => Ok(ParticleEffect::ParticlePopcornsplash),
            4 => Ok(ParticleEffect::ParticlePowie),
            5 => Ok(ParticleEffect::ParticleJackexplode),
            6 => Ok(ParticleEffect::ParticleZombieHead),
            7 => Ok(ParticleEffect::ParticleZombieArm),
            8 => Ok(ParticleEffect::ParticleZombieTrafficCone),
            9 => Ok(ParticleEffect::ParticleZombiePail),
            10 => Ok(ParticleEffect::ParticleZombieHelmet),
            11 => Ok(ParticleEffect::ParticleZombieFlag),
            12 => Ok(ParticleEffect::ParticleZombieDoor),
            13 => Ok(ParticleEffect::ParticleZombieNewspaper),
            14 => Ok(ParticleEffect::ParticleZombieHeadlight),
            15 => Ok(ParticleEffect::ParticlePow),
            16 => Ok(ParticleEffect::ParticleZombiePogo),
            17 => Ok(ParticleEffect::ParticleZombieNewspaperHead),
            18 => Ok(ParticleEffect::ParticleZombieBalloonHead),
            19 => Ok(ParticleEffect::ParticleSodRoll),
            20 => Ok(ParticleEffect::ParticleGraveStoneRise),
            21 => Ok(ParticleEffect::ParticlePlanting),
            22 => Ok(ParticleEffect::ParticlePlantingPool),
            23 => Ok(ParticleEffect::ParticleZombieRise),
            24 => Ok(ParticleEffect::ParticleGraveBuster),
            25 => Ok(ParticleEffect::ParticleGraveBusterDie),
            26 => Ok(ParticleEffect::ParticlePoolSplash),
            27 => Ok(ParticleEffect::ParticleIceSparkle),
            28 => Ok(ParticleEffect::ParticleSeedPacket),
            29 => Ok(ParticleEffect::ParticleTallNutBlock),
            30 => Ok(ParticleEffect::ParticleDoom),
            31 => Ok(ParticleEffect::ParticleDiggerRise),
            32 => Ok(ParticleEffect::ParticleDiggerTunnel),
            33 => Ok(ParticleEffect::ParticleDancerRise),
            34 => Ok(ParticleEffect::ParticlePoolSparkly),
            35 => Ok(ParticleEffect::ParticleWallnutEatSmall),
            36 => Ok(ParticleEffect::ParticleWallnutEatLarge),
            37 => Ok(ParticleEffect::ParticlePeaSplat),
            38 => Ok(ParticleEffect::ParticleButterSplat),
            39 => Ok(ParticleEffect::ParticleCabbageSplat),
            40 => Ok(ParticleEffect::ParticlePuffSplat),
            41 => Ok(ParticleEffect::ParticleStarSplat),
            42 => Ok(ParticleEffect::ParticleIceTrap),
            43 => Ok(ParticleEffect::ParticleSnowpeaSplat),
            44 => Ok(ParticleEffect::ParticleSnowpeaPuff),
            45 => Ok(ParticleEffect::ParticleSnowpeaTrail),
            46 => Ok(ParticleEffect::ParticleLanternShine),
            47 => Ok(ParticleEffect::ParticleSeedPacketPickup),
            48 => Ok(ParticleEffect::ParticlePotatoMine),
            49 => Ok(ParticleEffect::ParticlePotatoMineRise),
            50 => Ok(ParticleEffect::ParticlePuffshroomTrail),
            51 => Ok(ParticleEffect::ParticlePuffshroomMuzzle),
            52 => Ok(ParticleEffect::ParticleSeedPacketFlash),
            53 => Ok(ParticleEffect::ParticleWhackAZombieRise),
            54 => Ok(ParticleEffect::ParticleZombieLadder),
            55 => Ok(ParticleEffect::ParticleUmbrellaReflect),
            56 => Ok(ParticleEffect::ParticleSeedPacketPick),
            57 => Ok(ParticleEffect::ParticleIceTrapZombie),
            58 => Ok(ParticleEffect::ParticleIceTrapRelease),
            59 => Ok(ParticleEffect::ParticleZamboniSmoke),
            60 => Ok(ParticleEffect::ParticleGloomcloud),
            61 => Ok(ParticleEffect::ParticleZombiePogoHead),
            62 => Ok(ParticleEffect::ParticleZamboniTire),
            63 => Ok(ParticleEffect::ParticleZamboniExplosion),
            64 => Ok(ParticleEffect::ParticleZamboniExplosion2),
            65 => Ok(ParticleEffect::ParticleCatapultExplosion),
            66 => Ok(ParticleEffect::ParticleMowerCloud),
            67 => Ok(ParticleEffect::ParticleBossIceBall),
            68 => Ok(ParticleEffect::ParticleBlastmark),
            69 => Ok(ParticleEffect::ParticleCoinPickupArrow),
            70 => Ok(ParticleEffect::ParticlePresentPickup),
            71 => Ok(ParticleEffect::ParticleImitaterMorph),
            72 => Ok(ParticleEffect::ParticleMoweredZombieHead),
            73 => Ok(ParticleEffect::ParticleMoweredZombieArm),
            74 => Ok(ParticleEffect::ParticleZombieHeadPool),
            75 => Ok(ParticleEffect::ParticleZombieBossFireball),
            76 => Ok(ParticleEffect::ParticleFireballDeath),
            77 => Ok(ParticleEffect::ParticleIceballDeath),
            78 => Ok(ParticleEffect::ParticleIceballTrail),
            79 => Ok(ParticleEffect::ParticleFireballTrail),
            80 => Ok(ParticleEffect::ParticleBossExplosion),
            81 => Ok(ParticleEffect::ParticleScreenFlash),
            82 => Ok(ParticleEffect::ParticleTrophySparkle),
            83 => Ok(ParticleEffect::ParticlePortalCircle),
            84 => Ok(ParticleEffect::ParticlePortalSquare),
            85 => Ok(ParticleEffect::ParticlePottedPlantGlow),
            86 => Ok(ParticleEffect::ParticlePottedWaterPlantGlow),
            87 => Ok(ParticleEffect::ParticlePottedZenGlow),
            88 => Ok(ParticleEffect::ParticleMindControl),
            89 => Ok(ParticleEffect::ParticleVaseShatter),
            90 => Ok(ParticleEffect::ParticleVaseShatterLeaf),
            91 => Ok(ParticleEffect::ParticleVaseShatterZombie),
            92 => Ok(ParticleEffect::ParticleAwardPickupArrow),
            93 => Ok(ParticleEffect::ParticleZombieSeaweed),
            94 => Ok(ParticleEffect::ParticleZombieMustache),
            95 => Ok(ParticleEffect::ParticleZombieSunglass),
            96 => Ok(ParticleEffect::ParticleZombiePinata),
            97 => Ok(ParticleEffect::ParticleDustSquash),
            98 => Ok(ParticleEffect::ParticleDustFoot),
            99 => Ok(ParticleEffect::ParticleZombieDaisies),
            100 => Ok(ParticleEffect::ParticleCreditStrobe),
            101 => Ok(ParticleEffect::ParticleCreditsRayswipe),
            102 => Ok(ParticleEffect::ParticleCreditsZombieheadwipe),
            103 => Ok(ParticleEffect::ParticleStarburst),
            104 => Ok(ParticleEffect::ParticleCreditsFog),
            105 => Ok(ParticleEffect::ParticlePersentPickUpArrow),
            _ => Err(value),
        }
    }
}

/// ref: enum PlantPriority
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(i32)]
pub enum PlantPriority {
    TopplantEatingOrder = 0,
    TopplantDiggingOrder = 1,
    TopplantBungeeOrder = 2,
    TopplantCatapultOrder = 3,
    TopplantZenToolOrder = 4,
    TopplantAny = 5,
    TopplantOnlyNormalPosition = 6,
    TopplantOnlyFlying = 7,
    TopplantOnlyPumpkin = 8,
    TopplantOnlyUnderPlant = 9,
}

impl PlantPriority {
    /// All real variants (NUM_ sentinels excluded).
    pub const ALL: [PlantPriority; 10] = [
        PlantPriority::TopplantEatingOrder,
        PlantPriority::TopplantDiggingOrder,
        PlantPriority::TopplantBungeeOrder,
        PlantPriority::TopplantCatapultOrder,
        PlantPriority::TopplantZenToolOrder,
        PlantPriority::TopplantAny,
        PlantPriority::TopplantOnlyNormalPosition,
        PlantPriority::TopplantOnlyFlying,
        PlantPriority::TopplantOnlyPumpkin,
        PlantPriority::TopplantOnlyUnderPlant,
    ];
}

impl TryFrom<i32> for PlantPriority {
    type Error = i32;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(PlantPriority::TopplantEatingOrder),
            1 => Ok(PlantPriority::TopplantDiggingOrder),
            2 => Ok(PlantPriority::TopplantBungeeOrder),
            3 => Ok(PlantPriority::TopplantCatapultOrder),
            4 => Ok(PlantPriority::TopplantZenToolOrder),
            5 => Ok(PlantPriority::TopplantAny),
            6 => Ok(PlantPriority::TopplantOnlyNormalPosition),
            7 => Ok(PlantPriority::TopplantOnlyFlying),
            8 => Ok(PlantPriority::TopplantOnlyPumpkin),
            9 => Ok(PlantPriority::TopplantOnlyUnderPlant),
            _ => Err(value),
        }
    }
}

/// ref: enum PlantingReason
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(i32)]
pub enum PlantingReason {
    PlantingOk = 0,
    PlantingNotHere = 1,
    PlantingOnlyOnGraves = 2,
    PlantingOnlyInPool = 3,
    PlantingOnlyOnGround = 4,
    PlantingNeedsPot = 5,
    PlantingNotOnArt = 6,
    PlantingNotPassedLine = 7,
    PlantingNeedsUpgrade = 8,
    PlantingNotOnGrave = 9,
    PlantingNotOnCrater = 10,
    PlantingNotOnWater = 11,
    PlantingNeedsGround = 12,
    PlantingNeedsSleeping = 13,
}

impl PlantingReason {
    /// All real variants (NUM_ sentinels excluded).
    pub const ALL: [PlantingReason; 14] = [
        PlantingReason::PlantingOk,
        PlantingReason::PlantingNotHere,
        PlantingReason::PlantingOnlyOnGraves,
        PlantingReason::PlantingOnlyInPool,
        PlantingReason::PlantingOnlyOnGround,
        PlantingReason::PlantingNeedsPot,
        PlantingReason::PlantingNotOnArt,
        PlantingReason::PlantingNotPassedLine,
        PlantingReason::PlantingNeedsUpgrade,
        PlantingReason::PlantingNotOnGrave,
        PlantingReason::PlantingNotOnCrater,
        PlantingReason::PlantingNotOnWater,
        PlantingReason::PlantingNeedsGround,
        PlantingReason::PlantingNeedsSleeping,
    ];
}

impl TryFrom<i32> for PlantingReason {
    type Error = i32;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(PlantingReason::PlantingOk),
            1 => Ok(PlantingReason::PlantingNotHere),
            2 => Ok(PlantingReason::PlantingOnlyOnGraves),
            3 => Ok(PlantingReason::PlantingOnlyInPool),
            4 => Ok(PlantingReason::PlantingOnlyOnGround),
            5 => Ok(PlantingReason::PlantingNeedsPot),
            6 => Ok(PlantingReason::PlantingNotOnArt),
            7 => Ok(PlantingReason::PlantingNotPassedLine),
            8 => Ok(PlantingReason::PlantingNeedsUpgrade),
            9 => Ok(PlantingReason::PlantingNotOnGrave),
            10 => Ok(PlantingReason::PlantingNotOnCrater),
            11 => Ok(PlantingReason::PlantingNotOnWater),
            12 => Ok(PlantingReason::PlantingNeedsGround),
            13 => Ok(PlantingReason::PlantingNeedsSleeping),
            _ => Err(value),
        }
    }
}

/// ref: enum PlantRowType
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(i32)]
pub enum PlantRowType {
    PlantrowDirt = 0,
    PlantrowNormal = 1,
    PlantrowPool = 2,
    PlantrowHighGround = 3,
}

impl PlantRowType {
    /// All real variants (NUM_ sentinels excluded).
    pub const ALL: [PlantRowType; 4] = [
        PlantRowType::PlantrowDirt,
        PlantRowType::PlantrowNormal,
        PlantRowType::PlantrowPool,
        PlantRowType::PlantrowHighGround,
    ];
}

impl TryFrom<i32> for PlantRowType {
    type Error = i32;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(PlantRowType::PlantrowDirt),
            1 => Ok(PlantRowType::PlantrowNormal),
            2 => Ok(PlantRowType::PlantrowPool),
            3 => Ok(PlantRowType::PlantrowHighGround),
            _ => Err(value),
        }
    }
}

/// ref: enum PottedPlantAge
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(i32)]
pub enum PottedPlantAge {
    PlantageSprout = 0,
    PlantageSmall = 1,
    PlantageMedium = 2,
    PlantageFull = 3,
}

impl PottedPlantAge {
    /// All real variants (NUM_ sentinels excluded).
    pub const ALL: [PottedPlantAge; 4] = [
        PottedPlantAge::PlantageSprout,
        PottedPlantAge::PlantageSmall,
        PottedPlantAge::PlantageMedium,
        PottedPlantAge::PlantageFull,
    ];
}

impl TryFrom<i32> for PottedPlantAge {
    type Error = i32;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(PottedPlantAge::PlantageSprout),
            1 => Ok(PottedPlantAge::PlantageSmall),
            2 => Ok(PottedPlantAge::PlantageMedium),
            3 => Ok(PottedPlantAge::PlantageFull),
            _ => Err(value),
        }
    }
}

/// ref: enum PottedPlantNeed
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(i32)]
pub enum PottedPlantNeed {
    PlantneedNone = 0,
    PlantneedWater = 1,
    PlantneedFertilizer = 2,
    PlantneedBugspray = 3,
    PlantneedPhonograph = 4,
}

impl PottedPlantNeed {
    /// All real variants (NUM_ sentinels excluded).
    pub const ALL: [PottedPlantNeed; 5] = [
        PottedPlantNeed::PlantneedNone,
        PottedPlantNeed::PlantneedWater,
        PottedPlantNeed::PlantneedFertilizer,
        PottedPlantNeed::PlantneedBugspray,
        PottedPlantNeed::PlantneedPhonograph,
    ];
}

impl TryFrom<i32> for PottedPlantNeed {
    type Error = i32;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(PottedPlantNeed::PlantneedNone),
            1 => Ok(PottedPlantNeed::PlantneedWater),
            2 => Ok(PottedPlantNeed::PlantneedFertilizer),
            3 => Ok(PottedPlantNeed::PlantneedBugspray),
            4 => Ok(PottedPlantNeed::PlantneedPhonograph),
            _ => Err(value),
        }
    }
}

/// ref: enum ProjectileMotion
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(i32)]
pub enum ProjectileMotion {
    MotionStraight = 0,
    MotionLobbed = 1,
    MotionThreepeater = 2,
    MotionBee = 3,
    MotionBeeBackwards = 4,
    MotionPuff = 5,
    MotionBackwards = 6,
    MotionStar = 7,
    MotionFloatOver = 8,
    MotionHoming = 9,
}

impl ProjectileMotion {
    /// All real variants (NUM_ sentinels excluded).
    pub const ALL: [ProjectileMotion; 10] = [
        ProjectileMotion::MotionStraight,
        ProjectileMotion::MotionLobbed,
        ProjectileMotion::MotionThreepeater,
        ProjectileMotion::MotionBee,
        ProjectileMotion::MotionBeeBackwards,
        ProjectileMotion::MotionPuff,
        ProjectileMotion::MotionBackwards,
        ProjectileMotion::MotionStar,
        ProjectileMotion::MotionFloatOver,
        ProjectileMotion::MotionHoming,
    ];
}

impl TryFrom<i32> for ProjectileMotion {
    type Error = i32;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(ProjectileMotion::MotionStraight),
            1 => Ok(ProjectileMotion::MotionLobbed),
            2 => Ok(ProjectileMotion::MotionThreepeater),
            3 => Ok(ProjectileMotion::MotionBee),
            4 => Ok(ProjectileMotion::MotionBeeBackwards),
            5 => Ok(ProjectileMotion::MotionPuff),
            6 => Ok(ProjectileMotion::MotionBackwards),
            7 => Ok(ProjectileMotion::MotionStar),
            8 => Ok(ProjectileMotion::MotionFloatOver),
            9 => Ok(ProjectileMotion::MotionHoming),
            _ => Err(value),
        }
    }
}

/// ref: enum ProjectileType
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(i32)]
pub enum ProjectileType {
    ProjectilePea = 0,
    ProjectileSnowpea = 1,
    ProjectileCabbage = 2,
    ProjectileMelon = 3,
    ProjectilePuff = 4,
    ProjectileWintermelon = 5,
    ProjectileFireball = 6,
    ProjectileStar = 7,
    ProjectileSpike = 8,
    ProjectileBasketball = 9,
    ProjectileKernel = 10,
    ProjectileCobbig = 11,
    ProjectileButter = 12,
    ProjectileZombiePea = 13,
}

impl ProjectileType {
    /// ref: NUM_PROJECTILES
    pub const NUM_PROJECTILES: i32 = 14;

    /// All real variants (NUM_ sentinels excluded).
    pub const ALL: [ProjectileType; 14] = [
        ProjectileType::ProjectilePea,
        ProjectileType::ProjectileSnowpea,
        ProjectileType::ProjectileCabbage,
        ProjectileType::ProjectileMelon,
        ProjectileType::ProjectilePuff,
        ProjectileType::ProjectileWintermelon,
        ProjectileType::ProjectileFireball,
        ProjectileType::ProjectileStar,
        ProjectileType::ProjectileSpike,
        ProjectileType::ProjectileBasketball,
        ProjectileType::ProjectileKernel,
        ProjectileType::ProjectileCobbig,
        ProjectileType::ProjectileButter,
        ProjectileType::ProjectileZombiePea,
    ];
}

impl TryFrom<i32> for ProjectileType {
    type Error = i32;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(ProjectileType::ProjectilePea),
            1 => Ok(ProjectileType::ProjectileSnowpea),
            2 => Ok(ProjectileType::ProjectileCabbage),
            3 => Ok(ProjectileType::ProjectileMelon),
            4 => Ok(ProjectileType::ProjectilePuff),
            5 => Ok(ProjectileType::ProjectileWintermelon),
            6 => Ok(ProjectileType::ProjectileFireball),
            7 => Ok(ProjectileType::ProjectileStar),
            8 => Ok(ProjectileType::ProjectileSpike),
            9 => Ok(ProjectileType::ProjectileBasketball),
            10 => Ok(ProjectileType::ProjectileKernel),
            11 => Ok(ProjectileType::ProjectileCobbig),
            12 => Ok(ProjectileType::ProjectileButter),
            13 => Ok(ProjectileType::ProjectileZombiePea),
            _ => Err(value),
        }
    }
}

/// ref: enum RenderLayer
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(i32)]
pub enum RenderLayer {
    RenderLayerRowOffset = 10000,
    RenderLayerUiBottom = 100000,
    RenderLayerGround = 200000,
    RenderLayerLawn = 300000,
    RenderLayerGraveStone = 301000,
    RenderLayerPlant = 302000,
    RenderLayerZombie = 303000,
    RenderLayerBoss = 304000,
    RenderLayerProjectile = 305000,
    RenderLayerLawnMower = 306000,
    RenderLayerParticle = 307000,
    RenderLayerTop = 400000,
    RenderLayerFog = 500000,
    RenderLayerCoinBank = 600000,
    RenderLayerUiTop = 700000,
    RenderLayerAboveUi = 800000,
    RenderLayerScreenFade = 900000,
}

impl RenderLayer {
    /// All real variants (NUM_ sentinels excluded).
    pub const ALL: [RenderLayer; 17] = [
        RenderLayer::RenderLayerRowOffset,
        RenderLayer::RenderLayerUiBottom,
        RenderLayer::RenderLayerGround,
        RenderLayer::RenderLayerLawn,
        RenderLayer::RenderLayerGraveStone,
        RenderLayer::RenderLayerPlant,
        RenderLayer::RenderLayerZombie,
        RenderLayer::RenderLayerBoss,
        RenderLayer::RenderLayerProjectile,
        RenderLayer::RenderLayerLawnMower,
        RenderLayer::RenderLayerParticle,
        RenderLayer::RenderLayerTop,
        RenderLayer::RenderLayerFog,
        RenderLayer::RenderLayerCoinBank,
        RenderLayer::RenderLayerUiTop,
        RenderLayer::RenderLayerAboveUi,
        RenderLayer::RenderLayerScreenFade,
    ];
}

impl TryFrom<i32> for RenderLayer {
    type Error = i32;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            10000 => Ok(RenderLayer::RenderLayerRowOffset),
            100000 => Ok(RenderLayer::RenderLayerUiBottom),
            200000 => Ok(RenderLayer::RenderLayerGround),
            300000 => Ok(RenderLayer::RenderLayerLawn),
            301000 => Ok(RenderLayer::RenderLayerGraveStone),
            302000 => Ok(RenderLayer::RenderLayerPlant),
            303000 => Ok(RenderLayer::RenderLayerZombie),
            304000 => Ok(RenderLayer::RenderLayerBoss),
            305000 => Ok(RenderLayer::RenderLayerProjectile),
            306000 => Ok(RenderLayer::RenderLayerLawnMower),
            307000 => Ok(RenderLayer::RenderLayerParticle),
            400000 => Ok(RenderLayer::RenderLayerTop),
            500000 => Ok(RenderLayer::RenderLayerFog),
            600000 => Ok(RenderLayer::RenderLayerCoinBank),
            700000 => Ok(RenderLayer::RenderLayerUiTop),
            800000 => Ok(RenderLayer::RenderLayerAboveUi),
            900000 => Ok(RenderLayer::RenderLayerScreenFade),
            _ => Err(value),
        }
    }
}

/// ref: enum RenderObjectType
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(i32)]
pub enum RenderObjectType {
    RenderItemCoin = 0,
    RenderItemProjectile = 1,
    RenderItemZombie = 2,
    RenderItemZombieShadow = 3,
    RenderItemZombieBungeeTarget = 4,
    RenderItemPlant = 5,
    RenderItemPlantOverlay = 6,
    RenderItemPlantMagnetItems = 7,
    RenderItemCursorPreview = 8,
    RenderItemParticle = 9,
    RenderItemReanimation = 10,
    RenderItemIce = 11,
    RenderItemTopUi = 12,
    RenderItemFog = 13,
    RenderItemStorm = 14,
    RenderItemBottomUi = 15,
    RenderItemBackdrop = 16,
    RenderItemDoorMask = 17,
    RenderItemCoinBank = 18,
    RenderItemProjectileShadow = 19,
    RenderItemMower = 20,
    RenderItemScreenFade = 21,
    RenderItemBossPart = 22,
    RenderItemGridItem = 23,
    RenderItemGridItemOverlay = 24,
}

impl RenderObjectType {
    /// All real variants (NUM_ sentinels excluded).
    pub const ALL: [RenderObjectType; 25] = [
        RenderObjectType::RenderItemCoin,
        RenderObjectType::RenderItemProjectile,
        RenderObjectType::RenderItemZombie,
        RenderObjectType::RenderItemZombieShadow,
        RenderObjectType::RenderItemZombieBungeeTarget,
        RenderObjectType::RenderItemPlant,
        RenderObjectType::RenderItemPlantOverlay,
        RenderObjectType::RenderItemPlantMagnetItems,
        RenderObjectType::RenderItemCursorPreview,
        RenderObjectType::RenderItemParticle,
        RenderObjectType::RenderItemReanimation,
        RenderObjectType::RenderItemIce,
        RenderObjectType::RenderItemTopUi,
        RenderObjectType::RenderItemFog,
        RenderObjectType::RenderItemStorm,
        RenderObjectType::RenderItemBottomUi,
        RenderObjectType::RenderItemBackdrop,
        RenderObjectType::RenderItemDoorMask,
        RenderObjectType::RenderItemCoinBank,
        RenderObjectType::RenderItemProjectileShadow,
        RenderObjectType::RenderItemMower,
        RenderObjectType::RenderItemScreenFade,
        RenderObjectType::RenderItemBossPart,
        RenderObjectType::RenderItemGridItem,
        RenderObjectType::RenderItemGridItemOverlay,
    ];
}

impl TryFrom<i32> for RenderObjectType {
    type Error = i32;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(RenderObjectType::RenderItemCoin),
            1 => Ok(RenderObjectType::RenderItemProjectile),
            2 => Ok(RenderObjectType::RenderItemZombie),
            3 => Ok(RenderObjectType::RenderItemZombieShadow),
            4 => Ok(RenderObjectType::RenderItemZombieBungeeTarget),
            5 => Ok(RenderObjectType::RenderItemPlant),
            6 => Ok(RenderObjectType::RenderItemPlantOverlay),
            7 => Ok(RenderObjectType::RenderItemPlantMagnetItems),
            8 => Ok(RenderObjectType::RenderItemCursorPreview),
            9 => Ok(RenderObjectType::RenderItemParticle),
            10 => Ok(RenderObjectType::RenderItemReanimation),
            11 => Ok(RenderObjectType::RenderItemIce),
            12 => Ok(RenderObjectType::RenderItemTopUi),
            13 => Ok(RenderObjectType::RenderItemFog),
            14 => Ok(RenderObjectType::RenderItemStorm),
            15 => Ok(RenderObjectType::RenderItemBottomUi),
            16 => Ok(RenderObjectType::RenderItemBackdrop),
            17 => Ok(RenderObjectType::RenderItemDoorMask),
            18 => Ok(RenderObjectType::RenderItemCoinBank),
            19 => Ok(RenderObjectType::RenderItemProjectileShadow),
            20 => Ok(RenderObjectType::RenderItemMower),
            21 => Ok(RenderObjectType::RenderItemScreenFade),
            22 => Ok(RenderObjectType::RenderItemBossPart),
            23 => Ok(RenderObjectType::RenderItemGridItem),
            24 => Ok(RenderObjectType::RenderItemGridItemOverlay),
            _ => Err(value),
        }
    }
}

/// ref: enum ScaryPotType
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(i32)]
pub enum ScaryPotType {
    ScarypotNone = 0,
    ScarypotSeed = 1,
    ScarypotZombie = 2,
    ScarypotSun = 3,
}

impl ScaryPotType {
    /// All real variants (NUM_ sentinels excluded).
    pub const ALL: [ScaryPotType; 4] = [
        ScaryPotType::ScarypotNone,
        ScaryPotType::ScarypotSeed,
        ScaryPotType::ScarypotZombie,
        ScaryPotType::ScarypotSun,
    ];
}

impl TryFrom<i32> for ScaryPotType {
    type Error = i32;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(ScaryPotType::ScarypotNone),
            1 => Ok(ScaryPotType::ScarypotSeed),
            2 => Ok(ScaryPotType::ScarypotZombie),
            3 => Ok(ScaryPotType::ScarypotSun),
            _ => Err(value),
        }
    }
}

/// ref: enum SeedChooserState
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(i32)]
pub enum SeedChooserState {
    ChooseNormal = 0,
    ChooseViewLawn = 1,
}

impl SeedChooserState {
    /// All real variants (NUM_ sentinels excluded).
    pub const ALL: [SeedChooserState; 2] = [
        SeedChooserState::ChooseNormal,
        SeedChooserState::ChooseViewLawn,
    ];
}

impl TryFrom<i32> for SeedChooserState {
    type Error = i32;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(SeedChooserState::ChooseNormal),
            1 => Ok(SeedChooserState::ChooseViewLawn),
            _ => Err(value),
        }
    }
}

/// ref: enum SeedType
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(i32)]
pub enum SeedType {
    SeedPeashooter = 0,
    SeedSunflower = 1,
    SeedCherrybomb = 2,
    SeedWallnut = 3,
    SeedPotatomine = 4,
    SeedSnowpea = 5,
    SeedChomper = 6,
    SeedRepeater = 7,
    SeedPuffshroom = 8,
    SeedSunshroom = 9,
    SeedFumeshroom = 10,
    SeedGravebuster = 11,
    SeedHypnoshroom = 12,
    SeedScaredyshroom = 13,
    SeedIceshroom = 14,
    SeedDoomshroom = 15,
    SeedLilypad = 16,
    SeedSquash = 17,
    SeedThreepeater = 18,
    SeedTanglekelp = 19,
    SeedJalapeno = 20,
    SeedSpikeweed = 21,
    SeedTorchwood = 22,
    SeedTallnut = 23,
    SeedSeashroom = 24,
    SeedPlantern = 25,
    SeedCactus = 26,
    SeedBlover = 27,
    SeedSplitpea = 28,
    SeedStarfruit = 29,
    SeedPumpkinshell = 30,
    SeedMagnetshroom = 31,
    SeedCabbagepult = 32,
    SeedFlowerpot = 33,
    SeedKernelpult = 34,
    SeedInstantCoffee = 35,
    SeedGarlic = 36,
    SeedUmbrella = 37,
    SeedMarigold = 38,
    SeedMelonpult = 39,
    SeedGatlingpea = 40,
    SeedTwinsunflower = 41,
    SeedGloomshroom = 42,
    SeedCattail = 43,
    SeedWintermelon = 44,
    SeedGoldMagnet = 45,
    SeedSpikerock = 46,
    SeedCobcannon = 47,
    SeedImitater = 48,
    SeedExplodeONut = 49,
    SeedGiantWallnut = 50,
    SeedSprout = 51,
    SeedLeftpeater = 52,
    SeedBeghouledButtonShuffle = 54,
    SeedBeghouledButtonCrater = 55,
    SeedSlotMachineSun = 56,
    SeedSlotMachineDiamond = 57,
    SeedZombiquariumSnorkle = 58,
    SeedZombiquariumTrophy = 59,
    SeedZombieNormal = 60,
    SeedZombieTrafficCone = 61,
    SeedZombiePolevaulter = 62,
    SeedZombiePail = 63,
    SeedZombieLadder = 64,
    SeedZombieDigger = 65,
    SeedZombieBungee = 66,
    SeedZombieFootball = 67,
    SeedZombieBalloon = 68,
    SeedZombieScreenDoor = 69,
    SeedZomboni = 70,
    SeedZombiePogo = 71,
    SeedZombieDancer = 72,
    SeedZombieGargantuar = 73,
    SeedZombieImp = 74,
    SeedNone = -1,
}

impl SeedType {
    /// ref: NUM_SEED_TYPES
    pub const NUM_SEED_TYPES: i32 = 53;
    /// ref: NUM_SEEDS_IN_CHOOSER
    pub const NUM_SEEDS_IN_CHOOSER: i32 = 49;

    /// All real variants (NUM_ sentinels excluded).
    pub const ALL: [SeedType; 75] = [
        SeedType::SeedPeashooter,
        SeedType::SeedSunflower,
        SeedType::SeedCherrybomb,
        SeedType::SeedWallnut,
        SeedType::SeedPotatomine,
        SeedType::SeedSnowpea,
        SeedType::SeedChomper,
        SeedType::SeedRepeater,
        SeedType::SeedPuffshroom,
        SeedType::SeedSunshroom,
        SeedType::SeedFumeshroom,
        SeedType::SeedGravebuster,
        SeedType::SeedHypnoshroom,
        SeedType::SeedScaredyshroom,
        SeedType::SeedIceshroom,
        SeedType::SeedDoomshroom,
        SeedType::SeedLilypad,
        SeedType::SeedSquash,
        SeedType::SeedThreepeater,
        SeedType::SeedTanglekelp,
        SeedType::SeedJalapeno,
        SeedType::SeedSpikeweed,
        SeedType::SeedTorchwood,
        SeedType::SeedTallnut,
        SeedType::SeedSeashroom,
        SeedType::SeedPlantern,
        SeedType::SeedCactus,
        SeedType::SeedBlover,
        SeedType::SeedSplitpea,
        SeedType::SeedStarfruit,
        SeedType::SeedPumpkinshell,
        SeedType::SeedMagnetshroom,
        SeedType::SeedCabbagepult,
        SeedType::SeedFlowerpot,
        SeedType::SeedKernelpult,
        SeedType::SeedInstantCoffee,
        SeedType::SeedGarlic,
        SeedType::SeedUmbrella,
        SeedType::SeedMarigold,
        SeedType::SeedMelonpult,
        SeedType::SeedGatlingpea,
        SeedType::SeedTwinsunflower,
        SeedType::SeedGloomshroom,
        SeedType::SeedCattail,
        SeedType::SeedWintermelon,
        SeedType::SeedGoldMagnet,
        SeedType::SeedSpikerock,
        SeedType::SeedCobcannon,
        SeedType::SeedImitater,
        SeedType::SeedExplodeONut,
        SeedType::SeedGiantWallnut,
        SeedType::SeedSprout,
        SeedType::SeedLeftpeater,
        SeedType::SeedBeghouledButtonShuffle,
        SeedType::SeedBeghouledButtonCrater,
        SeedType::SeedSlotMachineSun,
        SeedType::SeedSlotMachineDiamond,
        SeedType::SeedZombiquariumSnorkle,
        SeedType::SeedZombiquariumTrophy,
        SeedType::SeedZombieNormal,
        SeedType::SeedZombieTrafficCone,
        SeedType::SeedZombiePolevaulter,
        SeedType::SeedZombiePail,
        SeedType::SeedZombieLadder,
        SeedType::SeedZombieDigger,
        SeedType::SeedZombieBungee,
        SeedType::SeedZombieFootball,
        SeedType::SeedZombieBalloon,
        SeedType::SeedZombieScreenDoor,
        SeedType::SeedZomboni,
        SeedType::SeedZombiePogo,
        SeedType::SeedZombieDancer,
        SeedType::SeedZombieGargantuar,
        SeedType::SeedZombieImp,
        SeedType::SeedNone,
    ];
}

impl TryFrom<i32> for SeedType {
    type Error = i32;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(SeedType::SeedPeashooter),
            1 => Ok(SeedType::SeedSunflower),
            2 => Ok(SeedType::SeedCherrybomb),
            3 => Ok(SeedType::SeedWallnut),
            4 => Ok(SeedType::SeedPotatomine),
            5 => Ok(SeedType::SeedSnowpea),
            6 => Ok(SeedType::SeedChomper),
            7 => Ok(SeedType::SeedRepeater),
            8 => Ok(SeedType::SeedPuffshroom),
            9 => Ok(SeedType::SeedSunshroom),
            10 => Ok(SeedType::SeedFumeshroom),
            11 => Ok(SeedType::SeedGravebuster),
            12 => Ok(SeedType::SeedHypnoshroom),
            13 => Ok(SeedType::SeedScaredyshroom),
            14 => Ok(SeedType::SeedIceshroom),
            15 => Ok(SeedType::SeedDoomshroom),
            16 => Ok(SeedType::SeedLilypad),
            17 => Ok(SeedType::SeedSquash),
            18 => Ok(SeedType::SeedThreepeater),
            19 => Ok(SeedType::SeedTanglekelp),
            20 => Ok(SeedType::SeedJalapeno),
            21 => Ok(SeedType::SeedSpikeweed),
            22 => Ok(SeedType::SeedTorchwood),
            23 => Ok(SeedType::SeedTallnut),
            24 => Ok(SeedType::SeedSeashroom),
            25 => Ok(SeedType::SeedPlantern),
            26 => Ok(SeedType::SeedCactus),
            27 => Ok(SeedType::SeedBlover),
            28 => Ok(SeedType::SeedSplitpea),
            29 => Ok(SeedType::SeedStarfruit),
            30 => Ok(SeedType::SeedPumpkinshell),
            31 => Ok(SeedType::SeedMagnetshroom),
            32 => Ok(SeedType::SeedCabbagepult),
            33 => Ok(SeedType::SeedFlowerpot),
            34 => Ok(SeedType::SeedKernelpult),
            35 => Ok(SeedType::SeedInstantCoffee),
            36 => Ok(SeedType::SeedGarlic),
            37 => Ok(SeedType::SeedUmbrella),
            38 => Ok(SeedType::SeedMarigold),
            39 => Ok(SeedType::SeedMelonpult),
            40 => Ok(SeedType::SeedGatlingpea),
            41 => Ok(SeedType::SeedTwinsunflower),
            42 => Ok(SeedType::SeedGloomshroom),
            43 => Ok(SeedType::SeedCattail),
            44 => Ok(SeedType::SeedWintermelon),
            45 => Ok(SeedType::SeedGoldMagnet),
            46 => Ok(SeedType::SeedSpikerock),
            47 => Ok(SeedType::SeedCobcannon),
            48 => Ok(SeedType::SeedImitater),
            49 => Ok(SeedType::SeedExplodeONut),
            50 => Ok(SeedType::SeedGiantWallnut),
            51 => Ok(SeedType::SeedSprout),
            52 => Ok(SeedType::SeedLeftpeater),
            54 => Ok(SeedType::SeedBeghouledButtonShuffle),
            55 => Ok(SeedType::SeedBeghouledButtonCrater),
            56 => Ok(SeedType::SeedSlotMachineSun),
            57 => Ok(SeedType::SeedSlotMachineDiamond),
            58 => Ok(SeedType::SeedZombiquariumSnorkle),
            59 => Ok(SeedType::SeedZombiquariumTrophy),
            60 => Ok(SeedType::SeedZombieNormal),
            61 => Ok(SeedType::SeedZombieTrafficCone),
            62 => Ok(SeedType::SeedZombiePolevaulter),
            63 => Ok(SeedType::SeedZombiePail),
            64 => Ok(SeedType::SeedZombieLadder),
            65 => Ok(SeedType::SeedZombieDigger),
            66 => Ok(SeedType::SeedZombieBungee),
            67 => Ok(SeedType::SeedZombieFootball),
            68 => Ok(SeedType::SeedZombieBalloon),
            69 => Ok(SeedType::SeedZombieScreenDoor),
            70 => Ok(SeedType::SeedZomboni),
            71 => Ok(SeedType::SeedZombiePogo),
            72 => Ok(SeedType::SeedZombieDancer),
            73 => Ok(SeedType::SeedZombieGargantuar),
            74 => Ok(SeedType::SeedZombieImp),
            -1 => Ok(SeedType::SeedNone),
            _ => Err(value),
        }
    }
}

/// ref: enum ShieldType
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(i32)]
pub enum ShieldType {
    ShieldtypeNone = 0,
    ShieldtypeDoor = 1,
    ShieldtypeNewspaper = 2,
    ShieldtypeLadder = 3,
}

impl ShieldType {
    /// All real variants (NUM_ sentinels excluded).
    pub const ALL: [ShieldType; 4] = [
        ShieldType::ShieldtypeNone,
        ShieldType::ShieldtypeDoor,
        ShieldType::ShieldtypeNewspaper,
        ShieldType::ShieldtypeLadder,
    ];
}

impl TryFrom<i32> for ShieldType {
    type Error = i32;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(ShieldType::ShieldtypeNone),
            1 => Ok(ShieldType::ShieldtypeDoor),
            2 => Ok(ShieldType::ShieldtypeNewspaper),
            3 => Ok(ShieldType::ShieldtypeLadder),
            _ => Err(value),
        }
    }
}

/// ref: enum StoreItem
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(i32)]
pub enum StoreItem {
    StoreItemPlantGatlingpea = 0,
    StoreItemPlantTwinsunflower = 1,
    StoreItemPlantGloomshroom = 2,
    StoreItemPlantCattail = 3,
    StoreItemPlantWintermelon = 4,
    StoreItemPlantGoldMagnet = 5,
    StoreItemPlantSpikerock = 6,
    StoreItemPlantCobcannon = 7,
    StoreItemPlantImitater = 8,
    StoreItemBonusLawnMower = 9,
    StoreItemPottedMarigold1 = 10,
    StoreItemPottedMarigold2 = 11,
    StoreItemPottedMarigold3 = 12,
    StoreItemGoldWateringcan = 13,
    StoreItemFertilizer = 14,
    StoreItemBugSpray = 15,
    StoreItemPhonograph = 16,
    StoreItemGardeningGlove = 17,
    StoreItemMushroomGarden = 18,
    StoreItemWheelBarrow = 19,
    StoreItemStinkyTheSnail = 20,
    StoreItemPacketUpgrade = 21,
    StoreItemPoolCleaner = 22,
    StoreItemRoofCleaner = 23,
    StoreItemRake = 24,
    StoreItemAquariumGarden = 25,
    StoreItemChocolate = 26,
    StoreItemTreeOfWisdom = 27,
    StoreItemTreeFood = 28,
    StoreItemFirstaid = 29,
    StoreItemPvz = 30,
    StoreItemInvalid = -1,
}

impl StoreItem {
    /// All real variants (NUM_ sentinels excluded).
    pub const ALL: [StoreItem; 32] = [
        StoreItem::StoreItemPlantGatlingpea,
        StoreItem::StoreItemPlantTwinsunflower,
        StoreItem::StoreItemPlantGloomshroom,
        StoreItem::StoreItemPlantCattail,
        StoreItem::StoreItemPlantWintermelon,
        StoreItem::StoreItemPlantGoldMagnet,
        StoreItem::StoreItemPlantSpikerock,
        StoreItem::StoreItemPlantCobcannon,
        StoreItem::StoreItemPlantImitater,
        StoreItem::StoreItemBonusLawnMower,
        StoreItem::StoreItemPottedMarigold1,
        StoreItem::StoreItemPottedMarigold2,
        StoreItem::StoreItemPottedMarigold3,
        StoreItem::StoreItemGoldWateringcan,
        StoreItem::StoreItemFertilizer,
        StoreItem::StoreItemBugSpray,
        StoreItem::StoreItemPhonograph,
        StoreItem::StoreItemGardeningGlove,
        StoreItem::StoreItemMushroomGarden,
        StoreItem::StoreItemWheelBarrow,
        StoreItem::StoreItemStinkyTheSnail,
        StoreItem::StoreItemPacketUpgrade,
        StoreItem::StoreItemPoolCleaner,
        StoreItem::StoreItemRoofCleaner,
        StoreItem::StoreItemRake,
        StoreItem::StoreItemAquariumGarden,
        StoreItem::StoreItemChocolate,
        StoreItem::StoreItemTreeOfWisdom,
        StoreItem::StoreItemTreeFood,
        StoreItem::StoreItemFirstaid,
        StoreItem::StoreItemPvz,
        StoreItem::StoreItemInvalid,
    ];
}

impl TryFrom<i32> for StoreItem {
    type Error = i32;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(StoreItem::StoreItemPlantGatlingpea),
            1 => Ok(StoreItem::StoreItemPlantTwinsunflower),
            2 => Ok(StoreItem::StoreItemPlantGloomshroom),
            3 => Ok(StoreItem::StoreItemPlantCattail),
            4 => Ok(StoreItem::StoreItemPlantWintermelon),
            5 => Ok(StoreItem::StoreItemPlantGoldMagnet),
            6 => Ok(StoreItem::StoreItemPlantSpikerock),
            7 => Ok(StoreItem::StoreItemPlantCobcannon),
            8 => Ok(StoreItem::StoreItemPlantImitater),
            9 => Ok(StoreItem::StoreItemBonusLawnMower),
            10 => Ok(StoreItem::StoreItemPottedMarigold1),
            11 => Ok(StoreItem::StoreItemPottedMarigold2),
            12 => Ok(StoreItem::StoreItemPottedMarigold3),
            13 => Ok(StoreItem::StoreItemGoldWateringcan),
            14 => Ok(StoreItem::StoreItemFertilizer),
            15 => Ok(StoreItem::StoreItemBugSpray),
            16 => Ok(StoreItem::StoreItemPhonograph),
            17 => Ok(StoreItem::StoreItemGardeningGlove),
            18 => Ok(StoreItem::StoreItemMushroomGarden),
            19 => Ok(StoreItem::StoreItemWheelBarrow),
            20 => Ok(StoreItem::StoreItemStinkyTheSnail),
            21 => Ok(StoreItem::StoreItemPacketUpgrade),
            22 => Ok(StoreItem::StoreItemPoolCleaner),
            23 => Ok(StoreItem::StoreItemRoofCleaner),
            24 => Ok(StoreItem::StoreItemRake),
            25 => Ok(StoreItem::StoreItemAquariumGarden),
            26 => Ok(StoreItem::StoreItemChocolate),
            27 => Ok(StoreItem::StoreItemTreeOfWisdom),
            28 => Ok(StoreItem::StoreItemTreeFood),
            29 => Ok(StoreItem::StoreItemFirstaid),
            30 => Ok(StoreItem::StoreItemPvz),
            -1 => Ok(StoreItem::StoreItemInvalid),
            _ => Err(value),
        }
    }
}

/// ref: enum StorePages
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(i32)]
pub enum StorePages {
    StorePageSlotUpgrades = 0,
    StorePagePlantUpgrades = 1,
    StorePageZen1 = 2,
    StorePageZen2 = 3,
}

impl StorePages {
    /// ref: NUM_STORE_PAGES
    pub const NUM_STORE_PAGES: i32 = 4;

    /// All real variants (NUM_ sentinels excluded).
    pub const ALL: [StorePages; 4] = [
        StorePages::StorePageSlotUpgrades,
        StorePages::StorePagePlantUpgrades,
        StorePages::StorePageZen1,
        StorePages::StorePageZen2,
    ];
}

impl TryFrom<i32> for StorePages {
    type Error = i32;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(StorePages::StorePageSlotUpgrades),
            1 => Ok(StorePages::StorePagePlantUpgrades),
            2 => Ok(StorePages::StorePageZen1),
            3 => Ok(StorePages::StorePageZen2),
            _ => Err(value),
        }
    }
}

/// ref: enum PvzpCurves
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(i32)]
pub enum PvzpCurves {
    CurveConstant = 0,
    CurveLinear = 1,
    CurveEaseIn = 2,
    CurveEaseOut = 3,
    CurveEaseInOut = 4,
    CurveEaseInOutWeak = 5,
    CurveFastInOut = 6,
    CurveFastInOutWeak = 7,
    CurveWeakFastInOut = 8,
    CurveBounce = 9,
    CurveBounceFastMiddle = 10,
    CurveBounceSlowMiddle = 11,
    CurveSinWave = 12,
    CurveEaseSinWave = 13,
}

impl PvzpCurves {
    /// All real variants (NUM_ sentinels excluded).
    pub const ALL: [PvzpCurves; 14] = [
        PvzpCurves::CurveConstant,
        PvzpCurves::CurveLinear,
        PvzpCurves::CurveEaseIn,
        PvzpCurves::CurveEaseOut,
        PvzpCurves::CurveEaseInOut,
        PvzpCurves::CurveEaseInOutWeak,
        PvzpCurves::CurveFastInOut,
        PvzpCurves::CurveFastInOutWeak,
        PvzpCurves::CurveWeakFastInOut,
        PvzpCurves::CurveBounce,
        PvzpCurves::CurveBounceFastMiddle,
        PvzpCurves::CurveBounceSlowMiddle,
        PvzpCurves::CurveSinWave,
        PvzpCurves::CurveEaseSinWave,
    ];
}

impl TryFrom<i32> for PvzpCurves {
    type Error = i32;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(PvzpCurves::CurveConstant),
            1 => Ok(PvzpCurves::CurveLinear),
            2 => Ok(PvzpCurves::CurveEaseIn),
            3 => Ok(PvzpCurves::CurveEaseOut),
            4 => Ok(PvzpCurves::CurveEaseInOut),
            5 => Ok(PvzpCurves::CurveEaseInOutWeak),
            6 => Ok(PvzpCurves::CurveFastInOut),
            7 => Ok(PvzpCurves::CurveFastInOutWeak),
            8 => Ok(PvzpCurves::CurveWeakFastInOut),
            9 => Ok(PvzpCurves::CurveBounce),
            10 => Ok(PvzpCurves::CurveBounceFastMiddle),
            11 => Ok(PvzpCurves::CurveBounceSlowMiddle),
            12 => Ok(PvzpCurves::CurveSinWave),
            13 => Ok(PvzpCurves::CurveEaseSinWave),
            _ => Err(value),
        }
    }
}

/// ref: enum TrialType
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(i32)]
pub enum TrialType {
    TrialtypeNone = 0,
    TrialtypeStagelocked = 1,
}

impl TrialType {
    /// All real variants (NUM_ sentinels excluded).
    pub const ALL: [TrialType; 2] = [TrialType::TrialtypeNone, TrialType::TrialtypeStagelocked];
}

impl TryFrom<i32> for TrialType {
    type Error = i32;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(TrialType::TrialtypeNone),
            1 => Ok(TrialType::TrialtypeStagelocked),
            _ => Err(value),
        }
    }
}

/// ref: enum TutorialState
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(i32)]
pub enum TutorialState {
    TutorialOff = 0,
    TutorialLevel1PickUpPeashooter = 1,
    TutorialLevel1PlantPeashooter = 2,
    TutorialLevel1RefreshPeashooter = 3,
    TutorialLevel1Completed = 4,
    TutorialLevel2PickUpSunflower = 5,
    TutorialLevel2PlantSunflower = 6,
    TutorialLevel2RefreshSunflower = 7,
    TutorialLevel2Completed = 8,
    TutorialMoresunPickUpSunflower = 9,
    TutorialMoresunPlantSunflower = 10,
    TutorialMoresunRefreshSunflower = 11,
    TutorialMoresunCompleted = 12,
    TutorialSlotMachinePull = 13,
    TutorialSlotMachineCompleted = 14,
    TutorialShovelPickup = 15,
    TutorialShovelDig = 16,
    TutorialShovelKeepDigging = 17,
    TutorialShovelCompleted = 18,
    TutorialZombiquariumBuySnorkel = 19,
    TutorialZombiquariumBoughtSnorkel = 20,
    TutorialZombiquariumClickTrophy = 21,
    TutorialZenGardenPickupWater = 22,
    TutorialZenGardenWaterPlant = 23,
    TutorialZenGardenKeepWatering = 24,
    TutorialZenGardenVisitStore = 25,
    TutorialZenGardenFertilizePlants = 26,
    TutorialZenGardenCompleted = 27,
    TutorialWhackAZombieBeforePickSeed = 28,
    TutorialWhackAZombiePickSeed = 29,
    TutorialWhackAZombieCompleted = 30,
}

impl TutorialState {
    /// All real variants (NUM_ sentinels excluded).
    pub const ALL: [TutorialState; 31] = [
        TutorialState::TutorialOff,
        TutorialState::TutorialLevel1PickUpPeashooter,
        TutorialState::TutorialLevel1PlantPeashooter,
        TutorialState::TutorialLevel1RefreshPeashooter,
        TutorialState::TutorialLevel1Completed,
        TutorialState::TutorialLevel2PickUpSunflower,
        TutorialState::TutorialLevel2PlantSunflower,
        TutorialState::TutorialLevel2RefreshSunflower,
        TutorialState::TutorialLevel2Completed,
        TutorialState::TutorialMoresunPickUpSunflower,
        TutorialState::TutorialMoresunPlantSunflower,
        TutorialState::TutorialMoresunRefreshSunflower,
        TutorialState::TutorialMoresunCompleted,
        TutorialState::TutorialSlotMachinePull,
        TutorialState::TutorialSlotMachineCompleted,
        TutorialState::TutorialShovelPickup,
        TutorialState::TutorialShovelDig,
        TutorialState::TutorialShovelKeepDigging,
        TutorialState::TutorialShovelCompleted,
        TutorialState::TutorialZombiquariumBuySnorkel,
        TutorialState::TutorialZombiquariumBoughtSnorkel,
        TutorialState::TutorialZombiquariumClickTrophy,
        TutorialState::TutorialZenGardenPickupWater,
        TutorialState::TutorialZenGardenWaterPlant,
        TutorialState::TutorialZenGardenKeepWatering,
        TutorialState::TutorialZenGardenVisitStore,
        TutorialState::TutorialZenGardenFertilizePlants,
        TutorialState::TutorialZenGardenCompleted,
        TutorialState::TutorialWhackAZombieBeforePickSeed,
        TutorialState::TutorialWhackAZombiePickSeed,
        TutorialState::TutorialWhackAZombieCompleted,
    ];
}

impl TryFrom<i32> for TutorialState {
    type Error = i32;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(TutorialState::TutorialOff),
            1 => Ok(TutorialState::TutorialLevel1PickUpPeashooter),
            2 => Ok(TutorialState::TutorialLevel1PlantPeashooter),
            3 => Ok(TutorialState::TutorialLevel1RefreshPeashooter),
            4 => Ok(TutorialState::TutorialLevel1Completed),
            5 => Ok(TutorialState::TutorialLevel2PickUpSunflower),
            6 => Ok(TutorialState::TutorialLevel2PlantSunflower),
            7 => Ok(TutorialState::TutorialLevel2RefreshSunflower),
            8 => Ok(TutorialState::TutorialLevel2Completed),
            9 => Ok(TutorialState::TutorialMoresunPickUpSunflower),
            10 => Ok(TutorialState::TutorialMoresunPlantSunflower),
            11 => Ok(TutorialState::TutorialMoresunRefreshSunflower),
            12 => Ok(TutorialState::TutorialMoresunCompleted),
            13 => Ok(TutorialState::TutorialSlotMachinePull),
            14 => Ok(TutorialState::TutorialSlotMachineCompleted),
            15 => Ok(TutorialState::TutorialShovelPickup),
            16 => Ok(TutorialState::TutorialShovelDig),
            17 => Ok(TutorialState::TutorialShovelKeepDigging),
            18 => Ok(TutorialState::TutorialShovelCompleted),
            19 => Ok(TutorialState::TutorialZombiquariumBuySnorkel),
            20 => Ok(TutorialState::TutorialZombiquariumBoughtSnorkel),
            21 => Ok(TutorialState::TutorialZombiquariumClickTrophy),
            22 => Ok(TutorialState::TutorialZenGardenPickupWater),
            23 => Ok(TutorialState::TutorialZenGardenWaterPlant),
            24 => Ok(TutorialState::TutorialZenGardenKeepWatering),
            25 => Ok(TutorialState::TutorialZenGardenVisitStore),
            26 => Ok(TutorialState::TutorialZenGardenFertilizePlants),
            27 => Ok(TutorialState::TutorialZenGardenCompleted),
            28 => Ok(TutorialState::TutorialWhackAZombieBeforePickSeed),
            29 => Ok(TutorialState::TutorialWhackAZombiePickSeed),
            30 => Ok(TutorialState::TutorialWhackAZombieCompleted),
            _ => Err(value),
        }
    }
}

/// ref: enum UnlockingState
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(i32)]
pub enum UnlockingState {
    UnlockOff = 0,
    UnlockShaking = 1,
    UnlockFading = 2,
}

impl UnlockingState {
    /// All real variants (NUM_ sentinels excluded).
    pub const ALL: [UnlockingState; 3] = [
        UnlockingState::UnlockOff,
        UnlockingState::UnlockShaking,
        UnlockingState::UnlockFading,
    ];
}

impl TryFrom<i32> for UnlockingState {
    type Error = i32;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(UnlockingState::UnlockOff),
            1 => Ok(UnlockingState::UnlockShaking),
            2 => Ok(UnlockingState::UnlockFading),
            _ => Err(value),
        }
    }
}

/// ref: enum ZombieHeight
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(i32)]
pub enum ZombieHeight {
    HeightZombieNormal = 0,
    HeightInToPool = 1,
    HeightOutOfPool = 2,
    HeightDraggedUnder = 3,
    HeightUpToHighGround = 4,
    HeightDownOffHighGround = 5,
    HeightUpLadder = 6,
    HeightFalling = 7,
    HeightInToChimney = 8,
    HeightGettingBungeeDropped = 9,
    HeightZombiquarium = 10,
}

impl ZombieHeight {
    /// All real variants (NUM_ sentinels excluded).
    pub const ALL: [ZombieHeight; 11] = [
        ZombieHeight::HeightZombieNormal,
        ZombieHeight::HeightInToPool,
        ZombieHeight::HeightOutOfPool,
        ZombieHeight::HeightDraggedUnder,
        ZombieHeight::HeightUpToHighGround,
        ZombieHeight::HeightDownOffHighGround,
        ZombieHeight::HeightUpLadder,
        ZombieHeight::HeightFalling,
        ZombieHeight::HeightInToChimney,
        ZombieHeight::HeightGettingBungeeDropped,
        ZombieHeight::HeightZombiquarium,
    ];
}

impl TryFrom<i32> for ZombieHeight {
    type Error = i32;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(ZombieHeight::HeightZombieNormal),
            1 => Ok(ZombieHeight::HeightInToPool),
            2 => Ok(ZombieHeight::HeightOutOfPool),
            3 => Ok(ZombieHeight::HeightDraggedUnder),
            4 => Ok(ZombieHeight::HeightUpToHighGround),
            5 => Ok(ZombieHeight::HeightDownOffHighGround),
            6 => Ok(ZombieHeight::HeightUpLadder),
            7 => Ok(ZombieHeight::HeightFalling),
            8 => Ok(ZombieHeight::HeightInToChimney),
            9 => Ok(ZombieHeight::HeightGettingBungeeDropped),
            10 => Ok(ZombieHeight::HeightZombiquarium),
            _ => Err(value),
        }
    }
}

/// ref: enum ZombiePhase
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(i32)]
pub enum ZombiePhase {
    PhaseZombieNormal = 0,
    PhaseZombieDying = 1,
    PhaseZombieBurned = 2,
    PhaseZombieMowered = 3,
    PhaseBungeeDiving = 4,
    PhaseBungeeDivingScreaming = 5,
    PhaseBungeeAtBottom = 6,
    PhaseBungeeGrabbing = 7,
    PhaseBungeeRising = 8,
    PhaseBungeeHitOuchy = 9,
    PhaseBungeeCutscene = 10,
    PhasePolevaulterPreVault = 11,
    PhasePolevaulterInVault = 12,
    PhasePolevaulterPostVault = 13,
    PhaseRisingFromGrave = 14,
    PhaseJackInTheBoxRunning = 15,
    PhaseJackInTheBoxPopping = 16,
    PhaseBobsledSliding = 17,
    PhaseBobsledBoarding = 18,
    PhaseBobsledCrashing = 19,
    PhasePogoBouncing = 20,
    PhasePogoHighBounce1 = 21,
    PhasePogoHighBounce2 = 22,
    PhasePogoHighBounce3 = 23,
    PhasePogoHighBounce4 = 24,
    PhasePogoHighBounce5 = 25,
    PhasePogoHighBounce6 = 26,
    PhasePogoForwardBounce2 = 27,
    PhasePogoForwardBounce7 = 28,
    PhaseNewspaperReading = 29,
    PhaseNewspaperMaddening = 30,
    PhaseNewspaperMad = 31,
    PhaseDiggerTunneling = 32,
    PhaseDiggerRising = 33,
    PhaseDiggerTunnelingPauseWithoutAxe = 34,
    PhaseDiggerRiseWithoutAxe = 35,
    PhaseDiggerStunned = 36,
    PhaseDiggerWalking = 37,
    PhaseDiggerWalkingWithoutAxe = 38,
    PhaseDiggerCutscene = 39,
    PhaseDancerDancingIn = 40,
    PhaseDancerSnappingFingers = 41,
    PhaseDancerSnappingFingersWithLight = 42,
    PhaseDancerSnappingFingersHold = 43,
    PhaseDancerDancingLeft = 44,
    PhaseDancerWalkToRaise = 45,
    PhaseDancerRaiseLeft1 = 46,
    PhaseDancerRaiseRight1 = 47,
    PhaseDancerRaiseLeft2 = 48,
    PhaseDancerRaiseRight2 = 49,
    PhaseDancerRising = 50,
    PhaseDolphinWalking = 51,
    PhaseDolphinIntoPool = 52,
    PhaseDolphinRiding = 53,
    PhaseDolphinInJump = 54,
    PhaseDolphinWalkingInPool = 55,
    PhaseDolphinWalkingWithoutDolphin = 56,
    PhaseSnorkelWalking = 57,
    PhaseSnorkelIntoPool = 58,
    PhaseSnorkelWalkingInPool = 59,
    PhaseSnorkelUpToEat = 60,
    PhaseSnorkelEatingInPool = 61,
    PhaseSnorkelDownFromEat = 62,
    PhaseZombiquariumAccel = 63,
    PhaseZombiquariumDrift = 64,
    PhaseZombiquariumBackAndForth = 65,
    PhaseZombiquariumBite = 66,
    PhaseCatapultLaunching = 67,
    PhaseCatapultReloading = 68,
    PhaseGargantuarThrowing = 69,
    PhaseGargantuarSmashing = 70,
    PhaseImpGettingThrown = 71,
    PhaseImpLanding = 72,
    PhaseBalloonFlying = 73,
    PhaseBalloonPopping = 74,
    PhaseBalloonWalking = 75,
    PhaseLadderCarrying = 76,
    PhaseLadderPlacing = 77,
    PhaseBossEnter = 78,
    PhaseBossIdle = 79,
    PhaseBossSpawning = 80,
    PhaseBossStomping = 81,
    PhaseBossBungeesEnter = 82,
    PhaseBossBungeesDrop = 83,
    PhaseBossBungeesLeave = 84,
    PhaseBossDropRv = 85,
    PhaseBossHeadEnter = 86,
    PhaseBossHeadIdleBeforeSpit = 87,
    PhaseBossHeadIdleAfterSpit = 88,
    PhaseBossHeadSpit = 89,
    PhaseBossHeadLeave = 90,
    PhaseYetiRunning = 91,
    PhaseSquashPreLaunch = 92,
    PhaseSquashRising = 93,
    PhaseSquashFalling = 94,
    PhaseSquashDoneFalling = 95,
}

impl ZombiePhase {
    /// All real variants (NUM_ sentinels excluded).
    pub const ALL: [ZombiePhase; 96] = [
        ZombiePhase::PhaseZombieNormal,
        ZombiePhase::PhaseZombieDying,
        ZombiePhase::PhaseZombieBurned,
        ZombiePhase::PhaseZombieMowered,
        ZombiePhase::PhaseBungeeDiving,
        ZombiePhase::PhaseBungeeDivingScreaming,
        ZombiePhase::PhaseBungeeAtBottom,
        ZombiePhase::PhaseBungeeGrabbing,
        ZombiePhase::PhaseBungeeRising,
        ZombiePhase::PhaseBungeeHitOuchy,
        ZombiePhase::PhaseBungeeCutscene,
        ZombiePhase::PhasePolevaulterPreVault,
        ZombiePhase::PhasePolevaulterInVault,
        ZombiePhase::PhasePolevaulterPostVault,
        ZombiePhase::PhaseRisingFromGrave,
        ZombiePhase::PhaseJackInTheBoxRunning,
        ZombiePhase::PhaseJackInTheBoxPopping,
        ZombiePhase::PhaseBobsledSliding,
        ZombiePhase::PhaseBobsledBoarding,
        ZombiePhase::PhaseBobsledCrashing,
        ZombiePhase::PhasePogoBouncing,
        ZombiePhase::PhasePogoHighBounce1,
        ZombiePhase::PhasePogoHighBounce2,
        ZombiePhase::PhasePogoHighBounce3,
        ZombiePhase::PhasePogoHighBounce4,
        ZombiePhase::PhasePogoHighBounce5,
        ZombiePhase::PhasePogoHighBounce6,
        ZombiePhase::PhasePogoForwardBounce2,
        ZombiePhase::PhasePogoForwardBounce7,
        ZombiePhase::PhaseNewspaperReading,
        ZombiePhase::PhaseNewspaperMaddening,
        ZombiePhase::PhaseNewspaperMad,
        ZombiePhase::PhaseDiggerTunneling,
        ZombiePhase::PhaseDiggerRising,
        ZombiePhase::PhaseDiggerTunnelingPauseWithoutAxe,
        ZombiePhase::PhaseDiggerRiseWithoutAxe,
        ZombiePhase::PhaseDiggerStunned,
        ZombiePhase::PhaseDiggerWalking,
        ZombiePhase::PhaseDiggerWalkingWithoutAxe,
        ZombiePhase::PhaseDiggerCutscene,
        ZombiePhase::PhaseDancerDancingIn,
        ZombiePhase::PhaseDancerSnappingFingers,
        ZombiePhase::PhaseDancerSnappingFingersWithLight,
        ZombiePhase::PhaseDancerSnappingFingersHold,
        ZombiePhase::PhaseDancerDancingLeft,
        ZombiePhase::PhaseDancerWalkToRaise,
        ZombiePhase::PhaseDancerRaiseLeft1,
        ZombiePhase::PhaseDancerRaiseRight1,
        ZombiePhase::PhaseDancerRaiseLeft2,
        ZombiePhase::PhaseDancerRaiseRight2,
        ZombiePhase::PhaseDancerRising,
        ZombiePhase::PhaseDolphinWalking,
        ZombiePhase::PhaseDolphinIntoPool,
        ZombiePhase::PhaseDolphinRiding,
        ZombiePhase::PhaseDolphinInJump,
        ZombiePhase::PhaseDolphinWalkingInPool,
        ZombiePhase::PhaseDolphinWalkingWithoutDolphin,
        ZombiePhase::PhaseSnorkelWalking,
        ZombiePhase::PhaseSnorkelIntoPool,
        ZombiePhase::PhaseSnorkelWalkingInPool,
        ZombiePhase::PhaseSnorkelUpToEat,
        ZombiePhase::PhaseSnorkelEatingInPool,
        ZombiePhase::PhaseSnorkelDownFromEat,
        ZombiePhase::PhaseZombiquariumAccel,
        ZombiePhase::PhaseZombiquariumDrift,
        ZombiePhase::PhaseZombiquariumBackAndForth,
        ZombiePhase::PhaseZombiquariumBite,
        ZombiePhase::PhaseCatapultLaunching,
        ZombiePhase::PhaseCatapultReloading,
        ZombiePhase::PhaseGargantuarThrowing,
        ZombiePhase::PhaseGargantuarSmashing,
        ZombiePhase::PhaseImpGettingThrown,
        ZombiePhase::PhaseImpLanding,
        ZombiePhase::PhaseBalloonFlying,
        ZombiePhase::PhaseBalloonPopping,
        ZombiePhase::PhaseBalloonWalking,
        ZombiePhase::PhaseLadderCarrying,
        ZombiePhase::PhaseLadderPlacing,
        ZombiePhase::PhaseBossEnter,
        ZombiePhase::PhaseBossIdle,
        ZombiePhase::PhaseBossSpawning,
        ZombiePhase::PhaseBossStomping,
        ZombiePhase::PhaseBossBungeesEnter,
        ZombiePhase::PhaseBossBungeesDrop,
        ZombiePhase::PhaseBossBungeesLeave,
        ZombiePhase::PhaseBossDropRv,
        ZombiePhase::PhaseBossHeadEnter,
        ZombiePhase::PhaseBossHeadIdleBeforeSpit,
        ZombiePhase::PhaseBossHeadIdleAfterSpit,
        ZombiePhase::PhaseBossHeadSpit,
        ZombiePhase::PhaseBossHeadLeave,
        ZombiePhase::PhaseYetiRunning,
        ZombiePhase::PhaseSquashPreLaunch,
        ZombiePhase::PhaseSquashRising,
        ZombiePhase::PhaseSquashFalling,
        ZombiePhase::PhaseSquashDoneFalling,
    ];
}

impl TryFrom<i32> for ZombiePhase {
    type Error = i32;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(ZombiePhase::PhaseZombieNormal),
            1 => Ok(ZombiePhase::PhaseZombieDying),
            2 => Ok(ZombiePhase::PhaseZombieBurned),
            3 => Ok(ZombiePhase::PhaseZombieMowered),
            4 => Ok(ZombiePhase::PhaseBungeeDiving),
            5 => Ok(ZombiePhase::PhaseBungeeDivingScreaming),
            6 => Ok(ZombiePhase::PhaseBungeeAtBottom),
            7 => Ok(ZombiePhase::PhaseBungeeGrabbing),
            8 => Ok(ZombiePhase::PhaseBungeeRising),
            9 => Ok(ZombiePhase::PhaseBungeeHitOuchy),
            10 => Ok(ZombiePhase::PhaseBungeeCutscene),
            11 => Ok(ZombiePhase::PhasePolevaulterPreVault),
            12 => Ok(ZombiePhase::PhasePolevaulterInVault),
            13 => Ok(ZombiePhase::PhasePolevaulterPostVault),
            14 => Ok(ZombiePhase::PhaseRisingFromGrave),
            15 => Ok(ZombiePhase::PhaseJackInTheBoxRunning),
            16 => Ok(ZombiePhase::PhaseJackInTheBoxPopping),
            17 => Ok(ZombiePhase::PhaseBobsledSliding),
            18 => Ok(ZombiePhase::PhaseBobsledBoarding),
            19 => Ok(ZombiePhase::PhaseBobsledCrashing),
            20 => Ok(ZombiePhase::PhasePogoBouncing),
            21 => Ok(ZombiePhase::PhasePogoHighBounce1),
            22 => Ok(ZombiePhase::PhasePogoHighBounce2),
            23 => Ok(ZombiePhase::PhasePogoHighBounce3),
            24 => Ok(ZombiePhase::PhasePogoHighBounce4),
            25 => Ok(ZombiePhase::PhasePogoHighBounce5),
            26 => Ok(ZombiePhase::PhasePogoHighBounce6),
            27 => Ok(ZombiePhase::PhasePogoForwardBounce2),
            28 => Ok(ZombiePhase::PhasePogoForwardBounce7),
            29 => Ok(ZombiePhase::PhaseNewspaperReading),
            30 => Ok(ZombiePhase::PhaseNewspaperMaddening),
            31 => Ok(ZombiePhase::PhaseNewspaperMad),
            32 => Ok(ZombiePhase::PhaseDiggerTunneling),
            33 => Ok(ZombiePhase::PhaseDiggerRising),
            34 => Ok(ZombiePhase::PhaseDiggerTunnelingPauseWithoutAxe),
            35 => Ok(ZombiePhase::PhaseDiggerRiseWithoutAxe),
            36 => Ok(ZombiePhase::PhaseDiggerStunned),
            37 => Ok(ZombiePhase::PhaseDiggerWalking),
            38 => Ok(ZombiePhase::PhaseDiggerWalkingWithoutAxe),
            39 => Ok(ZombiePhase::PhaseDiggerCutscene),
            40 => Ok(ZombiePhase::PhaseDancerDancingIn),
            41 => Ok(ZombiePhase::PhaseDancerSnappingFingers),
            42 => Ok(ZombiePhase::PhaseDancerSnappingFingersWithLight),
            43 => Ok(ZombiePhase::PhaseDancerSnappingFingersHold),
            44 => Ok(ZombiePhase::PhaseDancerDancingLeft),
            45 => Ok(ZombiePhase::PhaseDancerWalkToRaise),
            46 => Ok(ZombiePhase::PhaseDancerRaiseLeft1),
            47 => Ok(ZombiePhase::PhaseDancerRaiseRight1),
            48 => Ok(ZombiePhase::PhaseDancerRaiseLeft2),
            49 => Ok(ZombiePhase::PhaseDancerRaiseRight2),
            50 => Ok(ZombiePhase::PhaseDancerRising),
            51 => Ok(ZombiePhase::PhaseDolphinWalking),
            52 => Ok(ZombiePhase::PhaseDolphinIntoPool),
            53 => Ok(ZombiePhase::PhaseDolphinRiding),
            54 => Ok(ZombiePhase::PhaseDolphinInJump),
            55 => Ok(ZombiePhase::PhaseDolphinWalkingInPool),
            56 => Ok(ZombiePhase::PhaseDolphinWalkingWithoutDolphin),
            57 => Ok(ZombiePhase::PhaseSnorkelWalking),
            58 => Ok(ZombiePhase::PhaseSnorkelIntoPool),
            59 => Ok(ZombiePhase::PhaseSnorkelWalkingInPool),
            60 => Ok(ZombiePhase::PhaseSnorkelUpToEat),
            61 => Ok(ZombiePhase::PhaseSnorkelEatingInPool),
            62 => Ok(ZombiePhase::PhaseSnorkelDownFromEat),
            63 => Ok(ZombiePhase::PhaseZombiquariumAccel),
            64 => Ok(ZombiePhase::PhaseZombiquariumDrift),
            65 => Ok(ZombiePhase::PhaseZombiquariumBackAndForth),
            66 => Ok(ZombiePhase::PhaseZombiquariumBite),
            67 => Ok(ZombiePhase::PhaseCatapultLaunching),
            68 => Ok(ZombiePhase::PhaseCatapultReloading),
            69 => Ok(ZombiePhase::PhaseGargantuarThrowing),
            70 => Ok(ZombiePhase::PhaseGargantuarSmashing),
            71 => Ok(ZombiePhase::PhaseImpGettingThrown),
            72 => Ok(ZombiePhase::PhaseImpLanding),
            73 => Ok(ZombiePhase::PhaseBalloonFlying),
            74 => Ok(ZombiePhase::PhaseBalloonPopping),
            75 => Ok(ZombiePhase::PhaseBalloonWalking),
            76 => Ok(ZombiePhase::PhaseLadderCarrying),
            77 => Ok(ZombiePhase::PhaseLadderPlacing),
            78 => Ok(ZombiePhase::PhaseBossEnter),
            79 => Ok(ZombiePhase::PhaseBossIdle),
            80 => Ok(ZombiePhase::PhaseBossSpawning),
            81 => Ok(ZombiePhase::PhaseBossStomping),
            82 => Ok(ZombiePhase::PhaseBossBungeesEnter),
            83 => Ok(ZombiePhase::PhaseBossBungeesDrop),
            84 => Ok(ZombiePhase::PhaseBossBungeesLeave),
            85 => Ok(ZombiePhase::PhaseBossDropRv),
            86 => Ok(ZombiePhase::PhaseBossHeadEnter),
            87 => Ok(ZombiePhase::PhaseBossHeadIdleBeforeSpit),
            88 => Ok(ZombiePhase::PhaseBossHeadIdleAfterSpit),
            89 => Ok(ZombiePhase::PhaseBossHeadSpit),
            90 => Ok(ZombiePhase::PhaseBossHeadLeave),
            91 => Ok(ZombiePhase::PhaseYetiRunning),
            92 => Ok(ZombiePhase::PhaseSquashPreLaunch),
            93 => Ok(ZombiePhase::PhaseSquashRising),
            94 => Ok(ZombiePhase::PhaseSquashFalling),
            95 => Ok(ZombiePhase::PhaseSquashDoneFalling),
            _ => Err(value),
        }
    }
}

/// ref: enum ZombieType
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(i32)]
pub enum ZombieType {
    ZombieInvalid = -1,
    ZombieNormal = 0,
    ZombieFlag = 1,
    ZombieTrafficCone = 2,
    ZombiePolevaulter = 3,
    ZombiePail = 4,
    ZombieNewspaper = 5,
    ZombieDoor = 6,
    ZombieFootball = 7,
    ZombieDancer = 8,
    ZombieBackupDancer = 9,
    ZombieDuckyTube = 10,
    ZombieSnorkel = 11,
    ZombieZamboni = 12,
    ZombieBobsled = 13,
    ZombieDolphinRider = 14,
    ZombieJackInTheBox = 15,
    ZombieBalloon = 16,
    ZombieDigger = 17,
    ZombiePogo = 18,
    ZombieYeti = 19,
    ZombieBungee = 20,
    ZombieLadder = 21,
    ZombieCatapult = 22,
    ZombieGargantuar = 23,
    ZombieImp = 24,
    ZombieBoss = 25,
    ZombiePeaHead = 26,
    ZombieWallnutHead = 27,
    ZombieJalapenoHead = 28,
    ZombieGatlingHead = 29,
    ZombieSquashHead = 30,
    ZombieTallnutHead = 31,
    ZombieRedeyeGargantuar = 32,
    ZombieCachedPolevaulterWithPole = 34,
}

impl ZombieType {
    /// ref: NUM_ZOMBIE_TYPES
    pub const NUM_ZOMBIE_TYPES: i32 = 33;
    /// ref: NUM_CACHED_ZOMBIE_TYPES
    pub const NUM_CACHED_ZOMBIE_TYPES: i32 = 35;

    /// All real variants (NUM_ sentinels excluded).
    pub const ALL: [ZombieType; 35] = [
        ZombieType::ZombieInvalid,
        ZombieType::ZombieNormal,
        ZombieType::ZombieFlag,
        ZombieType::ZombieTrafficCone,
        ZombieType::ZombiePolevaulter,
        ZombieType::ZombiePail,
        ZombieType::ZombieNewspaper,
        ZombieType::ZombieDoor,
        ZombieType::ZombieFootball,
        ZombieType::ZombieDancer,
        ZombieType::ZombieBackupDancer,
        ZombieType::ZombieDuckyTube,
        ZombieType::ZombieSnorkel,
        ZombieType::ZombieZamboni,
        ZombieType::ZombieBobsled,
        ZombieType::ZombieDolphinRider,
        ZombieType::ZombieJackInTheBox,
        ZombieType::ZombieBalloon,
        ZombieType::ZombieDigger,
        ZombieType::ZombiePogo,
        ZombieType::ZombieYeti,
        ZombieType::ZombieBungee,
        ZombieType::ZombieLadder,
        ZombieType::ZombieCatapult,
        ZombieType::ZombieGargantuar,
        ZombieType::ZombieImp,
        ZombieType::ZombieBoss,
        ZombieType::ZombiePeaHead,
        ZombieType::ZombieWallnutHead,
        ZombieType::ZombieJalapenoHead,
        ZombieType::ZombieGatlingHead,
        ZombieType::ZombieSquashHead,
        ZombieType::ZombieTallnutHead,
        ZombieType::ZombieRedeyeGargantuar,
        ZombieType::ZombieCachedPolevaulterWithPole,
    ];
}

impl TryFrom<i32> for ZombieType {
    type Error = i32;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            -1 => Ok(ZombieType::ZombieInvalid),
            0 => Ok(ZombieType::ZombieNormal),
            1 => Ok(ZombieType::ZombieFlag),
            2 => Ok(ZombieType::ZombieTrafficCone),
            3 => Ok(ZombieType::ZombiePolevaulter),
            4 => Ok(ZombieType::ZombiePail),
            5 => Ok(ZombieType::ZombieNewspaper),
            6 => Ok(ZombieType::ZombieDoor),
            7 => Ok(ZombieType::ZombieFootball),
            8 => Ok(ZombieType::ZombieDancer),
            9 => Ok(ZombieType::ZombieBackupDancer),
            10 => Ok(ZombieType::ZombieDuckyTube),
            11 => Ok(ZombieType::ZombieSnorkel),
            12 => Ok(ZombieType::ZombieZamboni),
            13 => Ok(ZombieType::ZombieBobsled),
            14 => Ok(ZombieType::ZombieDolphinRider),
            15 => Ok(ZombieType::ZombieJackInTheBox),
            16 => Ok(ZombieType::ZombieBalloon),
            17 => Ok(ZombieType::ZombieDigger),
            18 => Ok(ZombieType::ZombiePogo),
            19 => Ok(ZombieType::ZombieYeti),
            20 => Ok(ZombieType::ZombieBungee),
            21 => Ok(ZombieType::ZombieLadder),
            22 => Ok(ZombieType::ZombieCatapult),
            23 => Ok(ZombieType::ZombieGargantuar),
            24 => Ok(ZombieType::ZombieImp),
            25 => Ok(ZombieType::ZombieBoss),
            26 => Ok(ZombieType::ZombiePeaHead),
            27 => Ok(ZombieType::ZombieWallnutHead),
            28 => Ok(ZombieType::ZombieJalapenoHead),
            29 => Ok(ZombieType::ZombieGatlingHead),
            30 => Ok(ZombieType::ZombieSquashHead),
            31 => Ok(ZombieType::ZombieTallnutHead),
            32 => Ok(ZombieType::ZombieRedeyeGargantuar),
            34 => Ok(ZombieType::ZombieCachedPolevaulterWithPole),
            _ => Err(value),
        }
    }
}

/// ref: enum AttachmentID
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(i32)]
pub enum AttachmentID {
    AttachmentidNull = 0,
}

impl AttachmentID {
    /// All real variants (NUM_ sentinels excluded).
    pub const ALL: [AttachmentID; 1] = [AttachmentID::AttachmentidNull];
}

impl TryFrom<i32> for AttachmentID {
    type Error = i32;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(AttachmentID::AttachmentidNull),
            _ => Err(value),
        }
    }
}

/// Give the save-game layer a uniform way to carry an enum through a
/// `SyncEnum32` field (SaveGame.cpp:548-556) without a per-enum adapter.
/// Only the enums that actually appear in a serialized record are listed;
/// adding one is a one-line change.
macro_rules! enum_value {
    ($($ty:ty),* $(,)?) => {
        $(
            impl crate::save::player::EnumValue for $ty {
                fn to_i32(self) -> i32 {
                    self as i32
                }

                fn from_i32(value: i32) -> Result<Self, i32> {
                    <$ty>::try_from(value)
                }
            }
        )*
    };
}

enum_value!(
    AdviceType,
    BackgroundType,
    BoardResult,
    DebugTextMode,
    DrawVariation,
    GardenType,
    GridSquareType,
    HelmType,
    PlantRowType,
    PottedPlantAge,
    PottedPlantNeed,
    SeedType,
    ShieldType,
    TutorialState,
    ZombieHeight,
    ZombiePhase,
    ZombieType,
);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seed_type_discriminants_match_cpp() {
        // ref: ConstEnums.h SeedType
        assert_eq!(SeedType::SeedPeashooter as i32, 0);
        assert_eq!(SeedType::SeedSunflower as i32, 1);
        assert_eq!(SeedType::SeedCherrybomb as i32, 2);
        assert_eq!(SeedType::SeedExplodeONut as i32, 49);
        assert_eq!(SeedType::NUM_SEEDS_IN_CHOOSER, 49);
        assert_eq!(SeedType::SeedNone as i32, -1);
    }

    #[test]
    fn zombie_type_spots() {
        // regular zombie + flag zombie sanity
        let _ = ZombieType::ALL.len();
        assert_eq!(ZombieType::ALL.len(), 35);
    }

    #[test]
    fn try_from_roundtrip() {
        for s in SeedType::ALL {
            assert_eq!(SeedType::try_from(s as i32), Ok(s));
        }
        for z in ZombieType::ALL {
            assert_eq!(ZombieType::try_from(z as i32), Ok(z));
        }
        // invalid values error out
        assert!(SeedType::try_from(9999).is_err());
        assert!(ZombieType::try_from(-5).is_err());
    }

    #[test]
    fn game_mode_and_scene_spots() {
        // GameScenes: 1..5 main scenes + NUM
        assert_eq!(GameScenes::ALL.len(), 8);
        // ReanimLoopType intentionally lives in pvz-reanim
    }
}
