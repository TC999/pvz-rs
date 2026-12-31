//! The Zen Garden: plant care needs, growth, selling and Stinky the snail.
//!
//! Clean-room translation of src/Lawn/ZenGarden.{h,cpp} (2462 lines) in three
//! behaviour clusters (AGENTS.md 6):
//!
//! 1. **needs** -- the pure clock-driven decision table (get_plants_need)
//!    plus watering/fertilizing/feeding side effects,
//! 2. **inventory** -- the potted-plant list mutations (add/sell/move/
//!    wheelbarrow) against the profile's plant vec,
//! 3. **Stinky** -- the coin-collecting snail's goal picking and walk/sleep
//!    state machine over the GridItem record.
//!
//! The C++ reaches into mBoard/mApp everywhere; the reads funnel through the
//! ZenBoard trait and the writes through ZenView events, so the whole thing
//! runs headless against a scripted clock (the C++ wall-clock mNowTime/mNowTM
//! pair arrives as a ZenClock value the caller advances).
//!
//! Every method cites its C++ line range.

use crate::enums::{
    BackgroundType, ChallengeState, CoinType, DrawVariation, GameMode, GardenType, GridItemState,
    GridItemType, PottedPlantAge, PottedPlantNeed, SeedType, StoreItem,
};
use crate::plant_table::{is_aquatic, is_nocturnal};
use crate::rng::MTRand;
use crate::save::player::{PottedPlant, PURCHASE_COUNT_OFFSET};

/// ref: ZEN_MAX_GRIDSIZE_X/Y (ZenGarden.h:32-33) -- the main garden is 8x4.
pub const ZEN_MAX_GRIDSIZE_X: i32 = 8;
pub const ZEN_MAX_GRIDSIZE_Y: i32 = 4;

/// ref: STINKY_SLEEP_POS_Y (ZenGarden.cpp:44)
pub const STINKY_SLEEP_POS_Y: f32 = 461.0;

/// ref: the watering freshness windows (857-858) -- seconds; the C++ clocks
/// are wall seconds and the tutorial writes fake deltas (PlantWatered 652-657).
pub const WATER_FRESH_MAX: i64 = 15;
pub const WATER_FRESH_MIN: i64 = 3;
/// ref: WasPlantNeedFulfilledToday's hour window (777) and the fertilizer one (840)
pub const NEED_FULFILLED_WINDOW: i64 = 3600;
pub const FERTILIZED_WINDOW: i64 = 3600;
/// ref: PlantHighOnChocolate (2345) -- 5 minutes of doubled speed
pub const CHOCOLATE_WINDOW: i64 = 300;
/// ref: ShouldStinkyBeAwake (2362) -- the wake stamp buys 3 minutes
pub const STINKY_AWAKE_WINDOW: u32 = 180;
/// ref: the chocolate stock cap (318)
pub const CHOCOLATE_STOCK_MAX: u32 = PURCHASE_COUNT_OFFSET + 10;

/// ref: SpecialGridPlacement (ZenGarden.h:47-54)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpecialGridPlacement {
    pub pixel_x: i32,
    pub pixel_y: i32,
    pub grid_x: i32,
    pub grid_y: i32,
}

/// ref: gGreenhouseGridPlacement (ZenGarden.cpp:46-80) -- the main garden's
/// 8x4 grid in screen pixels (rows have perspective wobble).
pub const GREENHOUSE_GRID: [SpecialGridPlacement; 32] = [
    SpecialGridPlacement {
        pixel_x: 73,
        pixel_y: 73,
        grid_x: 0,
        grid_y: 0,
    },
    SpecialGridPlacement {
        pixel_x: 155,
        pixel_y: 71,
        grid_x: 1,
        grid_y: 0,
    },
    SpecialGridPlacement {
        pixel_x: 239,
        pixel_y: 68,
        grid_x: 2,
        grid_y: 0,
    },
    SpecialGridPlacement {
        pixel_x: 321,
        pixel_y: 73,
        grid_x: 3,
        grid_y: 0,
    },
    SpecialGridPlacement {
        pixel_x: 406,
        pixel_y: 71,
        grid_x: 4,
        grid_y: 0,
    },
    SpecialGridPlacement {
        pixel_x: 484,
        pixel_y: 67,
        grid_x: 5,
        grid_y: 0,
    },
    SpecialGridPlacement {
        pixel_x: 566,
        pixel_y: 70,
        grid_x: 6,
        grid_y: 0,
    },
    SpecialGridPlacement {
        pixel_x: 648,
        pixel_y: 72,
        grid_x: 7,
        grid_y: 0,
    },
    SpecialGridPlacement {
        pixel_x: 67,
        pixel_y: 168,
        grid_x: 0,
        grid_y: 1,
    },
    SpecialGridPlacement {
        pixel_x: 150,
        pixel_y: 165,
        grid_x: 1,
        grid_y: 1,
    },
    SpecialGridPlacement {
        pixel_x: 232,
        pixel_y: 170,
        grid_x: 2,
        grid_y: 1,
    },
    SpecialGridPlacement {
        pixel_x: 314,
        pixel_y: 175,
        grid_x: 3,
        grid_y: 1,
    },
    SpecialGridPlacement {
        pixel_x: 416,
        pixel_y: 173,
        grid_x: 4,
        grid_y: 1,
    },
    SpecialGridPlacement {
        pixel_x: 497,
        pixel_y: 170,
        grid_x: 5,
        grid_y: 1,
    },
    SpecialGridPlacement {
        pixel_x: 578,
        pixel_y: 164,
        grid_x: 6,
        grid_y: 1,
    },
    SpecialGridPlacement {
        pixel_x: 660,
        pixel_y: 168,
        grid_x: 7,
        grid_y: 1,
    },
    SpecialGridPlacement {
        pixel_x: 41,
        pixel_y: 268,
        grid_x: 0,
        grid_y: 2,
    },
    SpecialGridPlacement {
        pixel_x: 130,
        pixel_y: 266,
        grid_x: 1,
        grid_y: 2,
    },
    SpecialGridPlacement {
        pixel_x: 219,
        pixel_y: 260,
        grid_x: 2,
        grid_y: 2,
    },
    SpecialGridPlacement {
        pixel_x: 310,
        pixel_y: 266,
        grid_x: 3,
        grid_y: 2,
    },
    SpecialGridPlacement {
        pixel_x: 416,
        pixel_y: 267,
        grid_x: 4,
        grid_y: 2,
    },
    SpecialGridPlacement {
        pixel_x: 504,
        pixel_y: 261,
        grid_x: 5,
        grid_y: 2,
    },
    SpecialGridPlacement {
        pixel_x: 594,
        pixel_y: 265,
        grid_x: 6,
        grid_y: 2,
    },
    SpecialGridPlacement {
        pixel_x: 684,
        pixel_y: 269,
        grid_x: 7,
        grid_y: 2,
    },
    SpecialGridPlacement {
        pixel_x: 37,
        pixel_y: 371,
        grid_x: 0,
        grid_y: 3,
    },
    SpecialGridPlacement {
        pixel_x: 124,
        pixel_y: 369,
        grid_x: 1,
        grid_y: 3,
    },
    SpecialGridPlacement {
        pixel_x: 211,
        pixel_y: 368,
        grid_x: 2,
        grid_y: 3,
    },
    SpecialGridPlacement {
        pixel_x: 302,
        pixel_y: 369,
        grid_x: 3,
        grid_y: 3,
    },
    SpecialGridPlacement {
        pixel_x: 425,
        pixel_y: 375,
        grid_x: 4,
        grid_y: 3,
    },
    SpecialGridPlacement {
        pixel_x: 512,
        pixel_y: 368,
        grid_x: 5,
        grid_y: 3,
    },
    SpecialGridPlacement {
        pixel_x: 602,
        pixel_y: 365,
        grid_x: 6,
        grid_y: 3,
    },
    SpecialGridPlacement {
        pixel_x: 691,
        pixel_y: 368,
        grid_x: 7,
        grid_y: 3,
    },
];

/// ref: gMushroomGridPlacement (82-91) -- 8 free-form mushroom spots.
pub const MUSHROOM_GRID: [SpecialGridPlacement; 8] = [
    SpecialGridPlacement {
        pixel_x: 110,
        pixel_y: 441,
        grid_x: 0,
        grid_y: 0,
    },
    SpecialGridPlacement {
        pixel_x: 237,
        pixel_y: 360,
        grid_x: 1,
        grid_y: 0,
    },
    SpecialGridPlacement {
        pixel_x: 298,
        pixel_y: 458,
        grid_x: 2,
        grid_y: 0,
    },
    SpecialGridPlacement {
        pixel_x: 355,
        pixel_y: 296,
        grid_x: 3,
        grid_y: 0,
    },
    SpecialGridPlacement {
        pixel_x: 387,
        pixel_y: 203,
        grid_x: 4,
        grid_y: 0,
    },
    SpecialGridPlacement {
        pixel_x: 460,
        pixel_y: 385,
        grid_x: 5,
        grid_y: 0,
    },
    SpecialGridPlacement {
        pixel_x: 486,
        pixel_y: 478,
        grid_x: 6,
        grid_y: 0,
    },
    SpecialGridPlacement {
        pixel_x: 552,
        pixel_y: 283,
        grid_x: 7,
        grid_y: 0,
    },
];

/// ref: gAquariumGridPlacement (93-102) -- 8 free-form tank spots.
pub const AQUARIUM_GRID: [SpecialGridPlacement; 8] = [
    SpecialGridPlacement {
        pixel_x: 113,
        pixel_y: 185,
        grid_x: 0,
        grid_y: 0,
    },
    SpecialGridPlacement {
        pixel_x: 306,
        pixel_y: 120,
        grid_x: 1,
        grid_y: 0,
    },
    SpecialGridPlacement {
        pixel_x: 356,
        pixel_y: 270,
        grid_x: 2,
        grid_y: 0,
    },
    SpecialGridPlacement {
        pixel_x: 622,
        pixel_y: 120,
        grid_x: 3,
        grid_y: 0,
    },
    SpecialGridPlacement {
        pixel_x: 669,
        pixel_y: 270,
        grid_x: 4,
        grid_y: 0,
    },
    SpecialGridPlacement {
        pixel_x: 122,
        pixel_y: 355,
        grid_x: 5,
        grid_y: 0,
    },
    SpecialGridPlacement {
        pixel_x: 365,
        pixel_y: 458,
        grid_x: 6,
        grid_y: 0,
    },
    SpecialGridPlacement {
        pixel_x: 504,
        pixel_y: 417,
        grid_x: 7,
        grid_y: 0,
    },
];

/// ref: GetSpecialGridPlacements (1973-1989) -- the background picks the table.
pub fn special_grid_placements(background: BackgroundType) -> &'static [SpecialGridPlacement] {
    match background {
        BackgroundType::BackgroundMushroomGarden => &MUSHROOM_GRID,
        BackgroundType::BackgroundZombiquarium => &AQUARIUM_GRID,
        BackgroundType::BackgroundGreenhouse => &GREENHOUSE_GRID,
        // ref: 1987 PVZP_ASSERT(false) -- other backgrounds have no garden
        _ => &[],
    }
}

/// The broken-down wall clock the C++ caches per frame
/// (mNowTime + mNowTM; ZenGarden.cpp:109-110, 1751-1752). tm_year is
/// years-since-1900 and tm_yday 0-based, exactly as localtime fills them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ZenClock {
    pub now: i64,
    pub tm_year: i32,
    pub tm_yday: i32,
}

// =====================================================================
// Grid <-> pixel conversions
// =====================================================================

/// ref: PixelToGridX (1991-2001) -- the 80x85 hit box per placement.
pub fn pixel_to_grid_x(background: BackgroundType, x: i32, y: i32) -> i32 {
    for grid in special_grid_placements(background) {
        if x >= grid.pixel_x
            && x <= grid.pixel_x + 80
            && y >= grid.pixel_y
            && y <= grid.pixel_y + 85
        {
            return grid.grid_x;
        }
    }
    -1
}

/// ref: PixelToGridY (2003-2013)
pub fn pixel_to_grid_y(background: BackgroundType, x: i32, y: i32) -> i32 {
    for grid in special_grid_placements(background) {
        if x >= grid.pixel_x
            && x <= grid.pixel_x + 80
            && y >= grid.pixel_y
            && y <= grid.pixel_y + 85
        {
            return grid.grid_y;
        }
    }
    -1
}

