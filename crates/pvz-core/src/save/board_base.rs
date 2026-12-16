//! Board base state — the 99 fields `gBoardBaseFields` persists.
//!
//! Clean-room translation of `Board.h:127-250` (the member declarations) and
//! `SaveGame.cpp:1488-1750` (the `BoardBaseFieldId` enum, the
//! `gBoardBaseFields` table and `SyncBoardBasePortable`).
//!
//! Two invariants from the C++ are load-bearing and are asserted here:
//! 1. the field ids are contiguous from 1 and the table is in id order
//!    (`static_assert` at SaveGame.cpp:1710-1717) — the reader indexes the
//!    table directly with `fieldId - 1`, so a reordering silently corrupts
//!    every existing save,
//! 2. a field that fails to read is skipped, not fatal: `ApplyFieldWithSync`
//!    (SaveGame.cpp:1028-1036) reports failure per field and
//!    `SyncBoardBasePortable` ignores the result, so a short/older field
//!    just leaves the value as it was.
//!
//! Members the C++ keeps out of the save are out of the save here too:
//! `mBoardUpdateCounter` (Board.h:180 — it also advances outside
//! `SCENE_PLAYING`, so it is not part of the level state), the entity
//! `DataArray`s (their own chunks), the widget pointers, and `mApp`.

use crate::board::{
    MAX_GRID_SIZE_X, MAX_GRID_SIZE_Y, MAX_ZOMBIES_IN_WAVE as ZOMBIES_IN_WAVE_I32,
    MAX_ZOMBIE_WAVES as ZOMBIE_WAVES_I32,
};
use crate::enums::{
    AdviceType, BackgroundType, BoardResult, DebugTextMode, GridSquareType, PlantRowType,
    TutorialState,
};
use crate::save::datasync::{DataError, DataSync};
use crate::save::player::sync_enum32;

/// ref: NUM_ADVICE_TYPES (ConstEnums.h:95)
pub const NUM_ADVICE_TYPES: usize = 66;
/// ref: mZombieAllowed[100] (Board.h:165)
pub const MAX_ZOMBIE_ALLOWED: usize = 100;
/// ref: mFwooshID[MAX_GRID_SIZE_Y][12] (Board.h:211)
pub const FWOOSH_SLOTS: usize = 12;
/// ref: MAX_ZOMBIE_WAVES (Board.h:45) — the C++ declares it as `int`
pub const MAX_ZOMBIE_WAVES: usize = ZOMBIE_WAVES_I32 as usize;
/// ref: MAX_ZOMBIES_IN_WAVE (Board.h:44)
pub const MAX_ZOMBIES_IN_WAVE: usize = ZOMBIES_IN_WAVE_I32 as usize;

/// ref: class PvzpSmoothArray (PvzpCommon.h:62-69) — the row picker weight
/// history, serialized by `SyncPvzpSmoothArray` (SaveGame.cpp:592-598)
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct SmoothArray {
    pub item: i32,
    pub weight: f32,
    pub last_picked: f32,
    pub second_last_picked: f32,
}

impl SmoothArray {
    fn sync(&mut self, sync: &mut DataSync<'_>) -> Result<(), DataError> {
        sync.sync_i32(&mut self.item)?;
        sync.sync_f32(&mut self.weight)?;
        sync.sync_f32(&mut self.last_picked)?;
        sync.sync_f32(&mut self.second_last_picked)
    }
}

/// ref: enum BoardBaseFieldId (SaveGame.cpp:1488-1594).
///
/// `#[repr(u32)]` with the same explicit values as the C++; `ALL` is the
/// table order and is asserted to be `1..=COUNT`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u32)]
pub enum BoardFieldId {
    Paused = 1,
    GridSquareType,
    GridCelLook,
    GridCelOffset,
    GridCelFog,
    EnableGravestones,
    SpecialGravestoneX,
    SpecialGravestoneY,
    FogOffset,
    FogBlownCountdown,
    PlantRow,
    WaveRowGotLawnMowered,
    BonusLawnMowersRemaining,
    IceMinX,
    IceTimer,
    IceParticleId,
    RowPickingArray,
    ZombiesInWave,
    ZombieAllowed,
    SunCountdown,
    NumSunsFallen,
    ShakeCounter,
    ShakeAmountX,
    ShakeAmountY,
    Background,
    Level,
    SodPosition,
    PrevMouseX,
    PrevMouseY,
    SunMoney,
    NumWaves,
    MainCounter,
    EffectCounter,
    DrawCount,
    RiseFromGraveCounter,
    OutOfMoneyCounter,
    CurrentWave,
    TotalSpawnedWaves,
    TutorialState,
    TutorialParticleId,
    TutorialTimer,
    LastBungeeWave,
    ZombieHealthToNextWave,
    ZombieHealthWaveStart,
    ZombieCountdown,
    ZombieCountdownStart,
    HugeWaveCountdown,
    HelpDisplayed,
    HelpIndex,
    FinalBossKilled,
    ShowShovel,
    CoinBankFadeCount,
    DebugTextMode,
    LevelComplete,
    BoardFadeOutCounter,
    NextSurvivalStageCounter,
    ScoreNextMowerCounter,
    LevelAwardSpawned,
    ProgressMeterWidth,
    FlagRaiseCounter,
    IceTrapCounter,
    BoardRandSeed,
    PoolSparklyParticleId,
    FwooshId,
    FwooshCountdown,
    TimeStopCounter,
    DroppedFirstCoin,
    FinalWaveSoundCounter,
    CobCannonCursorDelayCounter,
    CobCannonMouseX,
    CobCannonMouseY,
    KilledYeti,
    MustacheMode,
    SuperMowerMode,
    FutureMode,
    PinataMode,
    DanceMode,
    DaisyMode,
    SukhbirMode,
    PrevBoardResult,
    TriggeredLawnMowers,
    PlayTimeActiveLevel,
    PlayTimeInactiveLevel,
    MaxSunPlants,
    StartDrawTime,
    IntervalDrawTime,
    IntervalDrawCountStart,
    MinFps,
    PreloadTime,
    GameId,
    GravesCleared,
    PlantsEaten,
    PlantsShoveled,
    PeaShooterUsed,
    CatapultPlantsUsed,
    MushroomAndCoffeeBeansOnly,
    MushroomsUsed,
    LevelCoinsCollected,
    GargantuarsKillsByCornCob,
    CoinsCollected,
    DiamondsCollected,
    PottedPlantsCollected,
    ChocolateCollected,
}

