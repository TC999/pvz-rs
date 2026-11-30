//! `user<N>.dat` — per-profile progress records.
//!
//! Clean-room translation of `src/Lawn/System/PlayerInfo.{h,cpp}`:
//! - `PlayerInfo::SyncSummary` (PlayerInfo.cpp:69-74) — name + use-sequence +
//!   id, the only part `users.dat` stores,
//! - `PlayerInfo::SyncDetails` (76-213) — the whole `user<N>.dat` body,
//!   gated by `gUserVersion = 12`,
//! - `PottedPlant` (PlayerInfo.h:36-66) — 15 fields, **not** a raw struct
//!   dump: the C++ zeroes its padding words (`mPadding1`/`mPadding2`) and
//!   the writer only serializes the real fields, so the on-disk size is 76
//!   bytes, not `sizeof(PottedPlant)` = 88. This is the layout the
//!   `pvzp-v4-converter.py` `POTTED_PLANT_SCHEMA` (line 617-633) and
//!   `SyncPottedPlantPortable` (SaveGame.cpp:606-623) both describe.
//!
//! Compatibility notes:
//! - the Zombatar tail (accepted flag / head count / raw 0x48-byte records /
//!   0x14 mini-game flags / created-before flag) is read inside a try block:
//!   a file that ends before it loads fine with those fields zeroed, which is
//!   how pre-Zombatar saves stay readable (PlayerInfo.cpp:145-183),
//! - the 0x14 mini-game flag bytes are **derived** on save from
//!   `mChallengeRecords[0x0F..0x0F+20] > 0` and discarded on load
//!   (PlayerInfo.cpp:167, 201-208),
//! - `mShownAchievements` is not stored; it is re-derived as
//!   `mEarnedAchievements` on load (PlayerInfo.cpp:140-141).

use crate::enums::{
    DrawVariation, GameMode, GardenType, PottedPlantAge, PottedPlantNeed, SeedType,
};
use crate::rng::MTRand;
use crate::save::datasync::{DataError, DataSync};

/// ref: gUserVersion (PlayerInfo.cpp:35)
pub const USER_FILE_VERSION: i32 = 12;
/// ref: MAX_POTTED_PLANTS (PlayerInfo.h:25)
pub const MAX_POTTED_PLANTS: usize = 200;
/// ref: PURCHASE_COUNT_OFFSET (PlayerInfo.h:26) — purchases above this value
/// store a remaining-charge count instead of a purchase flag
pub const PURCHASE_COUNT_OFFSET: u32 = 1000;
/// ref: ZOMBATAR_RECORD_SIZE (PlayerInfo.h:27)
pub const ZOMBATAR_RECORD_SIZE: usize = 0x48;
/// ref: MAX_ZOMBATAR_HEADS (PlayerInfo.h:28)
pub const MAX_ZOMBATAR_HEADS: u32 = 100;
/// ref: the fixed array extents in PlayerInfo.h:78-79
pub const CHALLENGE_RECORD_COUNT: usize = 100;
pub const PURCHASE_COUNT: usize = 80;
/// ref: the 20 achievement slots (PlayerInfo.cpp:134)
pub const NUM_ACHIEVEMENTS: usize = 20;
/// ref: `uint8_t aMiniGameFlags[0x14]` (PlayerInfo.cpp:167/202)
pub const MINI_GAME_FLAGS_SIZE: usize = 0x14;
/// ref: NUM_CHALLENGE_MODES = NUM_GAME_MODES - 1 (ChallengeScreen.h:31);
/// the C++ enum ends at GAMEMODE_INTRO (72) followed by NUM_GAME_MODES (73)
pub const NUM_CHALLENGE_MODES: i32 = GameMode::GamemodeIntro as i32;

/// ref: PottedPlant::FacingDirection (PlayerInfo.h:39-43) — a nested enum, so
/// it lives here rather than in `enums.rs`
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[repr(i32)]
pub enum FacingDirection {
    #[default]
    FacingRight = 0,
    FacingLeft = 1,
}

impl FacingDirection {
    pub const ALL: [FacingDirection; 2] =
        [FacingDirection::FacingRight, FacingDirection::FacingLeft];
}

impl TryFrom<i32> for FacingDirection {
    type Error = i32;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(FacingDirection::FacingRight),
            1 => Ok(FacingDirection::FacingLeft),
            other => Err(other),
        }
    }
}

impl EnumValue for FacingDirection {
    fn to_i32(self) -> i32 {
        self as i32
    }

    fn from_i32(value: i32) -> Result<Self, i32> {
        Self::try_from(value)
    }
}