/// ref: GridToPixelX (2015-2025)
pub fn grid_to_pixel_x(background: BackgroundType, grid_x: i32, grid_y: i32) -> i32 {
    for grid in special_grid_placements(background) {
        if grid_x == grid.grid_x && grid_y == grid.grid_y {
            return grid.pixel_x;
        }
    }
    -1
}

/// ref: GridToPixelY (2027-2037)
pub fn grid_to_pixel_y(background: BackgroundType, grid_x: i32, grid_y: i32) -> i32 {
    for grid in special_grid_placements(background) {
        if grid_x == grid.grid_x && grid_y == grid.grid_y {
            return grid.pixel_y;
        }
    }
    -1
}

// =====================================================================
// The need decision table
// =====================================================================

/// Clock + garden placement facts get_plants_need consults.
///
/// `crazy_dave_talking` is mApp->mCrazyDaveMessageIndex != -1 (357).
#[derive(Debug, Clone, Copy)]
pub struct NeedQuery<'a> {
    pub clock: ZenClock,
    pub garden_type: GardenType,
    /// the profile's potted plants (C++ mPlayerInfo->mPottedPlant[0..num])
    pub plants: &'a [PottedPlant],
}

/// ref: WasPlantNeedFulfilledToday (774-785) -- inside the hour window, or
/// the same calendar day (year/yday comparison).
pub fn was_plant_need_fulfilled_today(clock: ZenClock, plant: &PottedPlant) -> bool {
    if clock.now - plant.last_need_fulfilled_time < NEED_FULFILLED_WINDOW {
        return true;
    }
    // ref: 782-784 -- localtime day comparison
    day_le(plant.last_need_fulfilled_time, clock.now)
}

/// ref: PlantShouldRefreshNeed (787-798) -- past the hour window AND a
/// different calendar day than the last watering.
pub fn plant_should_refresh_need(clock: ZenClock, plant: &PottedPlant) -> bool {
    if clock.now - plant.last_watered_time < NEED_FULFILLED_WINDOW {
        return false;
    }
    day_after(plant.last_watered_time, clock.now)
}

/// ref: WasPlantFertilizedInLastHour (838-841)
pub fn was_plant_fertilized_in_last_hour(clock: ZenClock, plant: &PottedPlant) -> bool {
    clock.now - plant.last_fertilized_time < FERTILIZED_WINDOW
}

/// ref: PlantHighOnChocolate (2343-2346)
pub fn plant_high_on_chocolate(clock: ZenClock, plant: &PottedPlant) -> bool {
    clock.now - plant.last_chocolate_time < CHOCOLATE_WINDOW
}

/// Day-boundary comparison. The C++ breaks the stamps down with localtime
/// and compares (tm_year, tm_yday); the equivalent day index is the civil
/// day number (stamp / 86400), which matches the localtime comparison
/// whenever both stamps are interpreted in the same fixed offset. The shell
/// feeds clock stamps in its own zone and the profile stamps carry the same
/// zone, so the day numbers agree with the C++ behaviour on real data.
fn civil_day(stamp: i64) -> i64 {
    stamp.div_euclid(86400)
}

/// "the fulfilled stamp is today or later" -- the C++ compares
/// mNowTM <= aLastTM (784), i.e. the civil day of now <= the stamp's day.
/// A zero stamp (1970) therefore reads as NOT fulfilled today, matching the
/// C++ where localtime(0) is 1970-01-01.
fn day_le(last: i64, now: i64) -> bool {
    civil_day(now) <= civil_day(last)
}

/// "now is on a strictly later day" (tm_year > || tm_yday >).
fn day_after(last: i64, now: i64) -> bool {
    civil_day(last) < civil_day(now)
}

// =====================================================================
// get_plants_need -- the heart of the garden
// =====================================================================

/// ref: GetPlantsNeed (843-908)
///
/// The C++ decision table, in order:
/// 1. nocturnal plants in the main garden never need anything (845-850),
/// 2. wheelbarrow plants never need anything (851-854),
/// 3. satisfied recently (fertilized <1h or fulfilled today) -> NONE (860-863),
/// 4. aquatic: FULL keeps its need until the day refresh; younger plants only
///    grow inside the aquarium (864-882),
/// 5. still water-fresh -> NONE (883-886),
/// 6. fewer feeds than feedings_per_grow -> WATER (887-890),
/// 7. too soon after the last watering -> NONE (891-894),
/// 8. not FULL -> FERTILIZER (895-898),
/// 9. FULL: day refresh -> NONE, else the stored need, defaulting WATER (899-907).
pub fn get_plants_need(query: &NeedQuery, plant: &PottedPlant) -> PottedPlantNeed {
    // ref: 845-850
    if plant.plant_age != PottedPlantAge::PlantageSprout
        && is_nocturnal(plant.seed_type)
        && plant.which_zen_garden == GardenType::GardenMain
    {
        return PottedPlantNeed::PlantneedNone;
    }
    // ref: 851-854
    if plant.which_zen_garden == GardenType::GardenWheelbarrow {
        return PottedPlantNeed::PlantneedNone;
    }

    // ref: 856-858
    let too_long_since_watering = query.clock.now - plant.last_watered_time > WATER_FRESH_MAX;
    let too_short_since_watering = query.clock.now - plant.last_watered_time < WATER_FRESH_MIN;

    // ref: 860-863
    if was_plant_fertilized_in_last_hour(query.clock, plant)
        || was_plant_need_fulfilled_today(query.clock, plant)
    {
        return PottedPlantNeed::PlantneedNone;
    }
    // ref: 864-882
    if is_aquatic(plant.seed_type) && plant.plant_age != PottedPlantAge::PlantageSprout {
        if plant.plant_age == PottedPlantAge::PlantageFull {
            if plant_should_refresh_need(query.clock, plant) {
                return PottedPlantNeed::PlantneedNone;
            }
            return plant.plant_need;
        }
        if plant.which_zen_garden != GardenType::GardenAquarium {
            return PottedPlantNeed::PlantneedNone;
        }
        return PottedPlantNeed::PlantneedFertilizer;
    }
    // ref: 883-886
    if !too_long_since_watering {
        return PottedPlantNeed::PlantneedNone;
    }
    // ref: 887-890
    if plant.times_fed < plant.feedings_per_grow {
        return PottedPlantNeed::PlantneedWater;
    }
    // ref: 891-894
    if too_short_since_watering {
        return PottedPlantNeed::PlantneedNone;
    }
    // ref: 895-898
    if plant.plant_age != PottedPlantAge::PlantageFull {
        return PottedPlantNeed::PlantneedFertilizer;
    }
    // ref: 899-902
    if plant_should_refresh_need(query.clock, plant) {
        return PottedPlantNeed::PlantneedNone;
    }
    // ref: 903-905
    if plant.plant_need != PottedPlantNeed::PlantneedNone {
        return plant.plant_need;
    }
    // ref: 907
    PottedPlantNeed::PlantneedWater
}

/// ref: RefreshPlantNeeds (800-819) -- the daily reset for FULL plants.
/// Mutates in place; the caller walks the profile vec (UpdatePlantNeeds 821-836).
pub fn refresh_plant_needs(
    clock: ZenClock,
    garden_type: GardenType,
    plant: &mut PottedPlant,
    rng: &mut MTRand,
) {
    if plant.plant_age != PottedPlantAge::PlantageFull || !plant_should_refresh_need(clock, plant) {
        return;
    }
    if is_aquatic(plant.seed_type) {
        // ref: 807-813 -- aquatic plants roll a fresh accessory need
        plant.last_watered_time = clock.now;
        plant.plant_need = random_accessory_need(rng);
    } else {
        // ref: 814-818
        plant.times_fed = 0;
        plant.plant_need = PottedPlantNeed::PlantneedNone;
    }
    let _ = garden_type;
}

/// ref: the RandRangeInt(BUGSPRAY, PHONOGRAPH) rolls (663-665, 810-812)
pub fn random_accessory_need(rng: &mut MTRand) -> PottedPlantNeed {
    let roll = rng.next_bounded(
        (PottedPlantNeed::PlantneedPhonograph as i32 - PottedPlantNeed::PlantneedBugspray as i32
            + 1) as u32,
    ) as i32;
    PottedPlantNeed::try_from(PottedPlantNeed::PlantneedBugspray as i32 + roll)
        .unwrap_or(PottedPlantNeed::PlantneedNone)
}

// =====================================================================
// Sell prices
// =====================================================================

/// ref: GetPlantSellPrice (407-453) -- marigolds have their own ladder; the
/// nocturnal/aquatic FULL plants sell for 1000, others 800.
pub fn plant_sell_price(seed_type: SeedType, age: PottedPlantAge) -> i32 {
    if seed_type == SeedType::SeedMarigold {
        return match age {
            PottedPlantAge::PlantageSprout => 150,
            PottedPlantAge::PlantageSmall => 200,
            PottedPlantAge::PlantageMedium => 250,
            PottedPlantAge::PlantageFull => 300,
        };
    }
    match age {
        PottedPlantAge::PlantageSprout => 150,
        PottedPlantAge::PlantageSmall => 300,
        PottedPlantAge::PlantageMedium => 500,
        PottedPlantAge::PlantageFull => {
            if is_nocturnal(seed_type) || is_aquatic(seed_type) {
                1000
            } else {
                800
            }
        }
    }
}

/// ref: PlantSetLaunchCounter (194-199) -- 3000..15000 centiseconds scaled by
/// the minutes since the plant was happy.
///
/// `minutes_since_happy` is PlantGetMinutesSinceHappy (2217-2226): the raw
/// clock delta halved to minutes, zeroed while the plant is high.
pub fn plant_set_launch_counter(minutes_since_happy: i32, rng: &mut MTRand) -> i32 {
    // ref: 197 -- PvzpAnimateCurve(5,30, minutes, 3000,15000, LINEAR)
    let t = ((minutes_since_happy - 5) as f32 / (30 - 5) as f32).clamp(0.0, 1.0);
    let counter_max = (15000.0 - 3000.0) * t + 3000.0;
    // ref: 198 -- RandRangeInt(1800, counterMax)
    let lo = 1800;
    let hi = counter_max as i32;
    rng.next_bounded((hi - lo + 1) as u32) as i32 + lo
}

// =====================================================================
// Stinky the snail
// =====================================================================

/// ref: StinkyUpdate (1525-1721) over the GridItem record + a view callback.
///
/// The C++ drives the reanimation directly; this layer keeps the state
/// machine and positions, and reports the animations via
/// [`StinkyEvent`](StinkyEvent). `ground_track_velocity` stands in for the
/// C++ GetTrackVelocity("_ground") * 15.0f (1637) -- the renderer supplies
/// the crawl speed.
pub struct StinkySpec {
    /// ref: 1637 -- the renderer-provided crawl speed, already scaled by 15
    pub ground_track_velocity: f32,
}

/// What the Stinky update wants the view to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StinkyEvent {
    /// ref: 1416/1424 -- the "turn" anim plays once
    Turn,
    /// ref: 1431 -- "anim_out" plays once (waking)
    WakeUp,
    /// ref: 1443 -- "anim_in" plays once (falling asleep starts)
    StartFallingAsleep,
    /// ref: 1450 -- the sleeping pose holds at rate 0
    FinishFallingAsleep,
    /// ref: 1568 -- "anim_crawl" resumes
    Crawl,
    /// ref: 1625 -- "anim_idle" (waiting for the chocolate cursor)
    Idle,
    /// ref: 1614-1616 -- a coin in reach is collected
    CollectCoin(usize),
}

/// Coin facts StinkyPickGoal needs (1338-1368).
#[derive(Debug, Clone, Copy)]
pub struct StinkyCoin {
    pub pos_x: f32,
    pub pos_y: f32,
    pub ground_y: f32,
    pub is_being_collected: bool,
    pub is_gold: bool,
    pub is_diamond: bool,
    pub disappear_counter: i32,
}

/// Placement facts for the wander goal (1385-1404): the special grid spots
/// and which ones hold a plant.
#[derive(Debug, Clone, Copy)]
pub struct StinkySpot {
    pub pixel_x: i32,
    pub pixel_y: i32,
    pub has_plant: bool,
}

/// Distance2D (1333 etc.)
fn distance_2d(x1: f32, y1: f32, x2: f32, y2: f32) -> f32 {
    ((x1 - x2) * (x1 - x2) + (y1 - y2) * (y1 - y2)).sqrt()
}