impl BoardFieldId {
    /// ref: BOARD_FIELD_COUNT - 1 — the table covers every id
    pub const COUNT: usize = 103;

    /// The table order, i.e. the write order.
    pub const ALL: [BoardFieldId; Self::COUNT] = {
        use BoardFieldId::*;
        [
            Paused,
            GridSquareType,
            GridCelLook,
            GridCelOffset,
            GridCelFog,
            EnableGravestones,
            SpecialGravestoneX,
            SpecialGravestoneY,
            FogOffset,
            FogBlownCountdown,
            PlantRow,
            WaveRowGotLawnMowered,
            BonusLawnMowersRemaining,
            IceMinX,
            IceTimer,
            IceParticleId,
            RowPickingArray,
            ZombiesInWave,
            ZombieAllowed,
            SunCountdown,
            NumSunsFallen,
            ShakeCounter,
            ShakeAmountX,
            ShakeAmountY,
            Background,
            Level,
            SodPosition,
            PrevMouseX,
            PrevMouseY,
            SunMoney,
            NumWaves,
            MainCounter,
            EffectCounter,
            DrawCount,
            RiseFromGraveCounter,
            OutOfMoneyCounter,
            CurrentWave,
            TotalSpawnedWaves,
            TutorialState,
            TutorialParticleId,
            TutorialTimer,
            LastBungeeWave,
            ZombieHealthToNextWave,
            ZombieHealthWaveStart,
            ZombieCountdown,
            ZombieCountdownStart,
            HugeWaveCountdown,
            HelpDisplayed,
            HelpIndex,
            FinalBossKilled,
            ShowShovel,
            CoinBankFadeCount,
            DebugTextMode,
            LevelComplete,
            BoardFadeOutCounter,
            NextSurvivalStageCounter,
            ScoreNextMowerCounter,
            LevelAwardSpawned,
            ProgressMeterWidth,
            FlagRaiseCounter,
            IceTrapCounter,
            BoardRandSeed,
            PoolSparklyParticleId,
            FwooshId,
            FwooshCountdown,
            TimeStopCounter,
            DroppedFirstCoin,
            FinalWaveSoundCounter,
            CobCannonCursorDelayCounter,
            CobCannonMouseX,
            CobCannonMouseY,
            KilledYeti,
            MustacheMode,
            SuperMowerMode,
            FutureMode,
            PinataMode,
            DanceMode,
            DaisyMode,
            SukhbirMode,
            PrevBoardResult,
            TriggeredLawnMowers,
            PlayTimeActiveLevel,
            PlayTimeInactiveLevel,
            MaxSunPlants,
            StartDrawTime,
            IntervalDrawTime,
            IntervalDrawCountStart,
            MinFps,
            PreloadTime,
            GameId,
            GravesCleared,
            PlantsEaten,
            PlantsShoveled,
            PeaShooterUsed,
            CatapultPlantsUsed,
            MushroomAndCoffeeBeansOnly,
            MushroomsUsed,
            LevelCoinsCollected,
            GargantuarsKillsByCornCob,
            CoinsCollected,
            DiamondsCollected,
            PottedPlantsCollected,
            ChocolateCollected,
        ]
    };
}

impl TryFrom<u32> for BoardFieldId {
    type Error = u32;

    fn try_from(value: u32) -> Result<Self, Self::Error> {
        if (1..=Self::COUNT as u32).contains(&value) {
            Ok(Self::ALL[value as usize - 1])
        } else {
            Err(value)
        }
    }
}

