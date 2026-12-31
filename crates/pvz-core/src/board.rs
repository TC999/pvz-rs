//! Board skeleton: entity arrays, grid math, stage properties.
//!
//! Clean-room translation of `src/Lawn/Board.{h,cpp}` — the infrastructure
//! half: `MAX_GRID_SIZE_*` (Board.h:42-46), the six `DataArray` members
//! (Board.h:131-136), `MakeRenderOrder` (Board.cpp:448-451),
//! `PixelToGridX`/`PixelToGridY`/`PixelToGridYKeepOnBoard`/`GridToPixelX`/
//! `GridToPixelY` (8782-8922), `GetPosYBasedOnRow` (8863-8877) and the
//! `Stage*` predicates (8624-8662). Zen-garden branches land with M5.
//! The per-entity Update loops (waves, mowers, sun) assemble here as the
//! entity batches finish.

use crate::coin::Coin;
use crate::constants::{
    BOARD_HEIGHT, BOARD_WIDTH, HIGH_GROUND_HEIGHT, LAWN_XMIN, LAWN_YMIN, LEVELS_PER_AREA,
};
use crate::data_array::{DataArray, DataArrayError, DataArrayId};
use crate::enums::{
    BackgroundType, GameMode, GridItemState, GridItemType, GridSquareType, NotRecommend,
    PlantRowType, RenderLayer, SeedType,
};
use crate::grid_item::GridItem;
use crate::lawn_mower::LawnMower;
use crate::plant::Plant;
use crate::projectile::Projectile;
use crate::rect::Rect;
use crate::save::board_base::BoardBase;
use crate::zombie::Zombie;

/// ref: MAX_GRID_SIZE_X (Board.h:42)
pub const MAX_GRID_SIZE_X: usize = 9;
/// ref: MAX_GRID_SIZE_Y (Board.h:43)
pub const MAX_GRID_SIZE_Y: usize = 6;
/// ref: MAX_ZOMBIES_IN_WAVE (Board.h:44)
pub const MAX_ZOMBIES_IN_WAVE: i32 = 50;
/// ref: MAX_ZOMBIE_WAVES (Board.h:45)
pub const MAX_ZOMBIE_WAVES: i32 = 100;
/// ref: MAX_GRAVE_STONES (Board.h:46)
pub const MAX_GRAVE_STONES: usize = MAX_GRID_SIZE_X * MAX_GRID_SIZE_Y;

/// ref: enum PLANT_ORDER (Plant.h:113-120) — the intra-row draw class a plant
/// sorts into. Lily pads and flower pots sit under everything else, pumpkins
/// wrap around a plant and flyers float above it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum PlantOrder {
    Lilypad = 0,
    Normal = 1,
    Pumpkin = 2,
    Flyer = 3,
    Cherrybomb = 4,
}

/// Stage layout flags derived from the background (drives grid math).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StageFlags {
    pub has_roof: bool,
    pub has_pool: bool,
    pub is_night: bool,
}

impl StageFlags {
    /// ref: StageIsNight (8624-8632)
    pub fn from_background(background: BackgroundType) -> Self {
        Self {
            has_roof: matches!(
                background,
                BackgroundType::Background5Roof | BackgroundType::Background6Boss
            ),
            has_pool: matches!(
                background,
                BackgroundType::Background3Pool | BackgroundType::Background4Fog
            ),
            is_night: matches!(
                background,
                BackgroundType::Background2Night
                    | BackgroundType::Background4Fog
                    | BackgroundType::Background6Boss
                    | BackgroundType::BackgroundMushroomGarden
                    | BackgroundType::BackgroundZombiquarium
            ),
        }
    }

    /// ref: StageHasRoof
    pub fn has_roof(&self) -> bool {
        self.has_roof
    }

    /// ref: StageHasPool (8654-8657) — same backgrounds as 6 rows
    pub fn has_pool(&self) -> bool {
        self.has_pool
    }

    /// ref: StageHas6Rows (8659-8662)
    pub fn has_6_rows(&self) -> bool {
        self.has_pool
    }
}

/// Board skeleton — the entity arrays plus grid state.
/// Per-entity Update loops assemble as the entity batches finish.
///
/// The persisted state lives in `base` (`crate::save::board_base`), which is
/// the single source of truth for the fields `gBoardBaseFields` writes;
/// `stage`/`game_mode` are runtime derivatives kept alongside.
pub struct Board {
    pub stage: StageFlags,
    pub game_mode: GameMode,
    /// ref: the `gBoardBaseFields` half of `Board` (SaveGame.cpp:1488-1750)
    pub base: BoardBase,
    /// ref: mPlants (Board.cpp:78) — capacity 1024
    pub plants: DataArray<Plant>,
    /// ref: mZombies (Board.cpp:77) — capacity 1024
    pub zombies: DataArray<Zombie>,
    /// ref: mProjectiles (Board.cpp:79) — capacity 1024
    pub projectiles: DataArray<Projectile>,
    /// ref: mCoins (Board.cpp:80) — capacity 1024
    pub coins: DataArray<Coin>,
    /// ref: mLawnMowers (Board.cpp:81) — capacity 32
    pub lawn_mowers: DataArray<LawnMower>,
    /// ref: mGridItems (Board.cpp:82) — capacity 128
    pub grid_items: DataArray<GridItem>,
    /// ref: mRand (Board.h) — the board's deterministic MTRand.
    ///
    /// The entity logic asks the board for random numbers (`Sexy::Rand`), so
    /// the generator has to live on the board and keep its state between
    /// ticks -- a fresh generator per call would make the whole game
    /// non-deterministic (AGENTS.md 5.4).
    pub rand: crate::rng::MTRand,
    /// ref: mSeedBank (Board.h) -- the packet strip the level plays with.
    ///
    /// The C++ owns a `SeedBank` widget; the port keeps the widget's logic
    /// half here so the board can commit a chooser bank and recharge the
    /// packets without a view.
    pub seed_bank: crate::seed_bank::SeedBank,
    /// ref: mSeedPackets[SEEDBANK_MAX] -- the packets themselves. The first
    /// `seed_bank.num_packets` slots are live.
    pub seed_packets: [crate::seed_bank::SeedPacket; crate::constants::SEEDBANK_MAX as usize],
    /// ref: mChallenge (Board.h:145) -- the per-mode rules record.
    ///
    /// The board owns it in the C++ and every challenge-flavoured level reads
    /// it: the bowling stripe (`mShowBowlingLine`), the conveyor-belt spawn
    /// timer, the beghouled grid, the survival stage. Adventure levels reach
    /// these through `IsWallnutBowlingLevel` and friends, so an adventure
    /// board needs the record too.
    pub challenge: crate::challenge::Challenge,
    /// ref: mApp->IsFirstTimeAdventureMode() -- `IsAdventureMode() &&
    /// !mPlayerInfo->mFinishedAdventure`. `IsFlagWave` (Board.cpp:527) reads
    /// it, so the wave logic needs it on the board.
    pub first_time_adventure: bool,
    /// ref: `mApp->HasFinishedAdventure()` -- the award table and `CanDropLoot`
    /// read it, and the board cannot ask the app from inside an entity update.
    pub finished_adventure: bool,
    /// ref: `mPlayerInfo->mPurchases[STORE_ITEM_PACKET_UPGRADE]` -- the loot
    /// roll needs it to pick a diamond over a gold coin (Board.cpp:9123).
    pub packet_upgrades: i32,
    /// ref: `mPlayerInfo->mPurchases[STORE_ITEM_POOL_CLEANER]` -- the pool
    /// rows' mower type (LawnMower.cpp:52-55) and the bonus mower replacement
    /// in Die() (373-379). Runtime-only, never serialized.
    pub purchased_pool_cleaner: bool,
    /// ref: `mPlayerInfo->mPurchases[STORE_ITEM_ROOF_CLEANER]` -- the roof
    /// level gate in InitLawnMowers (1595). Runtime-only, never serialized.
    pub purchased_roof_cleaner: bool,
    /// ref: gShownMoreSunTutorial (Board.cpp:70) -- the "plant more sunflowers"
    /// lesson fires once per profile. The C++ keeps it in a file-scope flag and
    /// clears it in `BoardInitForPlayer` when the selector opens (240-243); the
    /// port keeps it on the board and starts every new board at false, which is
    /// the same per-level reset because a level always builds a fresh board.
    /// Runtime-only: never part of the save.
    pub shown_more_sun_tutorial: bool,
    /// ref: `mApp->mEasyPlantingCheat` -- the debug toggle that lets a seed
    /// be picked up regardless of sun, recharge or upgrade prerequisites.
    /// `SeedPacket::Draw` reads it to drop the recharge shade (673-676); the
    /// port keeps it on the board because the packet draw has no app handle.
    /// Runtime-only: never serialized.
    pub easy_planting_cheat: bool,
    /// ref: mCursorObject -- the type of the plant the cursor is carrying and
    /// the bank slot it came from (`mType`/`mSeedBankIndex`/`mImitaterType`).
    /// `None` means the cursor is empty (`CURSOR_TYPE_NORMAL`).
    pub cursor_plant: Option<CursorPlant>,
    /// ref: mCursorObject->mCoinID -- the usable seed-packet coin the cursor
    /// is carrying (CURSOR_TYPE_PLANT_FROM_USABLE_COIN). Runtime-only.
    pub cursor_usable_coin: Option<u32>,
    /// ref: mCursorObject->mCursorType for the tools (`None` is
    /// CURSOR_TYPE_NORMAL). The shovel is picked up from its button and is
    /// what digs a plant up.
    pub cursor_tool: Option<CursorTool>,
    /// ref: mCursorObject->mCobCannonPlantID with
    /// CURSOR_TYPE_COBCANNON_TARGET -- the ready cob cannon the player picked
    /// with a click. The next click on the lawn fires it. Runtime-only (the
    /// C++ cursor object is not saved).
    pub cursor_cobcannon: Option<usize>,
    /// ref: the `REANIM_HAMMER` cursor animation's `mAnimTime`.
    ///
    /// The hammer cursor reanimation lives in the shell (`pvz-app`), which
    /// owns the live `Reanimation` instances; the logic half that drives it
    /// is here: `Challenge::StartLevel` sets it to 1.0 (play-once-and-hold at
    /// the end frame), `MouseDownWhackAZombie` resets it to 0.2 for a swing,
    /// and the shell advances it every tick through the reanimation.
    /// Runtime-only: never serialized.
    pub cursor_hammer_anim_time: f32,
    /// ref: the widget position `mX`/`mY` -- `CutScene::AnimateBoard` pans the
    /// whole board during the intro (CutScene.cpp:1130-1170), and every entity
    /// and the backdrop draw translated by it (`GameObject::BeginDraw` 49-54).
    /// The C++ keeps these on the `Widget` base, which the port has no need of,
    /// so they live here as the runtime scroll offset.
    pub offset_x: i32,
    pub offset_y: i32,
    /// ref: mBoardUpdateCounter (Board.h:180) -- ticks since level start;
    /// unlike `mMainCounter` it also advances outside SCENE_PLAYING
    /// (CutScene.cpp:1392 reads it to defer the first cut scene tick).
    /// Runtime-only, never serialized.
    pub board_update_counter: u32,
    /// ref: CutScene::mUpsellHideBoard -- the runtime state behind
    /// `ShouldRunUpsellBoard` (CutScene.cpp:2312-2315). Only the upsell mode
    /// starts with the board hidden (CutScene.cpp:825-830); the opening film
    /// keeps it running and its fps/wave clock advancing. Runtime-only.
    pub upsell_hide_board: bool,
    /// ref: mBoard->FadeOutLevel's win-music events -- the collected award
    /// coin calls fade_out_level, which returns the events once. They are
    /// buffered here (a runtime-only field, never serialized) so the app layer
    /// can play the fanfare without the board owning the music player.
    pub pending_level_end_events: Vec<crate::level_end::LevelEndEvent>,
    /// The one-shot sounds the entity logic queues for the shell
    /// (`mApp->PlayFoley` / `PlaySample`). A runtime-only field like
    /// `pending_level_end_events`: the core has no audio device, so the app
    /// drains this list after each tick and plays the ids.
    pub pending_sounds: Vec<&'static str>,
    /// Advice writes the challenge layer produced while no return value was
    /// available to the caller (a pot opened by a zombie explosion inside the
    /// board update). Drained by the shell next to `pending_sounds`.
    /// Runtime-only, never serialized.
    pub pending_tutorial_effects: Vec<crate::gameplay::TutorialEffect>,
    /// The particle systems the logic asks the shell to spawn.
    ///
    /// // ref: the `mApp->AddPvzpParticle(...)` calls that sit inside gameplay
    /// code (Board.cpp:2062-2067 for planting, Projectile.cpp:933 for a splat,
    /// Zombie.cpp:3581 for a dropped head). The core owns the decision and the
    /// coordinates, the shell owns the effect definitions, so a request rides
    /// here -- the same split as `pending_sounds`. A runtime-only field: it is
    /// drained every tick and never serialized.
    pub pending_particles: Vec<ParticleRequest>,
    /// The `AttachmentDetachCrossFadeParticleType` calls the logic performed.
    ///
    /// // ref: Coin.cpp:1225-1227 -- collecting a level award detaches the
    /// bounce arrow the coin was showing. The C++ kills the system through the
    /// attachment; the port records the request and the shell, which owns the
    /// live systems, drops the matching one. A runtime-only field like
    /// `pending_particles`.
    pub pending_particle_detaches: Vec<ParticleDetach>,
    /// Money the board has just awarded to the player profile.
    ///
    /// // ref: Coin::ScoreCoin (Coin.cpp:445) -- the C++ calls
    /// `mApp->mPlayerInfo->AddCoins` straight from the coin. The profile lives
    /// in the shell, so the board queues the delta here and the app drains it
    /// into the profile after each tick. Runtime-only, never serialized.
    pub pending_player_coins: i32,
    /// Zombies that just ran `Zombie::DropLoot` this tick.
    ///
    /// // ref: Zombie.cpp:7282 -- `DropLoot` calls
    /// `AlmanacPlayerDefeatedZombie(mZombieType)`, which feeds the almanac's
    /// reveal table. That table lives in the app (it is not saved), so the
    /// core queues the types here and the shell drains them into
    /// `AlmanacState`. Runtime-only, never serialized.
    pub pending_almanac_defeats: Vec<crate::enums::ZombieType>,
    /// The charred (burned) corpse animations the board is showing.
    ///
    /// // ref: Zombie::ApplyBurn (Zombie.cpp:8724-8802) -- the C++ spawns a
    /// `REANIM_ZOMBIE_CHARRED*` through `mApp->AddReanimation`; it plays its
    /// whole definition once (`REANIM_PLAY_ONCE`), then the effect system
    /// frees it. The port keeps the descriptors on the board so the draw path
    /// can sort them with the other render items at their `mRenderOrder`; the
    /// shell owns the live `Reanimation` instances and prunes a finished
    /// entry through its stable `id` (see [`CharredReanim`]). Runtime-only,
    /// never serialized.
    pub charred_reanims: Vec<CharredReanim>,
    /// Next id handed to a `CharredReanim` (runtime-only).
    pub next_charred_id: u32,
    /// One-shot splash reanimations the plant logic asked for (the squash
    /// drowning in a pool, the tangle kelp's big splash). The core records
    /// the `mApp->AddReanimation(..., REANIM_SPLASH)` request; the shell owns
    /// the live reanimation instance and retires the entry when it ends.
    /// Runtime-only, never serialized.
    pub splash_reanims: Vec<SplashReanim>,
    /// Next id handed to a `SplashReanim` (runtime-only).
    pub next_splash_id: u32,
    /// One-shot effect reanimations the zombie logic asked for through
    /// `mApp->AddReanimation` / `mApp->AddAttachedReanim` (the digger's rising
    /// dirt and the "!" surprise mark). Like [`Self::splash_reanims`], the shell
    /// owns the live instance and retires the entry once it ends. Runtime-only,
    /// never serialized.
    pub effect_reanims: Vec<EffectReanim>,
    /// Next id handed to an `EffectReanim` (runtime-only).
    pub next_effect_reanim_id: u32,
    /// ref: mApp->mZenGarden -- the zen-garden runtime the care logic reads
    /// (garden type, placed plants, tools, Stinky). Runtime-only, never saved.
    pub zen: crate::zen_runtime::ZenRuntime,
}