/// One zen-garden pot. Field order here **is** the file order.
///
/// **Two different layouts serialize this struct**, and they are not the same:
/// - `user*.dat` uses `SyncBytes(&mPottedPlant[i], sizeof(PottedPlant))`
///   (PlayerInfo.cpp:129) — a raw memory dump, so the two explicit alignment
///   fields `mPadding1` (+0x14) and `mPadding2` (+0x34) ARE written and the
///   record is 88 bytes. Verified against the original game's save:
///   a 32-pot profile is 3702 bytes = 886 + 32 * 88.
/// - the Coin's `mPottedPlantSpec` field uses `SyncPottedPlantPortable`
///   (SaveGame.cpp:606-623), a compact 15-field walk totalling 80 bytes.
/// `sync` below is the **user-file** (88-byte) form.
///
/// ref: class PottedPlant (PlayerInfo.h:36-66).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PottedPlant {
    pub seed_type: SeedType,
    pub which_zen_garden: GardenType,
    pub x: i32,
    pub y: i32,
    pub facing: FacingDirection,
    pub last_watered_time: i64,
    pub draw_variation: DrawVariation,
    pub plant_age: PottedPlantAge,
    pub times_fed: i32,
    pub feedings_per_grow: i32,
    pub plant_need: PottedPlantNeed,
    pub last_need_fulfilled_time: i64,
    pub last_fertilized_time: i64,
    pub last_chocolate_time: i64,
    pub future_attribute: i64,
}

/// ref: the C++ `memset(this, 0, sizeof(PottedPlant))` zero-fills every
/// field; enum value 0 is `SEED_NONE`/`GARDEN_MAIN`/`FACING_RIGHT`/
/// `VARIATION_NORMAL`/`PLANTAGE_SPROUT`/`PLANTNEED_NONE`, so this Default
/// is exactly the zeroed struct.
impl Default for PottedPlant {
    fn default() -> Self {
        Self {
            seed_type: SeedType::SeedNone,
            which_zen_garden: GardenType::GardenMain,
            x: 0,
            y: 0,
            facing: FacingDirection::FacingRight,
            last_watered_time: 0,
            draw_variation: DrawVariation::VariationNormal,
            plant_age: PottedPlantAge::PlantageSprout,
            times_fed: 0,
            feedings_per_grow: 0,
            plant_need: PottedPlantNeed::PlantneedNone,
            last_need_fulfilled_time: 0,
            last_fertilized_time: 0,
            last_chocolate_time: 0,
            future_attribute: 0,
        }
    }
}

impl PottedPlant {
    /// ref: `sizeof(PottedPlant)` (PlayerInfo.h:36-66) — the user-file record
    /// size, including the two alignment fields at +0x14 and +0x34.
    pub const SERIALIZED_SIZE: usize = 88;

    /// ref: SyncPottedPlantPortable (SaveGame.cpp:606-623) — the *compact*
    /// 15-field layout used by the Coin's `mPottedPlantSpec`, which omits the
    /// two padding words. Not used for `user*.dat`.
    pub const PORTABLE_FIELD_SIZE: usize = 80;

    /// ref: PottedPlant::InitializePottedPlant (PlayerInfo.cpp:314-329).
    /// The C++ `memset(this, 0, sizeof(PottedPlant))` zeroes the padding too;
    /// the Rust struct has no padding, so `Default` is the equivalent.
    pub fn initialize_potted_plant(&mut self, seed_type: SeedType, rng: &mut MTRand) {
        *self = PottedPlant::default();
        self.seed_type = seed_type;
        self.draw_variation = DrawVariation::VariationNormal;
        self.last_watered_time = 0;
        // ref: RandRangeInt(FACING_RIGHT, FACING_LEFT) — inclusive both ends
        self.facing = if rand_range_int(rng, 0, 1) == 0 {
            FacingDirection::FacingRight
        } else {
            FacingDirection::FacingLeft
        };
        self.plant_age = PottedPlantAge::PlantageSprout;
        self.times_fed = 0;
        self.which_zen_garden = GardenType::GardenMain;
        // ref: RandRangeInt(3, 5)
        self.feedings_per_grow = rand_range_int(rng, 3, 5);
        self.plant_need = PottedPlantNeed::PlantneedNone;
        self.last_need_fulfilled_time = 0;
        self.last_fertilized_time = 0;
        self.last_chocolate_time = 0;
    }

