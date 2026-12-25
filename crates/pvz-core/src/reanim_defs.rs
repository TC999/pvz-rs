//! The reanimation registry: which `.reanim` file backs each
//! `ReanimationType`, and the plant/zombie/coin/mower type -> reanimation
//! mapping the board draw path needs.
//!
//! Clean-room transcription of:
//! - `enum ReanimationType` (ConstEnums.h:818-965) — the discriminant order is
//!   part of the data files' contract, so it is reproduced verbatim,
//! - `gReanimDefs` (Reanimator.cpp:45-190) — type -> pak path + param flags,
//! - `gPlantDefs[i].mReanimationType` (Plant.cpp:48-102),
//! - `gZombieDefs[i].mReanimationType` (Zombie.cpp:80-113),
//! - the coin/mower/projectile reanimation picks in Coin.cpp:78-121,
//!   LawnMower.cpp:50-60 and Projectile.cpp.
//!
//! Nothing here touches the pak: the asset layer resolves a path on demand.

use crate::enums::{CoinType, GridItemType, LawnMowerType, ProjectileType, SeedType, ZombieType};

/// ref: enum ReanimationType (ConstEnums.h:818-965). The values are the index
/// into `gReanimDefs`; `NUM_REANIMS` = 144.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(i32)]
pub enum ReanimationType {
    ReanimNone = -1,
    ReanimLoadbarSprout = 0,
    ReanimLoadbarZombiehead = 1,
    ReanimSodroll = 2,
    ReanimFinalWave = 3,
    ReanimPeashooter = 4,
    ReanimWallnut = 5,
    ReanimLilypad = 6,
    ReanimSunflower = 7,
    ReanimLawnmower = 8,
    ReanimReadysetplant = 9,
    ReanimCherrybomb = 10,
    ReanimSquash = 11,
    ReanimDoomshroom = 12,
    ReanimSnowpea = 13,
    ReanimRepeater = 14,
    ReanimSunshroom = 15,
    ReanimTallnut = 16,
    ReanimFumeshroom = 17,
    ReanimPuffshroom = 18,
    ReanimHypnoshroom = 19,
    ReanimChomper = 20,
    ReanimZombie = 21,
    ReanimSun = 22,
    ReanimPotatomine = 23,
    ReanimSpikeweed = 24,
    ReanimSpikerock = 25,
    ReanimThreepeater = 26,
    ReanimMarigold = 27,
    ReanimIceshroom = 28,
    ReanimZombieFootball = 29,
    ReanimZombieNewspaper = 30,
    ReanimZombieZamboni = 31,
    ReanimSplash = 32,
    ReanimJalapeno = 33,
    ReanimJalapenoFire = 34,
    ReanimCoinSilver = 35,
    ReanimZombieCharred = 36,
    ReanimZombieCharredImp = 37,
    ReanimZombieCharredDigger = 38,
    ReanimZombieCharredZamboni = 39,
    ReanimZombieCharredCatapult = 40,
    ReanimZombieCharredGargantuar = 41,
    ReanimScrareyshroom = 42,
    ReanimPumpkin = 43,
    ReanimPlantern = 44,
    ReanimTorchwood = 45,
    ReanimSplitpea = 46,
    ReanimSeashroom = 47,
    ReanimBlover = 48,
    ReanimFlowerPot = 49,
    ReanimCactus = 50,
    ReanimDancer = 51,
    ReanimTanglekelp = 52,
    ReanimStarfruit = 53,
    ReanimPolevaulter = 54,
    ReanimBalloon = 55,
    ReanimGargantuar = 56,
    ReanimImp = 57,
    ReanimDigger = 58,
    ReanimDiggerDirt = 59,
    ReanimZombieDolphinrider = 60,
    ReanimPogo = 61,
    ReanimBackupDancer = 62,
    ReanimBobsled = 63,
    ReanimJackinthebox = 64,
    ReanimSnorkel = 65,
    ReanimBungee = 66,
    ReanimCatapult = 67,
    ReanimLadder = 68,
    ReanimPuff = 69,
    ReanimSleeping = 70,
    ReanimGraveBuster = 71,
    ReanimZombiesWon = 72,
    ReanimMagnetshroom = 73,
    ReanimBoss = 74,
    ReanimCabbagepult = 75,
    ReanimKernelpult = 76,
    ReanimMelonpult = 77,
    ReanimCoffeebean = 78,
    ReanimUmbrellaleaf = 79,
    ReanimGatlingpea = 80,
    ReanimCattail = 81,
    ReanimGloomshroom = 82,
    ReanimBossIceball = 83,
    ReanimBossFireball = 84,
    ReanimCobcannon = 85,
    ReanimGarlic = 86,
    ReanimGoldMagnet = 87,
    ReanimWinterMelon = 88,
    ReanimTwinSunflower = 89,
    ReanimPoolCleaner = 90,
    ReanimRoofCleaner = 91,
    ReanimFirePea = 92,
    ReanimImitater = 93,
    ReanimYeti = 94,
    ReanimBossDriver = 95,
    ReanimLawnMoweredZombie = 96,
    ReanimCrazyDave = 97,
    ReanimTextFadeOn = 98,
    ReanimHammer = 99,
    ReanimSlotMachineHandle = 100,
    ReanimCreditsFootball = 101,
    ReanimCreditsJackbox = 102,
    ReanimSelectorScreen = 103,
    ReanimPortalCircle = 104,
    ReanimPortalSquare = 105,
    ReanimZengardenSprout = 106,
    ReanimZengardenWateringcan = 107,
    ReanimZengardenFertilizer = 108,
    ReanimZengardenBugspray = 109,
    ReanimZengardenPhonograph = 110,
    ReanimDiamond = 111,
    ReanimZombieHand = 112,
    ReanimStinky = 113,
    ReanimRake = 114,
    ReanimRainCircle = 115,
    ReanimRainSplash = 116,
    ReanimZombieSurprise = 117,
    ReanimCoinGold = 118,
    ReanimTreeofwisdom = 119,
    ReanimTreeofwisdomClouds = 120,
    ReanimTreeofwisdomTreefood = 121,
    ReanimCreditsMain = 122,
    ReanimCreditsMain2 = 123,
    ReanimCreditsMain3 = 124,
    ReanimZombieCreditsDance = 125,
    ReanimCreditsStage = 126,
    ReanimCreditsBigbrain = 127,
    ReanimCreditsFlowerPetals = 128,
    ReanimCreditsInfantry = 129,
    ReanimCreditsThroat = 130,
    ReanimCreditsCrazydave = 131,
    ReanimCreditsBossdance = 132,
    ReanimZombieCreditsScreenDoor = 133,
    ReanimZombieCreditsConehead = 134,
    ReanimCreditsZombiearmy1 = 135,
    ReanimCreditsZombiearmy2 = 136,
    ReanimCreditsTombstones = 137,
    ReanimCreditsSolarpower = 138,
    ReanimCreditsAnyhour = 139,
    ReanimCreditsWearetheundead = 140,
    ReanimCreditsDiscolights = 141,
    ReanimFlag = 142,
    ReanimZombatarHead = 143,
}