/// One live charred-corpse reanimation on the board.
#[derive(Debug, Clone, PartialEq)]
pub struct CharredReanim {
    /// Stable id the shell keys its `Reanimation` instance with; the array
    /// index shifts when an entry retires, the id does not.
    pub id: u32,
    /// The descriptor `Zombie::ApplyBurn` produced.
    pub corpse: crate::zombie::CharredCorpse,
}

/// One live `REANIM_SPLASH` reanimation on the board.
///
/// // ref: the `mApp->AddReanimation(x, y, order, REANIM_SPLASH)` calls in
/// Plant::UpdateSquash (Plant.cpp:1555) and Plant::UpdateTanglekelp
/// (1247). The C++ starts a bare reanimation; the port keeps its descriptor
/// on the board so the draw list can sort it at its render order and the
/// shell can retire the instance once it plays out.
#[derive(Debug, Clone, PartialEq)]
pub struct SplashReanim {
    /// Stable id the shell keys its `Reanimation` instance with.
    pub id: u32,
    pub x: f32,
    pub y: f32,
    pub render_order: i32,
    pub scale_x: f32,
    pub scale_y: f32,
}

/// One live one-shot effect reanimation on the board.
///
/// // ref: `mApp->AddReanimation(x, y, render_order, type)` -- the C++ passes
/// `REANIM_DIGGER_DIRT` in `Zombie::UpdateZombieDigger` (Zombie.cpp:2729,
/// 2772) and `REANIM_ZOMBIE_SURPRISE` through `AddAttachedReanim` (2760). The
/// reanimation plays its whole definition once (`REANIM_PLAY_ONCE`, the
/// `Reanimation` constructor default) at the definition's fps; the C++ then
/// forces the dirt to 24 fps, which is what `anim_rate_factor` carries.
/// `render_order` is the `mRenderOrder` the shell sorts it with; an attached
/// reanimation is frozen in world space here because the digger stands still
/// for the whole pause that spawns the surprise mark.
#[derive(Debug, Clone, PartialEq)]
pub struct EffectReanim {
    /// Stable id the shell keys its `Reanimation` instance with.
    pub id: u32,
    pub reanim_type: crate::reanim_defs::ReanimationType,
    pub x: f32,
    pub y: f32,
    pub render_order: i32,
    /// Playback rate as a factor of the definition's fps (24 / 12 = 2.0 for
    /// the digger dirt).
    pub anim_rate_factor: f32,
    /// ref: `Reanimation::OverrideScale` (Reanimator.cpp:1124-1128) -- the
    /// overlay matrix m00/m11; the storm rain splashes scale themselves.
    pub scale_x: f32,
    pub scale_y: f32,
    /// ref: `Reanimation::mColorOverride` (Reanimator.cpp:321, default
    /// Color::White) -- the splash overrides the alpha with
    /// `Color(255, 255, 255, RandRangeInt(100, 200))`.
    pub color_override: [f32; 4],
}

/// One `AddPvzpParticle` the logic performed.
///
/// `x`/`y` are board-space pixels (the C++ passes the same values to
/// `AddPvzpParticle`), `render_order` is the `Board::MakeRenderOrder` value the
/// particle system is sorted by.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ParticleRequest {
    pub effect: crate::enums::ParticleEffect,
    pub x: f32,
    pub y: f32,
    pub render_order: i32,
    /// ref: `AttachParticle`'s parent `mAttachmentID` -- the shell ties the
    /// system to this handle so a matching detach can kill it, the way the
    /// C++ attachment owns the system it spawned.
    pub attachment: Option<u32>,
    /// A zombie body-reanimation track the system follows, when the C++
    /// attached it with `Reanimation::AttachParticleToTrack` instead of a
    /// plain coordinate (the rise-from-grave seaweed).
    pub track: Option<ParticleTrack>,
    /// ref: `PvzpParticleSystem::OverrideScale(nullptr, mScaleZombie)`
    /// (Zombie.cpp:3342-3348) -- the zombie drops and its seaweed draw at the
    /// zombie's own scale (0.8 for the dancer pair, 0.5 in Little Trouble).
    /// 1.0 leaves the particle definitions' own scale untouched.
    pub scale_override: f32,
    /// ref: `PvzpParticleSystem::OverrideImage(nullptr, image)` (Zombie.cpp
    /// 3618-3630) -- the dropped head of a snorkel / dolphin rider uses its
    /// own head art instead of the generic zombie head.
    pub image_override: Option<&'static str>,
}

/// A particle system that follows a zombie's body reanimation track.
///
/// // ref: Reanimation::AttachParticleToTrack (Reanimator.cpp:1011-1019) +
/// Zombie::RiseFromGrave's pool branch (Zombie.cpp:8211-8239)
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ParticleTrack {
    /// the zombie slot whose body reanimation carries the track
    pub zombie_index: u32,
    /// the track name, e.g. `anim_head1`, `anim_cone`, `Zombie_duckytube`
    pub track: &'static str,
    /// the offset in the track's base-pose space
    pub offset_x: f32,
    pub offset_y: f32,
}

/// One `AttachmentDetachCrossFadeParticleType` the logic performed.
///
/// // ref: `Attachment.cpp:792-843` -- a detach kills every particle system of
/// the given effect that hangs off one attachment. The port carries the pair
/// because the systems themselves live in `pvz-particle`, outside the core.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ParticleDetach {
    pub attachment: u32,
    pub effect: crate::enums::ParticleEffect,
}

/// ref: the tool half of `mCursorObject->mCursorType` -- the shovel the
/// tutorial and every level past 1-4 let the player carry. The zen-garden
/// tools ride with their own batch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CursorTool {
    /// ref: CURSOR_TYPE_SHOVEL
    Shovel,
    /// ref: CURSOR_TYPE_HAMMER -- the whack-a-zombie cursor (2-5 / the
    /// challenge mode). It is never picked up: the level hands it to the
    /// player in `Challenge::StartLevel`, and `Challenge::ClearCursor` puts
    /// it back after a planting.
    Hammer,
}