/// ref: PvzpPickFromWeightedGridArray (PvzpCommon.cpp:148-172) over (x, y).
fn pick_weighted_spot<'a>(picks: &'a [(f32, f32, i32)], rng: &mut MTRand) -> (f32, f32) {
    let total: i32 = picks.iter().map(|p| p.2).sum();
    debug_assert!(total > 0, "weighted pick with zero total");
    let mut roll = rng.next_bounded(total as u32) as i32;
    for (x, y, w) in picks {
        roll -= *w;
        if roll < 0 {
            return (*x, *y);
        }
    }
    (picks[0].0, picks[0].1)
}

/// ref: StinkyPickGoal (1331-1426) -- coins first (weighted by type and
/// distance), then a weighted wander spot.
///
/// `state` is the snail's current GridItemState; the returned events list
/// carries the turn animation when the direction flips.
pub fn stinky_pick_goal(
    item: &mut crate::grid_item::GridItem,
    coins: &[StinkyCoin],
    spots: &[StinkySpot],
    rng: &mut MTRand,
    events: &mut Vec<StinkyEvent>,
) {
    let cur_dist_to_goal = distance_2d(item.goal_x, item.goal_y, item.pos_x, item.pos_y);

    // ref: 1335-1368 -- the weighted coin scan
    let mut best: Option<usize> = None;
    let mut best_weight = 0.0f32;
    for (idx, coin) in coins.iter().enumerate() {
        if coin.is_being_collected || coin.pos_y != coin.ground_y {
            continue;
        }
        let mut weight = distance_2d(coin.pos_x, coin.pos_y + 30.0, item.pos_x, item.pos_y);
        if coin.is_gold {
            weight -= 40.0;
        } else if coin.is_diamond {
            weight -= 80.0;
        }
        let dist_from_last_goal =
            distance_2d(coin.pos_x, coin.pos_y + 30.0, item.goal_x, item.goal_y);
        if dist_from_last_goal < 5.0 {
            // ref: 1358 -- PvzpAnimateCurve(3000,6000, disappear, 0,-40, LINEAR)
            let t = ((coin.disappear_counter - 3000) as f32 / 3000.0).clamp(0.0, 1.0);
            weight += -40.0 * t;
        }
        if best.is_none() || weight < best_weight {
            best = Some(idx);
            best_weight = weight;
        }
    }

    if let Some(idx) = best {
        let coin = &coins[idx];
        item.goal_x = coin.pos_x;
        item.goal_y = coin.pos_y + 30.0;
        events.push(StinkyEvent::CollectCoin(idx));
    } else {
        // ref: 1377-1380 -- keep walking to the old goal
        if cur_dist_to_goal > 10.0 {
            item.grid_item_counter = 100;
            return;
        }
        // ref: 1382-1404 -- the weighted wander over grid spots
        let mut picks: Vec<(f32, f32, i32)> = Vec::with_capacity(spots.len());
        for spot in spots {
            let gx = (spot.pixel_x + 15) as f32;
            let gy = (spot.pixel_y + 80) as f32;
            let weight = if spot.has_plant {
                2000 - ((gy as i32) - (item.pos_y as i32)).abs()
            } else {
                1
            };
            picks.push((gx, gy, weight));
        }
        let (gx, gy) = pick_weighted_spot(&picks, rng);
        item.goal_x = gx;
        item.goal_y = gy;
    }

    // ref: 1411-1425 -- turn when the goal flips the direction
    item.grid_item_counter = 100;
    if item.goal_x < item.pos_x && item.grid_item_state == GridItemState::GriditemStinkyWalkingRight
    {
        item.grid_item_state = GridItemState::GriditemStinkyTurningLeft;
        item.motion_trail_count = 0;
        events.push(StinkyEvent::Turn);
    } else if item.goal_x > item.pos_x
        && item.grid_item_state == GridItemState::GriditemStinkyWalkingLeft
    {
        item.grid_item_state = GridItemState::GriditemStinkyTurningRight;
        item.motion_trail_count = 0;
        events.push(StinkyEvent::Turn);
    }
}

/// Per-frame Stinky inputs the board supplies.
pub struct StinkyFrame<'a> {
    /// ref: 1608 -- the coins on the ground (dead ones excluded)
    pub coins: &'a [StinkyCoin],
    /// ref: 1385 -- the garden's grid spots + plant occupancy
    pub spots: &'a [StinkySpot],
    /// ref: 1637 -- the crawl velocity the renderer derives from the ground track
    pub ground_track_velocity: f32,
    /// ref: 1547 -- the chocolate cursor is hovering
    pub chocolate_cursor: bool,
    /// ref: 1556/1574 -- the wake window check (ShouldStinkyBeAwake)
    pub should_be_awake: bool,
}

/// ref: StinkyUpdate (1525-1721) -- one tick of the snail state machine.
pub fn stinky_update(
    item: &mut crate::grid_item::GridItem,
    frame: &StinkyFrame,
    clock: ZenClock,
    last_chocolate_time: u32,
    rng: &mut MTRand,
    events: &mut Vec<StinkyEvent>,
) {
    let high_on_chocolate = (clock.now as u32).wrapping_sub(last_chocolate_time) < 3600;
    update_stinky_motion_trail(item, high_on_chocolate);

    // ref: 1533-1540
    if item.grid_item_state == GridItemState::GriditemStinkyFallingAsleep {
        events.push(StinkyEvent::FinishFallingAsleep);
        return;
    }
    // ref: 1542-1561 -- the sleeping pose only reacts to wake conditions
    if item.grid_item_state == GridItemState::GriditemStinkySleeping {
        if frame.should_be_awake {
            // ref: StinkyWakeUp 1428-1438
            item.grid_item_state = GridItemState::GriditemStinkyWakingUp;
            events.push(StinkyEvent::WakeUp);
        }
        return;
    }
    // ref: 1563-1572
    if item.grid_item_state == GridItemState::GriditemStinkyWakingUp {
        item.grid_item_state = GridItemState::GriditemStinkyWalkingLeft;
        events.push(StinkyEvent::Crawl);
        stinky_pick_goal(item, frame.coins, frame.spots, rng, events);
        return;
    }

    // ref: 1574-1601 -- walk to the sleep position when the window closes
    if !frame.should_be_awake {
        if item.pos_y < STINKY_SLEEP_POS_Y {
            if item.goal_y != STINKY_SLEEP_POS_Y {
                item.goal_y = STINKY_SLEEP_POS_Y + 10.0;
            }
        } else if item.grid_item_state == GridItemState::GriditemStinkyWalkingLeft {
            item.grid_item_state = GridItemState::GriditemStinkyFallingAsleep;
            events.push(StinkyEvent::StartFallingAsleep);
            return;
        } else if item.grid_item_state == GridItemState::GriditemStinkyWalkingRight {
            // ref: 1590-1599 -- turn left in place first
            item.grid_item_state = GridItemState::GriditemStinkyTurningLeft;
            item.motion_trail_count = 0;
            item.goal_x = item.pos_x;
            item.goal_y = item.pos_y;
            events.push(StinkyEvent::Turn);
            return;
        }
    }

    // ref: 1603-1606
    if item.grid_item_counter > 0 {
        item.grid_item_counter -= 1;
    }

    // ref: 1608-1617 -- collect coins within reach
    for (idx, coin) in frame.coins.iter().enumerate() {
        if coin.is_being_collected {
            continue;
        }
        if distance_2d(coin.pos_x, coin.pos_y + 30.0, item.pos_x, item.pos_y) < 20.0 {
            events.push(StinkyEvent::CollectCoin(idx));
        }
    }

    // ref: 1619-1632 -- the animation swap on chocolate hover
    if matches!(
        item.grid_item_state,
        GridItemState::GriditemStinkyWalkingLeft | GridItemState::GriditemStinkyWalkingRight
    ) {
        if frame.chocolate_cursor && !high_on_chocolate {
            events.push(StinkyEvent::Idle);
        } else {
            events.push(StinkyEvent::Crawl);
        }
    }

    // ref: 1634-1664 -- the walk integration
    let delta_x = item.pos_x - item.goal_x;
    let delta_y = item.pos_y - item.goal_y;
    let mut speed_y = 0.5f32;
    let mut speed_x = frame.ground_track_velocity;
    if high_on_chocolate {
        speed_y = 1.0;
        speed_x = speed_x.max(0.5);
    } else if frame.chocolate_cursor {
        speed_y = 0.0;
        speed_x = 0.0;
    }
    // ref: 1648 -- PvzpAnimateCurveFloatTime(20,5,|dY|,1,0.2,LINEAR)
    let t = ((delta_y.abs() - 20.0) / (5.0 - 20.0)).clamp(0.0, 1.0);
    speed_y *= (0.2 - 1.0) * t + 1.0;

    if item.grid_item_state == GridItemState::GriditemStinkyWalkingLeft {
        item.pos_x -= speed_x;
        if item.pos_x < item.goal_x {
            item.pos_x = item.goal_x;
        }
    } else if item.grid_item_state == GridItemState::GriditemStinkyWalkingRight {
        item.pos_x += speed_x;
        if item.pos_x > item.goal_x {
            item.pos_x = item.goal_x;
        }
    }

    // ref: 1666-1689 -- the Y approach and the goal re-picks
    if matches!(
        item.grid_item_state,
        GridItemState::GriditemStinkyWalkingLeft | GridItemState::GriditemStinkyWalkingRight
    ) {
        if delta_y.abs() < speed_y {
            item.pos_y = item.goal_y;
        } else if delta_y > 0.0 {
            item.pos_y -= speed_y;
        } else {
            item.pos_y += speed_y;
        }
        if delta_x.abs() < 5.0 && delta_y.abs() < 5.0 {
            stinky_pick_goal(item, frame.coins, frame.spots, rng, events);
        } else if item.grid_item_counter == 0 {
            stinky_pick_goal(item, frame.coins, frame.spots, rng, events);
        }
    }

    // ref: 1691-1706 -- the turn animations complete
    if item.grid_item_state == GridItemState::GriditemStinkyTurningLeft {
        item.grid_item_state = GridItemState::GriditemStinkyWalkingLeft;
        events.push(StinkyEvent::Crawl);
    } else if item.grid_item_state == GridItemState::GriditemStinkyTurningRight {
        item.grid_item_state = GridItemState::GriditemStinkyWalkingRight;
        events.push(StinkyEvent::Crawl);
    }
}

/// ref: UpdateStinkyMotionTrail (1465-1492) -- the chocolate speed trail.
pub fn update_stinky_motion_trail(item: &mut crate::grid_item::GridItem, high_on_chocolate: bool) {
    const NUM_MOTION_TRAIL_FRAMES: usize = 10; // ref: the C++ constant
    if !high_on_chocolate {
        item.motion_trail_count = 0;
        return;
    }
    if !matches!(
        item.grid_item_state,
        GridItemState::GriditemStinkyWalkingRight | GridItemState::GriditemStinkyWalkingLeft
    ) {
        item.motion_trail_count = 0;
        return;
    }
    let cap = NUM_MOTION_TRAIL_FRAMES as i32;
    if item.motion_trail_count == cap {
        item.motion_trail_count -= 1;
    }
    if item.motion_trail_count > 0 {
        // ref: 1485 memmove -- shift right by one
        let n = item.motion_trail_count as usize;
        for i in (1..=n).rev() {
            if i < NUM_MOTION_TRAIL_FRAMES {
                item.motion_trail_frames[i] = item.motion_trail_frames[i - 1];
            }
        }
    }
    item.motion_trail_frames[0] = crate::grid_item::MotionTrailFrame {
        pos_x: item.pos_x,
        pos_y: item.pos_y,
        anim_time: 0.0,
    };
    item.motion_trail_count += 1;
}

// =====================================================================
// Inventory & the garden shell
// =====================================================================