impl ReanimationType {
    /// ref: NUM_REANIMS
    pub const NUM_REANIMS: i32 = 144;
}

/// ref: struct ReanimatorDefinition (Reanimator.cpp:40-44)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReanimDef {
    pub reanim_type: ReanimationType,
    /// the pak path, already in the pak's lower-case-with-extension form
    pub file_name: &'static str,
    /// ref: mReanimParamFlags — 1 = draws through the param track, 3 = full
    /// screen (the value feeds `Reanimation::mReanimParamFlags`)
    pub param_flags: i32,
}

/// ref: gReanimDefs (Reanimator.cpp:45-190), indexed by ReanimationType.
pub const REANIM_DEFS: [ReanimDef; 144] = [
    ReanimDef {
        reanim_type: ReanimationType::ReanimLoadbarSprout,
        file_name: "reanim/LoadBar_sprout.reanim",
        param_flags: 1,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimLoadbarZombiehead,
        file_name: "reanim/LoadBar_Zombiehead.reanim",
        param_flags: 1,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimSodroll,
        file_name: "reanim/SodRoll.reanim",
        param_flags: 0,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimFinalWave,
        file_name: "reanim/FinalWave.reanim",
        param_flags: 1,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimPeashooter,
        file_name: "reanim/PeaShooterSingle.reanim",
        param_flags: 0,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimWallnut,
        file_name: "reanim/Wallnut.reanim",
        param_flags: 0,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimLilypad,
        file_name: "reanim/Lilypad.reanim",
        param_flags: 0,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimSunflower,
        file_name: "reanim/SunFlower.reanim",
        param_flags: 0,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimLawnmower,
        file_name: "reanim/LawnMower.reanim",
        param_flags: 0,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimReadysetplant,
        file_name: "reanim/StartReadySetPlant.reanim",
        param_flags: 1,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimCherrybomb,
        file_name: "reanim/CherryBomb.reanim",
        param_flags: 0,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimSquash,
        file_name: "reanim/Squash.reanim",
        param_flags: 0,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimDoomshroom,
        file_name: "reanim/DoomShroom.reanim",
        param_flags: 0,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimSnowpea,
        file_name: "reanim/SnowPea.reanim",
        param_flags: 0,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimRepeater,
        file_name: "reanim/PeaShooter.reanim",
        param_flags: 0,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimSunshroom,
        file_name: "reanim/SunShroom.reanim",
        param_flags: 0,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimTallnut,
        file_name: "reanim/Tallnut.reanim",
        param_flags: 0,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimFumeshroom,
        file_name: "reanim/Fumeshroom.reanim",
        param_flags: 0,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimPuffshroom,
        file_name: "reanim/Puffshroom.reanim",
        param_flags: 0,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimHypnoshroom,
        file_name: "reanim/Hypnoshroom.reanim",
        param_flags: 0,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimChomper,
        file_name: "reanim/Chomper.reanim",
        param_flags: 0,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimZombie,
        file_name: "reanim/Zombie.reanim",
        param_flags: 0,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimSun,
        file_name: "reanim/Sun.reanim",
        param_flags: 0,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimPotatomine,
        file_name: "reanim/PotatoMine.reanim",
        param_flags: 0,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimSpikeweed,
        file_name: "reanim/Caltrop.reanim",
        param_flags: 0,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimSpikerock,
        file_name: "reanim/SpikeRock.reanim",
        param_flags: 0,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimThreepeater,
        file_name: "reanim/ThreePeater.reanim",
        param_flags: 0,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimMarigold,
        file_name: "reanim/Marigold.reanim",
        param_flags: 0,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimIceshroom,
        file_name: "reanim/IceShroom.reanim",
        param_flags: 0,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimZombieFootball,
        file_name: "reanim/Zombie_football.reanim",
        param_flags: 0,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimZombieNewspaper,
        file_name: "reanim/Zombie_paper.reanim",
        param_flags: 0,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimZombieZamboni,
        file_name: "reanim/Zombie_zamboni.reanim",
        param_flags: 0,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimSplash,
        file_name: "reanim/splash.reanim",
        param_flags: 0,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimJalapeno,
        file_name: "reanim/Jalapeno.reanim",
        param_flags: 0,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimJalapenoFire,
        file_name: "reanim/fire.reanim",
        param_flags: 0,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimCoinSilver,
        file_name: "reanim/Coin_silver.reanim",
        param_flags: 0,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimZombieCharred,
        file_name: "reanim/Zombie_charred.reanim",
        param_flags: 0,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimZombieCharredImp,
        file_name: "reanim/Zombie_charred_imp.reanim",
        param_flags: 0,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimZombieCharredDigger,
        file_name: "reanim/Zombie_charred_digger.reanim",
        param_flags: 0,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimZombieCharredZamboni,
        file_name: "reanim/Zombie_charred_zamboni.reanim",
        param_flags: 0,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimZombieCharredCatapult,
        file_name: "reanim/Zombie_charred_catapult.reanim",
        param_flags: 0,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimZombieCharredGargantuar,
        file_name: "reanim/Zombie_charred_gargantuar.reanim",
        param_flags: 0,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimScrareyshroom,
        file_name: "reanim/ScaredyShroom.reanim",
        param_flags: 0,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimPumpkin,
        file_name: "reanim/Pumpkin.reanim",
        param_flags: 0,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimPlantern,
        file_name: "reanim/Plantern.reanim",
        param_flags: 0,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimTorchwood,
        file_name: "reanim/Torchwood.reanim",
        param_flags: 0,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimSplitpea,
        file_name: "reanim/SplitPea.reanim",
        param_flags: 0,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimSeashroom,
        file_name: "reanim/SeaShroom.reanim",
        param_flags: 0,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimBlover,
        file_name: "reanim/Blover.reanim",
        param_flags: 0,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimFlowerPot,
        file_name: "reanim/Pot.reanim",
        param_flags: 0,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimCactus,
        file_name: "reanim/Cactus.reanim",
        param_flags: 0,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimDancer,
        file_name: "reanim/Zombie_disco.reanim",
        param_flags: 0,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimTanglekelp,
        file_name: "reanim/Tanglekelp.reanim",
        param_flags: 0,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimStarfruit,
        file_name: "reanim/Starfruit.reanim",
        param_flags: 0,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimPolevaulter,
        file_name: "reanim/Zombie_polevaulter.reanim",
        param_flags: 0,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimBalloon,
        file_name: "reanim/Zombie_balloon.reanim",
        param_flags: 0,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimGargantuar,
        file_name: "reanim/Zombie_gargantuar.reanim",
        param_flags: 0,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimImp,
        file_name: "reanim/Zombie_imp.reanim",
        param_flags: 0,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimDigger,
        file_name: "reanim/Zombie_digger.reanim",
        param_flags: 0,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimDiggerDirt,
        file_name: "reanim/Digger_rising_dirt.reanim",
        param_flags: 0,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimZombieDolphinrider,
        file_name: "reanim/Zombie_dolphinrider.reanim",
        param_flags: 0,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimPogo,
        file_name: "reanim/Zombie_pogo.reanim",
        param_flags: 0,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimBackupDancer,
        file_name: "reanim/Zombie_backup.reanim",
        param_flags: 0,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimBobsled,
        file_name: "reanim/Zombie_bobsled.reanim",
        param_flags: 0,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimJackinthebox,
        file_name: "reanim/Zombie_jackbox.reanim",
        param_flags: 0,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimSnorkel,
        file_name: "reanim/Zombie_snorkle.reanim",
        param_flags: 0,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimBungee,
        file_name: "reanim/Zombie_bungi.reanim",
        param_flags: 0,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimCatapult,
        file_name: "reanim/Zombie_catapult.reanim",
        param_flags: 0,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimLadder,
        file_name: "reanim/Zombie_ladder.reanim",
        param_flags: 0,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimPuff,
        file_name: "reanim/Puff.reanim",
        param_flags: 0,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimSleeping,
        file_name: "reanim/Z.reanim",
        param_flags: 0,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimGraveBuster,
        file_name: "reanim/Gravebuster.reanim",
        param_flags: 0,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimZombiesWon,
        file_name: "reanim/ZombiesWon.reanim",
        param_flags: 1,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimMagnetshroom,
        file_name: "reanim/Magnetshroom.reanim",
        param_flags: 0,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimBoss,
        file_name: "reanim/Zombie_boss.reanim",
        param_flags: 0,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimCabbagepult,
        file_name: "reanim/Cabbagepult.reanim",
        param_flags: 0,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimKernelpult,
        file_name: "reanim/Cornpult.reanim",
        param_flags: 0,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimMelonpult,
        file_name: "reanim/Melonpult.reanim",
        param_flags: 0,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimCoffeebean,
        file_name: "reanim/Coffeebean.reanim",
        param_flags: 1,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimUmbrellaleaf,
        file_name: "reanim/Umbrellaleaf.reanim",
        param_flags: 0,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimGatlingpea,
        file_name: "reanim/GatlingPea.reanim",
        param_flags: 0,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimCattail,
        file_name: "reanim/Cattail.reanim",
        param_flags: 0,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimGloomshroom,
        file_name: "reanim/GloomShroom.reanim",
        param_flags: 0,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimBossIceball,
        file_name: "reanim/Zombie_boss_iceball.reanim",
        param_flags: 1,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimBossFireball,
        file_name: "reanim/Zombie_boss_fireball.reanim",
        param_flags: 1,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimCobcannon,
        file_name: "reanim/CobCannon.reanim",
        param_flags: 0,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimGarlic,
        file_name: "reanim/Garlic.reanim",
        param_flags: 0,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimGoldMagnet,
        file_name: "reanim/GoldMagnet.reanim",
        param_flags: 0,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimWinterMelon,
        file_name: "reanim/WinterMelon.reanim",
        param_flags: 0,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimTwinSunflower,
        file_name: "reanim/TwinSunflower.reanim",
        param_flags: 0,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimPoolCleaner,
        file_name: "reanim/PoolCleaner.reanim",
        param_flags: 0,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimRoofCleaner,
        file_name: "reanim/RoofCleaner.reanim",
        param_flags: 0,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimFirePea,
        file_name: "reanim/FirePea.reanim",
        param_flags: 0,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimImitater,
        file_name: "reanim/Imitater.reanim",
        param_flags: 0,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimYeti,
        file_name: "reanim/Zombie_yeti.reanim",
        param_flags: 0,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimBossDriver,
        file_name: "reanim/Zombie_Boss_driver.reanim",
        param_flags: 0,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimLawnMoweredZombie,
        file_name: "reanim/LawnMoweredZombie.reanim",
        param_flags: 0,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimCrazyDave,
        file_name: "reanim/CrazyDave.reanim",
        param_flags: 1,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimTextFadeOn,
        file_name: "reanim/TextFadeOn.reanim",
        param_flags: 0,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimHammer,
        file_name: "reanim/Hammer.reanim",
        param_flags: 0,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimSlotMachineHandle,
        file_name: "reanim/SlotMachine.reanim",
        param_flags: 0,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimCreditsFootball,
        file_name: "reanim/Credits_Football.reanim",
        param_flags: 1,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimCreditsJackbox,
        file_name: "reanim/Credits_Jackbox.reanim",
        param_flags: 1,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimSelectorScreen,
        file_name: "reanim/SelectorScreen.reanim",
        param_flags: 3,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimPortalCircle,
        file_name: "reanim/Portal_Circle.reanim",
        param_flags: 0,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimPortalSquare,
        file_name: "reanim/Portal_Square.reanim",
        param_flags: 0,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimZengardenSprout,
        file_name: "reanim/ZenGarden_sprout.reanim",
        param_flags: 0,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimZengardenWateringcan,
        file_name: "reanim/ZenGarden_wateringcan.reanim",
        param_flags: 1,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimZengardenFertilizer,
        file_name: "reanim/ZenGarden_fertilizer.reanim",
        param_flags: 1,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimZengardenBugspray,
        file_name: "reanim/ZenGarden_bugspray.reanim",
        param_flags: 1,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimZengardenPhonograph,
        file_name: "reanim/ZenGarden_phonograph.reanim",
        param_flags: 1,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimDiamond,
        file_name: "reanim/Diamond.reanim",
        param_flags: 0,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimZombieHand,
        file_name: "reanim/Zombie_hand.reanim",
        param_flags: 1,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimStinky,
        file_name: "reanim/Stinky.reanim",
        param_flags: 0,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimRake,
        file_name: "reanim/Rake.reanim",
        param_flags: 0,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimRainCircle,
        file_name: "reanim/Rain_circle.reanim",
        param_flags: 0,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimRainSplash,
        file_name: "reanim/Rain_splash.reanim",
        param_flags: 0,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimZombieSurprise,
        file_name: "reanim/Zombie_surprise.reanim",
        param_flags: 0,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimCoinGold,
        file_name: "reanim/Coin_gold.reanim",
        param_flags: 0,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimTreeofwisdom,
        file_name: "reanim/TreeOfWisdom.reanim",
        param_flags: 1,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimTreeofwisdomClouds,
        file_name: "reanim/TreeOfWisdomClouds.reanim",
        param_flags: 1,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimTreeofwisdomTreefood,
        file_name: "reanim/TreeFood.reanim",
        param_flags: 1,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimCreditsMain,
        file_name: "reanim/Credits_Main.reanim",
        param_flags: 3,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimCreditsMain2,
        file_name: "reanim/Credits_Main2.reanim",
        param_flags: 3,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimCreditsMain3,
        file_name: "reanim/Credits_Main3.reanim",
        param_flags: 3,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimZombieCreditsDance,
        file_name: "reanim/Zombie_credits_dance.reanim",
        param_flags: 0,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimCreditsStage,
        file_name: "reanim/Credits_stage.reanim",
        param_flags: 1,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimCreditsBigbrain,
        file_name: "reanim/Credits_BigBrain.reanim",
        param_flags: 1,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimCreditsFlowerPetals,
        file_name: "reanim/Credits_Flower_petals.reanim",
        param_flags: 1,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimCreditsInfantry,
        file_name: "reanim/Credits_Infantry.reanim",
        param_flags: 1,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimCreditsThroat,
        file_name: "reanim/Credits_Throat.reanim",
        param_flags: 1,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimCreditsCrazydave,
        file_name: "reanim/Credits_CrazyDave.reanim",
        param_flags: 1,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimCreditsBossdance,
        file_name: "reanim/Credits_Bossdance.reanim",
        param_flags: 1,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimZombieCreditsScreenDoor,
        file_name: "reanim/Zombie_Credits_Screendoor.reanim",
        param_flags: 1,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimZombieCreditsConehead,
        file_name: "reanim/Zombie_Credits_Conehead.reanim",
        param_flags: 1,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimCreditsZombiearmy1,
        file_name: "reanim/Credits_ZombieArmy1.reanim",
        param_flags: 1,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimCreditsZombiearmy2,
        file_name: "reanim/Credits_ZombieArmy2.reanim",
        param_flags: 1,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimCreditsTombstones,
        file_name: "reanim/Credits_Tombstones.reanim",
        param_flags: 1,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimCreditsSolarpower,
        file_name: "reanim/Credits_SolarPower.reanim",
        param_flags: 1,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimCreditsAnyhour,
        file_name: "reanim/Credits_Anyhour.reanim",
        param_flags: 3,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimCreditsWearetheundead,
        file_name: "reanim/Credits_WeAreTheUndead.reanim",
        param_flags: 1,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimCreditsDiscolights,
        file_name: "reanim/Credits_DiscoLights.reanim",
        param_flags: 1,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimFlag,
        file_name: "reanim/Zombie_FlagPole.reanim",
        param_flags: 0,
    },
    ReanimDef {
        reanim_type: ReanimationType::ReanimZombatarHead,
        file_name: "reanim/zombatar_zombie_head.reanim",
        param_flags: 0,
    },
];