/// ref: `mCursorObject` while a seed packet is in hand.
///
/// The C++ stores `mType`/`mImitaterType`/`mSeedBankIndex` on the cursor
/// object; the port only needs those three, and `None` on `Board::cursor_plant`
/// is the C++'s `CURSOR_TYPE_NORMAL`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CursorPlant {
    pub seed_type: SeedType,
    pub imitater_type: SeedType,
    /// ref: mSeedBankIndex -- which packet the seed came from
    pub seed_bank_index: i32,
}

/// ref: the six `DataArrayInitialize` capacities (Board.cpp:77-82)
pub const MAX_PLANTS: u32 = 1024;
pub const MAX_ZOMBIES: u32 = 1024;
pub const MAX_PROJECTILES: u32 = 1024;
pub const MAX_COINS: u32 = 1024;
pub const MAX_LAWN_MOWERS: u32 = 32;
pub const MAX_GRID_ITEMS: u32 = 128;

impl Board {
    /// ref: Board::BoardInitialize — the array capacity contract lives in the
    /// C++ constructor; capacities follow the C++ DataArrayInitialize calls.
    pub fn new(background: BackgroundType, game_mode: GameMode) -> Self {
        let mut base = BoardBase::new();
        base.background = background;
        let rand_seed = base.board_rand_seed as u32;
        let mut rand = crate::rng::MTRand::with_seed(rand_seed);
        // ref: Board::Board (Board.cpp:96-112) -- the constructor fills every
        // cell's decor cel and offset from the app RNG. In the port that
        // stream is the board's own MTRand (`rand`), so the draws happen here
        // in the same x-major order and before InitLevel consumes the rest.
        base.special_gravestone_x = -1;
        base.special_gravestone_y = -1;
        for col in 0..MAX_GRID_SIZE_X {
            for row in 0..MAX_GRID_SIZE_Y {
                base.grid_square_type[col][row] = GridSquareType::GridsquareGrass;
                base.grid_cel_look[col][row] = rand.next_bounded(20) as i32;
                base.grid_cel_offset[col][row][0] = rand.next_bounded(10) as i32 - 5;
                base.grid_cel_offset[col][row][1] = rand.next_bounded(10) as i32 - 5;
            }
        }
        Self {
            stage: StageFlags::from_background(background),
            game_mode,
            base,
            plants: DataArray::new(MAX_PLANTS, "plants"),
            zombies: DataArray::new(MAX_ZOMBIES, "zombies"),
            projectiles: DataArray::new(MAX_PROJECTILES, "projectiles"),
            coins: DataArray::new(MAX_COINS, "coins"),
            lawn_mowers: DataArray::new(MAX_LAWN_MOWERS, "lawnmowers"),
            grid_items: DataArray::new(MAX_GRID_ITEMS, "griditems"),
            // ref: Board::mRand -- seeded from the board's own seed field so a
            // replay of the same level produces the same sequence
            // (AGENTS.md 5.4)
            rand,
            // ref: SeedBank::SeedBank (919-927) -- the bank starts empty; the
            // level init fills the packets
            seed_bank: crate::seed_bank::SeedBank::default(),
            seed_packets: [crate::seed_bank::SeedPacket::default();
                crate::constants::SEEDBANK_MAX as usize],
            // ref: Board::Board -- `mChallenge = new Challenge()`, whose
            // constructor (Challenge.cpp:68-105) zeroes every field
            challenge: crate::challenge::Challenge::default(),
            first_time_adventure: true,
            finished_adventure: false,
            packet_upgrades: 0,
            purchased_pool_cleaner: false,
            purchased_roof_cleaner: false,
            shown_more_sun_tutorial: false,
            easy_planting_cheat: false,
            cursor_plant: None,
            cursor_usable_coin: None,
            cursor_tool: None,
            cursor_cobcannon: None,
            // ref: CursorObject::CursorObject -- mHammerDownCounter = 0; the
            // hammer reanimation itself starts on its held end frame once
            // StartLevel creates it (Challenge.cpp:198)
            cursor_hammer_anim_time: 1.0,
            offset_x: 0,
            offset_y: 0,
            board_update_counter: 0,
            upsell_hide_board: false,
            pending_level_end_events: Vec::new(),
            pending_sounds: Vec::new(),
            pending_tutorial_effects: Vec::new(),
            pending_particles: Vec::new(),
            pending_particle_detaches: Vec::new(),
            pending_player_coins: 0,
            pending_almanac_defeats: Vec::new(),
            charred_reanims: Vec::new(),
            next_charred_id: 0,
            splash_reanims: Vec::new(),
            next_splash_id: 0,
            effect_reanims: Vec::new(),
            next_effect_reanim_id: 0,
            zen: crate::zen_runtime::ZenRuntime::default(),
        }
    }

    /// ref: mGridSquareType[9][6] (Board.h:148)
    pub fn grid_square_types(&self) -> &[[GridSquareType; MAX_GRID_SIZE_Y]; MAX_GRID_SIZE_X] {
        &self.base.grid_square_type
    }

    /// ref: mGridSquareType mutation
    pub fn set_grid_square_type(&mut self, grid_x: usize, grid_y: usize, value: GridSquareType) {
        self.base.grid_square_type[grid_x][grid_y] = value;
    }

    // =================================================================
    // Gravestones (Board.cpp:373-518, 4671-4878, 9019-9034)
    // =================================================================

    /// ref: Board::GetGridItemAt (Board.cpp:373-385) -- the live grid item of
    /// one type standing on one square, in slot order.
    pub fn grid_item_at_type(
        &self,
        grid_item_type: crate::enums::GridItemType,
        grid_x: i32,
        grid_y: i32,
    ) -> Option<crate::data_array::DataArrayId> {
        self.grid_items
            .iter()
            .find(|(_, item)| {
                !item.dead
                    && item.grid_x == grid_x
                    && item.grid_y == grid_y
                    && item.grid_item_type == grid_item_type
            })
            .map(|(id, _)| id)
    }

    /// ref: Board::GetGraveStoneAt (Board.cpp:406-409)
    pub fn get_grave_stone_at(
        &self,
        grid_x: i32,
        grid_y: i32,
    ) -> Option<crate::data_array::DataArrayId> {
        self.grid_item_at_type(
            crate::enums::GridItemType::GriditemGravestone,
            grid_x,
            grid_y,
        )
    }

    /// ref: Board::CanAddGraveStoneAt (Board.cpp:426-446) -- grass or high
    /// ground only, and the square must not already hold a gravestone, crater
    /// or ladder (dead items are skipped).
    pub fn can_add_grave_stone_at(&self, grid_x: i32, grid_y: i32) -> bool {
        if !(0..MAX_GRID_SIZE_X as i32).contains(&grid_x)
            || !(0..MAX_GRID_SIZE_Y as i32).contains(&grid_y)
        {
            return false;
        }
        let square = self.base.grid_square_type[grid_x as usize][grid_y as usize];
        if !matches!(
            square,
            GridSquareType::GridsquareGrass | GridSquareType::GridsquareHighGround
        ) {
            return false;
        }
        for (_, item) in self.grid_items.iter() {
            if item.dead {
                continue;
            }
            if item.grid_x == grid_x
                && item.grid_y == grid_y
                && matches!(
                    item.grid_item_type,
                    GridItemType::GriditemGravestone
                        | GridItemType::GriditemCrater
                        | GridItemType::GriditemLadder
                )
            {
                return false;
            }
        }
        true
    }

    /// ref: Board::AddAGraveStone (Board.cpp:473-482) -- the stone starts
    /// buried, the counter at `-Rand(50)`, and grows to 100 once the intro
    /// turns `mEnableGraveStones` on (UpdateGridItems 9256-9259).
    pub fn add_a_grave_stone(
        &mut self,
        grid_x: i32,
        grid_y: i32,
    ) -> Option<crate::data_array::DataArrayId> {
        let counter = -(self.rand.next_bounded(50) as i32);
        let item = GridItem {
            grid_item_type: GridItemType::GriditemGravestone,
            grid_item_counter: counter,
            render_order: Self::make_render_order(RenderLayer::RenderLayerGraveStone, grid_y, 3),
            grid_x,
            grid_y,
            ..Default::default()
        };
        self.grid_items.alloc(item).ok()
    }

    /// ref: Board::AddACrater (Board.cpp:463-471) -- the doom shroom's blast
    /// crater: a ground-layer grid item on its own square. The caller sets the
    /// counter (18000 for a doom shroom, Plant.cpp:4330); UpdateGridItems
    /// counts it down and removes the item at zero (Board.cpp:9261-9271).
    pub fn add_a_crater(
        &mut self,
        grid_x: i32,
        grid_y: i32,
    ) -> Option<crate::data_array::DataArrayId> {
        let item = GridItem {
            grid_item_type: GridItemType::GriditemCrater,
            render_order: Self::make_render_order(RenderLayer::RenderLayerGround, grid_y, 1),
            grid_x,
            grid_y,
            ..Default::default()
        };
        self.grid_items.alloc(item).ok()
    }

    /// ref: Board::AddGraveStones (Board.cpp:484-518) -- drop up to
    /// `the_count` stones on one column, re-checking CanAddGraveStoneAt each
    /// draw (rejection keeps the same count to place). The caller supplies
    /// the level RNG (aLevelRNG = MTRand(GetLevelRandSeed())).
    pub fn add_grave_stones(&mut self, grid_x: i32, the_count: i32, rng: &mut crate::rng::MTRand) {
        let mut allowed = 0i32;
        for y in 0..MAX_GRID_SIZE_Y as i32 {
            if self.can_add_grave_stone_at(grid_x, y) {
                allowed += 1;
            }
        }
        let count = the_count.min(allowed);
        let mut placed = 0i32;
        while placed < count {
            let grid_y = rng.next_bounded(MAX_GRID_SIZE_Y as u32) as i32;
            if self.can_add_grave_stone_at(grid_x, grid_y) {
                self.add_a_grave_stone(grid_x, grid_y);
                placed += 1;
            }
        }
    }

    /// ref: Board::GetGraveStonesCount (Board.cpp:4671-4686) /
    /// GetGraveStoneCount (9019-9034)
    pub fn get_grave_stones_count(&self) -> i32 {
        self.grid_items
            .iter()
            .filter(|(_, item)| {
                !item.dead && item.grid_item_type == GridItemType::GriditemGravestone
            })
            .count() as i32
    }

    /// ref: Board::PickSpecialGraveStone (Board.cpp:4688-4708) -- pick one
    /// live gravestone at random (Sexy::Rand via the board MTRand) and mark it
    /// GRIDITEM_STATE_GRAVESTONE_SPECIAL so DrawGraveStone uses the special
    /// row of the tombstone atlas.
    pub fn pick_special_grave_stone(&mut self) {
        let picks: Vec<u32> = self
            .grid_items
            .iter()
            .filter(|(_, item)| {
                !item.dead && item.grid_item_type == GridItemType::GriditemGravestone
            })
            .map(|(id, _)| id.index())
            .collect();
        if picks.is_empty() {
            return;
        }
        let index = self.rand.next_bounded(picks.len() as u32) as usize;
        if let Some(slot) = self.grid_items.get_at_mut(picks[index]) {
            slot.grid_item_state = GridItemState::GriditemStateGravestoneSpecial;
        }
    }