    /// ref: PlayerInfo.cpp:125-131 — `SyncBytes(&mPottedPlant[i],
    /// sizeof(PottedPlant))`, a raw memory dump of the whole struct.
    ///
    /// The C++ `PottedPlant` is:
    /// ```text
    ///   +0x00 SeedType        mSeedType            (i32)
    ///   +0x04 GardenType      mWhichZenGarden      (i32)
    ///   +0x08 int32_t         mX
    ///   +0x0C int32_t         mY
    ///   +0x10 FacingDirection mFacing              (i32)
    ///   +0x14 uint32_t        mPadding1            <- written, always 0
    ///   +0x18 int64_t         mLastWateredTime
    ///   +0x20 DrawVariation   mDrawVariation       (i32)
    ///   +0x24 PottedPlantAge  mPlantAge            (i32)
    ///   +0x28 int32_t         mTimesFed
    ///   +0x2C int32_t         mFeedingsPerGrow
    ///   +0x30 PottedPlantNeed mPlantNeed           (i32)
    ///   +0x34 uint32_t        mPadding2            <- written, always 0
    ///   +0x38 int64_t         mLastNeedFulfilledTime
    ///   +0x40 int64_t         mLastFertilizedTime
    ///   +0x48 int64_t         mLastChocolateTime
    ///   +0x50 int64_t         mFutureAttribute[1]
    ///   = 0x58 = 88 bytes
    /// ```
    /// The two padding words are part of the on-disk record; `InitializePottedPlant`
    /// memsets the whole struct, so they are always zero in practice, but they
    /// still occupy their bytes and must be read and written.
    pub fn sync(&mut self, sync: &mut DataSync<'_>) -> Result<(), DataError> {
        sync_enum32(sync, &mut self.seed_type, "PottedPlant.mSeedType")?;
        sync_enum32(
            sync,
            &mut self.which_zen_garden,
            "PottedPlant.mWhichZenGarden",
        )?;
        sync.sync_i32(&mut self.x)?;
        sync.sync_i32(&mut self.y)?;
        sync_enum32(sync, &mut self.facing, "PottedPlant.mFacing")?;
        // ref: +0x14 mPadding1 — alignment filler, always written as 0
        let mut padding1 = 0u32;
        sync.sync_u32(&mut padding1)?;
        sync.sync_i64(&mut self.last_watered_time)?;
        sync_enum32(sync, &mut self.draw_variation, "PottedPlant.mDrawVariation")?;
        sync_enum32(sync, &mut self.plant_age, "PottedPlant.mPlantAge")?;
        sync.sync_i32(&mut self.times_fed)?;
        sync.sync_i32(&mut self.feedings_per_grow)?;
        sync_enum32(sync, &mut self.plant_need, "PottedPlant.mPlantNeed")?;
        // ref: +0x34 mPadding2 — alignment filler, always written as 0
        let mut padding2 = 0u32;
        sync.sync_u32(&mut padding2)?;
        sync.sync_i64(&mut self.last_need_fulfilled_time)?;
        sync.sync_i64(&mut self.last_fertilized_time)?;
        sync.sync_i64(&mut self.last_chocolate_time)?;
        sync.sync_i64(&mut self.future_attribute)?;
        Ok(())
    }

    /// ref: SyncPottedPlantPortable (SaveGame.cpp:606-623) — the compact
    /// 15-field layout (no padding) used inside a Coin's `mPottedPlantSpec`.
    pub fn sync_portable(&mut self, sync: &mut DataSync<'_>) -> Result<(), DataError> {
        sync_enum32(sync, &mut self.seed_type, "PottedPlant.mSeedType")?;
        sync_enum32(
            sync,
            &mut self.which_zen_garden,
            "PottedPlant.mWhichZenGarden",
        )?;
        sync.sync_i32(&mut self.x)?;
        sync.sync_i32(&mut self.y)?;
        sync_enum32(sync, &mut self.facing, "PottedPlant.mFacing")?;
        sync.sync_i64(&mut self.last_watered_time)?;
        sync_enum32(sync, &mut self.draw_variation, "PottedPlant.mDrawVariation")?;
        sync_enum32(sync, &mut self.plant_age, "PottedPlant.mPlantAge")?;
        sync.sync_i32(&mut self.times_fed)?;
        sync.sync_i32(&mut self.feedings_per_grow)?;
        sync_enum32(sync, &mut self.plant_need, "PottedPlant.mPlantNeed")?;
        sync.sync_i64(&mut self.last_need_fulfilled_time)?;
        sync.sync_i64(&mut self.last_fertilized_time)?;
        sync.sync_i64(&mut self.last_chocolate_time)?;
        sync.sync_i64(&mut self.future_attribute)?;
        Ok(())
    }
}

/// ref: RandRangeInt (PvzpCommon.cpp:381-385) — `Rand(max-min+1) + min`.
fn rand_range_int(rng: &mut MTRand, min: i32, max: i32) -> i32 {
    assert!(min <= max, "RandRangeInt({min}, {max})");
    rng.next_bounded((max - min + 1) as u32) as i32 + min
}

/// The `#[repr(i32)]` discriminator of a translated enum, used to carry an
/// enum value through a `SyncEnum32` field. Implemented by every `enums.rs`
/// enum via the `repr_i32_enums!` macro.
pub trait EnumValue: Copy {
    fn to_i32(self) -> i32;
    fn from_i32(value: i32) -> Result<Self, i32>;
}

/// ref: SyncEnum32 (SaveGame.cpp:548-556) — an i32 discriminator; unknown
/// values are rejected instead of silently coerced.
pub(crate) fn sync_enum32<E>(
    sync: &mut DataSync<'_>,
    value: &mut E,
    field: &'static str,
) -> Result<(), DataError>
where
    E: EnumValue,
{
    let mut raw = value.to_i32();
    sync.sync_i32(&mut raw)?;
    if sync.is_reading() {
        *value = E::from_i32(raw).map_err(|v| DataError::BadEnum { field, value: v })?;
    }
    Ok(())
}