/// The persisted part of `Board`. Field order mirrors `gBoardBaseFields`
/// exactly; `BoardFieldId` drives the wire order, this struct only holds
/// the values.
#[derive(Debug, Clone, PartialEq)]
pub struct BoardBase {
    pub paused: bool,
    /// ref: mGridSquareType[9][6]
    pub grid_square_type: [[GridSquareType; MAX_GRID_SIZE_Y]; MAX_GRID_SIZE_X],
    /// ref: mGridCelLook[9][6]
    pub grid_cel_look: [[i32; MAX_GRID_SIZE_Y]; MAX_GRID_SIZE_X],
    /// ref: mGridCelOffset[9][6][2]
    pub grid_cel_offset: [[[i32; 2]; MAX_GRID_SIZE_Y]; MAX_GRID_SIZE_X],
    /// ref: mGridCelFog[9][MAX_GRID_SIZE_Y + 1]
    pub grid_cel_fog: [[i32; MAX_GRID_SIZE_Y + 1]; MAX_GRID_SIZE_X],
    pub enable_gravestones: bool,
    pub special_gravestone_x: i32,
    pub special_gravestone_y: i32,
    pub fog_offset: f32,
    pub fog_blown_countdown: i32,
    /// ref: mPlantRow[6]
    pub plant_row: [PlantRowType; MAX_GRID_SIZE_Y],
    pub wave_row_got_lawn_mowered: [i32; MAX_GRID_SIZE_Y],
    pub bonus_lawn_mowers_remaining: i32,
    pub ice_min_x: [i32; MAX_GRID_SIZE_Y],
    pub ice_timer: [i32; MAX_GRID_SIZE_Y],
    /// ref: ParticleSystemID[6] — `SyncEnumU32Array`, an unsigned handle
    pub ice_particle_id: [u32; MAX_GRID_SIZE_Y],
    pub row_picking_array: [SmoothArray; MAX_GRID_SIZE_Y],
    /// ref: mZombiesInWave[MAX_ZOMBIE_WAVES][MAX_ZOMBIES_IN_WAVE]
    ///
    /// Stored as the **raw u32 words**, not `ZombieType`, because the C++ field
    /// is a plain enum array that some real saves have written non-enum data
    /// into (game1_19.v4 holds six pointer-looking words at wave 11). Decoding
    /// strictly would make those saves unloadable and un-resaveable.
    pub zombies_in_wave: [[u32; MAX_ZOMBIES_IN_WAVE]; MAX_ZOMBIE_WAVES],
    pub zombie_allowed: [bool; MAX_ZOMBIE_ALLOWED],
    pub sun_countdown: i32,
    pub num_suns_fallen: i32,
    pub shake_counter: i32,
    pub shake_amount_x: i32,
    pub shake_amount_y: i32,
    pub background: BackgroundType,
    pub level: i32,
    pub sod_position: i32,
    pub prev_mouse_x: i32,
    pub prev_mouse_y: i32,
    pub sun_money: i32,
    pub num_waves: i32,
    pub main_counter: u32,
    pub effect_counter: u32,
    pub draw_count: u32,
    pub rise_from_grave_counter: i32,
    pub out_of_money_counter: i32,
    pub current_wave: i32,
    pub total_spawned_waves: i32,
    pub tutorial_state: TutorialState,
    /// ref: ParticleSystemID — `SyncEnumU32`
    pub tutorial_particle_id: u32,
    pub tutorial_timer: i32,
    pub last_bungee_wave: i32,
    pub zombie_health_to_next_wave: i32,
    pub zombie_health_wave_start: i32,
    pub zombie_countdown: i32,
    pub zombie_countdown_start: i32,
    pub huge_wave_countdown: i32,
    pub help_displayed: [bool; NUM_ADVICE_TYPES],
    pub help_index: AdviceType,
    pub final_boss_killed: bool,
    pub show_shovel: bool,
    pub coin_bank_fade_count: i32,
    pub debug_text_mode: DebugTextMode,
    pub level_complete: bool,
    pub board_fade_out_counter: i32,
    pub next_survival_stage_counter: i32,
    pub score_next_mower_counter: i32,
    pub level_award_spawned: bool,
    pub progress_meter_width: i32,
    pub flag_raise_counter: i32,
    pub ice_trap_counter: i32,
    pub board_rand_seed: i32,
    /// ref: ParticleSystemID — `SyncEnumU32`
    pub pool_sparkly_particle_id: u32,
    /// ref: ReanimationID[6][12] — `SyncEnumU32Array`
    pub fwoosh_id: [[u32; FWOOSH_SLOTS]; MAX_GRID_SIZE_Y],
    pub fwoosh_countdown: i32,
    pub time_stop_counter: i32,
    pub dropped_first_coin: bool,
    pub final_wave_sound_counter: i32,
    pub cob_cannon_cursor_delay_counter: i32,
    pub cob_cannon_mouse_x: i32,
    pub cob_cannon_mouse_y: i32,
    pub killed_yeti: bool,
    pub mustache_mode: bool,
    pub super_mower_mode: bool,
    pub future_mode: bool,
    pub pinata_mode: bool,
    pub dance_mode: bool,
    pub daisy_mode: bool,
    pub sukhbir_mode: bool,
    pub prev_board_result: BoardResult,
    pub triggered_lawn_mowers: i32,
    pub play_time_active_level: u32,
    pub play_time_inactive_level: u32,
    pub max_sun_plants: i32,
    pub start_draw_time: i64,
    pub interval_draw_time: i64,
    pub interval_draw_count_start: u32,
    pub min_fps: f32,
    pub preload_time: i32,
    /// ref: `intptr_t mGameID` — the C++ widens it to `int64_t` for the save
    pub game_id: i64,
    pub graves_cleared: u32,
    pub plants_eaten: u32,
    pub plants_shoveled: u32,
    pub pea_shooter_used: bool,
    pub catapult_plants_used: bool,
    pub mushroom_and_coffee_beans_only: bool,
    pub mushrooms_used: bool,
    pub level_coins_collected: u32,
    pub gargantuars_kills_by_corn_cob: u32,
    pub coins_collected: u32,
    pub diamonds_collected: u32,
    pub potted_plants_collected: u32,
    pub chocolate_collected: u32,
}