    /// ref: `GridItem::AddGraveStoneParticles` (GridItem.cpp:409-417) -- the
    /// dirt puff + FOLEY_DIRT_RISE when a gravestone rises. The particle rides
    /// one layer above the stone (mRenderOrder + 1).
    pub fn add_grave_stone_particles(&mut self, item: &GridItem) {
        let offset_x = self.base.grid_cel_offset[item.grid_x as usize][item.grid_y as usize][0];
        let offset_y = self.base.grid_cel_offset[item.grid_x as usize][item.grid_y as usize][1];
        let x = self.grid_to_pixel_x(item.grid_x) + 14 + offset_x;
        let y = self.grid_to_pixel_y(item.grid_x, item.grid_y) + 78 + offset_y;
        self.add_particle(
            crate::enums::ParticleEffect::ParticleGraveStoneRise,
            x as f32,
            y as f32,
            item.render_order + 1,
        );
        self.pending_sounds.push("FOLEY_DIRT_RISE");
    }

    /// ref: CutScene::AddGraveStoneParticles (CutScene.cpp:1042-1053) -- every
    /// live gravestone in slot order gets its dirt puff.
    pub fn add_all_grave_stone_particles(&mut self) {
        let stones: Vec<GridItem> = self
            .grid_items
            .iter()
            .filter(|(_, item)| {
                !item.dead && item.grid_item_type == GridItemType::GriditemGravestone
            })
            .map(|(_, item)| item.clone())
            .collect();
        for item in stones {
            self.add_grave_stone_particles(&item);
        }
    }

    /// ref: Board::MakeRenderOrder (Board.cpp:448-451)
    /// row * RENDER_LAYER_ROW_OFFSET + layer + offset
    pub fn make_render_order(render_layer: RenderLayer, row: i32, layer_offset: i32) -> i32 {
        // ref: theRenderRow * RENDER_LAYER_ROW_OFFSET + theRenderLayer + theLayerOffset
        row * RenderLayer::RenderLayerRowOffset as i32 + render_layer as i32 + layer_offset
    }

    /// Queue one `AddPvzpParticle` for the shell.
    ///
    /// // ref: `LawnApp::AddPvzpParticle` (LawnApp.cpp:2306-2315) -- the C++
    /// spawns at once; the port records the request because the effect
    /// definitions live in `pvz-particle`, which `pvz-core` must not depend on.
    pub fn add_particle(
        &mut self,
        effect: crate::enums::ParticleEffect,
        x: f32,
        y: f32,
        render_order: i32,
    ) {
        self.add_particle_scaled(effect, x, y, render_order, 1.0);
    }

    /// Queue one `AddPvzpParticle` whose systems are rescaled with
    /// `PvzpParticleSystem::OverrideScale(nullptr, scale)`.
    pub fn add_particle_scaled(
        &mut self,
        effect: crate::enums::ParticleEffect,
        x: f32,
        y: f32,
        render_order: i32,
        scale_override: f32,
    ) {
        self.add_particle_scaled_image(effect, x, y, render_order, scale_override, None);
    }

    /// Like [`Self::add_particle_scaled`] but with an `OverrideImage` request
    /// (the snorkel / dolphin rider dropped heads, Zombie.cpp:3618-3630).
    pub fn add_particle_scaled_image(
        &mut self,
        effect: crate::enums::ParticleEffect,
        x: f32,
        y: f32,
        render_order: i32,
        scale_override: f32,
        image_override: Option<&'static str>,
    ) {
        self.pending_particles.push(ParticleRequest {
            effect,
            x,
            y,
            render_order,
            attachment: None,
            track: None,
            scale_override,
            image_override,
        });
    }

    /// ref: Zombie::mAttachmentID (Zombie.cpp:213, 7422) -- the handle every
    /// particle attached to one zombie hangs off. The port derives it from the
    /// slot index instead of allocating one; the high bit keeps it clear of the
    /// coin attachment ids (`coin index + 1`).
    pub fn zombie_attachment_id(zombie_index: usize) -> u32 {
        0x4000_0000 | (zombie_index as u32 & 0x0fff_ffff)
    }

    /// ref: `Plant::mParticleID` (Plant.h:187) -- the plantern's lantern-shine
    /// particle is spawned with this handle so `Plant::RemoveEffects` can kill
    /// the same system when the plant dies or is squished. The high bit keeps
    /// it clear of the coin and zombie attachment ids.
    pub fn plant_attachment_id(plant_index: usize) -> u32 {
        0x2000_0000 | (plant_index as u32 & 0x0fff_ffff)
    }

    /// ref: `AttachParticle` (Attachment.cpp) -- a system that hangs off one
    /// `mAttachmentID`, so a later detach can find and kill it.
    pub fn add_attached_particle(
        &mut self,
        attachment: u32,
        effect: crate::enums::ParticleEffect,
        x: f32,
        y: f32,
        render_order: i32,
    ) {
        self.pending_particles.push(ParticleRequest {
            effect,
            x,
            y,
            render_order,
            attachment: Some(attachment),
            track: None,
            scale_override: 1.0,
            image_override: None,
        });
    }

    /// Queue a particle system attached to a zombie reanimation track.
    ///
    /// // ref: Reanimation::AttachParticleToTrack (Reanimator.cpp:1011-1019) --
    /// the C++ creates the system at (0, 0) and stores the track + offset; the
    /// shell follows the track every frame. The request carries the same data
    /// so the domain layer can resolve it without the reanimation.
    pub fn add_track_particle(
        &mut self,
        effect: crate::enums::ParticleEffect,
        zombie_index: u32,
        track: &'static str,
        offset_x: f32,
        offset_y: f32,
    ) {
        self.add_track_particle_scaled(effect, zombie_index, track, offset_x, offset_y, 1.0);
    }

    /// Like [`Self::add_track_particle`] but with the zombie's scale override
    /// (`Zombie::RiseFromGrave` calls `OverrideParticleScale` on every seaweed).
    pub fn add_track_particle_scaled(
        &mut self,
        effect: crate::enums::ParticleEffect,
        zombie_index: u32,
        track: &'static str,
        offset_x: f32,
        offset_y: f32,
        scale_override: f32,
    ) {
        self.pending_particles.push(ParticleRequest {
            effect,
            x: 0.0,
            y: 0.0,
            render_order: 0,
            attachment: None,
            track: Some(ParticleTrack {
                zombie_index,
                track,
                offset_x,
                offset_y,
            }),
            scale_override,
            image_override: None,
        });
    }

    /// ref: `AttachmentDetachCrossFadeParticleType` (Attachment.cpp:792-843) --
    /// queue the kill of every system of this effect on this attachment.
    pub fn detach_particle_type(&mut self, attachment: u32, effect: crate::enums::ParticleEffect) {
        self.pending_particle_detaches
            .push(ParticleDetach { attachment, effect });
    }

    /// ref: Board::PixelToGridX (8782-8798)
    pub fn pixel_to_grid_x(&self, x: i32) -> i32 {
        if x < LAWN_XMIN {
            return -1;
        }
        ((x - LAWN_XMIN) / 80).clamp(0, MAX_GRID_SIZE_X as i32 - 1)
    }

    /// ref: Board::PixelToGridY (8806-8838) — roof slope shifts the Y sample,
    /// pool rows use 85 px, lawn rows 100 px, roof rows cap at MAX-2
    pub fn pixel_to_grid_y(&self, x: i32, mut y: i32) -> i32 {
        let grid_x = self.pixel_to_grid_x(x);
        if grid_x == -1 || y < LAWN_YMIN {
            return -1;
        }

        if self.stage.has_roof() {
            if grid_x < 5 {
                y -= (4 - grid_x) * 20;
            }
            ((y - LAWN_YMIN) / 85).clamp(0, MAX_GRID_SIZE_Y as i32 - 2)
        } else if self.stage.has_pool() {
            ((y - LAWN_YMIN) / 85).clamp(0, MAX_GRID_SIZE_Y as i32 - 1)
        } else {
            ((y - LAWN_YMIN) / 100).clamp(0, MAX_GRID_SIZE_Y as i32 - 2)
        }
    }

    /// ref: PixelToGridXKeepOnBoard (Board.cpp:8800-8804)
    pub fn pixel_to_grid_x_keep_on_board(&self, x: i32, _y: i32) -> i32 {
        self.pixel_to_grid_x(x).max(0)
    }

    /// ref: PixelToGridYKeepOnBoard (8840-8844)
    pub fn pixel_to_grid_y_keep_on_board(&self, x: i32, y: i32) -> i32 {
        let grid_y = self.pixel_to_grid_y(x.max(80), y);
        grid_y.max(0)
    }

    /// ref: GridToPixelX (8846-8861)
    pub fn grid_to_pixel_x(&self, grid_x: i32) -> i32 {
        grid_x * 80 + LAWN_XMIN
    }

    /// ref: GridToPixelY (8879-8922) — roof slope + pool spacing + high ground
    pub fn grid_to_pixel_y(&self, grid_x: i32, grid_y: i32) -> i32 {
        let y = if self.stage.has_roof() {
            let slope_offset = if grid_x < 5 { (5 - grid_x) * 20 } else { 0 };
            grid_y * 85 + slope_offset + LAWN_YMIN - 10
        } else if self.stage.has_pool() {
            grid_y * 85 + LAWN_YMIN
        } else {
            grid_y * 100 + LAWN_YMIN
        };

        // ref: 8916-8919 — high-ground squares raise the baseline
        if grid_x != -1
            && self.base.grid_square_type[grid_x as usize][grid_y as usize]
                == GridSquareType::GridsquareHighGround
        {
            return y - HIGH_GROUND_HEIGHT;
        }
        y
    }

    /// ref: Board::GetPosYBasedOnRow (8863-8877)
    pub fn pos_y_based_on_row(&self, pos_x: f32, row: i32) -> f32 {
        if self.stage.has_roof() {
            let slope_offset = if pos_x < 440.0 {
                (440.0 - pos_x) * 0.25
            } else {
                0.0
            };
            return self.grid_to_pixel_y(8, row) as f32 + slope_offset;
        }
        self.grid_to_pixel_y(0, row) as f32
    }

    /// ref: the grid square under a pixel row, used by Zombie::IsOnHighGround
    /// (Zombie.cpp:6962-6965). `pixel_y` only matters for the zen-garden
    /// conversion, which high ground never uses.
    pub fn is_high_ground_at_pixel(&self, pixel_x: i32, pixel_y: i32, row: i32) -> bool {
        if !(0..MAX_GRID_SIZE_Y as i32).contains(&row) {
            return false;
        }
        let grid_x = self.pixel_to_grid_x_keep_on_board(pixel_x, pixel_y);
        self.base.grid_square_type[grid_x as usize][row as usize]
            == GridSquareType::GridsquareHighGround
    }

    /// Board rect (used by fullscreen tracks / effects).
    pub fn board_rect(&self) -> Rect {
        Rect::new(0, 0, BOARD_WIDTH, BOARD_HEIGHT)
    }