/// A profile: identity (`SyncSummary`) plus progress (`SyncDetails`).
/// ref: class PlayerInfo (PlayerInfo.h:69-123)
#[derive(Debug, Clone, PartialEq)]
pub struct PlayerInfo {
    // --- SyncSummary (PlayerInfo.cpp:69-74) ---
    pub name: String,
    pub use_seq: u32,
    pub id: u32,
    // --- SyncDetails (PlayerInfo.cpp:91-122) ---
    pub level: i32,
    pub coins: i32,
    pub finished_adventure: u32,
    pub challenge_records: [u32; CHALLENGE_RECORD_COUNT],
    pub purchases: [u32; PURCHASE_COUNT],
    pub play_time_active_player: u32,
    pub play_time_inactive_player: u32,
    pub has_used_cheat_keys: i32,
    pub has_woken_stinky: i32,
    pub didnt_purchase_packet_upgrade: i32,
    pub last_stinky_chocolate_time: u32,
    pub stinky_pos_x: i32,
    pub stinky_pos_y: i32,
    pub has_unlocked_minigames: i32,
    pub has_unlocked_puzzle_mode: i32,
    pub has_new_mini_game: i32,
    pub has_new_scary_potter: i32,
    pub has_new_izombie: i32,
    pub has_new_survival: i32,
    pub has_unlocked_survival_mode: i32,
    pub needs_message_on_game_selector: i32,
    pub needs_magic_taco_reward: i32,
    pub has_seen_stinky: i32,
    pub has_seen_upsell: i32,
    pub placeholder_player_stats: i32,
    /// ref: mPottedPlant[200] + mNumPottedPlants — only the first N are stored
    pub potted_plants: Vec<PottedPlant>,
    pub earned_achievements: [bool; NUM_ACHIEVEMENTS],
    pub shown_achievements: [bool; NUM_ACHIEVEMENTS],
    pub zombatar_accepted: u8,
    pub zombatar_head_count: u32,
    /// raw `0x48 * count` Zombatar records
    pub zombatar_data: Vec<u8>,
    pub zombatar_created_before: u8,
}

fn zeroed<T: Copy + Default, const N: usize>() -> [T; N] {
    std::array::from_fn(|_| T::default())
}

impl Default for PlayerInfo {
    fn default() -> Self {
        Self::new()
    }
}

impl PlayerInfo {
    /// ref: PlayerInfo::PlayerInfo (PlayerInfo.cpp:64-67) → Reset()
    pub fn new() -> Self {
        let mut info = Self {
            name: String::new(),
            use_seq: 0,
            id: 0,
            level: 0,
            coins: 0,
            finished_adventure: 0,
            challenge_records: zeroed(),
            purchases: zeroed(),
            play_time_active_player: 0,
            play_time_inactive_player: 0,
            has_used_cheat_keys: 0,
            has_woken_stinky: 0,
            didnt_purchase_packet_upgrade: 0,
            last_stinky_chocolate_time: 0,
            stinky_pos_x: 0,
            stinky_pos_y: 0,
            has_unlocked_minigames: 0,
            has_unlocked_puzzle_mode: 0,
            has_new_mini_game: 0,
            has_new_scary_potter: 0,
            has_new_izombie: 0,
            has_new_survival: 0,
            has_unlocked_survival_mode: 0,
            needs_message_on_game_selector: 0,
            needs_magic_taco_reward: 0,
            has_seen_stinky: 0,
            has_seen_upsell: 0,
            placeholder_player_stats: 0,
            potted_plants: Vec::new(),
            earned_achievements: [false; NUM_ACHIEVEMENTS],
            shown_achievements: [false; NUM_ACHIEVEMENTS],
            zombatar_accepted: 0,
            zombatar_head_count: 0,
            zombatar_data: Vec::new(),
            zombatar_created_before: 0,
        };
        info.reset();
        info
    }

    /// ref: PlayerInfo::Reset (PlayerInfo.cpp:264-299) — note `mLevel = 1`
    /// while everything else is zeroed, and the name/id survive.
    pub fn reset(&mut self) {
        self.level = 1;
        self.coins = 0;
        self.finished_adventure = 0;
        self.challenge_records = zeroed();
        self.purchases = zeroed();
        self.play_time_active_player = 0;
        self.play_time_inactive_player = 0;
        self.has_used_cheat_keys = 0;
        self.has_woken_stinky = 0;
        self.didnt_purchase_packet_upgrade = 0;
        self.last_stinky_chocolate_time = 0;
        self.stinky_pos_x = 0;
        self.stinky_pos_y = 0;
        self.has_unlocked_minigames = 0;
        self.has_unlocked_puzzle_mode = 0;
        self.has_new_mini_game = 0;
        self.has_new_scary_potter = 0;
        self.has_new_izombie = 0;
        self.has_new_survival = 0;
        self.has_unlocked_survival_mode = 0;
        self.needs_message_on_game_selector = 0;
        self.needs_magic_taco_reward = 0;
        self.has_seen_stinky = 0;
        self.has_seen_upsell = 0;
        self.placeholder_player_stats = 0;
        self.potted_plants.clear();
        self.earned_achievements = [false; NUM_ACHIEVEMENTS];
        self.shown_achievements = [false; NUM_ACHIEVEMENTS];
        self.zombatar_accepted = 0;
        self.zombatar_head_count = 0;
        self.zombatar_data.clear();
        self.zombatar_created_before = 0;
    }

    /// ref: PlayerInfo::AddCoins (PlayerInfo.cpp:301-305) — clamped to
    /// [0, 99999]; the C++ `std::clamp` on a possibly negative amount.
    pub fn add_coins(&mut self, amount: i32) {
        self.coins = self.coins.saturating_add(amount).clamp(0, 99999);
    }