// =====================================================================
// Entity type -> reanimation
// =====================================================================

/// ref: gPlantDefs[i].mReanimationType (Plant.cpp:48-102)
///
/// `SEED_EXPLODE_O_NUT`/`SEED_GIANT_WALLNUT` reuse the Wallnut reanim and
/// `SEED_LEFTPEATER` the Repeater one, exactly as the C++ table does.
pub fn plant_reanim(seed: SeedType) -> ReanimationType {
    use SeedType::*;
    match seed {
        SeedPeashooter => ReanimationType::ReanimPeashooter,
        SeedSunflower => ReanimationType::ReanimSunflower,
        SeedCherrybomb => ReanimationType::ReanimCherrybomb,
        SeedWallnut | SeedExplodeONut | SeedGiantWallnut => ReanimationType::ReanimWallnut,
        SeedPotatomine => ReanimationType::ReanimPotatomine,
        SeedSnowpea => ReanimationType::ReanimSnowpea,
        SeedChomper => ReanimationType::ReanimChomper,
        SeedRepeater | SeedLeftpeater => ReanimationType::ReanimRepeater,
        SeedPuffshroom => ReanimationType::ReanimPuffshroom,
        SeedSunshroom => ReanimationType::ReanimSunshroom,
        SeedFumeshroom => ReanimationType::ReanimFumeshroom,
        SeedGravebuster => ReanimationType::ReanimGraveBuster,
        SeedHypnoshroom => ReanimationType::ReanimHypnoshroom,
        SeedScaredyshroom => ReanimationType::ReanimScrareyshroom,
        SeedIceshroom => ReanimationType::ReanimIceshroom,
        SeedDoomshroom => ReanimationType::ReanimDoomshroom,
        SeedLilypad => ReanimationType::ReanimLilypad,
        SeedSquash => ReanimationType::ReanimSquash,
        SeedThreepeater => ReanimationType::ReanimThreepeater,
        SeedTanglekelp => ReanimationType::ReanimTanglekelp,
        SeedJalapeno => ReanimationType::ReanimJalapeno,
        SeedSpikeweed => ReanimationType::ReanimSpikeweed,
        SeedTorchwood => ReanimationType::ReanimTorchwood,
        SeedTallnut => ReanimationType::ReanimTallnut,
        SeedSeashroom => ReanimationType::ReanimSeashroom,
        SeedPlantern => ReanimationType::ReanimPlantern,
        SeedCactus => ReanimationType::ReanimCactus,
        SeedBlover => ReanimationType::ReanimBlover,
        SeedSplitpea => ReanimationType::ReanimSplitpea,
        SeedStarfruit => ReanimationType::ReanimStarfruit,
        SeedPumpkinshell => ReanimationType::ReanimPumpkin,
        SeedMagnetshroom => ReanimationType::ReanimMagnetshroom,
        SeedCabbagepult => ReanimationType::ReanimCabbagepult,
        SeedFlowerpot => ReanimationType::ReanimFlowerPot,
        SeedKernelpult => ReanimationType::ReanimKernelpult,
        SeedInstantCoffee => ReanimationType::ReanimCoffeebean,
        SeedGarlic => ReanimationType::ReanimGarlic,
        SeedUmbrella => ReanimationType::ReanimUmbrellaleaf,
        SeedMarigold => ReanimationType::ReanimMarigold,
        SeedMelonpult => ReanimationType::ReanimMelonpult,
        SeedGatlingpea => ReanimationType::ReanimGatlingpea,
        SeedTwinsunflower => ReanimationType::ReanimTwinSunflower,
        SeedGloomshroom => ReanimationType::ReanimGloomshroom,
        SeedCattail => ReanimationType::ReanimCattail,
        SeedWintermelon => ReanimationType::ReanimWinterMelon,
        SeedGoldMagnet => ReanimationType::ReanimGoldMagnet,
        SeedSpikerock => ReanimationType::ReanimSpikerock,
        SeedCobcannon => ReanimationType::ReanimCobcannon,
        SeedImitater => ReanimationType::ReanimImitater,
        SeedSprout => ReanimationType::ReanimZengardenSprout,
        // the slot-machine / zombiquarium / beghouled pseudo-seeds draw their
        // own packet art and never reach the board as a plant
        _ => ReanimationType::ReanimNone,
    }
}