/// What the care actions need from the shell. Extends the reads of
/// [`ZenBoard`](ZenBoard) with the tutorial state and the placed list.
pub trait ZenSession {
    /// ref: mBoard->mTutorialState
    fn tutorial_state(&self) -> u32;
    fn set_tutorial_state(&mut self, state: u32);
    /// the placed plants this session owns
    fn placed(&self) -> &[ZenPlaced];
    fn placed_mut(&mut self) -> &mut Vec<ZenPlaced>;
    /// ref: mApp->mPlayerInfo->mPurchases mutator + reader
    fn purchase(&self, item: StoreItem) -> u32;
    fn set_purchase(&mut self, item: StoreItem, value: u32);
    /// profile plants (shared with ZenBoard impls)
    fn plants(&self) -> &[PottedPlant];
    fn plants_mut(&mut self) -> &mut Vec<PottedPlant>;
    /// scripted RNG (C++ Sexy::Rand)
    fn rng(&mut self) -> &mut MTRand;
    /// ref: mPlayerInfo->mLastStinkyChocolateTime
    fn last_stinky_chocolate_time(&self) -> u32;
    fn set_last_stinky_chocolate_time(&mut self, value: u32);
    /// ref: mPlayerInfo->mHasWokenStinky
    fn set_has_woken_stinky(&mut self);
    /// ref: mPlayerInfo->mHasSeenStinky (1291)
    fn set_has_seen_stinky(&mut self);
    /// ref: mPlayerInfo->mStinkyPosX/Y 写回 (2440-2441)
    fn set_stinky_pos(&mut self, x: f32, y: f32);
    /// ref: mApp->mCrazyDaveMessageIndex (-1 idle)
    fn crazy_dave_message_index(&self) -> i32;
    /// ref: mApp->AdvanceCrazyDaveText() (2081)
    fn advance_crazy_dave_text(&mut self) -> bool;
    /// ref: mApp->CrazyDaveLeave() (2083)
    fn crazy_dave_leave(&mut self);
    /// ref: mApp->CrazyDaveTalkIndex (2407)
    fn crazy_dave_talk(&mut self, message_index: i32);
    /// ref: mPlayerInfo->AddCoins (503)
    fn add_coins(&mut self, amount: i32);
    /// ref: mApp->mZenGarden->mGardenType
    fn garden_type(&self) -> GardenType;
    /// ref: mBoard->mBackground (the grid table pick)
    fn background(&self) -> BackgroundType;
    /// ref: mApp->mGameMode
    fn game_mode(&self) -> GameMode;
    /// ref: mBoard->DisplayAdvice (the tutorial/advice strings)
    fn display_advice(&mut self, key: &str);
    /// ref: mPlayerInfo->mStinkyPosX/Y read (1301-1302)
    fn stinky_pos(&self) -> (f32, f32);
    /// ref: mPlayerInfo->mHasSeenStinky read
    fn has_seen_stinky(&self) -> bool;
    /// ref: mPlayerInfo->mHasWokenStinky read
    fn has_woken_stinky(&self) -> bool;
    /// ref: mApp->mCrazyDaveMessageIndex != -1 (357)
    fn crazy_dave_talking(&self) -> bool;
    /// ref: IsZenGardenFull's coin scan (323-328); None = no board (324)
    fn dropped_present_count(&self) -> Option<i32>;
    /// ref: Board::StageIsNight (Board.cpp:8624-8632) -- only a daytime stage
    /// puts a nocturnal plant to sleep in the garden (733-736). Defaults to
    /// night for the headless test shells.
    fn stage_is_night(&self) -> bool {
        true
    }
    /// ref: ZenGarden::AddHappyEffect (739-754) -- attach the potted-plant
    /// glow particle to the pot (or to the plant when it has no pot).
    fn add_happy_effect(&mut self, _placed_index: usize) {}
    /// ref: ZenGarden::RemoveHappyEffect (756-772) -- kill the glow system.
    fn remove_happy_effect(&mut self, _placed_index: usize) {}
}

/// Blanket: every zen session is also a board read.

/// The board reads the garden shell needs, mirroring the mBoard-> reads.
pub trait ZenBoard {
    /// ref: mBoard->mBackground (1975-1985)
    fn background(&self) -> BackgroundType;
    /// ref: mApp->mGameMode == GAMEMODE_CHALLENGE_ZEN_GARDEN (397)
    fn game_mode(&self) -> GameMode;
    /// ref: mApp->mPlayerInfo->mPurchases[item]
    fn purchase(&self, item: StoreItem) -> u32;
    /// ref: mPlayerInfo->mStinkyPosX/Y (1301-1302)
    fn stinky_pos(&self) -> (f32, f32);
    /// ref: mPlayerInfo->mHasSeenStinky / mHasWokenStinky
    fn has_seen_stinky(&self) -> bool;
    fn has_woken_stinky(&self) -> bool;
    /// ref: mApp->mCrazyDaveMessageIndex != -1 (357)
    fn crazy_dave_talking(&self) -> bool;
    /// ref: IsZenGardenFull's coin scan (323-328) -- the board's dropped
    /// presents; None encodes "no board" (324).
    fn dropped_present_count(&self) -> Option<i32>;
    /// ref: mApp->mPlayerInfo (the plant list owner)
    fn plants(&self) -> &[PottedPlant];
    fn plants_mut(&mut self) -> &mut Vec<PottedPlant>;
    /// scripted RNG for the Zen::RandRangeInt calls
    fn rng(&mut self) -> &mut MTRand;
    /// Profile write-through: mPlayerInfo->mPurchases[item] = value
    fn set_purchase(&mut self, item: StoreItem, value: u32);
    /// ref: mPlayerInfo->mLastStinkyChocolateTime (2340/1535)
    fn last_stinky_chocolate_time(&self) -> u32;
}
impl<T: ZenGrids + ?Sized> ZenBoard for T {
    fn background(&self) -> BackgroundType {
        ZenSession::background(self)
    }
    fn game_mode(&self) -> GameMode {
        ZenSession::game_mode(self)
    }
    fn purchase(&self, item: StoreItem) -> u32 {
        ZenSession::purchase(self, item)
    }
    fn stinky_pos(&self) -> (f32, f32) {
        ZenSession::stinky_pos(self)
    }
    fn has_seen_stinky(&self) -> bool {
        ZenSession::has_seen_stinky(self)
    }
    fn has_woken_stinky(&self) -> bool {
        ZenSession::has_woken_stinky(self)
    }
    fn crazy_dave_talking(&self) -> bool {
        ZenSession::crazy_dave_talking(self)
    }
    fn dropped_present_count(&self) -> Option<i32> {
        Some(0)
    }
    fn plants(&self) -> &[PottedPlant] {
        ZenSession::plants(self)
    }
    fn plants_mut(&mut self) -> &mut Vec<PottedPlant> {
        ZenSession::plants_mut(self)
    }
    fn rng(&mut self) -> &mut MTRand {
        ZenSession::rng(self)
    }
    fn set_purchase(&mut self, item: StoreItem, value: u32) {
        ZenSession::set_purchase(self, item, value)
    }
    fn last_stinky_chocolate_time(&self) -> u32 {
        ZenSession::last_stinky_chocolate_time(self)
    }
}

/// What the inventory mutations want the shell to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ZenEvent {
    /// ref: 402 -- DoPlantingEffects
    PlantingEffects {
        grid_x: i32,
        grid_y: i32,
    },
    /// ref: 402 -- DoPlantingEffects at the placed plant's pixel spot
    AddCoin {
        offset_x: i32,
        coin: CoinType,
        y: i32,
    },
    /// ref: 537-541 -- the SMALL growth re-pots the entity
    RespawnPlant {
        placed_index: usize,
    },
    /// ref: 548 -- SOUND_LOADINGBAR_FLOWER (growth re-pot)
    GrowSound,
    /// ref: 553/587/659 etc. -- the foley calls surface as events
    FoleyGrow,
    FoleyPrize,
    FoleySpawnSun,
    FoleyUseShovel,
    FoleyPlant,
    /// ref: 1293-1297 -- first Stinky sight stamps the purchase slot
    StinkyFirstSeen,
    /// ref: 1459-1462 -- the sleeping advice
    AdviceStinkySleeping,
}

/// ref: IsZenGardenFull (321-341) -- main-garden plants + dropped presents
/// against the 8x4 capacity.
pub fn is_zen_garden_full(board: &dyn ZenSession, include_dropped_presents: bool) -> bool {
    let mut dropped = 0;
    if include_dropped_presents {
        dropped += board.dropped_present_count().unwrap_or(0);
    }
    let in_garden = board
        .plants()
        .iter()
        .filter(|p| p.which_zen_garden == GardenType::GardenMain)
        .count() as i32;
    dropped + in_garden >= ZEN_MAX_GRIDSIZE_X * ZEN_MAX_GRIDSIZE_Y
}

/// ref: FindOpenZenGardenSpot (348-383) -- a uniform random free spot;
/// Crazy Dave's bubble reserves the top-left 2x1 (357-360).
pub fn find_open_zen_garden_spot(board: &mut dyn ZenSession, rng: &mut MTRand) -> (i32, i32) {
    let mut picks: Vec<(i32, i32)> = Vec::new();
    let dave_talking = board.crazy_dave_talking();
    let plants = board.plants().to_vec();
    for x in 0..ZEN_MAX_GRIDSIZE_X {
        for y in 0..ZEN_MAX_GRIDSIZE_Y {
            if dave_talking && (x < 2 || y < 1) {
                continue; // ref: 357-360 skip spots covered by Crazy Dave
            }
            let occupied = plants
                .iter()
                .any(|p| p.which_zen_garden == GardenType::GardenMain && p.x == x && p.y == y);
            if !occupied {
                picks.push((x, y));
            }
        }
    }
    if picks.is_empty() {
        // ref: PvzpPickFromWeightedGridArray returns nullptr on an empty
        // array and the C++ would then dereference it; the garden is full,
        // so this is unreachable through the purchase path (387 asserts).
        return (0, 0);
    }
    let roll = rng.next_bounded(picks.len() as u32) as usize;
    picks[roll]
}

/// ref: AddPottedPlant (385-405) -- append the spec, force the main garden,
/// stamp the watering clock to zero and pick a spot.
///
/// Returns the events the shell applies; the plant index is the vec length
/// before the push (C++ mNumPottedPlants before the increment).
pub fn add_potted_plant(
    board: &mut dyn ZenSession,
    spec: &PottedPlant,
    rng: &mut MTRand,
    events: &mut Vec<ZenEvent>,
) -> usize {
    let mut plant = spec.clone();
    plant.which_zen_garden = GardenType::GardenMain;
    plant.last_watered_time = 0;
    let (x, y) = find_open_zen_garden_spot(board, rng);
    plant.x = x;
    plant.y = y;
    let index = board.plants().len();
    board.plants_mut().push(plant);

    // ref: 397-404 -- placing immediately only happens inside the zen mode
    if board.game_mode() == GameMode::GamemodeChallengeZenGarden {
        events.push(ZenEvent::PlantingEffects {
            grid_x: x,
            grid_y: y,
        });
    }
    index
}

/// ref: GetPlantSellPrice wrapper -- the shell sells by plant age/type.
/// (The C++ reads them off the placed Plant entity; the profile record has
/// the same two fields.)
pub fn sell_price(plant: &PottedPlant) -> i32 {
    plant_sell_price(plant.seed_type, plant.plant_age)
}

/// ref: the sell flow's array compaction (506-522) -- remove the plant at
/// `index` and shift the survivors down; the caller fixes the placed
/// entities' mPottedPlantIndex values.
pub fn remove_potted_plant_at(board: &mut dyn ZenSession, index: usize) {
    let plants = board.plants_mut();
    if index < plants.len() {
        plants.remove(index);
    }
}

/// ref: GetPottedPlantInWheelbarrow (1960-1971)
pub fn get_potted_plant_in_wheelbarrow(board: &dyn ZenSession) -> Option<usize> {
    board
        .plants()
        .iter()
        .position(|p| p.which_zen_garden == GardenType::GardenWheelbarrow)
}

/// ref: MouseDownWithEmptyWheelBarrow (1950-1958) -- pick a plant up.
pub fn mouse_down_with_empty_wheelbarrow(
    board: &mut dyn ZenSession,
    plant_index: usize,
    events: &mut Vec<ZenEvent>,
) {
    let plant = &mut board.plants_mut()[plant_index];
    plant.which_zen_garden = GardenType::GardenWheelbarrow;
    plant.x = 0;
    plant.y = 0;
    events.push(ZenEvent::FoleyPlant);
}