    /// ref: Board::InitLawnMowers (Board.cpp:1588-1609)
    ///
    /// One mower per playable row, at x = -160, parked off-screen until the
    /// first zombie crosses it. The modes that never get mowers are skipped
    /// here; the store's roof/pool cleaner purchases switch the mower type in
    /// `LawnMower::LawnMowerInitialize`.
    pub fn init_lawn_mowers(&mut self, purchase_roof_cleaner: bool, purchase_pool_cleaner: bool) {
        // The C++ reads these straight from the profile purchases inside
        // LawnMowerInitialize / Die (LawnMower.cpp:52, 373-376). The board
        // keeps them so the bonus-mower replacement can pick the same type.
        self.purchased_pool_cleaner = purchase_pool_cleaner;
        self.purchased_roof_cleaner = purchase_roof_cleaner;
        use GameMode::*;
        if matches!(
            self.game_mode,
            GamemodeChallengeBeghouled
                | GamemodeChallengeBeghouledTwist
                | GamemodeChallengeZenGarden
                | GamemodeTreeOfWisdom
                | GamemodeChallengeLastStand
                | GamemodeChallengeZombiquarium
        ) || self.is_squirrel_level()
            || self.is_izombie_level()
            || (self.stage.has_roof() && !purchase_roof_cleaner)
        {
            return;
        }

        for row in 0..MAX_GRID_SIZE_Y as i32 {
            // ref: Board.cpp:1598-1602 -- one mower per non-dirt row. The
            // first-run 1-1 lawn is mostly dirt (InitLevel 996-1004), so it
            // fields the few mowers its sodded rows have; six mowers means the
            // board was built for a different mode's row table.
            let has_mower = (self.game_mode == GamemodeChallengeResodded && row <= 4)
                || (self.is_adventure_mode() && self.level() == 35)
                || (!self.is_scary_potter_level()
                    && self.plant_row(row) != PlantRowType::PlantrowDirt);
            if !has_mower {
                continue;
            }

            // ref: LawnMower::LawnMowerInitialize (LawnMower.cpp:30-61)
            let mut mower = self.new_lawn_mower(row);
            // ref: InitLawnMowers 1604-1606 -- parked off-screen until the
            // intro rolls it in
            mower.visible = false;
            let _ = self.lawn_mowers.alloc(mower);
        }
    }

    /// ref: LawnMower::LawnMowerInitialize (LawnMower.cpp:30-61) -- build one
    /// mower for a row: the type is the roof cleaner on roof stages, the pool
    /// cleaner on pool rows when it was bought, the wheeled mower otherwise.
    pub fn new_lawn_mower(&self, row: i32) -> LawnMower {
        let pos_x = -160.0f32;
        let pos_y = self.pos_y_based_on_row(pos_x + 40.0, row) + 23.0;
        let mower_type = if self.stage.has_roof() {
            crate::enums::LawnMowerType::LawnmowerRoof
        } else if self.plant_row(row) == PlantRowType::PlantrowPool
            && self.purchased_pool_cleaner
        {
            crate::enums::LawnMowerType::LawnmowerPool
        } else {
            crate::enums::LawnMowerType::LawnmowerLawn
        };
        LawnMower {
            pos_x,
            pos_y,
            render_order: Self::mower_render_order(row),
            row,
            visible: true,
            mower_type,
            last_portal_x: -1,
            ..Default::default()
        }
    }

    /// ref: Board::IsPoolSquare (Board.cpp:2009-2017)
    pub fn is_pool_square(&self, grid_x: i32, grid_y: i32) -> bool {
        if grid_x >= 0
            && grid_y >= 0
            && (grid_x as usize) < MAX_GRID_SIZE_X
            && (grid_y as usize) < MAX_GRID_SIZE_Y
        {
            return self.base.grid_square_type[grid_x as usize][grid_y as usize]
                == GridSquareType::GridsquarePool;
        }
        false
    }

    /// ref: mPlantRow[row] read
    pub fn plant_row(&self, row: i32) -> PlantRowType {
        self.base.plant_row[row as usize]
    }

    /// ref: SetPlantRow — used at board init per background
    pub fn set_plant_row(&mut self, row: i32, row_type: PlantRowType) {
        self.base.plant_row[row as usize] = row_type;
    }

    /// ref: mLevel read — the board's copy, set at InitLevel
    pub fn level(&self) -> i32 {
        self.base.level
    }

    // =================================================================
    // Entity arrays
    // =================================================================

    /// Allocate a plant slot. // ref: mPlants.DataArrayAlloc()
    pub fn add_plant(&mut self, plant: Plant) -> Result<DataArrayId, DataArrayError> {
        self.plants.alloc(plant)
    }

    /// Allocate a zombie slot. // ref: mZombies.DataArrayAlloc()
    pub fn add_zombie(&mut self, zombie: Zombie) -> Result<DataArrayId, DataArrayError> {
        self.zombies.alloc(zombie)
    }

    /// Allocate a projectile slot.
    pub fn add_projectile(&mut self, p: Projectile) -> Result<DataArrayId, DataArrayError> {
        self.projectiles.alloc(p)
    }

    /// Allocate a coin slot. // ref: Board::AddCoin (Coin.cpp)
    pub fn add_coin(&mut self, coin: Coin) -> Result<DataArrayId, DataArrayError> {
        self.coins.alloc(coin)
    }

    /// Show the coin-bank balance for `duration` ticks.
    /// // ref: Board::ShowCoinBank (Board.cpp:4643-4646); the C++ default is 1000.
    pub fn show_coin_bank(&mut self, duration: i32) {
        self.base.coin_bank_fade_count = duration;
    }

    /// Allocate a mower slot. // ref: the mower loop in BoardInitialize
    pub fn add_lawn_mower(&mut self, mower: LawnMower) -> Result<DataArrayId, DataArrayError> {
        self.lawn_mowers.alloc(mower)
    }

    /// Allocate a grid-item slot. // ref: Board::AddGridItem
    pub fn add_grid_item(&mut self, item: GridItem) -> Result<DataArrayId, DataArrayError> {
        self.grid_items.alloc(item)
    }

    /// ref: DataArrayFree on each array — the caller frees by handle.
    pub fn free_plant(&mut self, id: DataArrayId) -> Option<Plant> {
        self.plants.free(id)
    }
    pub fn free_zombie(&mut self, id: DataArrayId) -> Option<Zombie> {
        self.zombies.free(id)
    }
    pub fn free_projectile(&mut self, id: DataArrayId) -> Option<Projectile> {
        self.projectiles.free(id)
    }
    pub fn free_coin(&mut self, id: DataArrayId) -> Option<Coin> {
        self.coins.free(id)
    }
    pub fn free_lawn_mower(&mut self, id: DataArrayId) -> Option<LawnMower> {
        self.lawn_mowers.free(id)
    }
    pub fn free_grid_item(&mut self, id: DataArrayId) -> Option<GridItem> {
        self.grid_items.free(id)
    }

    /// ref: Plant::CalcRenderOrder (Plant.cpp:503-530)
    ///
    /// The plant's layer is `RENDER_LAYER_PLANT` except in wall-nut bowling,
    /// where plants ride the projectile layer. Within the row, the
    /// `PLANT_ORDER` class separates lilipad/flower-pot (lowest), normal,
    /// pumpkin, flyers; the tail term `order * 5 - x + 800` makes a plant
    /// further left draw in front of its neighbour.
    pub fn plant_render_order(&self, plant: &Plant) -> i32 {
        // ref: Plant::Squish (Plant.cpp:2343) -- a flattened plant draws on
        // the gravestone layer so the car passes in front of it.
        if plant.squished {
            return Self::make_render_order(RenderLayer::RenderLayerGraveStone, plant.row, 8);
        }
        // ref: Plant::UpdateSquash (Plant.cpp:1522) -- once the squash leaps
        // it draws on the particle layer, above the zombies, through its
        // landing; the port recomputes every frame, so mirror that state
        // override here instead of trusting the stored mRenderOrder.
        if plant.seed_type == SeedType::SeedSquash
            && matches!(
                plant.state,
                crate::plant::PlantState::SquashRising
                    | crate::plant::PlantState::SquashFalling
                    | crate::plant::PlantState::SquashDoneFalling
            )
        {
            return Self::make_render_order(RenderLayer::RenderLayerParticle, plant.row, 0);
        }
        let mut seed = plant.seed_type;
        if seed == SeedType::SeedImitater && plant.imitater_type != SeedType::SeedNone {
            seed = plant.imitater_type;
        }

        let mut layer = RenderLayer::RenderLayerPlant;
        let mut order = PlantOrder::Normal;
        if self.is_wallnut_bowling_level() {
            layer = RenderLayer::RenderLayerProjectile;
        } else if seed == SeedType::SeedPumpkinshell {
            order = PlantOrder::Pumpkin;
        } else if crate::plant_table::is_flying(seed) {
            order = PlantOrder::Flyer;
        } else if seed == SeedType::SeedFlowerpot
            || (seed == SeedType::SeedLilypad
                && self.game_mode != GameMode::GamemodeChallengeZenGarden)
        {
            order = PlantOrder::Lilypad;
        }

        // ref: 529 -- anOrder * 5 - mX + 800
        Self::make_render_order(layer, plant.row, order as i32 * 5 - plant.x + 800)
    }

    /// ref: the zombie `mRenderOrder` default (Zombie.cpp:241-242)
    /// `RENDER_LAYER_ZOMBIE`, row, offset 4.
    pub fn zombie_render_order(row: i32, offset: i32) -> i32 {
        Self::make_render_order(RenderLayer::RenderLayerZombie, row, offset)
    }

    /// ref: Projectile.cpp:962 — `RENDER_LAYER_PROJECTILE`, row, 0
    pub fn projectile_render_order(row: i32) -> i32 {
        Self::make_render_order(RenderLayer::RenderLayerProjectile, row, 0)
    }

    /// ref: LawnMower.cpp:36 — `RENDER_LAYER_LAWN_MOWER`, row, 0
    pub fn mower_render_order(row: i32) -> i32 {
        Self::make_render_order(RenderLayer::RenderLayerLawnMower, row, 0)
    }

    /// ref: Coin.cpp:65 — the coin bank layer until the coin drops
    pub fn coin_render_order_in_bank() -> i32 {
        Self::make_render_order(RenderLayer::RenderLayerCoinBank, 0, 1)
    }

    /// ref: Coin.cpp:129-190 — a dropped coin draws above the UI
    pub fn coin_render_order_dropped() -> i32 {
        Self::make_render_order(RenderLayer::RenderLayerAboveUi, 0, 0)
    }

    /// ref: `CoinInitialize`'s render-order table (Coin.cpp:127-260).
    ///
    /// Suns, silver and gold coins keep the coin-bank order they were given at
    /// line 65. The award pickups (seed packet, trophy, shovel, almanac, note,
    /// …) move above the UI so they can be collected over the seed bank, and
    /// the usable seed packet sits on the fog layer instead.
    pub fn coin_render_order(coin_type: crate::enums::CoinType) -> i32 {
        use crate::enums::CoinType::*;
        match coin_type {
            CoinFinalSeedPacket
            | CoinTrophy
            | CoinAwardSilverSunflower
            | CoinAwardGoldSunflower
            | CoinShovel
            | CoinCarkeys
            | CoinAlmanac
            | CoinVase
            | CoinWateringCan
            | CoinTaco
            | CoinNote => Self::make_render_order(RenderLayer::RenderLayerAboveUi, 0, 0),
            CoinUsableSeedPacket => Self::make_render_order(RenderLayer::RenderLayerFog, 0, 2),
            _ => Self::coin_render_order_in_bank(),
        }
    }