/// ref: gZombieDefs[i].mReanimationType (Zombie.cpp:80-113)
///
/// The helmet/head-only i-zombie variants all reuse `REANIM_ZOMBIE`; the
/// red-eye gargantuar reuses `REANIM_GARGANTUAR`.
pub fn zombie_reanim(zombie: ZombieType) -> ReanimationType {
    use ZombieType::*;
    match zombie {
        ZombieNormal | ZombieFlag | ZombieTrafficCone | ZombiePail | ZombieDoor
        | ZombieDuckyTube | ZombiePeaHead | ZombieWallnutHead | ZombieJalapenoHead
        | ZombieGatlingHead | ZombieSquashHead | ZombieTallnutHead => ReanimationType::ReanimZombie,
        ZombiePolevaulter => ReanimationType::ReanimPolevaulter,
        ZombieNewspaper => ReanimationType::ReanimZombieNewspaper,
        ZombieFootball => ReanimationType::ReanimZombieFootball,
        ZombieDancer => ReanimationType::ReanimDancer,
        ZombieBackupDancer => ReanimationType::ReanimBackupDancer,
        ZombieSnorkel => ReanimationType::ReanimSnorkel,
        ZombieZamboni => ReanimationType::ReanimZombieZamboni,
        ZombieBobsled => ReanimationType::ReanimBobsled,
        ZombieDolphinRider => ReanimationType::ReanimZombieDolphinrider,
        ZombieJackInTheBox => ReanimationType::ReanimJackinthebox,
        ZombieBalloon => ReanimationType::ReanimBalloon,
        ZombieDigger => ReanimationType::ReanimDigger,
        ZombiePogo => ReanimationType::ReanimPogo,
        ZombieYeti => ReanimationType::ReanimYeti,
        ZombieBungee => ReanimationType::ReanimBungee,
        ZombieLadder => ReanimationType::ReanimLadder,
        ZombieCatapult => ReanimationType::ReanimCatapult,
        ZombieGargantuar | ZombieRedeyeGargantuar => ReanimationType::ReanimGargantuar,
        ZombieImp => ReanimationType::ReanimImp,
        ZombieBoss => ReanimationType::ReanimBoss,
        ZombieCachedPolevaulterWithPole => ReanimationType::ReanimPolevaulter,
        ZombieInvalid => ReanimationType::ReanimNone,
    }
}