/// ref: MouseDownWithFullWheelBarrow (1923-1948) -- drop the plant at a grid
/// spot. `can_plant_at` mirrors Board::CanPlantAt's OK check; the caller
/// supplies it to avoid dragging the whole planting table in.
pub fn mouse_down_with_full_wheelbarrow(
    board: &mut dyn ZenSession,
    x: i32,
    y: i32,
    can_plant_at: impl Fn(i32, i32, SeedType) -> bool,
    events: &mut Vec<ZenEvent>,
) -> bool {
    let Some(index) = get_potted_plant_in_wheelbarrow(board) else {
        return false;
    };
    let garden_type = if board.background() == BackgroundType::BackgroundMushroomGarden {
        GardenType::GardenMushroom
    } else if board.background() == BackgroundType::BackgroundZombiquarium {
        GardenType::GardenAquarium
    } else {
        GardenType::GardenMain
    };
    let seed = board.plants()[index].seed_type;
    // ref: 1928-1932 -- the aquarium only accepts aquatics
    if garden_type == GardenType::GardenAquarium && !is_aquatic(seed) {
        return false;
    }
    // ref: 1934-1939
    let grid_x = pixel_to_grid_x(board.background(), x, y);
    let grid_y = pixel_to_grid_y(board.background(), x, y);
    if grid_x == -1 || grid_y == -1 || !can_plant_at(grid_x, grid_y, seed) {
        return false;
    }
    let plant = &mut board.plants_mut()[index];
    plant.which_zen_garden = garden_type;
    plant.x = grid_x;
    plant.y = grid_y;
    events.push(ZenEvent::PlantingEffects { grid_x, grid_y });
    true
}

/// ref: GotoNextGarden's rotation core (1833-1879) -- which garden comes
/// next given the purchases. Returns the new garden type and whether the
/// tree of wisdom takes over.
pub fn next_garden(
    current: GardenType,
    has_mushroom: bool,
    has_aquarium: bool,
    has_tree: bool,
) -> (GardenType, bool) {
    match current {
        GardenType::GardenMain => {
            if has_mushroom {
                (GardenType::GardenMushroom, false)
            } else if has_aquarium {
                (GardenType::GardenAquarium, false)
            } else if has_tree {
                (GardenType::GardenMain, true)
            } else {
                (GardenType::GardenMain, false)
            }
        }
        GardenType::GardenMushroom => {
            if has_aquarium {
                (GardenType::GardenAquarium, false)
            } else if has_tree {
                (GardenType::GardenMushroom, true)
            } else {
                (GardenType::GardenMain, false)
            }
        }
        GardenType::GardenAquarium => {
            if has_tree {
                (GardenType::GardenAquarium, true)
            } else {
                (GardenType::GardenMain, false)
            }
        }
        GardenType::GardenWheelbarrow => (GardenType::GardenMain, false),
    }
}

/// ref: CanDropChocolate (316-319)
pub fn can_drop_chocolate(board: &dyn ZenSession) -> bool {
    has_purchased_stinky(board)
        && board.purchase(StoreItem::StoreItemChocolate) < CHOCOLATE_STOCK_MAX
}

/// ref: HasPurchasedStinky (1279-1282)
pub fn has_purchased_stinky(board: &dyn ZenSession) -> bool {
    board.purchase(StoreItem::StoreItemStinkyTheSnail) != 0
}

/// ref: ShouldStinkyBeAwake (2354-2363) -- chocolate high or inside the
/// 3-minute wake window; both use wrapping u32 math (the 2106 comment).
pub fn should_stinky_be_awake(board: &dyn ZenSession, clock: ZenClock) -> bool {
    let now = clock.now as u32;
    // ref: 2356-2359 -- IsStinkyHighOnChocolate (2337-2341)
    if now.wrapping_sub(board.last_stinky_chocolate_time()) < 3600 {
        return true;
    }
    let wake_stamp = board.purchase(StoreItem::StoreItemStinkyTheSnail);
    now.wrapping_sub(wake_stamp) < STINKY_AWAKE_WINDOW
}

/// ref: CanDropPottedPlantLoot (343-346)
pub fn can_drop_potted_plant_loot(board: &dyn ZenSession, has_finished_adventure: bool) -> bool {
    has_finished_adventure && !is_zen_garden_full(board, true)
}

/// ref: ResetStinkyTimers (1519-1523) -- the cheat/debug reset.
pub fn reset_stinky_timers(board: &mut dyn ZenSession) {
    board.set_purchase(StoreItem::StoreItemStinkyTheSnail, 2);
    board.set_purchase(StoreItem::StoreItemChocolate, 0);
}

/// ref: PickRandomSeedType (2410-2424) -- the 40 base seeds minus marigold
/// and flower pot, uniform.
pub fn pick_random_seed_type(rng: &mut MTRand) -> SeedType {
    let mut list = Vec::with_capacity(40);
    for v in 0..40i32 {
        let seed = SeedType::try_from(v).unwrap_or(SeedType::SeedNone);
        if seed != SeedType::SeedMarigold && seed != SeedType::SeedFlowerpot {
            list.push(seed);
        }
    }
    list[rng.next_bounded(list.len() as u32) as usize]
}

// =====================================================================
// Placed-entity interactions (batch 2)
// =====================================================================

/// A potted plant placed on the garden grid: the C++ pairs a profile record
/// with a live Plant entity (mPottedPlantIndex links them). This port keeps
/// the pair in one struct so the care actions mutate both halves atomically.
#[derive(Debug, Clone)]
pub struct ZenPlaced {
    /// index into the profile's plant vec
    pub potted_index: usize,
    /// the placed entity's grid cell (C++ mPlantCol/mRow)
    pub grid_x: i32,
    pub grid_y: i32,
    /// pixel position (C++ mX/mY)
    pub pixel_x: i32,
    pub pixel_y: i32,
    /// C++ mState -- the zen states live in PlantState
    pub state: crate::plant::PlantState,
    /// C++ mStateCountdown
    pub state_countdown: i32,
    /// C++ mLaunchCounter
    pub launch_counter: i32,
    /// C++ mIsAsleep
    pub is_asleep: bool,
    /// C++ mParticleID presence (the happy glow)
    pub has_glow: bool,
    /// ref: ZenGarden::SetPlantAnimSpeed (2163-2215) -- the rate assigned to
    /// the placed Plant's body/head reanimation; 0 before the first update.
    pub anim_rate: f32,
}

/// Tutorial state ids the zen flow uses (TutorialState enum values).
/// ref: ConstEnums.h:1211-1216 -- the C++ numbering is 22..27 (the zengarden
/// tutorial follows the zombiquarium one in the TutorialState enum).
pub const TUTORIAL_ZEN_GARDEN_PICKUP_WATER: u32 = 22;
pub const TUTORIAL_ZEN_GARDEN_WATER_PLANT: u32 = 23;
pub const TUTORIAL_ZEN_GARDEN_KEEP_WATERING: u32 = 24;
pub const TUTORIAL_ZEN_GARDEN_VISIT_STORE: u32 = 25;
pub const TUTORIAL_ZEN_GARDEN_FERTILIZE_PLANTS: u32 = 26;
pub const TUTORIAL_ZEN_GARDEN_COMPLETED: u32 = 27;
pub const TUTORIAL_OFF: u32 = 0;

/// ref: PlantWatered (648-673) -- one watering can pour.
pub fn plant_watered(
    session: &mut dyn ZenSession,
    placed_index: usize,
    clock: ZenClock,
    events: &mut Vec<ZenEvent>,
) {
    let potted_index = session.placed()[placed_index].potted_index;
    // ref: 652-656 -- the tutorial pins the "just watered" span to 9s
    let tutorial = session.tutorial_state();
    let roll_need = session.plants()[potted_index].plant_age == PottedPlantAge::PlantageFull
        && session.plants()[potted_index].plant_need == PottedPlantNeed::PlantneedNone;
    let time_span = if tutorial == TUTORIAL_ZEN_GARDEN_WATER_PLANT
        || tutorial == TUTORIAL_ZEN_GARDEN_KEEP_WATERING
    {
        9
    } else {
        session.rng().next_bounded(9) as i32 // ref: 652 RandRangeInt(0, 8)
    };
    let new_need = if roll_need {
        random_accessory_need(session.rng())
    } else {
        PottedPlantNeed::PlantneedNone
    };

    {
        let plant = &mut session.plants_mut()[potted_index];
        plant.times_fed += 1;
        plant.last_watered_time = clock.now - time_span as i64;
        // ref: 661-666
        if roll_need {
            plant.plant_need = new_need;
        }
    }

    // ref: 659-660
    events.push(ZenEvent::FoleySpawnSun);
    let px = session.placed()[placed_index].pixel_x;
    let py = session.placed()[placed_index].pixel_y;
    events.push(ZenEvent::AddCoin {
        offset_x: px + 40,
        coin: CoinType::CoinSilver,
        y: py,
    });

    // ref: 668-672 -- the watering tutorial advances once
    if tutorial == TUTORIAL_ZEN_GARDEN_WATER_PLANT {
        session.set_tutorial_state(TUTORIAL_ZEN_GARDEN_KEEP_WATERING);
    }
}

/// ref: PlantFertilized (529-578) -- growth or the final bloom.
pub fn plant_fertilized(
    session: &mut dyn ZenSession,
    placed_index: usize,
    clock: ZenClock,
    events: &mut Vec<ZenEvent>,
) {
    let potted_index = session.placed()[placed_index].potted_index;
    let new_age = PottedPlantAge::try_from(session.plants()[potted_index].plant_age as i32 + 1)
        .unwrap_or(PottedPlantAge::PlantageFull);
    let seed = session.plants()[potted_index].seed_type;
    {
        // ref: 532-535
        let plant = &mut session.plants_mut()[potted_index];
        plant.last_fertilized_time = clock.now;
        // ref: 533 -- age += 1 (SPROUT->SMALL->MEDIUM->FULL)
        plant.plant_age = new_age;
        plant.plant_need = PottedPlantNeed::PlantneedNone;
        plant.times_fed = 0;
    }

    // ref: 537-554 -- SMALL re-pots (the entity respawns); others pause
    if new_age == PottedPlantAge::PlantageSmall {
        events.push(ZenEvent::RespawnPlant { placed_index });
        events.push(ZenEvent::GrowSound);
    } else {
        session.placed_mut()[placed_index].state_countdown = 100;
        events.push(ZenEvent::FoleyGrow);
    }

    // ref: 556-577 -- the coin rewards per new age
    events.push(ZenEvent::FoleySpawnSun);
    let px = session.placed()[placed_index].pixel_x;
    let py = session.placed()[placed_index].pixel_y;
    match new_age {
        PottedPlantAge::PlantageSmall => {
            events.push(ZenEvent::AddCoin {
                offset_x: px + 40,
                coin: CoinType::CoinGold,
                y: py,
            });
        }
        PottedPlantAge::PlantageMedium => {
            events.push(ZenEvent::AddCoin {
                offset_x: px + 30,
                coin: CoinType::CoinGold,
                y: py,
            });
            events.push(ZenEvent::AddCoin {
                offset_x: px + 50,
                coin: CoinType::CoinGold,
                y: py,
            });
        }
        PottedPlantAge::PlantageFull => {
            if seed == SeedType::SeedMarigold {
                events.push(ZenEvent::AddCoin {
                    offset_x: px + 40,
                    coin: CoinType::CoinDiamond,
                    y: py,
                });
            } else {
                events.push(ZenEvent::AddCoin {
                    offset_x: px + 10,
                    coin: CoinType::CoinDiamond,
                    y: py,
                });
                events.push(ZenEvent::AddCoin {
                    offset_x: px + 70,
                    coin: CoinType::CoinDiamond,
                    y: py,
                });
            }
        }
        _ => {}
    }
}

/// ref: PlantFulfillNeed (580-595) -- bug spray / phonograph satisfaction.
pub fn plant_fulfill_need(
    session: &mut dyn ZenSession,
    placed_index: usize,
    clock: ZenClock,
    events: &mut Vec<ZenEvent>,
) {
    let potted_index = session.placed()[placed_index].potted_index;
    let (seed, px, py) = {
        let plant = &mut session.plants_mut()[potted_index];
        plant.last_need_fulfilled_time = clock.now;
        plant.plant_need = PottedPlantNeed::PlantneedNone;
        plant.times_fed = 0;
        (
            plant.seed_type,
            session.placed()[placed_index].pixel_x,
            session.placed()[placed_index].pixel_y,
        )
    };

    // ref: 587-594
    events.push(ZenEvent::FoleyPrize);
    events.push(ZenEvent::FoleySpawnSun);
    events.push(ZenEvent::AddCoin {
        offset_x: px + 40,
        coin: CoinType::CoinGold,
        y: py,
    });
    if is_nocturnal(seed) || is_aquatic(seed) {
        events.push(ZenEvent::AddCoin {
            offset_x: px + 10,
            coin: CoinType::CoinGold,
            y: py,
        });
        events.push(ZenEvent::AddCoin {
            offset_x: px + 70,
            coin: CoinType::CoinGold,
            y: py,
        });
    }
}