    /// ref: PlayerInfo::ResetChallengeRecord (PlayerInfo.cpp:307-312)
    pub fn reset_challenge_record(&mut self, game_mode: GameMode) {
        let index = game_mode as i32 - GameMode::GamemodeSurvivalNormalStage1 as i32;
        assert!(
            (0..=NUM_CHALLENGE_MODES).contains(&index),
            "ResetChallengeRecord({game_mode:?}) out of range"
        );
        self.challenge_records[index as usize] = 0;
    }

    pub fn get_level(&self) -> i32 {
        self.level
    }

    pub fn set_level(&mut self, level: i32) {
        self.level = level;
    }

    /// ref: mNumPottedPlants (the C++ keeps it in sync with the array length)
    pub fn num_potted_plants(&self) -> i32 {
        self.potted_plants.len() as i32
    }

    /// ref: PlayerInfo::SyncSummary (PlayerInfo.cpp:69-74)
    pub fn sync_summary(&mut self, sync: &mut DataSync<'_>) -> Result<(), DataError> {
        sync.sync_string(&mut self.name)?;
        sync.sync_u32(&mut self.use_seq)?;
        sync.sync_u32(&mut self.id)?;
        Ok(())
    }

    /// ref: PlayerInfo::SyncDetails (PlayerInfo.cpp:76-213)
    pub fn sync_details(&mut self, sync: &mut DataSync<'_>) -> Result<(), DataError> {
        if sync.is_reading() {
            self.reset();
        }

        // ref: int aVersion = gUserVersion; SyncUInt32(aVersion); SetVersion()
        let mut version = USER_FILE_VERSION;
        sync.sync_i32(&mut version)?;
        sync.set_version(version);
        if version != USER_FILE_VERSION {
            // ref: a version mismatch leaves the freshly Reset() record alone
            return Ok(());
        }

        sync.sync_i32(&mut self.level)?;
        sync.sync_i32(&mut self.coins)?;
        sync.sync_u32(&mut self.finished_adventure)?;
        for record in self.challenge_records.iter_mut() {
            sync.sync_u32(record)?;
        }
        for purchase in self.purchases.iter_mut() {
            sync.sync_u32(purchase)?;
        }
        sync.sync_u32(&mut self.play_time_active_player)?;
        sync.sync_u32(&mut self.play_time_inactive_player)?;
        sync.sync_i32(&mut self.has_used_cheat_keys)?;
        sync.sync_i32(&mut self.has_woken_stinky)?;
        sync.sync_i32(&mut self.didnt_purchase_packet_upgrade)?;
        sync.sync_u32(&mut self.last_stinky_chocolate_time)?;
        sync.sync_i32(&mut self.stinky_pos_x)?;
        sync.sync_i32(&mut self.stinky_pos_y)?;
        sync.sync_i32(&mut self.has_unlocked_minigames)?;
        sync.sync_i32(&mut self.has_unlocked_puzzle_mode)?;
        sync.sync_i32(&mut self.has_new_mini_game)?;
        sync.sync_i32(&mut self.has_new_scary_potter)?;
        sync.sync_i32(&mut self.has_new_izombie)?;
        sync.sync_i32(&mut self.has_new_survival)?;
        sync.sync_i32(&mut self.has_unlocked_survival_mode)?;
        sync.sync_i32(&mut self.needs_message_on_game_selector)?;
        sync.sync_i32(&mut self.needs_magic_taco_reward)?;
        sync.sync_i32(&mut self.has_seen_stinky)?;
        sync.sync_i32(&mut self.has_seen_upsell)?;
        sync.sync_i32(&mut self.placeholder_player_stats)?;

        // ref: SyncUInt32(mNumPottedPlants) then that many PottedPlant records
        let mut num_potted = self.potted_plants.len() as i32;
        sync.sync_i32(&mut num_potted)?;
        if sync.is_reading() {
            if !(0..=MAX_POTTED_PLANTS as i32).contains(&num_potted) {
                return Err(DataError::TooManyPottedPlants {
                    count: num_potted,
                    max: MAX_POTTED_PLANTS as i32,
                });
            }
            self.potted_plants = vec![PottedPlant::default(); num_potted as usize];
        }
        for plant in self.potted_plants.iter_mut() {
            plant.sync(sync)?;
        }

        // ref: achievements are 20 x 16-bit 0/1 values (PlayerInfo.cpp:133-143)
        for i in 0..NUM_ACHIEVEMENTS {
            let mut value: u16 = if self.earned_achievements[i] { 1 } else { 0 };
            sync.sync_u16(&mut value)?;
            if sync.is_reading() {
                self.earned_achievements[i] = value != 0;
                self.shown_achievements[i] = self.earned_achievements[i];
            }
        }

        if sync.is_reading() {
            // ref: the Zombatar tail sits in a try block so that saves written
            // before the Zombatar feature still load (PlayerInfo.cpp:145-183)
            if self.sync_zombatar_tail(sync).is_err() {
                self.zombatar_accepted = 0;
                self.zombatar_head_count = 0;
                self.zombatar_data.clear();
                self.zombatar_created_before = 0;
            }
            return Ok(());
        }

        self.sync_zombatar_tail(sync)
    }