    /// ref: `Coin::CoinInitialize` (Coin.cpp:127-130, 132-197) -- the type
    /// table above, plus the stormy night override that runs BEFORE it: every
    /// coin of a stormy night rises above the UI (above the black storm fill),
    /// except the usable seed packet which the later table still drops onto
    /// FOG + 2.
    pub fn coin_render_order_for(
        coin_type: crate::enums::CoinType,
        stormy_night: bool,
    ) -> i32 {
        use crate::enums::CoinType::*;
        match coin_type {
            CoinFinalSeedPacket
            | CoinTrophy
            | CoinAwardSilverSunflower
            | CoinAwardGoldSunflower
            | CoinShovel
            | CoinCarkeys
            | CoinAlmanac
            | CoinVase
            | CoinWateringCan
            | CoinTaco
            | CoinNote => Self::make_render_order(RenderLayer::RenderLayerAboveUi, 0, 0),
            CoinUsableSeedPacket => Self::make_render_order(RenderLayer::RenderLayerFog, 0, 2),
            _ if stormy_night => Self::make_render_order(RenderLayer::RenderLayerAboveUi, 0, 0),
            _ => Self::coin_render_order_in_bank(),
        }
    }

    /// ref: GridItem.cpp:52 — the grid item's own order, set by its spawn
    pub fn grid_item_render_order(layer: RenderLayer, row: i32, offset: i32) -> i32 {
        Self::make_render_order(layer, row, offset)
    }

    /// ref: mZombieAllowed[ZOMBIE_BUNGEE] style reads
    pub fn zombie_allowed(&self, zombie_type: crate::enums::ZombieType) -> bool {
        self.base.zombie_allowed[zombie_type as usize]
    }

    /// ref: mZombiesInWave[wave][index] read
    pub fn zombie_in_wave(&self, wave: i32, index: i32) -> u32 {
        self.base.zombies_in_wave[wave as usize][index as usize]
    }

    /// ref: `mZombiesInWave` -- the wave plan as per-wave type lists, each
    /// terminated by `ZOMBIE_INVALID`. `CutScene::PlaceStreetZombies`
    /// (501-601) reads exactly this shape.
    pub fn zombies_in_wave_roster(&self) -> Vec<Vec<crate::enums::ZombieType>> {
        let mut waves = Vec::new();
        for wave in self
            .base
            .zombies_in_wave
            .iter()
            .take(self.base.num_waves.max(0) as usize)
        {
            let mut list = Vec::new();
            for &raw in wave {
                // ref: ZOMBIE_INVALID terminates the wave
                if raw == crate::enums::ZombieType::ZombieInvalid as u32 {
                    break;
                }
                match crate::enums::ZombieType::try_from(raw as i32) {
                    Ok(zombie_type) => list.push(zombie_type),
                    Err(_) => break,
                }
            }
            waves.push(list);
        }
        waves
    }

    /// ref: `mZombieAllowed` -- indexed by `ZombieType`
    pub fn zombie_allowed_types(&self) -> Vec<bool> {
        self.base.zombie_allowed.to_vec()
    }

    /// ref: Board::CountZombiesOnScreen (Board.cpp:272-285) -- the live, headed,
    /// un-mind-controlled zombies that are on the board; Music's burst
    /// threshold (>= 10 / < 4) reads this count.
    pub fn count_zombies_on_screen(&self) -> i32 {
        self.zombies
            .iter()
            .filter(|(_, z)| {
                !z.dead
                    && z.has_head
                    && !z.is_dead_or_dying()
                    && !z.mind_controlled
                    && z.is_on_board()
            })
            .count() as i32
    }

    // =====================================================================
    // LawnApp-level level/mode predicates the chooser consults. The C++
    // puts them on LawnApp and reads mBoard->mLevel; here the board owns
    // the level so the predicates live beside it. Adventure levels mirror
    // LawnApp.cpp:2076-2155.
    // =====================================================================

    /// ref: LawnApp::IsAdventureMode (LawnApp.cpp:1975-1978)
    pub fn is_adventure_mode(&self) -> bool {
        self.game_mode == GameMode::GamemodeAdventure
    }

    /// ref: LawnApp::IsSurvivalMode (LawnApp.cpp:1980-1983)
    pub fn is_survival_mode(&self) -> bool {
        (GameMode::GamemodeSurvivalNormalStage1 as i32
            ..=GameMode::GamemodeSurvivalEndlessStage5 as i32)
            .contains(&(self.game_mode as i32))
    }

    /// ref: LawnApp::IsScaryPotterLevel (LawnApp.cpp:2108-2114)
    pub fn is_scary_potter_level(&self) -> bool {
        (GameMode::GamemodeScaryPotter1 as i32..=GameMode::GamemodeScaryPotterEndless as i32)
            .contains(&(self.game_mode as i32))
            || (self.is_adventure_mode() && self.level() == 35)
    }

    /// ref: Board::GetScaryPotAt (Board.cpp:416-419)
    pub fn get_scary_pot_at(
        &self,
        grid_x: i32,
        grid_y: i32,
    ) -> Option<crate::data_array::DataArrayId> {
        self.grid_item_at_type(GridItemType::GriditemScaryPot, grid_x, grid_y)
    }

    /// ref: Board::IsFinalScaryPotterStage (Board.cpp:5126-5137)
    pub fn is_final_scary_potter_stage(&self) -> bool {
        if !self.is_scary_potter_level() {
            return false;
        }
        if self.is_adventure_mode() {
            return self.challenge.survival_stage == 2;
        }
        !crate::challenge_defs::is_endless_scary_potter(self.game_mode)
    }

    /// ref: LawnApp::IsIZombieLevel (LawnApp.cpp:2053-2069)
    pub fn is_izombie_level(&self) -> bool {
        (GameMode::GamemodePuzzleIZombie1 as i32..=GameMode::GamemodePuzzleIZombieEndless as i32)
            .contains(&(self.game_mode as i32))
    }

    /// ref: LawnApp::IsWhackAZombieLevel (LawnApp.cpp:2092-2101)
    pub fn is_whack_a_zombie_level(&self) -> bool {
        self.game_mode == GameMode::GamemodeChallengeWhackAZombie
            || (self.is_adventure_mode() && self.level() == 15)
    }

    /// ref: LawnApp::IsSlotMachineLevel (LawnApp.cpp:2087-2090)
    pub fn is_slot_machine_level(&self) -> bool {
        self.game_mode == GameMode::GamemodeChallengeSlotMachine
    }

    /// ref: LawnApp::IsWallnutBowlingLevel (LawnApp.cpp:2076-2085)
    pub fn is_wallnut_bowling_level(&self) -> bool {
        self.game_mode == GameMode::GamemodeChallengeWallnutBowling
            || self.game_mode == GameMode::GamemodeChallengeWallnutBowling2
            || (self.is_adventure_mode() && self.level() == 5)
    }

    /// ref: LawnApp::IsLittleTroubleLevel (LawnApp.cpp:2103-2106)
    pub fn is_little_trouble_level(&self) -> bool {
        self.game_mode == GameMode::GamemodeChallengeLittleTrouble
            || (self.is_adventure_mode() && self.level() == 25)
    }

    /// ref: LawnApp::IsSquirrelLevel (LawnApp.cpp:2048-2051)
    pub fn is_squirrel_level(&self) -> bool {
        self.game_mode == GameMode::GamemodeChallengeSquirrel
    }

    /// ref: LawnApp::IsArtChallenge (LawnApp.cpp:2037-2049)
    pub fn is_art_challenge(&self) -> bool {
        self.game_mode == GameMode::GamemodeChallengeArtChallengeWallnut
            || self.game_mode == GameMode::GamemodeChallengeArtChallengeSunflower
    }

    /// ref: LawnApp::IsContinuousChallenge (LawnApp.cpp:2025-2035)
    pub fn is_continuous_challenge(&self) -> bool {
        self.is_art_challenge()
            || self.is_slot_machine_level()
            || self.is_final_boss_level()
            || matches!(
                self.game_mode,
                GameMode::GamemodeChallengeBeghouled
                    | GameMode::GamemodeUpsell
                    | GameMode::GamemodeIntro
                    | GameMode::GamemodeChallengeBeghouledTwist
            )
    }

    /// ref: LawnApp::IsShovelLevel (LawnApp.cpp:2071-2074)
    pub fn is_shovel_level(&self) -> bool {
        self.game_mode == GameMode::GamemodeChallengeShovel
    }

    /// ref: LawnApp::IsStormyNightLevel (LawnApp.cpp:2116-2125)
    pub fn is_stormy_night_level(&self) -> bool {
        self.game_mode == GameMode::GamemodeChallengeStormyNight
            || (self.is_adventure_mode() && self.level() == 40)
    }

    /// ref: LawnApp::IsBungeeBlitzLevel (LawnApp.cpp:2127-2136)
    pub fn is_bungee_blitz_level(&self) -> bool {
        self.game_mode == GameMode::GamemodeChallengeBungeeBlitz
            || (self.is_adventure_mode() && self.level() == 45)
    }

    /// ref: LawnApp::IsMiniBossLevel (LawnApp.cpp:2138-2144)
    pub fn is_mini_boss_level(&self) -> bool {
        self.is_adventure_mode() && (self.level() == 10 || self.level() == 20 || self.level() == 30)
    }

    /// ref: LawnApp::IsFinalBossLevel (LawnApp.cpp:2146-2155)
    pub fn is_final_boss_level(&self) -> bool {
        self.game_mode == GameMode::GamemodeChallengeFinalBoss
            || (self.is_adventure_mode() && self.level() == 50)
    }

    /// ref: LawnApp::IsChallengeWithoutSeedBank (LawnApp.cpp:2157-2168)
    pub fn is_challenge_without_seed_bank(&self) -> bool {
        self.game_mode == GameMode::GamemodeChallengeRainingSeeds
            || self.game_mode == GameMode::GamemodeUpsell
            || self.game_mode == GameMode::GamemodeIntro
            || self.is_whack_a_zombie_level()
            || self.is_squirrel_level()
            || self.is_scary_potter_level()
            || self.game_mode == GameMode::GamemodeChallengeZenGarden
            || self.game_mode == GameMode::GamemodeTreeOfWisdom
    }

    /// ref: Board::HasConveyorBeltSeedBank (Board.cpp:8547-8560)
    pub fn has_conveyor_belt_seed_bank(&self) -> bool {
        self.is_final_boss_level()
            || self.is_mini_boss_level()
            || self.is_shovel_level()
            || self.is_wallnut_bowling_level()
            || self.is_little_trouble_level()
            || self.is_stormy_night_level()
            || self.is_bungee_blitz_level()
            || self.game_mode == GameMode::GamemodeChallengePortalCombat
            || self.game_mode == GameMode::GamemodeChallengeColumn
            || self.game_mode == GameMode::GamemodeChallengeInvisighoul
    }