/// ref: CoinInitialize's reanimation pick (Coin.cpp:78-121) — suns draw the
/// sun reanim, silver/gold the coin reanim, the diamond its own.
pub fn coin_reanim(coin: CoinType) -> ReanimationType {
    match coin {
        CoinType::CoinSun | CoinType::CoinSmallsun | CoinType::CoinLargesun => {
            ReanimationType::ReanimSun
        }
        CoinType::CoinSilver => ReanimationType::ReanimCoinSilver,
        CoinType::CoinGold => ReanimationType::ReanimCoinGold,
        CoinType::CoinDiamond => ReanimationType::ReanimDiamond,
        _ => ReanimationType::ReanimNone,
    }
}

/// ref: LawnMower::LawnMower (LawnMower.cpp:50-60) — the pool and roof mowers
/// are their own reanimations.
pub fn mower_reanim(mower: LawnMowerType) -> ReanimationType {
    match mower {
        LawnMowerType::LawnmowerRoof => ReanimationType::ReanimRoofCleaner,
        LawnMowerType::LawnmowerPool => ReanimationType::ReanimPoolCleaner,
        _ => ReanimationType::ReanimLawnmower,
    }
}

/// ref: Projectile::Draw — the cob cannon's projectile is drawn from its own
/// reanimation and the fireball only through the REANIM_FIRE_PEA attached by
/// `ConvertToFireball` (Projectile.cpp:1208, 1065-1070); every other
/// projectile is a plain image cel.
pub fn projectile_reanim(projectile: ProjectileType) -> ReanimationType {
    match projectile {
        ProjectileType::ProjectileCobbig => ReanimationType::ReanimCobcannon,
        ProjectileType::ProjectileFireball => ReanimationType::ReanimFirePea,
        _ => ReanimationType::ReanimNone,
    }
}

/// ref: GridItem's portal reanimations (GridItem.cpp:426-431)
pub fn grid_item_reanim(item: GridItemType) -> ReanimationType {
    match item {
        GridItemType::GriditemPortalCircle => ReanimationType::ReanimPortalCircle,
        GridItemType::GriditemPortalSquare => ReanimationType::ReanimPortalSquare,
        GridItemType::GriditemStinky => ReanimationType::ReanimStinky,
        GridItemType::GriditemRake => ReanimationType::ReanimRake,
        _ => ReanimationType::ReanimNone,
    }
}

/// The definition for one reanimation type, or `None` for `REANIM_NONE` and
/// anything past the table.
/// // ref: ReanimatorGetDefinitionFromType
pub fn reanim_def(t: ReanimationType) -> Option<&'static ReanimDef> {
    REANIM_DEFS.get(t as usize)
}

/// The pak path for one reanimation type.
pub fn reanim_file(t: ReanimationType) -> Option<&'static str> {
    reanim_def(t).map(|d| d.file_name)
}