    /// ref: the Zombatar block of SyncDetails (PlayerInfo.cpp:145-212)
    fn sync_zombatar_tail(&mut self, sync: &mut DataSync<'_>) -> Result<(), DataError> {
        if sync.is_reading() {
            let mut accepted = 0u8;
            sync.sync_u8(&mut accepted)?;
            self.zombatar_accepted = if accepted != 0 { 1 } else { 0 };

            let mut head_count = 0u32;
            sync.sync_u32(&mut head_count)?;
            if head_count > MAX_ZOMBATAR_HEADS {
                return Err(DataError::TooManyZombatarHeads {
                    count: head_count,
                    max: MAX_ZOMBATAR_HEADS,
                });
            }
            self.zombatar_head_count = head_count;
            let bytes = head_count as usize * ZOMBATAR_RECORD_SIZE;
            self.zombatar_data = vec![0u8; bytes];
            if bytes > 0 {
                sync.sync_bytes(&mut self.zombatar_data)?;
            }

            // ref: `uint8_t aMiniGameFlags[0x14]` — consumed and discarded
            let mut flags = [0u8; MINI_GAME_FLAGS_SIZE];
            sync.sync_bytes(&mut flags)?;

            let mut created_before = 0u8;
            sync.sync_u8(&mut created_before)?;
            self.zombatar_created_before = if created_before != 0 { 1 } else { 0 };
            return Ok(());
        }

        let mut accepted = if self.zombatar_accepted != 0 { 1u8 } else { 0 };
        sync.sync_u8(&mut accepted)?;
        self.zombatar_accepted = accepted;

        // ref: the writer re-derives the head count from the data length and
        // clamps it, truncating the tail (PlayerInfo.cpp:189-194)
        let mut head_count = (self.zombatar_data.len() / ZOMBATAR_RECORD_SIZE) as u32;
        if head_count > MAX_ZOMBATAR_HEADS {
            head_count = MAX_ZOMBATAR_HEADS;
            self.zombatar_data
                .truncate(head_count as usize * ZOMBATAR_RECORD_SIZE);
        }
        self.zombatar_head_count = head_count;
        let data_bytes = head_count as usize * ZOMBATAR_RECORD_SIZE;
        sync.sync_u32(&mut head_count)?;
        if data_bytes > 0 {
            sync.sync_bytes(&mut self.zombatar_data[..data_bytes])?;
        }

        // ref: mini-game flags are derived from mChallengeRecords[0x0F..]
        let mut flags = [0u8; MINI_GAME_FLAGS_SIZE];
        for (i, flag) in flags.iter_mut().enumerate() {
            *flag = if self.challenge_records[0x0F + i] > 0 {
                1
            } else {
                0
            };
        }
        sync.sync_bytes(&mut flags)?;

        let mut created_before = if self.zombatar_created_before != 0 {
            1u8
        } else {
            0
        };
        sync.sync_u8(&mut created_before)?;
        self.zombatar_created_before = created_before;
        Ok(())
    }

    /// ref: PlayerInfo::SaveDetails (PlayerInfo.cpp:238-248) — the file body.
    pub fn save_details(&self) -> Vec<u8> {
        let mut out = Vec::new();
        let mut sync = DataSync::writer(&mut out);
        let mut copy = self.clone();
        copy.sync_details(&mut sync)
            .expect("writing a user record cannot fail");
        out
    }

    /// ref: PlayerInfo::LoadDetails (PlayerInfo.cpp:215-236) — a corrupt or
    /// short file resets the profile rather than failing the load.
    pub fn load_details(&mut self, data: &[u8]) {
        if self.try_load_details(data).is_err() {
            self.reset();
        }
    }

    /// The fallible half of `load_details`, for tests and diagnostics.
    pub fn try_load_details(&mut self, data: &[u8]) -> Result<(), DataError> {
        let mut sync = DataSync::reader(data);
        self.sync_details(&mut sync)
    }