impl Default for BoardBase {
    /// The C++ zeroes the whole `Board` before `BoardInitialize`; enum value
    /// 0 is the C++ default for every enum field here except `PlantRowType`
    /// and `AdviceType` (see `BoardBase::new` for the live defaults).
    fn default() -> Self {
        Self {
            paused: false,
            grid_square_type: [[GridSquareType::GridsquareGrass; MAX_GRID_SIZE_Y]; MAX_GRID_SIZE_X],
            grid_cel_look: [[0; MAX_GRID_SIZE_Y]; MAX_GRID_SIZE_X],
            grid_cel_offset: [[[0; 2]; MAX_GRID_SIZE_Y]; MAX_GRID_SIZE_X],
            grid_cel_fog: [[0; MAX_GRID_SIZE_Y + 1]; MAX_GRID_SIZE_X],
            enable_gravestones: false,
            special_gravestone_x: 0,
            special_gravestone_y: 0,
            fog_offset: 0.0,
            fog_blown_countdown: 0,
            plant_row: [PlantRowType::PlantrowNormal; MAX_GRID_SIZE_Y],
            wave_row_got_lawn_mowered: [0; MAX_GRID_SIZE_Y],
            bonus_lawn_mowers_remaining: 0,
            ice_min_x: [0; MAX_GRID_SIZE_Y],
            ice_timer: [0; MAX_GRID_SIZE_Y],
            ice_particle_id: [0; MAX_GRID_SIZE_Y],
            row_picking_array: [SmoothArray::default(); MAX_GRID_SIZE_Y],
            // ref: the C++ zero-initializes the array, and ZOMBIE_NORMAL is 0,
            // so an untouched slot reads back as 0 — not the -1 ZOMBIE_INVALID
            // sentinel. Getting this wrong changes 20000 bytes of every save.
            zombies_in_wave: [[0; MAX_ZOMBIES_IN_WAVE]; MAX_ZOMBIE_WAVES],
            zombie_allowed: [false; MAX_ZOMBIE_ALLOWED],
            sun_countdown: 0,
            num_suns_fallen: 0,
            shake_counter: 0,
            shake_amount_x: 0,
            shake_amount_y: 0,
            background: BackgroundType::Background1Day,
            level: 0,
            sod_position: 0,
            prev_mouse_x: 0,
            prev_mouse_y: 0,
            sun_money: 0,
            num_waves: 0,
            main_counter: 0,
            effect_counter: 0,
            draw_count: 0,
            rise_from_grave_counter: 0,
            out_of_money_counter: 0,
            current_wave: 0,
            total_spawned_waves: 0,
            tutorial_state: TutorialState::TutorialOff,
            tutorial_particle_id: 0,
            // ref: Board::Board (Board.cpp:190) -- the tutorial clock starts at -1
            // (idle), which is what keeps the second hint of a lesson from firing on
            // the very first update.
            tutorial_timer: -1,
            last_bungee_wave: 0,
            zombie_health_to_next_wave: 0,
            zombie_health_wave_start: 0,
            zombie_countdown: 0,
            zombie_countdown_start: 0,
            huge_wave_countdown: 0,
            help_displayed: [false; NUM_ADVICE_TYPES],
            help_index: AdviceType::AdviceNone,
            final_boss_killed: false,
            show_shovel: false,
            coin_bank_fade_count: 0,
            debug_text_mode: DebugTextMode::DebugTextNone,
            level_complete: false,
            // ref: Board.cpp:123 -- mBoardFadeOutCounter = -1
            board_fade_out_counter: -1,
            next_survival_stage_counter: 0,
            score_next_mower_counter: 0,
            level_award_spawned: false,
            progress_meter_width: 0,
            flag_raise_counter: 0,
            ice_trap_counter: 0,
            board_rand_seed: 0,
            pool_sparkly_particle_id: 0,
            fwoosh_id: [[0; FWOOSH_SLOTS]; MAX_GRID_SIZE_Y],
            fwoosh_countdown: 0,
            time_stop_counter: 0,
            dropped_first_coin: false,
            final_wave_sound_counter: 0,
            cob_cannon_cursor_delay_counter: 0,
            cob_cannon_mouse_x: 0,
            cob_cannon_mouse_y: 0,
            killed_yeti: false,
            mustache_mode: false,
            super_mower_mode: false,
            future_mode: false,
            pinata_mode: false,
            dance_mode: false,
            daisy_mode: false,
            sukhbir_mode: false,
            prev_board_result: BoardResult::BoardresultNone,
            triggered_lawn_mowers: 0,
            play_time_active_level: 0,
            play_time_inactive_level: 0,
            max_sun_plants: 0,
            start_draw_time: 0,
            interval_draw_time: 0,
            interval_draw_count_start: 0,
            min_fps: 0.0,
            preload_time: 0,
            game_id: 0,
            graves_cleared: 0,
            plants_eaten: 0,
            plants_shoveled: 0,
            pea_shooter_used: false,
            catapult_plants_used: false,
            mushroom_and_coffee_beans_only: false,
            mushrooms_used: false,
            level_coins_collected: 0,
            gargantuars_kills_by_corn_cob: 0,
            coins_collected: 0,
            diamonds_collected: 0,
            potted_plants_collected: 0,
            chocolate_collected: 0,
        }
    }
}

impl BoardBase {
    /// ref: the C++ `Board` constructor's zero-initialized arrays plus
    /// `BoardInitialize`'s defaults for the enum fields.
    pub fn new() -> Self {
        Self::default()
    }