/// ref: FeedChocolateToPlant (1017-1023)
pub fn feed_chocolate_to_plant(
    session: &mut dyn ZenSession,
    placed_index: usize,
    clock: ZenClock,
    _events: &mut Vec<ZenEvent>,
) {
    let potted_index = session.placed()[placed_index].potted_index;
    session.plants_mut()[potted_index].last_chocolate_time = clock.now;
    let placed = session.placed_mut();
    placed[placed_index].launch_counter = 60;
}

/// The seed type of the live entity a placed record shows (C++
/// `thePlant->mSeedType`): a sprout is a SEED_SPROUT entity whatever the
/// profile record's original seed is (PlacePottedPlant 205-208).
fn placed_entity_seed(plant: &PottedPlant) -> SeedType {
    if plant.plant_age == PottedPlantAge::PlantageSprout {
        SeedType::SeedSprout
    } else {
        plant.seed_type
    }
}

/// ref: UpdatePlantEffectState (675-737) -- the placed state machine.
pub fn update_plant_effect_state(
    session: &mut dyn ZenSession,
    placed_index: usize,
    clock: ZenClock,
    garden_type: GardenType,
) -> bool {
    let potted_index = session.placed()[placed_index].potted_index;
    let plant = session.plants()[potted_index].clone();
    let entity_seed = placed_entity_seed(&plant);
    let original = session.placed()[placed_index].state;
    let need = get_plants_need(
        &NeedQuery {
            clock,
            garden_type,
            plants: session.plants(),
        },
        &plant,
    );
    let new_state = if need == PottedPlantNeed::PlantneedWater {
        crate::plant::PlantState::Notready
    } else if need == PottedPlantNeed::PlantneedNone {
        if was_plant_need_fulfilled_today(clock, &plant) {
            crate::plant::PlantState::ZenGardenHappy
        } else if session.placed()[placed_index].is_asleep {
            crate::plant::PlantState::Notready
        } else {
            crate::plant::PlantState::ZenGardenWatered
        }
    } else {
        crate::plant::PlantState::ZenGardenNeedy
    };
    session.placed_mut()[placed_index].state = new_state;
    if original == new_state {
        return false;
    }
    // ref: 723-736 -- glow attach/detach + nocturnal sleep
    if original == crate::plant::PlantState::ZenGardenHappy {
        session.remove_happy_effect(placed_index);
        session.placed_mut()[placed_index].has_glow = false;
    }
    if new_state == crate::plant::PlantState::ZenGardenHappy {
        session.placed_mut()[placed_index].is_asleep = false;
        session.placed_mut()[placed_index].has_glow = true;
        session.add_happy_effect(placed_index);
        true
    } else {
        // ref: 733-736 -- a nocturnal plant sleeps through a daytime stage
        if is_nocturnal(entity_seed) && !session.stage_is_night() {
            session.placed_mut()[placed_index].is_asleep = true;
        }
        false
    }
}

/// ref: PlantGetMinutesSinceHappy (2217-2226)
pub fn plant_minutes_since_happy(
    session: &dyn ZenSession,
    placed_index: usize,
    clock: ZenClock,
) -> i32 {
    let potted_index = session.placed()[placed_index].potted_index;
    let plant = &session.plants()[potted_index];
    let mut minutes = ((clock.now - plant.last_need_fulfilled_time) / 60) as i32;
    if plant_high_on_chocolate(clock, plant) {
        minutes = 0;
    }
    minutes
}

/// ref: PlantSetLaunchCounter (194-199) on the placed entity
pub fn place_launch_counter(session: &mut dyn ZenSession, placed_index: usize, clock: ZenClock) {
    let minutes = plant_minutes_since_happy(session, placed_index, clock);
    let rng = session.rng();
    let counter = plant_set_launch_counter(minutes, rng);
    session.placed_mut()[placed_index].launch_counter = counter;
}

/// ref: SetPlantAnimSpeed (2163-2215) -- the animation rate of the placed
/// Plant's body and head reanimations, with a latch on the high rate: the
/// rate is only re-rolled when the `>= 25` high-rate state disagrees with
/// the chocolate state. Body and head always share the same rate (the head
/// copies the body's rate/time in the C++).
pub fn set_plant_anim_speed(session: &mut dyn ZenSession, placed_index: usize, clock: ZenClock) {
    use crate::enums::SeedType as Seed;
    let potted_index = session.placed()[placed_index].potted_index;
    let plant = session.plants()[potted_index].clone();
    let high = plant_high_on_chocolate(clock, &plant);
    let at_high_rate = session.placed()[placed_index].anim_rate >= 25.0;
    if at_high_rate == high {
        return;
    }
    // ref: 2168-2188 -- the base rate by type; only the families with a
    // fast idle roll 15..20, the potato mine is fixed at 12.
    let seed = placed_entity_seed(&plant);
    let mut target = if matches!(
        seed,
        Seed::SeedPeashooter
            | Seed::SeedSnowpea
            | Seed::SeedRepeater
            | Seed::SeedLeftpeater
            | Seed::SeedGatlingpea
            | Seed::SeedSplitpea
            | Seed::SeedThreepeater
            | Seed::SeedMarigold
    ) {
        // ref: RandRangeFloat(15.0, 20.0)
        session.rng().next_f32(5.0) + 15.0
    } else if seed == Seed::SeedPotatomine {
        12.0
    } else {
        // ref: RandRangeFloat(10.0, 15.0)
        session.rng().next_f32(5.0) + 10.0
    };
    // ref: 2190-2194 -- chocolate doubles the rate, never below 25
    if high {
        target *= 2.0;
        target = target.max(25.0);
    }
    session.placed_mut()[placed_index].anim_rate = target;
}

/// ref: PlantUpdateProduction (2228-2252) -- the coin drops.
pub fn plant_update_production(
    session: &mut dyn ZenSession,
    placed_index: usize,
    clock: ZenClock,
    events: &mut Vec<ZenEvent>,
) {
    let placed = &session.placed()[placed_index];
    let potted_index = placed.potted_index;
    let high = plant_high_on_chocolate(clock, &session.plants()[potted_index]);
    session.placed_mut()[placed_index].launch_counter -= 1;
    // ref: 2231 -- SetPlantAnimSpeed runs before the chocolate's extra decrement
    set_plant_anim_speed(session, placed_index, clock);
    if high {
        session.placed_mut()[placed_index].launch_counter -= 1;
    }

    if session.placed()[placed_index].launch_counter <= 0 {
        place_launch_counter(session, placed_index, clock);
        events.push(ZenEvent::FoleySpawnSun);
        // ref: 2243-2249 -- Rand(1000) + the happy curve, gold under 100
        let minutes = plant_minutes_since_happy(session, placed_index, clock);
        let t = ((minutes - 5) as f32 / (30 - 5) as f32).clamp(0.0, 1.0);
        let bonus = (80.0 * t) as i32;
        let roll = session.rng().next_bounded(1000) as i32 + bonus;
        let coin = if roll < 100 {
            CoinType::CoinGold
        } else {
            CoinType::CoinSilver
        };
        let placed = &session.placed()[placed_index];
        events.push(ZenEvent::AddCoin {
            offset_x: placed.pixel_x,
            coin,
            y: placed.pixel_y,
        });
    }
}

/// ref: PottedPlantUpdate (2262-2287) -- one tick of a placed plant.
pub fn potted_plant_update(
    session: &mut dyn ZenSession,
    placed_index: usize,
    clock: ZenClock,
    garden_type: GardenType,
    events: &mut Vec<ZenEvent>,
) {
    let potted_index = session.placed()[placed_index].potted_index;
    // ref: 2266-2272 -- future-dated stamps reset (the demo-clock guard)
    {
        let plant = &session.plants()[potted_index];
        if plant.last_watered_time > clock.now
            || plant.last_need_fulfilled_time > clock.now
            || plant.last_fertilized_time > clock.now
            || plant.last_chocolate_time > clock.now
        {
            let p = &mut session.plants_mut()[potted_index];
            p.last_watered_time = 0;
            p.last_need_fulfilled_time = 0;
            p.last_fertilized_time = 0;
            p.last_chocolate_time = 0;
        }
    }
    if session.placed()[placed_index].is_asleep {
        return;
    }
    if session.placed()[placed_index].state_countdown > 0 {
        session.placed_mut()[placed_index].state_countdown -= 1;
    }
    // ref: 2282-2285 -- only happy FULL plants produce
    {
        let plant = &session.plants()[potted_index];
        if plant.plant_age == PottedPlantAge::PlantageFull
            && was_plant_need_fulfilled_today(clock, plant)
        {
            plant_update_production(session, placed_index, clock, events);
        }
    }
    update_plant_effect_state(session, placed_index, clock, garden_type);
}

// =====================================================================
// Batch 3: tool routing, the zen-tool grid items and the garden loop
// =====================================================================

/// The cursor/tool the player holds. // ref: CursorType (the zen subset)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ZenTool {
    WateringCan,
    GoldWateringCan,
    Fertilizer,
    BugSpray,
    Phonograph,
    Chocolate,
    MoneySign,
    Glove,
    WheelBarrow,
    Normal,
}

/// Grid items the zen session owns (zen tools + Stinky). The C++ parks them
/// on mBoard->mGridItems; this session keeps its own list so the loop is
/// headless.
pub trait ZenGrids: ZenSession {
    /// ref: mBoard->mChallenge->mChallengeState + counter (1757-1770)
    fn challenge_state(&self) -> ChallengeState;
    fn set_challenge_state(&mut self, state: ChallengeState);
    fn challenge_state_counter(&self) -> i32;
    fn set_challenge_state_counter(&mut self, counter: i32);
    /// the session's grid items (alive ones; dead are dropped)
    fn grid_items(&self) -> &[crate::grid_item::GridItem];
    fn grid_items_mut(&mut self) -> &mut Vec<crate::grid_item::GridItem>;
    /// ref: IsPlantInGoldWateringCanRange (Board) -- the gold can's area soak
    fn in_gold_can_range(&self, x: i32, y: i32, placed_index: usize) -> bool;
    /// ref: Board::ToolHitTest -- the highlighted plant under the cursor;
    /// None when the click misses every placed plant.
    fn tool_hit_test(&self, x: i32, y: i32) -> Option<usize>;
    /// ref: mBoard->mHighlighted reads in MouseDownWithFeedingTool
    fn highlighted_plant(&self) -> Option<usize>;
    /// ref: the foley/sample ids
    fn play_foley(&mut self, foley: &str);
    fn play_sample(&mut self, sample: &str);
    /// ref: ClearCursor (457, 1014, 1092...)
    fn clear_cursor(&mut self);
    /// the cursor tool currently held
    fn cursor_tool(&self) -> ZenTool;
    /// ref: StinkyUpdate 1608 -- the board's live coins in array order (the
    /// goal picker and the pickup check read this; the defaults keep the
    /// headless test shells compiling)
    fn stinky_coins(&self) -> Vec<StinkyCoin> {
        Vec::new()
    }
    /// ref: StinkyPickGoal 1385 -- the special grid spots and their occupancy
    fn stinky_spots(&self) -> Vec<StinkySpot> {
        special_grid_placements(self.background())
            .iter()
            .map(|g| StinkySpot {
                pixel_x: g.pixel_x,
                pixel_y: g.pixel_y,
                has_plant: self
                    .placed()
                    .iter()
                    .any(|p| p.grid_x == g.grid_x && p.grid_y == g.grid_y),
            })
            .collect()
    }
    /// ref: StinkyUpdate 1614 -> Coin::Collect on the i-th live coin
    fn collect_coin(&mut self, _coin_index: usize) {}
}

/// Map a cursor tool to the zen-tool GridItemState.
/// // ref: 952-1011 (the per-tool anim setup)
fn tool_state(tool: ZenTool) -> GridItemState {
    match tool {
        ZenTool::WateringCan => GridItemState::GriditemStateZenToolWateringCan,
        ZenTool::GoldWateringCan => GridItemState::GriditemStateZenToolGoldWateringCan,
        ZenTool::Fertilizer => GridItemState::GriditemStateZenToolFertilizer,
        ZenTool::BugSpray => GridItemState::GriditemStateZenToolBugSpray,
        ZenTool::Phonograph => GridItemState::GriditemStateZenToolPhonograph,
        _ => GridItemState::GriditemStateNormal,
    }
}