    /// ref: GetAppDataPath(format!("userdata/user{}.dat", mId)) — path only,
    /// the caller owns the filesystem.
    pub fn user_file_name(id: u32) -> String {
        format!("userdata/user{id}.dat")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::save::datasync::read_record;

    fn sample_profile() -> PlayerInfo {
        let mut info = PlayerInfo::new();
        info.name = "Crazy Dave".to_string();
        info.use_seq = 7;
        info.id = 3;
        info.level = 42;
        info.coins = 12345;
        info.finished_adventure = 1;
        info.challenge_records[0] = 1;
        info.challenge_records[0x0F] = 2;
        info.challenge_records[0x0F + 19] = 1;
        info.purchases[0] = 1;
        info.purchases[STORE_ITEM_TREE_FOOD_INDEX] = PURCHASE_COUNT_OFFSET + 5;
        info.play_time_active_player = 900;
        info.play_time_inactive_player = 100;
        info.has_seen_stinky = 1;
        info.earned_achievements[3] = true;
        let mut rng = MTRand::with_seed(99);
        let mut plant = PottedPlant::default();
        plant.initialize_potted_plant(SeedType::SeedSunflower, &mut rng);
        plant.x = 12;
        plant.y = 34;
        plant.last_watered_time = 1_700_000_000;
        info.potted_plants.push(plant);
        info.zombatar_accepted = 1;
        info.zombatar_data = vec![0xAB; ZOMBATAR_RECORD_SIZE * 2];
        info.zombatar_created_before = 1;
        info
    }

    /// ref: StoreItem::STORE_ITEM_TREE_FOOD — only the index matters here
    const STORE_ITEM_TREE_FOOD_INDEX: usize = 6;

    #[test]
    fn reset_starts_at_level_one() {
        let info = PlayerInfo::new();
        assert_eq!(info.level, 1);
        assert_eq!(info.coins, 0);
        assert_eq!(info.num_potted_plants(), 0);
        assert!(!info.earned_achievements[0]);
    }

    #[test]
    fn details_roundtrip_is_byte_stable() {
        let info = sample_profile();
        let bytes = info.save_details();
        let mut back = PlayerInfo::new();
        back.try_load_details(&bytes).unwrap();

        // identity comes from SyncSummary, which is not part of this record
        assert_eq!(back.name, "");
        assert_eq!(back.id, 0);
        assert_eq!(back.level, info.level);
        assert_eq!(back.coins, info.coins);
        assert_eq!(back.finished_adventure, 1);
        assert_eq!(back.challenge_records, info.challenge_records);
        assert_eq!(back.purchases, info.purchases);
        assert_eq!(back.play_time_active_player, 900);
        assert_eq!(back.potted_plants.len(), 1);
        assert_eq!(back.potted_plants[0], info.potted_plants[0]);
        assert!(back.earned_achievements[3]);
        // mShownAchievements is re-derived from mEarnedAchievements on load
        assert!(back.shown_achievements[3]);
        assert_eq!(back.zombatar_data, info.zombatar_data);
        assert_eq!(back.zombatar_accepted, 1);
        assert_eq!(back.zombatar_created_before, 1);

        // and re-saving reproduces the exact same bytes
        assert_eq!(back.save_details(), bytes);
    }

    #[test]
    fn record_size_matches_the_field_layout() {
        // 1 version + 3 header + 100 challenge + 80 purchase + 25 stats
        // + 1 potted count + achievements + zombatar tail
        let info = PlayerInfo::new();
        let bytes = info.save_details();
        let expected = 4                       // version
            + 4 + 4 + 4                        // level, coins, finishedAdventure
            + 100 * 4                          // challenge records
            + 80 * 4                           // purchases
            + 20 * 4                           // the 20 scalar flags/counters
            + 4                                // mNumPottedPlants
            + 20 * 2                           // achievements (u16 each)
            + 1 + 4 + MINI_GAME_FLAGS_SIZE + 1; // zombatar tail, 0 heads
        assert_eq!(bytes.len(), expected);
    }

    #[test]
    fn potted_plant_record_is_88_bytes() {
        // ref: PlayerInfo.cpp:129 writes sizeof(PottedPlant), which includes
        // the two alignment words. Confirmed against the original game's save:
        // a 32-pot profile is 3702 bytes = 886 + 32 * 88.
        let mut info = PlayerInfo::new();
        info.potted_plants.push(PottedPlant::default());
        let with_one = info.save_details().len();
        info.potted_plants.clear();
        let without = info.save_details().len();
        assert_eq!(with_one - without, PottedPlant::SERIALIZED_SIZE);
        assert_eq!(PottedPlant::SERIALIZED_SIZE, 88);
        // the compact Coin variant is the 15-field form without padding
        assert_eq!(PottedPlant::PORTABLE_FIELD_SIZE, 80);
    }

    #[test]
    fn potted_plant_padding_words_are_written_and_zero() {
        // the +0x14 and +0x34 alignment words occupy real bytes in the record
        let mut info = PlayerInfo::new();
        info.potted_plants.push(PottedPlant::default());
        let bytes = info.save_details();
        // the plant record starts right after mNumPottedPlants at offset 816+4
        let plant = &bytes[820..820 + PottedPlant::SERIALIZED_SIZE];
        assert_eq!(&plant[20..24], &0u32.to_le_bytes(), "+0x14 mPadding1");
        assert_eq!(&plant[52..56], &0u32.to_le_bytes(), "+0x34 mPadding2");
    }

    #[test]
    fn mini_game_flags_are_derived_from_challenge_records() {
        let mut info = PlayerInfo::new();
        info.challenge_records[0x0F] = 3;
        let bytes = info.save_details();
        // the flag block sits right before the trailing created-before byte
        let flags_start = bytes.len() - 1 - MINI_GAME_FLAGS_SIZE;
        assert_eq!(bytes[flags_start], 1);
        assert_eq!(bytes[flags_start + 1], 0);
        assert_eq!(bytes[flags_start + 19], 0);

        // and they are discarded on load — only the challenge records survive
        let mut back = PlayerInfo::new();
        back.try_load_details(&bytes).unwrap();
        assert_eq!(back.challenge_records[0x0F], 3);
    }

    #[test]
    fn missing_zombatar_tail_still_loads() {
        let mut info = PlayerInfo::new();
        info.level = 5;
        let bytes = info.save_details();
        // cut the whole Zombatar tail (1 + 4 + 0x14 + 1 bytes with 0 heads)
        let cut = bytes.len() - (1 + 4 + MINI_GAME_FLAGS_SIZE + 1);
        let mut back = PlayerInfo::new();
        back.try_load_details(&bytes[..cut]).unwrap();
        assert_eq!(back.level, 5);
        assert_eq!(back.zombatar_accepted, 0);
        assert_eq!(back.zombatar_head_count, 0);
        assert!(back.zombatar_data.is_empty());
    }

    #[test]
    fn truncated_file_resets_the_profile() {
        let info = sample_profile();
        let bytes = info.save_details();
        let mut back = sample_profile();
        back.load_details(&bytes[..bytes.len() / 2]);
        // ref: LoadDetails catches DataReaderException and calls Reset()
        assert_eq!(back.level, 1);
        assert_eq!(back.coins, 0);
        assert!(back.potted_plants.is_empty());
    }

    #[test]
    fn wrong_version_is_ignored_not_an_error() {
        let mut info = sample_profile();
        let mut bytes = info.save_details();
        bytes[..4].copy_from_slice(&11i32.to_le_bytes());
        let mut back = PlayerInfo::new();
        back.try_load_details(&bytes).unwrap();
        // ref: the record is Reset()ed and the mismatched body is not read
        assert_eq!(back.level, 1);
        assert_eq!(back.coins, 0);
        // writing again always stamps the current version
        assert_eq!(&back.save_details()[..4], &12i32.to_le_bytes());
        info.name.clear();
    }

    #[test]
    fn summary_is_name_use_seq_and_id() {
        let mut info = PlayerInfo::new();
        info.name = "Penny".to_string();
        info.use_seq = 4;
        info.id = 9;
        let bytes = crate::save::datasync::write_record(|s| info.sync_summary(s)).unwrap();
        assert_eq!(&bytes[..2], &5u16.to_le_bytes());
        assert_eq!(&bytes[2..7], b"Penny");
        assert_eq!(&bytes[7..11], &4u32.to_le_bytes());
        assert_eq!(&bytes[11..15], &9u32.to_le_bytes());

        let mut back = PlayerInfo::new();
        read_record(&bytes, |s| back.sync_summary(s)).unwrap();
        assert_eq!(back.name, "Penny");
        assert_eq!(back.use_seq, 4);
        assert_eq!(back.id, 9);
    }

    #[test]
    fn add_coins_clamps_to_the_documented_range() {
        let mut info = PlayerInfo::new();
        info.add_coins(999_999);
        assert_eq!(info.coins, 99_999);
        info.add_coins(-999_999);
        assert_eq!(info.coins, 0);
    }

    #[test]
    fn reset_challenge_record_indexes_from_survival_stage_one() {
        let mut info = PlayerInfo::new();
        info.challenge_records.fill(7);
        info.reset_challenge_record(GameMode::GamemodeSurvivalNormalStage1);
        assert_eq!(info.challenge_records[0], 0);
        info.reset_challenge_record(GameMode::GamemodeChallengeWarAndPeas);
        assert_eq!(info.challenge_records[15], 0);
        assert_eq!(info.challenge_records[1], 7);
    }

    #[test]
    fn potted_plant_initialization_uses_the_seeded_rng() {
        let mut a = PottedPlant::default();
        let mut b = PottedPlant::default();
        a.initialize_potted_plant(SeedType::SeedMarigold, &mut MTRand::with_seed(4));
        b.initialize_potted_plant(SeedType::SeedMarigold, &mut MTRand::with_seed(4));
        assert_eq!(a, b);
        assert_eq!(a.seed_type, SeedType::SeedMarigold);
        assert_eq!(a.which_zen_garden, GardenType::GardenMain);
        assert_eq!(a.draw_variation, DrawVariation::VariationNormal);
        assert_eq!(a.plant_age, PottedPlantAge::PlantageSprout);
        assert_eq!(a.plant_need, PottedPlantNeed::PlantneedNone);
        assert!((3..=5).contains(&a.feedings_per_grow));
    }

    #[test]
    fn zombatar_head_count_is_clamped_on_save() {
        let mut info = PlayerInfo::new();
        info.zombatar_data = vec![0u8; ZOMBATAR_RECORD_SIZE * (MAX_ZOMBATAR_HEADS as usize + 5)];
        let bytes = info.save_details();
        let mut back = PlayerInfo::new();
        back.try_load_details(&bytes).unwrap();
        assert_eq!(back.zombatar_head_count, MAX_ZOMBATAR_HEADS);
        assert_eq!(
            back.zombatar_data.len(),
            ZOMBATAR_RECORD_SIZE * MAX_ZOMBATAR_HEADS as usize
        );
    }

    #[test]
    fn oversized_potted_count_is_rejected() {
        let mut info = PlayerInfo::new();
        let mut bytes = info.save_details();
        // mNumPottedPlants lives right before the achievement block
        let offset = bytes.len() - (1 + 4 + MINI_GAME_FLAGS_SIZE + 1) - 20 * 2 - 4;
        bytes[offset..offset + 4].copy_from_slice(&201i32.to_le_bytes());
        let mut back = PlayerInfo::new();
        assert_eq!(
            back.try_load_details(&bytes).unwrap_err(),
            DataError::TooManyPottedPlants {
                count: 201,
                max: MAX_POTTED_PLANTS as i32
            }
        );
        info.level = 0;
    }
}