    /// ref: SyncBoardBasePortable (SaveGame.cpp:1719-1750).
    ///
    /// Writing emits every field in table order; reading walks the TLV stream
    /// and applies whichever ids are present, ignoring unknown ids and
    /// leaving fields alone when their payload fails to parse.
    pub fn sync(&mut self, sync: &mut DataSync<'_>) -> Result<(), DataError> {
        if sync.is_reading() {
            let mut blob = Vec::new();
            read_tlv_blob(sync, &mut blob)?;
            let mut pos = 0usize;
            while pos + 8 <= blob.len() {
                let field_id =
                    u32::from_le_bytes([blob[pos], blob[pos + 1], blob[pos + 2], blob[pos + 3]]);
                let size = u32::from_le_bytes([
                    blob[pos + 4],
                    blob[pos + 5],
                    blob[pos + 6],
                    blob[pos + 7],
                ]) as usize;
                pos += 8;
                if pos + size > blob.len() {
                    break;
                }
                let data = &blob[pos..pos + size];
                pos += size;
                // ref: unknown ids are skipped, and a field whose payload does
                // not parse is skipped too (ApplyFieldWithSync's return value
                // is ignored at SaveGame.cpp:1739)
                if let Ok(id) = BoardFieldId::try_from(field_id) {
                    let mut field_sync = DataSync::reader(data);
                    let _ = self.sync_field(id, &mut field_sync);
                }
            }
            return Ok(());
        }

        let mut blob = Vec::new();
        for id in BoardFieldId::ALL {
            let mut field_data = Vec::new();
            {
                let mut field_sync = DataSync::writer(&mut field_data);
                self.sync_field(id, &mut field_sync)?;
            }
            blob.extend_from_slice(&(id as u32).to_le_bytes());
            blob.extend_from_slice(&(field_data.len() as u32).to_le_bytes());
            blob.extend_from_slice(&field_data);
        }
        write_tlv_blob(sync, &blob)?;
        Ok(())
    }