/// The stock item each tool consumes.
/// // ref: 936/944/990/1000 -- the purchase decrements
fn tool_stock(tool: ZenTool) -> StoreItem {
    match tool {
        ZenTool::Fertilizer => StoreItem::StoreItemFertilizer,
        ZenTool::BugSpray => StoreItem::StoreItemBugSpray,
        ZenTool::Chocolate => StoreItem::StoreItemChocolate,
        _ => StoreItem::StoreItemInvalid,
    }
}

/// ref: MouseDownWithFeedingTool (910-1015) -- apply the held tool.
///
/// The reanimation spawns are view events; the purchase decrements, the zen
/// tool grid items and the tutorial follow-up are logic.
pub fn mouse_down_with_feeding_tool(
    session: &mut dyn ZenGrids,
    x: i32,
    y: i32,
    tool: ZenTool,
    clock: ZenClock,
    events: &mut Vec<ZenEvent>,
) {
    // ref: 912-924 -- the highlighted plant is the feed target
    let target = session.highlighted_plant();

    // ref: 926-948 -- chocolate wakes Stinky and/or feeds the plant
    if tool == ZenTool::Chocolate {
        // ref: 930-940 -- Stinky first
        let stinky_hit = session
            .grid_items()
            .iter()
            .position(|g| g.grid_item_type == GridItemType::GriditemStinky && g.highlighted);
        if let Some(idx) = stinky_hit {
            // ref: WakeStinky 2327-2335
            let stamp = if clock.now == 0 { 1 } else { clock.now as u32 };
            session.set_purchase(StoreItem::StoreItemStinkyTheSnail, stamp);
            session.play_sample("TAP");
            session.set_has_woken_stinky();
            session.set_last_stinky_chocolate_time(clock.now as u32);
            let stock = session.purchase(StoreItem::StoreItemChocolate);
            if stock > 0 {
                session.set_purchase(StoreItem::StoreItemChocolate, stock - 1);
            }
            session.play_foley("WAKEUP");
            session.play_sample("MINDCONTROLLED");
            let pos = session.grid_items()[idx].pos_x;
            let _ = pos;
        }
        if let Some(placed_index) = target {
            // ref: 942-947
            let stock = session.purchase(StoreItem::StoreItemChocolate);
            if stock > 0 {
                session.set_purchase(StoreItem::StoreItemChocolate, stock - 1);
            }
            feed_chocolate_to_plant(session, placed_index, clock, events);
            session.play_foley("WAKEUP");
        }
    }

    // ref: 950-1012 -- the zen tool animation item + the stock decrement
    if let Some(placed_index) = target {
        if matches!(
            tool,
            ZenTool::WateringCan
                | ZenTool::GoldWateringCan
                | ZenTool::Fertilizer
                | ZenTool::BugSpray
        | ZenTool::Phonograph
        ) {
            // ref: 958-977 -- the tool item anchors on the Plant entity's
            // pixel position (mX/mY), not the potted record's grid cell
            let plant_x = session.placed()[placed_index].pixel_x;
            let plant_y = session.placed()[placed_index].pixel_y;
            let mut item = crate::grid_item::GridItem {
                grid_item_type: GridItemType::GriditemZenTool,
                grid_item_state: tool_state(tool),
                grid_x: session.placed()[placed_index].grid_x,
                grid_y: session.placed()[placed_index].grid_y,
                pos_x: (plant_x + 40) as f32,
                pos_y: (plant_y + 40) as f32,
                render_order: 0, // ref: 958 -- RENDER_LAYER_ABOVE_UI
                ..crate::grid_item::GridItem::default()
            };
            // ref: 960-979 -- the gold can soaks an area at the click point
            if tool == ZenTool::GoldWateringCan {
                item.pos_x = x as f32;
                item.pos_y = y as f32;
                session.play_foley("WATERING");
            } else if tool == ZenTool::WateringCan {
                session.play_foley("WATERING");
            } else if tool == ZenTool::Fertilizer {
                session.play_foley("FERTILIZER");
            } else if tool == ZenTool::BugSpray {
                session.play_foley("BUGSPRAY");
            } else if tool == ZenTool::Phonograph {
                session.play_foley("PHONOGRAPH");
            }
            // ref: 989-1001 -- the stock decrement (asserted > OFFSET in C++)
            let stock_item = tool_stock(tool);
            if stock_item != StoreItem::StoreItemInvalid {
                let stock = session.purchase(stock_item);
                if stock > PURCHASE_COUNT_OFFSET {
                    session.set_purchase(stock_item, stock - 1);
                }
            }
            session.grid_items_mut().push(item);
        }
    }

    // ref: 1014
    session.clear_cursor();
}

/// ref: ZenToolUpdate (1723-1741) -- a finished tool animation applies.
pub fn zen_tool_update(
    session: &mut dyn ZenGrids,
    item_index: usize,
    clock: ZenClock,
    events: &mut Vec<ZenEvent>,
) {
    let item = &session.grid_items()[item_index];
    // ref: 1732-1735 -- the phonograph loops twice
    let play_time = if item.grid_item_state == GridItemState::GriditemStateZenToolPhonograph {
        2
    } else {
        1
    };
    // the view tracks loop counts; the logic re-checks via the item's counter
    // (the shell stores finished loops in grid_item_counter)
    if item.grid_item_counter >= play_time {
        let (x, y, state) = (item.pos_x, item.pos_y, item.grid_item_state);
        do_feeding_tool(session, x as i32, y as i32, state, clock, events);
        session.grid_items_mut().remove(item_index);
    }
}

/// ref: DoFeedingTool (1025-1085) -- apply a finished tool animation.
pub fn do_feeding_tool(
    session: &mut dyn ZenGrids,
    x: i32,
    y: i32,
    tool_state: GridItemState,
    clock: ZenClock,
    events: &mut Vec<ZenEvent>,
) {
    // ref: 1027-1043 -- the gold can waters every plant in range
    if tool_state == GridItemState::GriditemStateZenToolGoldWateringCan {
        let count = session.placed().len();
        for i in 0..count {
            if session.in_gold_can_range(x, y, i) {
                let potted_index = session.placed()[i].potted_index;
                let need = get_plants_need(
                    &NeedQuery {
                        clock,
                        garden_type: GardenType::GardenMain,
                        plants: session.plants(),
                    },
                    &session.plants()[potted_index],
                );
                if need == PottedPlantNeed::PlantneedWater {
                    plant_watered(session, i, clock, events);
                }
            }
        }
        return;
    }

    // ref: 1045-1067 -- the single-plant tools
    let grid_x = pixel_to_grid_x(session.background(), x, y);
    let grid_y = pixel_to_grid_y(session.background(), x, y);
    let target = session.tool_hit_test(x, y);
    if let Some(placed_index) = target {
        let potted_index = session.placed()[placed_index].potted_index;
        let need = get_plants_need(
            &NeedQuery {
                clock,
                garden_type: GardenType::GardenMain,
                plants: session.plants(),
            },
            &session.plants()[potted_index],
        );
        let want = match tool_state {
            GridItemState::GriditemStateZenToolWateringCan => Some(PottedPlantNeed::PlantneedWater),
            GridItemState::GriditemStateZenToolFertilizer => {
                Some(PottedPlantNeed::PlantneedFertilizer)
            }
            GridItemState::GriditemStateZenToolBugSpray => Some(PottedPlantNeed::PlantneedBugspray),
            GridItemState::GriditemStateZenToolPhonograph => {
                Some(PottedPlantNeed::PlantneedPhonograph)
            }
            _ => None,
        };
        if want == Some(need) {
            match need {
                PottedPlantNeed::PlantneedWater => {
                    plant_watered(session, placed_index, clock, events)
                }
                PottedPlantNeed::PlantneedFertilizer => {
                    plant_fertilized(session, placed_index, clock, events)
                }
                _ => plant_fulfill_need(session, placed_index, clock, events),
            }
        }

        // ref: 1069-1083 -- the fertilizer tutorial's completion + restock
        if session.tutorial_state() == TUTORIAL_ZEN_GARDEN_FERTILIZE_PLANTS
            && tool_state == GridItemState::GriditemStateZenToolFertilizer
        {
            if all_plants_fertilized(session) {
                session.set_tutorial_state(TUTORIAL_ZEN_GARDEN_COMPLETED);
                session.display_advice("ADVICE_ZEN_GARDEN_CONTINUE_ADVENTURE");
            } else if session.purchase(StoreItem::StoreItemFertilizer) == PURCHASE_COUNT_OFFSET {
                session.set_purchase(StoreItem::StoreItemFertilizer, PURCHASE_COUNT_OFFSET + 5);
                session.display_advice("ADVICE_ZEN_GARDEN_NEED_MORE_FERTILIZER");
            }
        }
    }
    let _ = (grid_x, grid_y);
}

/// ref: AllPlantsHaveBeenFertilized (635-646) -- no sprouts remain.
pub fn all_plants_fertilized(session: &dyn ZenSession) -> bool {
    session
        .plants()
        .iter()
        .all(|p| p.plant_age != PottedPlantAge::PlantageSprout)
}

/// ref: CountPlantsNeedingFertilizer (621-633)
pub fn count_plants_needing_fertilizer(
    session: &dyn ZenSession,
    clock: ZenClock,
    garden_type: GardenType,
) -> i32 {
    session
        .plants()
        .iter()
        .filter(|p| {
            get_plants_need(
                &NeedQuery {
                    clock,
                    garden_type,
                    plants: session.plants(),
                },
                p,
            ) == PottedPlantNeed::PlantneedFertilizer
        })
        .count() as i32
}

/// ref: PlantsNeedWater (597-608)
pub fn plants_need_water(
    session: &dyn ZenSession,
    clock: ZenClock,
    garden_type: GardenType,
) -> bool {
    session.plants().iter().any(|p| {
        get_plants_need(
            &NeedQuery {
                clock,
                garden_type,
                plants: session.plants(),
            },
            p,
        ) == PottedPlantNeed::PlantneedWater
    })
}

/// ref: MouseDownWithMoneySign (455-527) -- the sell flow.
///
/// The C++ runs Crazy Dave's pitch and a Yes/No dialog inline; this port
/// returns the pending sale for the shell to confirm.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PendingSale {
    pub placed_index: usize,
    pub price: i32,
}

pub fn mouse_down_with_money_sign(
    session: &mut dyn ZenGrids,
    placed_index: usize,
    _clock: ZenClock,
) -> PendingSale {
    session.clear_cursor();
    let potted_index = session.placed()[placed_index].potted_index;
    let (seed, age) = {
        let p = &session.plants()[potted_index];
        (p.seed_type, p.plant_age)
    };
    PendingSale {
        placed_index,
        price: plant_sell_price(seed, age),
    }
}

/// ref: 494-526 -- the Yes branch: pay, compact the profile array and fix
/// the placed entities' indices.
pub fn confirm_sale(
    session: &mut dyn ZenGrids,
    sale: PendingSale,
    accepted: bool,
    events: &mut Vec<ZenEvent>,
) {
    if !accepted {
        return;
    }
    let placed_index = sale.placed_index;
    let potted_index = session.placed()[placed_index].potted_index;
    // ref: 503-504
    session.add_coins(sale.price);
    // ref: 506-522 -- compact the profile vec
    remove_potted_plant_at(session, potted_index);
    // ref: 511-519 -- the placed entities above the sale shift down
    for placed in session.placed_mut() {
        if placed.potted_index > potted_index {
            placed.potted_index -= 1;
        }
    }
    // ref: 522-525
    events.push(ZenEvent::FoleyUseShovel);
    session.placed_mut().remove(placed_index);
}