    /// ref: CutScene::ShouldRunUpsellBoard (CutScene.cpp:2312-2315) -- the
    /// opening film and the upsell mode keep the board running outside
    /// SCENE_PLAYING until mUpsellHideBoard is raised.
    pub fn should_run_upsell_board(&self) -> bool {
        matches!(
            self.game_mode,
            GameMode::GamemodeUpsell | GameMode::GamemodeIntro
        ) && !self.upsell_hide_board
    }

    /// `IsFirstTimeAdventureMode` — the caller supplies "has finished
    /// adventure" since that lives on the profile, not the board.
    /// // ref: LawnApp::IsFirstTimeAdventureMode (LawnApp.cpp:2447-2450)
    pub fn is_first_time_adventure_mode(&self, finished_adventure: bool) -> bool {
        self.is_adventure_mode() && !finished_adventure
    }

    /// ref: Board::ChooseSeedsOnCurrentLevel (Board.cpp:1611-1626)
    ///
    /// `finished_adventure` = `mApp->HasFinishedAdventure()`.
    pub fn choose_seeds_on_current_level(&self, finished_adventure: bool) -> bool {
        if self.is_challenge_without_seed_bank() || self.has_conveyor_belt_seed_bank() {
            return false;
        }
        if self.game_mode == GameMode::GamemodeChallengeIce
            || self.game_mode == GameMode::GamemodeChallengeBeghouled
            || self.game_mode == GameMode::GamemodeChallengeBeghouledTwist
            || self.game_mode == GameMode::GamemodeChallengeZombiquarium
        {
            return false;
        }
        if self.is_izombie_level() || self.is_slot_machine_level() {
            return false;
        }
        !self.is_first_time_adventure_mode(finished_adventure) || self.level() > 7
    }

    /// ref: Board::GetNumSeedsInBank (Board.cpp:8562-8622)
    ///
    /// `packet_upgrades` = `mPlayerInfo->mPurchases[STORE_ITEM_PACKET_UPGRADE]`,
    /// `seeds_available` = `mApp->GetSeedsAvailable()` (see
    /// [`award_seed_for_level`]).
    pub fn num_seeds_in_bank(&self, packet_upgrades: i32, seeds_available: i32) -> i32 {
        if self.is_scary_potter_level() {
            return 1;
        }
        if self.is_whack_a_zombie_level() {
            return 3;
        }
        if self.is_challenge_without_seed_bank() {
            return 0;
        }
        if self.has_conveyor_belt_seed_bank() {
            return 10;
        }
        if self.is_slot_machine_level() {
            return 3;
        }
        if self.game_mode == GameMode::GamemodeChallengeIce {
            return 6;
        }
        if self.game_mode == GameMode::GamemodeChallengeBeghouled
            || self.game_mode == GameMode::GamemodeChallengeBeghouledTwist
        {
            return 0;
        }
        if self.game_mode == GameMode::GamemodeChallengeZombiquarium {
            return 2;
        }
        if (GameMode::GamemodePuzzleIZombie1 as i32..=GameMode::GamemodePuzzleIZombie4 as i32)
            .contains(&(self.game_mode as i32))
        {
            return 3;
        }
        if (GameMode::GamemodePuzzleIZombie5 as i32..=GameMode::GamemodePuzzleIZombie7 as i32)
            .contains(&(self.game_mode as i32))
        {
            return 4;
        }
        if self.game_mode == GameMode::GamemodePuzzleIZombie8 {
            return 6;
        }
        if self.game_mode == GameMode::GamemodePuzzleIZombie9 {
            return 8;
        }
        if self.game_mode == GameMode::GamemodePuzzleIZombieEndless {
            return 9;
        }
        (packet_upgrades + 6).min(seeds_available)
    }

    /// ref: Board::GetLevelRandSeed (Board.cpp:770-782)
    ///
    /// `player_id`/`finished_adventure` come from the profile;
    /// `survival_stage` from the challenge when not in adventure.
    pub fn level_rand_seed(
        &self,
        player_id: i32,
        finished_adventure: i32,
        survival_stage: i32,
    ) -> i32 {
        let mut seed = player_id + self.base.board_rand_seed;
        if self.is_adventure_mode() {
            seed += finished_adventure * 101 + self.level();
        } else {
            seed += survival_stage * 101 + self.game_mode as i32;
        }
        seed
    }

    /// ref: Board::StageHasFog (Board.cpp:8680-8683) — stormy night and
    /// Invisighoul clear it
    pub fn stage_has_fog(&self) -> bool {
        self.game_mode != GameMode::GamemodeChallengeInvisighoul
            && !self.is_stormy_night_level()
            && self.base.background == BackgroundType::Background4Fog
    }

    /// ref: Board::StageHasZombieWalkInFromRight (Board.cpp:8664-8682) -- the
    /// stages whose zombies walk in from the right edge instead of rising on
    /// the lawn.
    pub fn stage_has_zombie_walk_in_from_right(&self) -> bool {
        !(self.is_whack_a_zombie_level()
            || matches!(
                self.game_mode,
                GameMode::GamemodeChallengeIce
                    | GameMode::GamemodeChallengeZenGarden
                    | GameMode::GamemodeTreeOfWisdom
                    | GameMode::GamemodeChallengeZombiquarium
            )
            || self.is_final_boss_level()
            || self.is_izombie_level()
            || self.is_squirrel_level()
            || self.is_scary_potter_level())
    }

    /// ref: Board::LeftFogColumn (Board.cpp:8693-8703) -- the leftmost grid
    /// column the fog covers. Air Raid pushes it right; the adventure fog
    /// levels (4-1..4-10) depend on the level; every other mode sits at 5.
    pub fn left_fog_column(&self) -> i32 {
        if self.game_mode == GameMode::GamemodeChallengeAirRaid {
            return 6;
        }
        if !self.is_adventure_mode() {
            return 5;
        }
        match self.level() {
            31 => 6,
            32..=36 => 5,
            37..=40 => 4,
            // ref: 8700-8702 -- the C++ asserts and is unreachable on any
            // other adventure level. The fog only exists on 4-1..4-10, so this
            // fallback only keeps a stray call deterministic.
            _ => 5,
        }
    }

    /// ref: Board::StageHasGraveStones (Board.cpp:8634-8647)
    pub fn stage_has_grave_stones(&self) -> bool {
        if self.is_wallnut_bowling_level()
            || self.game_mode == GameMode::GamemodeChallengePogoParty
            || self.game_mode == GameMode::GamemodeChallengeBeghouled
            || self.game_mode == GameMode::GamemodeChallengeBeghouledTwist
            || self.game_mode == GameMode::GamemodeChallengePortalCombat
            || self.game_mode == GameMode::GamemodeChallengeLastStand
            || self.is_izombie_level()
            || self.is_scary_potter_level()
        {
            return false;
        }
        self.base.background == BackgroundType::Background2Night
    }

    /// ref: Board::SeedNotRecommendedForLevel (Board.cpp:8968-9000)
    pub fn seed_not_recommended_for_level(&self, seed_type: SeedType) -> u32 {
        use crate::plant_table::{is_aquatic, is_nocturnal};
        let mut flags = 0u32;
        let mut set = |bit: NotRecommend| flags |= 1 << bit as u32;
        if is_nocturnal(seed_type) && !self.stage.is_night {
            set(NotRecommend::NotRecommendedNocturnal);
        }
        if seed_type == SeedType::SeedInstantCoffee && self.stage.is_night {
            set(NotRecommend::NotRecommendedAtNight);
        }
        if seed_type == SeedType::SeedGravebuster && !self.stage_has_grave_stones() {
            set(NotRecommend::NotRecommendedNeedsGraves);
        }
        if seed_type == SeedType::SeedPlantern && !self.stage_has_fog() {
            set(NotRecommend::NotRecommendedNeedsFog);
        }
        if seed_type == SeedType::SeedFlowerpot && !self.stage.has_roof() {
            set(NotRecommend::NotRecommendedNeedsRoof);
        }
        if self.stage.has_roof()
            && (seed_type == SeedType::SeedSpikeweed || seed_type == SeedType::SeedSpikerock)
        {
            set(NotRecommend::NotRecommendedOnRoof);
        }
        if !self.stage.has_pool() && is_aquatic(seed_type) {
            set(NotRecommend::NotRecommendedNeedsPool);
        }
        flags
    }

    /// ref: LawnApp::GetAwardSeedForLevel (LawnApp.cpp:2233-2252)
    pub fn award_seed_for_level(level: i32) -> i32 {
        let area = (level - 1) / LEVELS_PER_AREA + 1;
        let sub = (level - 1) % LEVELS_PER_AREA + 1;
        let mut seeds = (area - 1) * 8 + sub;
        if sub >= 10 {
            seeds -= 2;
        } else if sub >= 5 {
            seeds -= 1;
        }
        seeds.min(40)
    }

    /// ref: LawnApp::GetSeedsAvailable (LawnApp.cpp:2254-2264)
    pub fn seeds_available(level: i32, finished_adventure: bool) -> i32 {
        if finished_adventure || level > 50 {
            return 49;
        }
        Self::NUM_SEEDS_IN_CHOOSER.min(Self::award_seed_for_level(level))
    }

    /// ref: NUM_SEEDS_IN_CHOOSER (ConstEnums.h) — the chooser grid size
    pub const NUM_SEEDS_IN_CHOOSER: i32 = 49;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lawn_board() -> Board {
        Board::new(BackgroundType::Background1Day, GameMode::GamemodeAdventure)
    }

    fn pool_board() -> Board {
        Board::new(BackgroundType::Background3Pool, GameMode::GamemodeAdventure)
    }

    fn roof_board() -> Board {
        Board::new(BackgroundType::Background5Roof, GameMode::GamemodeAdventure)
    }

    #[test]
    fn stage_flags_match_backgrounds() {
        // ref: StageIsNight / StageHasPool / StageHasRoof (8624-8662)
        assert!(!lawn_board().stage.is_night);
        assert!(!lawn_board().stage.has_pool);
        assert!(!lawn_board().stage.has_roof);

        let night = Board::new(
            BackgroundType::Background2Night,
            GameMode::GamemodeAdventure,
        );
        assert!(night.stage.is_night);
        assert!(!night.stage.has_pool);

        let fog = Board::new(BackgroundType::Background4Fog, GameMode::GamemodeAdventure);
        assert!(fog.stage.is_night);
        assert!(fog.stage.has_pool);
        assert!(fog.stage.has_6_rows());

        assert!(roof_board().stage.has_roof);
        // 5_ROOF is NOT in StageIsNight (only 6_BOSS is)
        assert!(!roof_board().stage.is_night);
    }