    /// ref: one `gBoardBaseFields` entry's `mSync` lambda
    /// (SaveGame.cpp:1603-1707).
    fn sync_field(&mut self, id: BoardFieldId, sync: &mut DataSync<'_>) -> Result<(), DataError> {
        use BoardFieldId::*;
        match id {
            Paused => sync.sync_bool(&mut self.paused),
            GridSquareType => {
                for col in self.grid_square_type.iter_mut() {
                    for value in col.iter_mut() {
                        sync_enum32(sync, value, "mGridSquareType")?;
                    }
                }
                Ok(())
            }
            GridCelLook => sync_i32_grid(sync, &mut self.grid_cel_look),
            GridCelOffset => {
                for col in self.grid_cel_offset.iter_mut() {
                    for cell in col.iter_mut() {
                        for value in cell.iter_mut() {
                            sync.sync_i32(value)?;
                        }
                    }
                }
                Ok(())
            }
            GridCelFog => {
                for col in self.grid_cel_fog.iter_mut() {
                    for value in col.iter_mut() {
                        sync.sync_i32(value)?;
                    }
                }
                Ok(())
            }
            EnableGravestones => sync.sync_bool(&mut self.enable_gravestones),
            SpecialGravestoneX => sync.sync_i32(&mut self.special_gravestone_x),
            SpecialGravestoneY => sync.sync_i32(&mut self.special_gravestone_y),
            FogOffset => sync.sync_f32(&mut self.fog_offset),
            FogBlownCountdown => sync.sync_i32(&mut self.fog_blown_countdown),
            PlantRow => {
                for value in self.plant_row.iter_mut() {
                    sync_enum32(sync, value, "mPlantRow")?;
                }
                Ok(())
            }
            WaveRowGotLawnMowered => {
                for value in self.wave_row_got_lawn_mowered.iter_mut() {
                    sync.sync_i32(value)?;
                }
                Ok(())
            }
            BonusLawnMowersRemaining => sync.sync_i32(&mut self.bonus_lawn_mowers_remaining),
            IceMinX => {
                for value in self.ice_min_x.iter_mut() {
                    sync.sync_i32(value)?;
                }
                Ok(())
            }
            IceTimer => {
                for value in self.ice_timer.iter_mut() {
                    sync.sync_i32(value)?;
                }
                Ok(())
            }
            IceParticleId => {
                for value in self.ice_particle_id.iter_mut() {
                    sync.sync_u32(value)?;
                }
                Ok(())
            }
            RowPickingArray => {
                for value in self.row_picking_array.iter_mut() {
                    value.sync(sync)?;
                }
                Ok(())
            }
            ZombiesInWave => {
                for wave in self.zombies_in_wave.iter_mut() {
                    for value in wave.iter_mut() {
                        sync.sync_u32(value)?;
                    }
                }
                Ok(())
            }
            ZombieAllowed => {
                for value in self.zombie_allowed.iter_mut() {
                    sync.sync_bool(value)?;
                }
                Ok(())
            }
            SunCountdown => sync.sync_i32(&mut self.sun_countdown),
            NumSunsFallen => sync.sync_i32(&mut self.num_suns_fallen),
            ShakeCounter => sync.sync_i32(&mut self.shake_counter),
            ShakeAmountX => sync.sync_i32(&mut self.shake_amount_x),
            ShakeAmountY => sync.sync_i32(&mut self.shake_amount_y),
            Background => sync_enum32(sync, &mut self.background, "mBackground"),
            Level => sync.sync_i32(&mut self.level),
            SodPosition => sync.sync_i32(&mut self.sod_position),
            PrevMouseX => sync.sync_i32(&mut self.prev_mouse_x),
            PrevMouseY => sync.sync_i32(&mut self.prev_mouse_y),
            SunMoney => sync.sync_i32(&mut self.sun_money),
            NumWaves => sync.sync_i32(&mut self.num_waves),
            MainCounter => sync.sync_u32(&mut self.main_counter),
            EffectCounter => sync.sync_u32(&mut self.effect_counter),
            DrawCount => sync.sync_u32(&mut self.draw_count),
            RiseFromGraveCounter => sync.sync_i32(&mut self.rise_from_grave_counter),
            OutOfMoneyCounter => sync.sync_i32(&mut self.out_of_money_counter),
            CurrentWave => sync.sync_i32(&mut self.current_wave),
            TotalSpawnedWaves => sync.sync_i32(&mut self.total_spawned_waves),
            TutorialState => sync_enum32(sync, &mut self.tutorial_state, "mTutorialState"),
            TutorialParticleId => sync.sync_u32(&mut self.tutorial_particle_id),
            TutorialTimer => sync.sync_i32(&mut self.tutorial_timer),
            LastBungeeWave => sync.sync_i32(&mut self.last_bungee_wave),
            ZombieHealthToNextWave => sync.sync_i32(&mut self.zombie_health_to_next_wave),
            ZombieHealthWaveStart => sync.sync_i32(&mut self.zombie_health_wave_start),
            ZombieCountdown => sync.sync_i32(&mut self.zombie_countdown),
            ZombieCountdownStart => sync.sync_i32(&mut self.zombie_countdown_start),
            HugeWaveCountdown => sync.sync_i32(&mut self.huge_wave_countdown),
            HelpDisplayed => {
                for value in self.help_displayed.iter_mut() {
                    sync.sync_bool(value)?;
                }
                Ok(())
            }
            HelpIndex => sync_enum32(sync, &mut self.help_index, "mHelpIndex"),
            FinalBossKilled => sync.sync_bool(&mut self.final_boss_killed),
            ShowShovel => sync.sync_bool(&mut self.show_shovel),
            CoinBankFadeCount => sync.sync_i32(&mut self.coin_bank_fade_count),
            DebugTextMode => sync_enum32(sync, &mut self.debug_text_mode, "mDebugTextMode"),
            LevelComplete => sync.sync_bool(&mut self.level_complete),
            BoardFadeOutCounter => sync.sync_i32(&mut self.board_fade_out_counter),
            NextSurvivalStageCounter => sync.sync_i32(&mut self.next_survival_stage_counter),
            ScoreNextMowerCounter => sync.sync_i32(&mut self.score_next_mower_counter),
            LevelAwardSpawned => sync.sync_bool(&mut self.level_award_spawned),
            ProgressMeterWidth => sync.sync_i32(&mut self.progress_meter_width),
            FlagRaiseCounter => sync.sync_i32(&mut self.flag_raise_counter),
            IceTrapCounter => sync.sync_i32(&mut self.ice_trap_counter),
            BoardRandSeed => sync.sync_i32(&mut self.board_rand_seed),
            PoolSparklyParticleId => sync.sync_u32(&mut self.pool_sparkly_particle_id),
            FwooshId => {
                for row in self.fwoosh_id.iter_mut() {
                    for value in row.iter_mut() {
                        sync.sync_u32(value)?;
                    }
                }
                Ok(())
            }
            FwooshCountdown => sync.sync_i32(&mut self.fwoosh_countdown),
            TimeStopCounter => sync.sync_i32(&mut self.time_stop_counter),
            DroppedFirstCoin => sync.sync_bool(&mut self.dropped_first_coin),
            FinalWaveSoundCounter => sync.sync_i32(&mut self.final_wave_sound_counter),
            CobCannonCursorDelayCounter => sync.sync_i32(&mut self.cob_cannon_cursor_delay_counter),
            CobCannonMouseX => sync.sync_i32(&mut self.cob_cannon_mouse_x),
            CobCannonMouseY => sync.sync_i32(&mut self.cob_cannon_mouse_y),
            KilledYeti => sync.sync_bool(&mut self.killed_yeti),
            MustacheMode => sync.sync_bool(&mut self.mustache_mode),
            SuperMowerMode => sync.sync_bool(&mut self.super_mower_mode),
            FutureMode => sync.sync_bool(&mut self.future_mode),
            PinataMode => sync.sync_bool(&mut self.pinata_mode),
            DanceMode => sync.sync_bool(&mut self.dance_mode),
            DaisyMode => sync.sync_bool(&mut self.daisy_mode),
            SukhbirMode => sync.sync_bool(&mut self.sukhbir_mode),
            PrevBoardResult => sync_enum32(sync, &mut self.prev_board_result, "mPrevBoardResult"),
            TriggeredLawnMowers => sync.sync_i32(&mut self.triggered_lawn_mowers),
            PlayTimeActiveLevel => sync.sync_u32(&mut self.play_time_active_level),
            PlayTimeInactiveLevel => sync.sync_u32(&mut self.play_time_inactive_level),
            MaxSunPlants => sync.sync_i32(&mut self.max_sun_plants),
            StartDrawTime => sync.sync_i64(&mut self.start_draw_time),
            IntervalDrawTime => sync.sync_i64(&mut self.interval_draw_time),
            IntervalDrawCountStart => sync.sync_u32(&mut self.interval_draw_count_start),
            MinFps => sync.sync_f32(&mut self.min_fps),
            PreloadTime => sync.sync_i32(&mut self.preload_time),
            GameId => sync.sync_i64(&mut self.game_id),
            GravesCleared => sync.sync_u32(&mut self.graves_cleared),
            PlantsEaten => sync.sync_u32(&mut self.plants_eaten),
            PlantsShoveled => sync.sync_u32(&mut self.plants_shoveled),
            PeaShooterUsed => sync.sync_bool(&mut self.pea_shooter_used),
            CatapultPlantsUsed => sync.sync_bool(&mut self.catapult_plants_used),
            MushroomAndCoffeeBeansOnly => sync.sync_bool(&mut self.mushroom_and_coffee_beans_only),
            MushroomsUsed => sync.sync_bool(&mut self.mushrooms_used),
            LevelCoinsCollected => sync.sync_u32(&mut self.level_coins_collected),
            GargantuarsKillsByCornCob => sync.sync_u32(&mut self.gargantuars_kills_by_corn_cob),
            CoinsCollected => sync.sync_u32(&mut self.coins_collected),
            DiamondsCollected => sync.sync_u32(&mut self.diamonds_collected),
            PottedPlantsCollected => sync.sync_u32(&mut self.potted_plants_collected),
            ChocolateCollected => sync.sync_u32(&mut self.chocolate_collected),
        }
    }
}