/// ref: MouseDownWithTool (1087-1132) -- the whole tool routing.
pub fn mouse_down_with_tool(
    session: &mut dyn ZenGrids,
    x: i32,
    y: i32,
    tool: ZenTool,
    clock: ZenClock,
    events: &mut Vec<ZenEvent>,
) -> ToolOutcome {
    // ref: 1089-1094 -- a loaded wheelbarrow drops at the click point
    if tool == ZenTool::WheelBarrow && get_potted_plant_in_wheelbarrow(session).is_some() {
        // snapshot the occupancy the closure checks (avoids double-borrowing
        // the session through both arguments)
        let occupied: Vec<(i32, i32)> = session
            .placed()
            .iter()
            .map(|p| (p.grid_x, p.grid_y))
            .collect();
        mouse_down_with_full_wheelbarrow(
            session,
            x,
            y,
            |gx, gy, _seed| !occupied.contains(&(gx, gy)),
            events,
        );
        session.clear_cursor();
        return ToolOutcome::Handled;
    }
    // ref: 1096-1104 -- the feeding tools route straight in
    if matches!(
        tool,
        ZenTool::WateringCan
            | ZenTool::GoldWateringCan
            | ZenTool::Fertilizer
            | ZenTool::BugSpray
            | ZenTool::Phonograph
            | ZenTool::Chocolate
    ) {
        mouse_down_with_feeding_tool(session, x, y, tool, clock, events);
        return ToolOutcome::Handled;
    }
    // ref: 1106-1112 -- no plant under the cursor: drop foley + clear
    let Some(placed_index) = session.tool_hit_test(x, y) else {
        session.play_foley("DROP");
        session.clear_cursor();
        return ToolOutcome::Missed;
    };
    match tool {
        // ref: 1114-1117
        ZenTool::MoneySign => {
            let sale = mouse_down_with_money_sign(session, placed_index, clock);
            ToolOutcome::SellPrompt(sale)
        }
        // ref: 1118-1122 -- the empty wheelbarrow picks the plant up
        ZenTool::WheelBarrow => {
            mouse_down_with_empty_wheelbarrow(session, placed_index, events);
            session.clear_cursor();
            ToolOutcome::WheelbarrowPicked(placed_index)
        }
        // ref: 1123-1131 -- the glove picks the plant up for a move
        ZenTool::Glove => {
            session.play_sample("TAP");
            ToolOutcome::PickedUp(placed_index)
        }
        _ => ToolOutcome::Handled,
    }
}

/// What mouse_down_with_tool decided.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolOutcome {
    Handled,
    Missed,
    PickedUp(usize),
    /// ref: 1118-1122 -- the empty wheelbarrow picked the plant up
    WheelbarrowPicked(usize),
    SellPrompt(PendingSale),
}

// =====================================================================
// The garden loop
// =====================================================================

/// ref: ZenGardenUpdate (1743-1808) -- one garden tick.
///
/// The C++ gates on the store dialog and runs Crazy Dave inline; the shell
/// does that and calls this with `store_open`/`dave_updates` flags.
pub fn zen_garden_update(
    session: &mut dyn ZenGrids,
    clock: ZenClock,
    garden_type: GardenType,
    store_open: bool,
    events: &mut Vec<ZenEvent>,
) {
    // ref: 1745-1748
    if store_open {
        return;
    }

    // ref: 1755-1771 -- the challenge fade timer (the auto-visit-store nudge)
    let cursor_holding = session.cursor_tool() != ZenTool::Normal;
    if cursor_holding {
        session.set_challenge_state_counter(3000);
        session.set_challenge_state(ChallengeState::StatechallengeNormal);
    } else if session.tutorial_state() == TUTORIAL_OFF {
        let counter = session.challenge_state_counter();
        if counter > 0 {
            session.set_challenge_state_counter(counter - 1);
        }
        if session.challenge_state() == ChallengeState::StatechallengeNormal
            && session.challenge_state_counter() == 0
        {
            session.set_challenge_state(ChallengeState::StatechallengeZenFading);
            session.set_challenge_state_counter(50);
        }
    }

    // ref: 1773 -- the daily need refresh
    update_plant_needs(session, clock, garden_type);

    // ref: 1775-1784 -- the placed plants tick
    let count = session.placed().len();
    let mut index = 0;
    while index < count {
        let potted = session.placed()[index].potted_index;
        let _ = potted;
        potted_plant_update(session, index, clock, garden_type, events);
        index += 1;
    }

    // ref: 1786-1799 -- the grid items (tools + Stinky)
    let mut index = 0;
    while index < session.grid_items().len() {
        let item_type = session.grid_items()[index].grid_item_type;
        match item_type {
            GridItemType::GriditemZenTool => {
                zen_tool_update(session, index, clock, events);
            }
            GridItemType::GriditemStinky => {
                stinky_grid_update(session, index, clock, events);
            }
            _ => {}
        }
        let alive = session
            .grid_items()
            .get(index)
            .map(|g| !g.dead)
            .unwrap_or(false);
        if !alive {
            // zen_tool_update may already have consumed the item (its
            // DoFeedingTool path removes it), so only remove what is still
            // there -- removing index 0 from an empty vec panics
            if index < session.grid_items().len() {
                session.grid_items_mut().remove(index);
            }
        } else {
            index += 1;
        }
    }

    // ref: 1801-1807 -- the visit-store nudge
    if session.tutorial_state() == TUTORIAL_ZEN_GARDEN_KEEP_WATERING
        && count_plants_needing_fertilizer(session, clock, garden_type) > 0
    {
        session.display_advice("ADVICE_ZEN_GARDEN_VISIT_STORE");
        session.set_tutorial_state(TUTORIAL_ZEN_GARDEN_VISIT_STORE);
    }
}

/// ref: UpdatePlantNeeds (821-836) -- the daily refresh walk.
pub fn update_plant_needs(session: &mut dyn ZenSession, clock: ZenClock, garden: GardenType) {
    let mut rng = MTRand::with_seed(clock.now as u32);
    for i in 0..session.plants().len() {
        let clone = session.plants()[i].clone();
        refresh_plant_needs(
            clock,
            garden,
            &mut session.plants_mut()[i],
            &mut rng,
        );
        let _ = clone;
    }
}

/// ref: AddStinky (1284-1329) -- spawn the snail if owned and in the main
/// garden; the first sight stamps the purchase slot.
pub fn add_stinky(session: &mut dyn ZenGrids, clock: ZenClock) {
    if !has_purchased_stinky(session) || session.garden_type() != GardenType::GardenMain {
        return;
    }
    // ref: 1291-1297 -- first sight
    if !session.has_seen_stinky() {
        let stamp = if clock.now == 0 { 1 } else { clock.now as u32 };
        session.set_purchase(StoreItem::StoreItemStinkyTheSnail, stamp);
        session.set_has_seen_stinky();
    }
    let (sx, sy) = session.stinky_pos();
    let mut item = crate::grid_item::GridItem {
        grid_item_type: GridItemType::GriditemStinky,
        pos_x: sx,
        pos_y: sy,
        goal_x: sx,
        goal_y: sy,
        reanim_alive: true,
        ..crate::grid_item::GridItem::default()
    };
    // ref: 1309-1314 -- a first spawn (0,0) snaps to a wander goal
    if sx == 0.0 {
        let spots: Vec<StinkySpot> = special_grid_placements(session.background())
            .iter()
            .map(|g| StinkySpot {
                pixel_x: g.pixel_x,
                pixel_y: g.pixel_y,
                has_plant: false,
            })
            .collect();
        let mut events = Vec::new();
        let mut rng = MTRand::with_seed(clock.now as u32);
        stinky_pick_goal(&mut item, &[], &spots, &mut rng, &mut events);
        item.pos_x = item.goal_x;
        item.pos_y = item.goal_y;
    }
    // ref: 1316-1325 -- wake window decides the starting pose
    if should_stinky_be_awake(session, clock) {
        item.grid_item_state = GridItemState::GriditemStinkyWalkingLeft;
    } else {
        item.pos_y = STINKY_SLEEP_POS_Y;
        item.grid_item_state = GridItemState::GriditemStinkySleeping;
    }
    session.grid_items_mut().push(item);
}

/// ref: GetStinky (1810-1822)
pub fn get_stinky(session: &dyn ZenGrids) -> Option<usize> {
    session
        .grid_items()
        .iter()
        .position(|g| g.grid_item_type == GridItemType::GriditemStinky && !g.dead)
}

/// ref: StinkyUpdate -- the grid-item wrapper: build the frame from the
/// session and run the state machine.
pub fn stinky_grid_update(
    session: &mut dyn ZenGrids,
    item_index: usize,
    clock: ZenClock,
    events: &mut Vec<ZenEvent>,
) {
    // ref: 1608/1385 -- the board's coins and the planted grid spots
    let coins = session.stinky_coins();
    let spots = session.stinky_spots();
    let chocolate_cursor = session.cursor_tool() == ZenTool::Chocolate;
    let should_awake = should_stinky_be_awake(session, clock);
    let last_choc = session.last_stinky_chocolate_time();
    let frame = StinkyFrame {
        coins: &coins,
        spots: &spots,
        ground_track_velocity: 0.5, // the renderer supplies the crawl speed
        chocolate_cursor,
        should_be_awake: should_awake,
    };
    // ref: the C++ draws from mBoard->mRand (Board::Rand) -- use the board's
    // own stream so the replay stays deterministic
    let mut rng = session.rng().clone();
    let mut stinky_events = Vec::new();
    let item = &mut session.grid_items_mut()[item_index];
    stinky_update(item, &frame, clock, last_choc, &mut rng, &mut stinky_events);
    *session.rng() = rng;
    for event in stinky_events {
        if let StinkyEvent::CollectCoin(index) = event {
            // ref: 1614-1616 -- a coin within reach starts its pickup flight
            session.collect_coin(index);
        }
    }
    let _ = events;
}

/// ref: LeaveGarden (2426-2461) -- apply pending tools, stash Stinky, score
/// the collected coins.
pub fn leave_garden(session: &mut dyn ZenGrids, clock: ZenClock, events: &mut Vec<ZenEvent>) {
    let mut index = 0;
    while index < session.grid_items().len() {
        let (item_type, x, y, state) = {
            let g = &session.grid_items()[index];
            (g.grid_item_type, g.pos_x, g.pos_y, g.grid_item_state)
        };
        match item_type {
            GridItemType::GriditemZenTool => {
                // ref: 2433-2437 -- a pending tool still applies
                do_feeding_tool(session, x as i32, y as i32, state, clock, events);
                session.grid_items_mut().remove(index);
            }
            GridItemType::GriditemStinky => {
                // ref: 2438-2443 -- stash the position for next time
                let (px, py) = (
                    session.grid_items()[index].pos_x,
                    session.grid_items()[index].pos_y,
                );
                session.set_stinky_pos(px, py);
                session.grid_items_mut().remove(index);
            }
            _ => {
                index += 1;
            }
        }
    }
}

/// ref: SetupForZenTutorial (2398-2408)
pub fn setup_for_zen_tutorial(session: &mut dyn ZenSession) {
    session.crazy_dave_talk(2100);
}

/// ref: ShowTutorialArrowOnWateringCan (2060-2067)
pub fn show_tutorial_arrow_on_watering_can(session: &mut dyn ZenSession) {
    session.display_advice("ADVICE_ZEN_GARDEN_PICK_UP_WATER");
    session.set_tutorial_state(TUTORIAL_ZEN_GARDEN_PICKUP_WATER);
}

/// ref: AdvanceCrazyDaveDialog (2069-2100)
pub fn advance_crazy_dave_dialog(
    session: &mut dyn ZenSession,
    clock: ZenClock,
    store_open: bool,
    sell_dialog_open: bool,
) -> bool {
    if session.crazy_dave_message_index() == -1 || store_open || sell_dialog_open {
        return false;
    }
    // ref: 2076-2079
    if session.crazy_dave_message_index() == 2104 {
        show_tutorial_arrow_on_watering_can(session);
    }
    // ref: 2081-2085
    if !session.advance_crazy_dave_text() {
        session.crazy_dave_leave();
        return false;
    }
    // ref: 2087-2099 -- the tutorial gift: two marigolds on message 2102
    if session.crazy_dave_message_index() == 2102 && session.plants().is_empty() {
        for _ in 0..2 {
            let mut rng = MTRand::with_seed(clock.now as u32);
            let mut spec = PottedPlant::default();
            spec.initialize_potted_plant(SeedType::SeedMarigold, &mut rng);
            // ref: 2093-2096 -- a random variation and a fixed feed count
            spec.draw_variation = DrawVariation::try_from(rand_range(session, 2, 12))
                .unwrap_or(DrawVariation::VariationMarigoldWhite);
            spec.feedings_per_grow = 3;
            let mut events = Vec::new();
            add_potted_plant(session, &spec, &mut rng, &mut events);
        }
    }
    true
}

/// ref: RandRangeInt(min,max) via the session RNG
fn rand_range(session: &mut dyn ZenSession, min: i32, max: i32) -> i32 {
    session.rng().next_bounded((max - min + 1) as u32) as i32 + min
}