    #[test]
    fn count_zombies_on_screen_filters_like_the_cpp() {
        // ref: Board::CountZombiesOnScreen (Board.cpp:272-285)
        let mut b = lawn_board();
        let idx = crate::gameplay::add_zombie_in_row(
            &mut b,
            crate::enums::ZombieType::ZombieNormal,
            2,
            1,
        )
        .expect("zombie spawns");
        assert_eq!(b.count_zombies_on_screen(), 1);
        {
            let z = b.zombies.get_at_mut(idx as u32).unwrap();
            z.has_head = false;
        }
        assert_eq!(b.count_zombies_on_screen(), 0, "headless");
        {
            let z = b.zombies.get_at_mut(idx as u32).unwrap();
            z.has_head = true;
            z.mind_controlled = true;
        }
        assert_eq!(b.count_zombies_on_screen(), 0, "mind controlled");
        {
            let z = b.zombies.get_at_mut(idx as u32).unwrap();
            z.mind_controlled = false;
            z.dead = true;
        }
        assert_eq!(b.count_zombies_on_screen(), 0, "dead");
        {
            let z = b.zombies.get_at_mut(idx as u32).unwrap();
            z.dead = false;
            z.from_wave = crate::level_end::ZOMBIE_WAVE_UI;
        }
        assert_eq!(
            b.count_zombies_on_screen(),
            0,
            "UI zombie is not on the board"
        );
    }

    #[test]
    fn make_render_order_layout() {
        // ref: row * RENDER_LAYER_ROW_OFFSET + layer + offset
        let order = Board::make_render_order(RenderLayer::RenderLayerZombie, 2, 4);
        assert_eq!(
            order,
            2 * RenderLayer::RenderLayerRowOffset as i32
                + RenderLayer::RenderLayerZombie as i32
                + 4
        );
    }

    #[test]
    fn pixel_to_grid_conversions_roundtrip() {
        let b = lawn_board();
        // LAWN_XMIN=40, 80 px columns: x=40 → col 0, x=119 → col 0, x=120 → col 1
        assert_eq!(b.pixel_to_grid_x(40), 0);
        assert_eq!(b.pixel_to_grid_x(119), 0);
        assert_eq!(b.pixel_to_grid_x(120), 1);
        // left of the lawn → -1
        assert_eq!(b.pixel_to_grid_x(39), -1);
        // lawn rows: 100 px from LAWN_YMIN=80
        assert_eq!(b.pixel_to_grid_y(120, 80), 0);
        assert_eq!(b.pixel_to_grid_y(120, 179), 0);
        assert_eq!(b.pixel_to_grid_y(120, 180), 1);
        // above the lawn → -1
        assert_eq!(b.pixel_to_grid_y(120, 79), -1);
        // grid → pixel inverse
        assert_eq!(b.grid_to_pixel_x(1), 120);
        assert_eq!(b.grid_to_pixel_y(0, 0), 80);
        assert_eq!(b.grid_to_pixel_y(0, 1), 180);
    }

    #[test]
    fn pool_rows_use_85px() {
        let b = pool_board();
        assert_eq!(b.grid_to_pixel_y(0, 0), 80);
        assert_eq!(b.grid_to_pixel_y(0, 1), 165);
        // 6 rows on pool boards
        assert!(b.stage.has_6_rows());
    }

    #[test]
    fn roof_has_slope_offset() {
        let b = roof_board();
        // ref: grid_x < 5 slopes up 20 px per column
        // grid_y 0 on the roof: 0 * 85 + slope(5 * 20) + LAWN_YMIN - 10
        assert_eq!(b.grid_to_pixel_y(0, 0), 100 + LAWN_YMIN - 10);
        // left side of the roof is higher on screen (smaller y... actually
        // larger slope offset → larger y in C++ since it ADDS the offset)
        let col0 = b.grid_to_pixel_y(0, 1);
        let col5 = b.grid_to_pixel_y(5, 1);
        assert_eq!(col0 - col5, 100, "roof slope: 5 columns × 20 px");
        // GetPosYBasedOnRow adds slope for x < 440
        let y_left = b.pos_y_based_on_row(100.0, 1);
        let y_right = b.pos_y_based_on_row(500.0, 1);
        assert!(y_left > y_right, "left side sits lower on screen");
    }

    #[test]
    fn keep_on_board_clamps() {
        let b = lawn_board();
        // x below 80 is pushed to 80 before conversion; y < 80 clamps to row 0
        assert_eq!(b.pixel_to_grid_y_keep_on_board(40, 79), 0);
    }

    #[test]
    fn high_ground_raises_baseline() {
        let mut b = lawn_board();
        // lawn row 1 baseline: 1*100 + 80 = 180
        b.set_grid_square_type(2, 1, GridSquareType::GridsquareGrass);
        let normal = b.grid_to_pixel_y(2, 1);
        assert_eq!(normal, 180);
        // high ground raises the visual baseline by 30 (smaller y)
        b.set_grid_square_type(2, 1, GridSquareType::GridsquareHighGround);
        assert_eq!(b.grid_to_pixel_y(2, 1), normal - HIGH_GROUND_HEIGHT);
    }

    #[test]
    fn plant_rows_default_and_set() {
        let mut b = lawn_board();
        for row in b.base.plant_row.iter() {
            assert_eq!(*row, PlantRowType::PlantrowNormal);
        }
        b.set_plant_row(2, PlantRowType::PlantrowPool);
        assert_eq!(b.plant_row(2), PlantRowType::PlantrowPool);
    }

    #[test]
    fn adventure_level_predicates_match_cpp() {
        // ref: LawnApp.cpp adventure level mirrors (2076-2155)
        let at = |level: i32| {
            let mut b = lawn_board();
            b.base.level = level;
            b
        };
        assert!(at(5).is_wallnut_bowling_level());
        assert!(at(15).is_whack_a_zombie_level());
        assert!(at(25).is_little_trouble_level());
        assert!(at(35).is_scary_potter_level());
        assert!(at(40).is_stormy_night_level());
        assert!(at(45).is_bungee_blitz_level());
        assert!(at(50).is_final_boss_level());
        assert!(
            at(10).is_mini_boss_level()
                && at(20).is_mini_boss_level()
                && at(30).is_mini_boss_level()
        );
        assert!(!at(12).is_mini_boss_level());
        // conveyor-belt levels by adventure level — the C++ list does NOT
        // include Whack a Zombie (15) or Scary Potter (35); both are
        // no-seed-bank levels instead
        for level in [5, 10, 20, 25, 30, 40, 45, 50] {
            assert!(at(level).has_conveyor_belt_seed_bank(), "level {level}");
        }
        assert!(!at(15).has_conveyor_belt_seed_bank());
        assert!(!at(35).has_conveyor_belt_seed_bank());
        // normal levels do not
        assert!(!at(3).has_conveyor_belt_seed_bank());
    }

    #[test]
    fn choose_seeds_only_past_level_7_first_time() {
        // ref: ChooseSeedsOnCurrentLevel (1611-1626)
        let mut b = lawn_board();
        b.base.level = 3;
        assert!(
            !b.choose_seeds_on_current_level(false),
            "first-time level 3"
        );
        assert!(b.choose_seeds_on_current_level(true), "replay level 3");
        b.base.level = 8;
        assert!(b.choose_seeds_on_current_level(false), "first-time level 8");
    }

    #[test]
    fn num_seeds_in_bank_modes_match_cpp() {
        // ref: GetNumSeedsInBank (8562-8622)
        let mut b = lawn_board();
        assert_eq!(b.num_seeds_in_bank(0, 49), 6, "6 + packet upgrades");
        assert_eq!(b.num_seeds_in_bank(2, 49), 8);
        assert_eq!(b.num_seeds_in_bank(5, 9), 9, "capped by seeds available");
        b.game_mode = GameMode::GamemodeChallengeLastStand;
        // Last Stand still uses the standard formula (its packet set is
        // constrained by SeedNotAllowedToPick instead)
        assert_eq!(b.num_seeds_in_bank(0, 49), 6);
        b.base.level = 35;
        b.game_mode = GameMode::GamemodeScaryPotterEndless;
        assert_eq!(b.num_seeds_in_bank(0, 49), 1, "scary potter");
        b.game_mode = GameMode::GamemodePuzzleIZombie5;
        assert_eq!(b.num_seeds_in_bank(0, 49), 4);
        b.game_mode = GameMode::GamemodePuzzleIZombieEndless;
        assert_eq!(b.num_seeds_in_bank(0, 49), 9);
    }

    #[test]
    fn not_recommended_flags_match_level() {
        // ref: SeedNotRecommendedForLevel (8968-9000)
        let b = lawn_board();
        // puffshroom on a day lawn: nocturnal
        assert_ne!(
            b.seed_not_recommended_for_level(SeedType::SeedPuffshroom)
                & (1 << NotRecommend::NotRecommendedNocturnal as u32),
            0
        );
        // peashooter on a day lawn: nothing
        assert_eq!(
            b.seed_not_recommended_for_level(SeedType::SeedPeashooter),
            0
        );
        // lily pad needs a pool
        assert_ne!(
            b.seed_not_recommended_for_level(SeedType::SeedLilypad)
                & (1 << NotRecommend::NotRecommendedNeedsPool as u32),
            0
        );
        let pool = pool_board();
        assert_eq!(
            pool.seed_not_recommended_for_level(SeedType::SeedLilypad),
            0
        );
        // flower pot needs a roof
        assert_ne!(
            b.seed_not_recommended_for_level(SeedType::SeedFlowerpot)
                & (1 << NotRecommend::NotRecommendedNeedsRoof as u32),
            0
        );
        assert_eq!(
            roof_board().seed_not_recommended_for_level(SeedType::SeedFlowerpot),
            0
        );
    }

    #[test]
    fn award_seed_curve_matches_cpp() {
        // ref: GetAwardSeedForLevel (2233-2252)
        assert_eq!(Board::award_seed_for_level(1), 1);
        // sub 5 (level 5) skips one award: 5 - 1 = 4
        assert_eq!(Board::award_seed_for_level(5), 4);
        assert_eq!(Board::award_seed_for_level(6), 5, "sub 6 skips one");
        assert_eq!(Board::award_seed_for_level(10), 8, "sub 10 skips two");
        assert_eq!(Board::award_seed_for_level(11), 9, "area 2 sub 1");
        assert_eq!(Board::award_seed_for_level(50), 40, "capped at 40");
        assert_eq!(Board::seeds_available(1, false), 1);
        assert_eq!(Board::seeds_available(10, false), 8);
        assert_eq!(Board::seeds_available(11, false), 9);
        assert_eq!(Board::seeds_available(60, false), 49);
        assert_eq!(Board::seeds_available(1, true), 49);
    }

    #[test]
    fn a_squash_mid_leap_draws_on_the_particle_layer() {
        // ref: Plant::UpdateSquash (Plant.cpp:1522) -- entering the rise
        // moves the render order to RENDER_LAYER_PARTICLE.
        let board = lawn_board();
        let mut p = Plant::new(SeedType::SeedSquash, 2, 0, 100, 80);
        let ground = board.plant_render_order(&p);
        for state in [
            crate::plant::PlantState::SquashLook,
            crate::plant::PlantState::SquashPreLaunch,
        ] {
            p.state = state;
            assert_eq!(board.plant_render_order(&p), ground);
        }
        for state in [
            crate::plant::PlantState::SquashRising,
            crate::plant::PlantState::SquashFalling,
            crate::plant::PlantState::SquashDoneFalling,
        ] {
            p.state = state;
            assert_eq!(
                board.plant_render_order(&p),
                Board::make_render_order(RenderLayer::RenderLayerParticle, 2, 0)
            );
        }
    }
}