fn sync_i32_grid<const X: usize, const Y: usize>(
    sync: &mut DataSync<'_>,
    grid: &mut [[i32; Y]; X],
) -> Result<(), DataError> {
    for col in grid.iter_mut() {
        for value in col.iter_mut() {
            sync.sync_i32(value)?;
        }
    }
    Ok(())
}

/// ref: WriteTLVBlob (SaveGame.cpp:1054-1060) — u32 length then the payload.
fn write_tlv_blob(sync: &mut DataSync<'_>, blob: &[u8]) -> Result<(), DataError> {
    let mut size = blob.len() as u32;
    sync.sync_u32(&mut size)?;
    let mut data = blob.to_vec();
    if !data.is_empty() {
        sync.sync_bytes(&mut data)?;
    }
    Ok(())
}

/// ref: ReadTLVBlob (SaveGame.cpp:1062-1072)
fn read_tlv_blob(sync: &mut DataSync<'_>, blob: &mut Vec<u8>) -> Result<(), DataError> {
    let mut size = 0u32;
    sync.sync_u32(&mut size)?;
    *blob = vec![0u8; size as usize];
    if size > 0 {
        sync.sync_bytes(blob)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn field_ids_are_contiguous_and_in_table_order() {
        // ref: the static_assert at SaveGame.cpp:1710-1717
        assert_eq!(BoardFieldId::ALL.len(), BoardFieldId::COUNT);
        for (index, id) in BoardFieldId::ALL.iter().enumerate() {
            assert_eq!(*id as u32, index as u32 + 1);
            assert_eq!(BoardFieldId::try_from(index as u32 + 1), Ok(*id));
        }
        assert!(BoardFieldId::try_from(0).is_err());
        assert!(BoardFieldId::try_from(BoardFieldId::COUNT as u32 + 1).is_err());
    }

    #[test]
    fn board_base_roundtrip_preserves_every_field() {
        let mut base = BoardBase::new();
        base.paused = true;
        base.grid_square_type[3][2] = GridSquareType::GridsquarePool;
        base.grid_cel_look[1][4] = -17;
        base.grid_cel_offset[2][3][1] = 9;
        base.grid_cel_fog[8][6] = 5; // the extra fog row past MAX_GRID_SIZE_Y
        base.enable_gravestones = true;
        base.special_gravestone_x = 700;
        base.fog_offset = 12.5;
        base.plant_row[2] = PlantRowType::PlantrowPool;
        base.ice_particle_id[1] = 0xDEAD_BEEF;
        base.row_picking_array[0] = SmoothArray {
            item: 3,
            weight: 0.25,
            last_picked: 1.5,
            second_last_picked: -2.0,
        };
        base.zombies_in_wave[7][9] = crate::enums::ZombieType::ZombieGargantuar as u32;
        base.zombie_allowed[42] = true;
        base.background = BackgroundType::Background4Fog;
        base.main_counter = 0xFFFF_FFFF;
        base.help_index = AdviceType::AdviceClickToContinue;
        base.help_displayed[65] = true;
        base.tutorial_state = TutorialState::TutorialOff;
        base.debug_text_mode = DebugTextMode::DebugTextCollision;
        base.prev_board_result = BoardResult::BoardresultWon;
        base.pool_sparkly_particle_id = 77;
        base.fwoosh_id[5][11] = 0x1234_5678;
        base.min_fps = 12.0;
        base.start_draw_time = 1_700_000_000_000;
        base.interval_draw_time = -5;
        base.game_id = 0x0102_0304_0506_0708;
        base.chocolate_collected = 9;

        let mut out = Vec::new();
        let mut sync = DataSync::writer(&mut out);
        base.sync(&mut sync).unwrap();

        let mut back = BoardBase::new();
        let mut read = DataSync::reader(&out);
        back.sync(&mut read).unwrap();

        assert_eq!(back, base);
    }

    #[test]
    fn field_ids_are_skipped_when_absent() {
        // a stream carrying only PAUSED and LEVEL must leave everything else
        // at its default value (the C++ reader applies whatever ids exist)
        let mut blob = Vec::new();
        for (id, data) in [(1u32, vec![1u8]), (26u32, 42i32.to_le_bytes().to_vec())] {
            blob.extend_from_slice(&id.to_le_bytes());
            blob.extend_from_slice(&(data.len() as u32).to_le_bytes());
            blob.extend_from_slice(&data);
        }
        let mut out = Vec::new();
        let mut sync = DataSync::writer(&mut out);
        write_tlv_blob(&mut sync, &blob).unwrap();

        let mut base = BoardBase::new();
        let mut read = DataSync::reader(&out);
        base.sync(&mut read).unwrap();
        assert!(base.paused);
        assert_eq!(base.level, 42);
        // untouched fields keep their defaults
        assert_eq!(base.background, BackgroundType::Background1Day);
        assert_eq!(base.sun_money, 0);
    }

    #[test]
    fn unknown_field_ids_are_ignored() {
        let mut blob = Vec::new();
        for (id, data) in [(1u32, vec![1u8]), (999u32, vec![9u8, 9, 9, 9])] {
            blob.extend_from_slice(&id.to_le_bytes());
            blob.extend_from_slice(&(data.len() as u32).to_le_bytes());
            blob.extend_from_slice(&data);
        }
        let mut out = Vec::new();
        let mut sync = DataSync::writer(&mut out);
        write_tlv_blob(&mut sync, &blob).unwrap();

        let mut base = BoardBase::new();
        let mut read = DataSync::reader(&out);
        base.sync(&mut read).unwrap();
        assert!(base.paused);
    }

    #[test]
    fn written_field_order_matches_the_table() {
        let mut base = BoardBase::new();
        let mut out = Vec::new();
        let mut sync = DataSync::writer(&mut out);
        base.sync(&mut sync).unwrap();

        // walk the blob and collect the ids in file order
        let mut blob = Vec::new();
        let mut read = DataSync::reader(&out);
        read_tlv_blob(&mut read, &mut blob).unwrap();

        let mut ids = Vec::new();
        let mut pos = 0usize;
        while pos + 8 <= blob.len() {
            let id = u32::from_le_bytes(blob[pos..pos + 4].try_into().unwrap());
            let size = u32::from_le_bytes(blob[pos + 4..pos + 8].try_into().unwrap()) as usize;
            ids.push(id);
            pos += 8 + size;
        }
        assert_eq!(pos, blob.len());
        assert_eq!(
            ids,
            BoardFieldId::ALL
                .iter()
                .map(|id| *id as u32)
                .collect::<Vec<_>>()
        );
    }

    #[test]
    fn array_field_sizes_match_the_cpp_extents() {
        // a default board's PAUSED field is 1 byte, the big arrays carry their
        // documented element counts — this catches an off-by-one in an extent
        let mut base = BoardBase::new();
        let mut out = Vec::new();
        let mut sync = DataSync::writer(&mut out);
        base.sync(&mut sync).unwrap();
        let mut blob = Vec::new();
        let mut read = DataSync::reader(&out);
        read_tlv_blob(&mut read, &mut blob).unwrap();

        let mut sizes = std::collections::HashMap::new();
        let mut pos = 0usize;
        while pos + 8 <= blob.len() {
            let id = u32::from_le_bytes(blob[pos..pos + 4].try_into().unwrap());
            let size = u32::from_le_bytes(blob[pos + 4..pos + 8].try_into().unwrap()) as usize;
            sizes.insert(id, size);
            pos += 8 + size;
        }

        let size_of = |id: BoardFieldId| *sizes.get(&(id as u32)).unwrap();
        assert_eq!(size_of(BoardFieldId::Paused), 1);
        assert_eq!(
            size_of(BoardFieldId::GridSquareType),
            MAX_GRID_SIZE_X * MAX_GRID_SIZE_Y * 4
        );
        assert_eq!(
            size_of(BoardFieldId::GridCelOffset),
            MAX_GRID_SIZE_X * MAX_GRID_SIZE_Y * 2 * 4
        );
        // ref: mGridCelFog[MAX_GRID_SIZE_X][MAX_GRID_SIZE_Y + 1]
        assert_eq!(
            size_of(BoardFieldId::GridCelFog),
            MAX_GRID_SIZE_X * (MAX_GRID_SIZE_Y + 1) * 4
        );
        assert_eq!(
            size_of(BoardFieldId::ZombiesInWave),
            MAX_ZOMBIE_WAVES * MAX_ZOMBIES_IN_WAVE * 4
        );
        assert_eq!(size_of(BoardFieldId::ZombieAllowed), MAX_ZOMBIE_ALLOWED);
        assert_eq!(size_of(BoardFieldId::HelpDisplayed), NUM_ADVICE_TYPES);
        assert_eq!(
            size_of(BoardFieldId::FwooshId),
            MAX_GRID_SIZE_Y * FWOOSH_SLOTS * 4
        );
        assert_eq!(size_of(BoardFieldId::RowPickingArray), MAX_GRID_SIZE_Y * 16);
        assert_eq!(size_of(BoardFieldId::StartDrawTime), 8);
        assert_eq!(size_of(BoardFieldId::GameId), 8);
        assert_eq!(size_of(BoardFieldId::MinFps), 4);
    }

    #[test]
    fn missing_array_payload_leaves_the_field_untouched() {
        // a truncated GRID_CEL_FOG payload must not panic and must not corrupt
        // the field (ApplyFieldWithSync reports failure per field)
        let mut blob = Vec::new();
        let id = BoardFieldId::GridCelFog as u32;
        let data = vec![1u8, 2, 3]; // far too short
        blob.extend_from_slice(&id.to_le_bytes());
        blob.extend_from_slice(&(data.len() as u32).to_le_bytes());
        blob.extend_from_slice(&data);

        let mut out = Vec::new();
        let mut sync = DataSync::writer(&mut out);
        write_tlv_blob(&mut sync, &blob).unwrap();

        let mut base = BoardBase::new();
        base.grid_cel_fog[0][0] = 123;
        let mut read = DataSync::reader(&out);
        base.sync(&mut read).unwrap();
        // the partially-applied field stops at the truncation point
        assert_eq!(base.grid_cel_fog[0][0], 123);
    }
}
