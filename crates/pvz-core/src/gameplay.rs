//! The adventure loop: spawning, sun, planting and eating.
//!
//! Clean-room translation of the gameplay half of `src/Lawn/Board.cpp`:
//!
//! * `UpdateSunSpawning` (5177-5212) -- the sky-sun timer,
//! * `UpdateZombieSpawning` (5235-5379) with `NextWaveComing` (5214-5233)
//!   and `SpawnZombieWave` (4895-4951),
//! * `AddZombie`/`AddZombieInRow` (2609-2638) and the zombie init the port
//!   models (Zombie.cpp:143-905),
//! * `AddPlant` (2071-2109) / `PlantInitialize` (Plant.cpp:108-492) and
//!   `CanPlantAt` (2688-2900),
//! * `Zombie::UpdateZombieEating` (6817-6895) / `EatPlant` (7026-7125),
//! * `TakeSunMoney`/`AddSunMoney` (8433-8487) and `UpdateProgressMeter`
//!   (5419-5479).
//!
//! The port keeps the C++ order inside a tick: the sun spawns, the wave
//! countdown runs, the entities update, the progress meter follows. The
//! view-side effects (sounds, particles, reanimations) surface as events.

use crate::board::{Board, CursorPlant, CursorTool, MAX_GRID_SIZE_X, MAX_GRID_SIZE_Y};
use crate::coin::{sun_scale, Coin};
use crate::enums::{
    AdviceType, CoinMotion, CoinType, DamageFlags, GameMode, GridSquareType, HelmType, MessageStyle,
    ParticleEffect, PlantingReason, SeedType, ShieldType, TutorialState, ZombieHeight, ZombiePhase,
    ZombieType,
};
use crate::level_init::{
    is_flag_wave, pick_row_for_new_zombie, rand_range_int, MAX_SUN_MONEY, SUN_COUNTDOWN,
    SUN_COUNTDOWN_MAX, SUN_COUNTDOWN_RANGE, ZOMBIE_COUNTDOWN, ZOMBIE_COUNTDOWN_BEFORE_FLAG,
    ZOMBIE_COUNTDOWN_RANGE,
};
use crate::plant::{Plant, PlantState, GRAVEBUSTER_LANDING_TICKS, POTATO_ARM_DELAY};
use crate::plant_table::{is_upgrade, plant_cost, plant_def};
use crate::rect::Rect;
use crate::zombie::{Zombie, ZombieDamageFlags};

/// ref: ZOMBIE_START_RANDOM_OFFSET (Zombie.cpp:48)
pub const ZOMBIE_START_RANDOM_OFFSET: i32 = 40;
/// ref: TICKS_BETWEEN_EATS (Zombie.cpp:67)
pub const TICKS_BETWEEN_EATS: i32 = 4;
/// ref: DAMAGE_PER_EAT (Zombie.cpp:68) -- same as the tick count
pub const DAMAGE_PER_EAT: i32 = TICKS_BETWEEN_EATS;
/// ref: BUNGEE_ZOMBIE_HEIGHT (Zombie.cpp:49)
pub const BUNGEE_ZOMBIE_HEIGHT: i32 = 3000;
/// ref: ZOMBIE_LIMP_SPEED_FACTOR (Zombie.cpp:59)
pub const ZOMBIE_LIMP_SPEED_FACTOR: i32 = 2;
/// ref: POGO_BOUNCE_TIME (Zombie.cpp)
pub const POGO_BOUNCE_TIME: i32 = 80;
/// ref: mOutOfMoneyCounter reset (Board.cpp:8480)
pub const OUT_OF_MONEY_COUNTER: i32 = 70;

/// What one gameplay tick wants the shell to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GameEvent {
    /// ref: SOUND_AWOOGA -- the first wave of the level
    WaveStart,
    /// ref: SOUND_SIREN -- a flag wave
    FlagWave,
    /// ref: SOUND_HUGE_WAVE -- the huge-wave warning (Board.cpp:5280)
    HugeWave,
    /// ref: AddReanimation(REANIM_FINAL_WAVE) -- the FINAL WAVE banner
    /// (Board.cpp:5220), which has no sound of its own
    FinalWaveBanner,
    /// ref: SOUND_FINALWAVE
    FinalWave,
    /// ref: SOUND_BUZZER -- TakeSunMoney failed
    OutOfMoney,
    /// ref: SOUND_GULP -- a zombie finished a plant
    PlantEaten,
    /// ref: PlaySample(SOUND_GULP) -- a zombie ate another zombie (EatZombie 7133)
    ZombieEaten,
    /// ref: PlayFoley(FOLEY_FLOOP) -- an awake hypno-shroom was chewed (4833)
    Floop,
    /// ref: PlaySample(SOUND_MINDCONTROLLED) -- a zombie was hypnotised (6986)
    MindControl,
    /// ref: PlayFoley(FOLEY_PLANT) -- a seed went into the ground
    Planted,
}

/// ref: UpdateSunSpawning (5177-5212).
///
/// Returns `true` when a sun dropped this tick.
pub fn update_sun_spawning(board: &mut Board, scene_playing: bool) -> bool {
    if !scene_playing {
        return false;
    }
    // ref: 5179-5194 -- the modes and stages that never drop sky sun
    if board.stage.is_night
        || board.base.level_award_spawned
        || matches!(
            board.game_mode,
            GameMode::GamemodeChallengeRainingSeeds
                | GameMode::GamemodeChallengeIce
                | GameMode::GamemodeUpsell
                | GameMode::GamemodeIntro
                | GameMode::GamemodeChallengeZombiquarium
                | GameMode::GamemodeChallengeZenGarden
                | GameMode::GamemodeTreeOfWisdom
                | GameMode::GamemodeChallengeLastStand
        )
        || board.is_izombie_level()
        || board.is_scary_potter_level()
        || board.is_squirrel_level()
        || board.has_conveyor_belt_seed_bank()
        || board.base.tutorial_state == TutorialState::TutorialSlotMachinePull
    {
        return false;
    }

    // ref: 5196-5202 -- the first level holds the sky sun while it teaches the
    // peashooter, but lets them fall again once the first plant is down
    if matches!(
        board.base.tutorial_state,
        TutorialState::TutorialLevel1PickUpPeashooter
            | TutorialState::TutorialLevel1PlantPeashooter
    ) && board.plants.size() == 0
    {
        return false;
    }

    // ref: 5204-5206 -- the countdown; a non-zero result means "not yet"
    board.base.sun_countdown -= 1;
    if board.base.sun_countdown != 0 {
        return false;
    }

    // ref: 5208-5211 -- the next sun's delay grows with how many fell
    board.base.num_suns_fallen += 1;
    board.base.sun_countdown = (SUN_COUNTDOWN + board.base.num_suns_fallen * 10)
        .min(SUN_COUNTDOWN_MAX)
        + rand_range_int(&mut board.rand, 0, SUN_COUNTDOWN_RANGE);
    let sun_type = if board.game_mode == GameMode::GamemodeChallengeSunnyDay {
        CoinType::CoinLargesun
    } else {
        CoinType::CoinSun
    };
    let x = rand_range_int(&mut board.rand, 100, 649);
    board.add_coin_at(x, 60, sun_type, CoinMotion::CoinMotionFromSky);
    true
}

impl Board {
    /// ref: Board::AddCoin (1956-1965) -- allocate, initialize, and drop.
    pub fn add_coin_at(
        &mut self,
        x: i32,
        y: i32,
        coin_type: CoinType,
        motion: CoinMotion,
    ) -> Option<crate::data_array::DataArrayId> {
        let mut coin = Coin::default();
        coin.initialize(x as f32, y as f32, coin_type, motion);
        initialize_coin_motion(self, &mut coin);
        // ref: CoinInitialize (Coin.cpp:402-405) -- `CoinGetsBouncyArrow` decides
        // once, when the coin spawns
        let lesson_first_coin =
            <Board as crate::coin::CoinBoard>::is_first_coin_of_night_lesson(self);
        if coin.coin_gets_bouncy_arrow(lesson_first_coin) {
            coin.needs_bouncy_arrow = true;
        }
        self.coins.alloc(coin).ok()
    }
}

/// ref: the `mCoinMotion` switch of CoinInitialize (Coin.cpp:313-385).
///
/// The rand calls run in the C++ order: the vertical speed, the horizontal
/// speed, then the ground row.
fn initialize_coin_motion(board: &mut Board, coin: &mut Coin) {
    match coin.coin_motion {
        CoinMotion::CoinMotionFromSky => {
            coin.vel_y = 0.67;
            coin.vel_x = 0.0;
            coin.ground_y = board.rand.next_bounded(250) as i32 + 300;
        }
        CoinMotion::CoinMotionFromSkySlow => {
            coin.vel_y = 0.33;
            coin.vel_x = 0.0;
            coin.ground_y = board.rand.next_bounded(250) as i32 + 300;
        }
        CoinMotion::CoinMotionFromPlant => {
            coin.vel_y = -1.7 - board.rand.next_f32(1.7);
            coin.vel_x = -0.4 + board.rand.next_f32(0.8);
            coin.ground_y = coin.pos_y as i32 + 15 + board.rand.next_bounded(20) as i32;
            coin.scale = 0.4;
        }
        CoinMotion::CoinMotionCoin => {
            coin.vel_y = -3.0 - board.rand.next_f32(2.0);
            coin.vel_x = -0.5 + board.rand.next_f32(1.0);
            let mut ground = coin.pos_y as i32 + 45 + board.rand.next_bounded(20) as i32;
            ground = ground.clamp(80, 521);
            if matches!(
                coin.coin_type,
                CoinType::CoinAwardSilverSunflower | CoinType::CoinAwardGoldSunflower
            ) {
                coin.pos_y -= 100.0;
                ground = (coin.pos_y as i32 + 45).min(400);
            }
            if matches!(
                coin.coin_type,
                CoinType::CoinFinalSeedPacket
                    | CoinType::CoinUsableSeedPacket
                    | CoinType::CoinTrophy
                    | CoinType::CoinShovel
                    | CoinType::CoinCarkeys
                    | CoinType::CoinAlmanac
                    | CoinType::CoinVase
                    | CoinType::CoinWateringCan
                    | CoinType::CoinTaco
                    | CoinType::CoinNote
            ) {
                ground -= 30;
            }
            coin.ground_y = ground;
        }
        CoinMotion::CoinMotionLawnmowerCoin => {
            coin.vel_y = 0.0;
            coin.vel_x = 0.0;
            coin.ground_y = 600;
            // ref: Coin.cpp:360-365 -- CoinInitialize calls Collect() for the
            // lawnmower coin, so it starts flying to the counter the moment the
            // level-end fade turns a mower into it. Without this the coin sat
            // still on the lawn and was never banked.
            coin.collect_x = coin.pos_x;
            coin.collect_y = coin.pos_y;
            coin.is_being_collected = true;
            coin.fade_count = 0;
            // ref: Coin::Collect (1259-1262) -- a money coin shows the balance
            // plaque while it flies to the counter.
            if coin.is_money() {
                board.show_coin_bank(1000);
            }
        }
        CoinMotion::CoinMotionFromPresent => {
            coin.vel_y = 0.0;
            coin.vel_x = 0.0;
            coin.ground_y = 600;
        }
        CoinMotion::CoinMotionFromBoss => {
            coin.vel_y = -5.0;
            coin.vel_x = -3.0;
            coin.pos_x = 750.0;
            coin.pos_y = if coin.coin_type == CoinType::CoinAwardSilverSunflower {
                130.0
            } else {
                245.0
            };
            coin.ground_y = coin.pos_y as i32 + 40;
        }
    }
    // ref: Coin.cpp:387-400 -- the type scale MULTIPLIES whatever the motion
    // set up (`mScale *= aScale`): a sun leaving a plant keeps the 0.4 the
    // FROM_PLANT branch gave it and grows in over the next 30 ticks. Writing
    // the table value directly would wipe that 0.4, so the sun would pop out
    // at full size.
    coin.scale *= sun_scale(coin.coin_type);
    // ref: Coin.cpp:127-130 -- on a stormy night every coin rides ABOVE_UI
    // (the black storm fill would hide it otherwise); the type table at
    // 132-197 still runs after this override.
    coin.render_order =
        Board::coin_render_order_for(coin.coin_type, board.is_stormy_night_level());
}
/// ref: UpdateZombieSpawning (5235-5379).
///
/// Returns the advice-line writes the C++ makes on the way (the huge-wave
/// banner and its clear) as tutorial effects, like `update_tutorial`.
pub fn update_zombie_spawning(
    board: &mut Board,
    events: &mut Vec<GameEvent>,
) -> Vec<TutorialEffect> {
    let mut effects = Vec::new();
    // ref: 5237-5238 -- the upsell and intro boards never spawn
    if matches!(
        board.game_mode,
        GameMode::GamemodeUpsell | GameMode::GamemodeIntro
    ) {
        return effects;
    }

    // ref: 5240-5247 -- the final-wave fanfare counter
    if board.base.final_wave_sound_counter > 0 {
        board.base.final_wave_sound_counter -= 1;
        if board.base.final_wave_sound_counter == 0 {
            events.push(GameEvent::FinalWave);
        }
    }

    // ref: 5249-5253 -- the first level keeps its zombie clock frozen through
    // the peashooter lesson, and the slot machine while its reels spin
    if matches!(
        board.base.tutorial_state,
        TutorialState::TutorialLevel1PickUpPeashooter
            | TutorialState::TutorialLevel1PlantPeashooter
            | TutorialState::TutorialLevel1RefreshPeashooter
            | TutorialState::TutorialSlotMachinePull
    ) {
        return effects;
    }

    // ref: 5255-5256 -- the award stops the waves
    if board.base.level_award_spawned {
        return effects;
    }

    // ref: 5258-5265 -- the final wave arms a 200-tick grave-rise timer; at
    // zero the graves give up their zombies (SpawnZombiesFromGraves).
    if board.base.rise_from_grave_counter > 0 {
        board.base.rise_from_grave_counter -= 1;
        if board.base.rise_from_grave_counter == 0 {
            spawn_zombies_from_graves(board);
        }
    }

    // ref: 5267-5304 -- the huge-wave warning window
    if board.base.huge_wave_countdown > 0 {
        board.base.huge_wave_countdown -= 1;
        if board.base.huge_wave_countdown == 0 {
            // ref: 5272 -- the warning is dropped as the wave lands
            if let Some(effect) = clear_advice(board, AdviceType::AdviceHugeWave) {
                effects.push(effect);
            }
            next_wave_coming(board, events);
            board.base.zombie_countdown = 1;
        } else {
            if board.base.huge_wave_countdown == 725 {
                // ref: 5278-5281 -- SOUND_HUGE_WAVE, then fall through to the
                // normal wave clock (the C++ only returns in the else branch)
                events.push(GameEvent::HugeWave);
            } else {
                // ref: 5284-5301 -- the day/night music bursts are not wired
                return effects;
            }
        }
    }

    // ref: 5306-5307 -- Challenge::UpdateZombieSpawning: whack-a-zombie runs
    // its own clock; the other custom modes skip the normal wave clock.
    if crate::challenge::update_zombie_spawning_is_custom(board) {
        if board.is_whack_a_zombie_level() {
            crate::challenge::whack_a_zombie_spawning_on_board(board, events);
        }
        return effects;
    }

    // ref: 5309-5323 -- the level is over when the last wave is out
    if board.base.current_wave == board.base.num_waves && !board.is_survival_mode() {
        return effects;
    }

    // ref: 5325-5333 -- the countdown
    board.base.zombie_countdown -= 1;
    if board.base.current_wave == board.base.num_waves && board.is_survival_mode() {
        return effects;
    }

    // ref: 5335-5338 -- a wiped-out wave pulls the next one forward
    if board.base.zombie_countdown > 200
        && board.base.zombie_countdown_start - board.base.zombie_countdown > 400
        && total_zombies_health_in_wave(board, board.base.current_wave - 1)
            <= board.base.zombie_health_to_next_wave
    {
        board.base.zombie_countdown = 200;
    }

    let flag = is_flag_wave(
        board.first_time_adventure,
        board.base.level,
        board.base.num_waves,
        board.base.current_wave,
    );

    // ref: 5339-5349 -- the flag wave raises its banner first
    if board.base.zombie_countdown == 5 && flag {
        // ref: 5342-5345 -- ClearAdviceImmediately, then DisplayAdviceAgain:
        // the huge-wave banner replaces whatever line was up and re-arms
        // mHelpDisplayed[ADVICE_HUGE_WAVE]
        if let Some(effect) = clear_advice(board, AdviceType::AdviceNone) {
            effects.push(effect);
        }
        let index = AdviceType::AdviceHugeWave as usize;
        if let Some(shown) = board.base.help_displayed.get_mut(index) {
            *shown = false;
        }
        if let Some(effect) = display_advice(
            board,
            "[ADVICE_HUGE_WAVE]",
            MessageStyle::MessageStyleHugeWave,
            AdviceType::AdviceHugeWave,
        ) {
            effects.push(effect);
        }
        board.base.huge_wave_countdown = 750;
        return effects;
    }
    if board.base.zombie_countdown == 5 {
        next_wave_coming(board, events);
    }

    // ref: 5350-5378 -- the wave lands
    if board.base.zombie_countdown == 0 {
        spawn_zombie_wave(board);
        board.base.zombie_health_wave_start =
            total_zombies_health_in_wave(board, board.base.current_wave - 1);

        if flag
            && !board.is_wallnut_bowling_level()
            && board.game_mode != GameMode::GamemodeChallengeLastStand
        {
            board.base.zombie_health_to_next_wave = 0;
            board.base.zombie_countdown = ZOMBIE_COUNTDOWN_BEFORE_FLAG;
        } else {
            // ref: 5367 -- RandRangeFloat(0.5, 0.65) * the wave's health
            let fraction = 0.5 + board.rand.next_f32(0.15);
            board.base.zombie_health_to_next_wave =
                (fraction * board.base.zombie_health_wave_start as f32) as i32;
            board.base.zombie_countdown = if board.is_little_trouble_level()
                || board.game_mode == GameMode::GamemodeChallengeColumn
                || board.game_mode == GameMode::GamemodeChallengeLastStand
            {
                750
            } else {
                ZOMBIE_COUNTDOWN + board.rand.next_bounded(ZOMBIE_COUNTDOWN_RANGE as u32) as i32
            };
        }
        board.base.zombie_countdown_start = board.base.zombie_countdown;
    }
    effects
}

/// ref: NextWaveComing (5214-5233)
pub(crate) fn next_wave_coming(board: &mut Board, events: &mut Vec<GameEvent>) {
    // ref: 5216-5223 -- the FINAL WAVE banner only in the modes that end on
    // the last wave (not a survival repick stage, last stand, or a continuous
    // challenge)
    if board.base.current_wave + 1 == board.base.num_waves
        && !board.is_survival_mode()
        && board.game_mode != GameMode::GamemodeChallengeLastStand
        && !board.is_continuous_challenge()
    {
        events.push(GameEvent::FinalWaveBanner);
        board.base.final_wave_sound_counter = 60;
    }
    if board.base.current_wave == 0 {
        events.push(GameEvent::WaveStart);
    } else {
        // ref: 5226 -- whack-a-zombie plays the siren ahead of its last wave
        let siren = if board.is_whack_a_zombie_level() {
            board.base.current_wave == board.base.num_waves - 1
        } else {
            is_flag_wave(
                board.first_time_adventure,
                board.base.level,
                board.base.num_waves,
                board.base.current_wave,
            )
        };
        if siren {
            events.push(GameEvent::FlagWave);
        }
    }
}

/// ref: SpawnZombieWave (4895-4951).
pub fn spawn_zombie_wave(board: &mut Board) {
    let wave = board.base.current_wave;
    if wave < 0 || wave >= board.base.num_waves {
        return;
    }
    // ref: Board.cpp:4897 -- mChallenge->SpawnZombieWave() runs first; the
    // gravestone part is what the port models.
    crate::challenge::challenge_spawn_graves_for_wave(board);
    if board.is_bungee_blitz_level() {
        // ref: 4898-4917 -- Bungee Blitz drops every wave zombie except the
        // bungees and zambonis from the sky.
        let mut grid = setup_bungee_drop();
        let mut index = 0usize;
        while index < crate::board::MAX_ZOMBIES_IN_WAVE as usize {
            let raw = board.base.zombies_in_wave[wave as usize][index];
            if raw == crate::level_init::ZOMBIE_INVALID_WORD {
                break;
            }
            let Some(zombie_type) = ZombieType::try_from(raw as i32).ok() else {
                break;
            };
            if matches!(
                zombie_type,
                ZombieType::ZombieBungee | ZombieType::ZombieZamboni
            ) {
                add_zombie(board, zombie_type, wave);
            } else {
                bungee_drop_zombie(board, &mut grid, zombie_type);
            }
            index += 1;
        }
    } else {
        let mut index = 0usize;
        while index < crate::board::MAX_ZOMBIES_IN_WAVE as usize {
            let raw = board.base.zombies_in_wave[wave as usize][index];
            if raw == crate::level_init::ZOMBIE_INVALID_WORD {
                break;
            }
            let Some(zombie_type) = ZombieType::try_from(raw as i32).ok() else {
                break;
            };
            add_zombie(board, zombie_type, wave);
            index += 1;
        }
    }

    // ref: 4941-4948 -- the last wave arms the grave rise and the flag
    if wave == board.base.num_waves - 1 && !board.is_continuous_challenge() {
        board.base.rise_from_grave_counter = 200;
    }
    if is_flag_wave(
        board.first_time_adventure,
        board.base.level,
        board.base.num_waves,
        wave,
    ) {
        board.base.flag_raise_counter = crate::constants::FLAG_RAISE_TIME;
    }
    board.base.current_wave += 1;
    board.base.total_spawned_waves += 1;
}

/// ref: TotalZombiesHealthInWave (Board.cpp) -- the live health of one wave.
pub fn total_zombies_health_in_wave(board: &Board, wave: i32) -> i32 {
    // ref: Board::TotalZombiesHealthInWave (4879-4893) -- a hypnotised
    // zombie no longer counts towards its wave, nor do the dying, a bungee
    // or the zombie a bungee is carrying; the shield counts for a fifth.
    let mut total = 0;
    for (_, zombie) in board.zombies.iter() {
        if zombie.dead {
            continue;
        }
        if zombie.from_wave == wave
            && !zombie.mind_controlled
            && !zombie.is_dead_or_dying()
            && zombie.zombie_type != ZombieType::ZombieBungee
            && zombie.related_zombie_id == 0
        {
            // C++: aTotalHealth += mBodyHealth + mHelmHealth +
            // mShieldHealth * 0.2f + mFlyingHealth; the float result is
            // truncated back to int on each accumulation.
            let health = zombie.body_health as f32
                + zombie.helm_health as f32
                + zombie.shield_health as f32 * 0.2
                + zombie.flying_health as f32;
            total = (total as f32 + health) as i32;
        }
    }
    total
}

/// ref: Board::AddZombie (2635-2638) -- pick a row and spawn.
pub fn add_zombie(board: &mut Board, zombie_type: ZombieType, from_wave: i32) -> Option<usize> {
    let row = pick_row_for_new_zombie(board, zombie_type);
    add_zombie_in_row(board, zombie_type, row, from_wave)
}

/// ref: Board::AddZombieInRow (2609-2633) + Zombie::ZombieInitialize
/// (Zombie.cpp:143-905) -- the logic half.
pub fn add_zombie_in_row(
    board: &mut Board,
    zombie_type: ZombieType,
    row: i32,
    from_wave: i32,
) -> Option<usize> {
    if board.zombies.max_used_count() >= board.zombies.max_size() - 1 {
        return None;
    }

    // ref: 2622 -- `bool aVariant = !Rand(5)`
    let variant = board.rand.next_bounded(5) == 0;
    let zombie = initialize_zombie(board, zombie_type, row, from_wave, variant);
    let id = board.add_zombie(zombie).ok()?;
    // ref: ZombieInitialize (899-903) -> PlayZombieAppearSound (7444-7458) --
    // the dolphin rider, the balloon and the zamboni play their appearance
    // foley when they spawn on the board (cut-scene / almanac props stay silent)
    let on_board = from_wave != crate::level_end::ZOMBIE_WAVE_CUTSCENE
        && from_wave != crate::level_end::ZOMBIE_WAVE_UI;
    if on_board {
        match zombie_type {
            ZombieType::ZombieDolphinRider => {
                board.pending_sounds.push("FOLEY_DOLPHIN_APPEARS")
            }
            ZombieType::ZombieBalloon => board.pending_sounds.push("FOLEY_BALLOONINFLATE"),
            ZombieType::ZombieZamboni => board.pending_sounds.push("FOLEY_ZAMBONI"),
            ZombieType::ZombieDigger => {
                // ref: ZombieInitialize (Zombie.cpp:368) -- the on-board digger
                // spawns with the tunnel particle attached at (60, 100) of its
                // integer anchor. The C++ AddAttachedParticle passes render
                // order 0; the shell draws attached systems through the normal
                // particle pass, so reuse the parent-on-top order the zamboni
                // smoke uses.
                let position = board.zombies.get_at(id.index()).map(|z| {
                    let m_x = z.pos_x as i32;
                    let m_y = (z.pos_y + crate::zombie::row_y_anchor(z.zombie_type)) as i32;
                    (
                        m_x as f32 + 60.0,
                        m_y as f32 + 100.0,
                        z.render_order + 1,
                    )
                });
                if let Some((x, y, order)) = position {
                    board.add_attached_particle(
                        Board::zombie_attachment_id(id.index() as usize),
                        ParticleEffect::ParticleDiggerTunnel,
                        x,
                        y,
                        order,
                    );
                }
            }
            _ => {}
        }
    }
    Some(id.index() as usize)
}

/// ref: Zombie::ZombieInitialize (143-905) -- the logic half.
pub fn initialize_zombie(
    board: &mut Board,
    zombie_type: ZombieType,
    row: i32,
    from_wave: i32,
    variant: bool,
) -> Zombie {
    // ref: 159-166 -- the spawn position and the base rect
    let mut zombie = Zombie {
        zombie_type,
        zombie_phase: ZombiePhase::PhaseZombieNormal,
        zombie_height: ZombieHeight::HeightZombieNormal,
        pos_x: 780.0 + board.rand.next_bounded(ZOMBIE_START_RANDOM_OFFSET as u32) as f32,
        pos_y: board.pos_y_based_on_row(780.0, row),
        vel_x: 0.0,
        vel_z: 0.0,
        row,
        altitude: 0.0,
        scale_zombie: 1.0,
        dead: false,
        has_head: true,
        has_arm: true,
        has_object: false,
        in_pool: false,
        on_high_ground: false,
        is_eating: false,
        mind_controlled: false,
        body_health: 270,
        body_max_health: 270,
        helm_type: HelmType::HelmtypeNone,
        helm_health: 0,
        helm_max_health: 0,
        shield_type: ShieldType::ShieldtypeNone,
        shield_health: 0,
        shield_max_health: 0,
        flying_health: 0,
        flying_max_health: 0,
        just_got_shot_counter: 0,
        shield_just_got_shot_counter: 0,
        shield_recoil_counter: 0,
        chilled_counter: 0,
        buttered_counter: 0,
        ice_trap_counter: 0,
        blowing_away: false,
        target_col: -1,
        related_zombie_id: 0,
        width: 120,
        height: 120,
        render_order: Board::zombie_render_order(row, 4),
        zombie_rect: Rect::new(36, 0, 42, 115),
        zombie_attack_rect: Rect::new(50, 0, 20, 115),
        from_wave,
        zombie_age: 0,
        anim_ticks_per_frame: 12,
        anim_counter: 0,
        frame: 0,
        dropped_loot: false,
        zombie_fade: -1,
        phase_counter: 0,
        flat_tires: false,
        zamboni_wheelie2: false,
        summon_counter: 0,
        follower_zombie_id: [0; 4],
        groan_counter: 0,
        variant,
    };
    // ref: 190 -- mGroanCounter = RandRangeInt(300, 400); the draw sits right
    // after the spawn-x roll, before the flag-wave shift and PickRandomSpeed
    zombie.groan_counter = crate::level_init::rand_range_int(&mut board.rand, 300, 400);

    // ref: 233-236 -- a flag wave spawns its zombies a little further in
    if is_flag_wave(
        board.first_time_adventure,
        board.base.level,
        board.base.num_waves,
        from_wave,
    ) {
        zombie.pos_x += 40.0;
    }
    // ref: 237-238 -- the random walk speed, then the plain body health
    pick_random_speed(board, &mut zombie);
    zombie.body_health = 270;

    // ref: 248-857 -- the per-type setup the logic reads
    apply_zombie_type_setup(board, &mut zombie);

    // ref: 871-878 -- Little Trouble halves the body scale and quarters
    // every health pool
    if board.is_little_trouble_level() {
        zombie.scale_zombie = 0.5;
        zombie.body_health /= 4;
        zombie.helm_health /= 4;
        zombie.shield_health /= 4;
        zombie.flying_health /= 4;
    }

    // ref: 886-897 -- the max values latch the current health
    zombie.body_max_health = zombie.body_health;
    zombie.helm_max_health = zombie.helm_health;
    zombie.shield_max_health = zombie.shield_health;
    zombie.flying_max_health = zombie.flying_health;
    zombie
}

/// ref: Board::PickGraveRisingZombieType (Board.cpp:2371-2397) -- the
/// zombie a gravestone gives up: normal / cone (plus pail on a stage with no
/// gravestones), weighted by the definition's mPickWeight, disallowed types
/// zeroed. Uses the board's RNG so the pick is deterministic.
pub fn pick_grave_rising_zombie_type(board: &mut Board) -> ZombieType {
    let mut picks: Vec<(i32, i32, i32)> = Vec::new();
    let stage_has_graves = board.stage_has_grave_stones();
    let mut types = vec![ZombieType::ZombieNormal, ZombieType::ZombieTrafficCone];
    if !stage_has_graves {
        types.push(ZombieType::ZombiePail);
    }
    for zombie_type in types {
        let weight = crate::zombie_defs::zombie_def(zombie_type)
            .map(|d| d.pick_weight)
            .unwrap_or(0);
        let def = crate::zombie_defs::zombie_def(zombie_type);
        let under_level = board.first_time_adventure
            && def
                .map(|d| board.base.level < d.starting_level)
                .unwrap_or(false);
        if under_level
            || (!board.zombie_allowed(zombie_type) && zombie_type != ZombieType::ZombieNormal)
        {
            picks.push((zombie_type as i32, 0, 0));
        } else {
            picks.push((zombie_type as i32, 0, weight));
        }
    }
    crate::challenge::weighted_pick_index(&picks, &mut board.rand)
        .and_then(|index| ZombieType::try_from(picks[index].0).ok())
        .unwrap_or(ZombieType::ZombieNormal)
}

/// ref: Zombie::RiseFromGrave (Zombie.cpp:8184-8264) -- the board half: put
/// the zombie on its grave, then spawn the rise particles and play the
/// foley. The logic half is `Zombie::rise_from_grave`.
pub fn rise_zombie_from_grave(board: &mut Board, zombie_index: usize, grid_x: i32, grid_y: i32) {
    let pos_x = board.grid_to_pixel_x(grid_x) as f32 - 25.0;
    // The port's Zombie::pos_y is the board row line (the view subtracts the
    // C++ Zombie::GetPosYBasedOnRow -30 / type offsets through
    // zombie_row_y_offset), so the stored y has no -30 here.
    let pos_y = board.pos_y_based_on_row(pos_x + 40.0, grid_y);
    let in_pool = board.stage.has_pool();
    // ref: 8247-8250 -- IsOnHighGround() uses the new mX/mY/mRow once
    // SetRow and the mX/mY update have run.
    let high = board.is_high_ground_at_pixel(pos_x as i32 + 75, pos_y as i32, grid_y);
    if let Some(zombie) = board.zombies.get_at_mut(zombie_index as u32) {
        zombie.rise_from_grave(grid_x, pos_y, grid_y, in_pool);
        // C++ drawing tests IsOnHighGround live; the view reads this field.
        zombie.on_high_ground = high;
    }

    // C++ Zombie::GetPosYBasedOnRow returns the board line minus 30 for the
    // grave-rising zombie types (normal / cone / pail); the particle anchors
    // below are in that C++ mPosY space.
    let cpp_pos_y = pos_y - 30.0;
    if in_pool {
        // ref: 8210-8239 -- three PARTICLE_ZOMBIE_SEAWEED systems, each
        // attached to a body track: the head (cone / bucket on the two
        // helmeted types), the outer arm and the ducky tube. They must follow
        // the track: creating them at (0, 0) without the attachment leaves the
        // seaweed stuck at the top-left of the board.
        let (zombie_type, zombie_scale) = board
            .zombies
            .get_at(zombie_index as u32)
            .map(|zombie| (zombie.zombie_type, zombie.scale_zombie))
            .unwrap_or((ZombieType::ZombieNormal, 1.0));
        let (head_track, head_x, head_y) = match zombie_type {
            ZombieType::ZombieTrafficCone => ("anim_cone", 37.0, 20.0),
            ZombieType::ZombiePail => ("anim_bucket", 37.0, 20.0),
            _ => ("anim_head1", 30.0, 20.0),
        };
        let seaweed = crate::enums::ParticleEffect::ParticleZombieSeaweed;
        // ref: 8212/8230/8237 -- every seaweed calls OverrideParticleScale,
        // so it draws at the zombie's Little Trouble scale too.
        board.add_track_particle_scaled(
            seaweed,
            zombie_index as u32,
            head_track,
            head_x,
            head_y,
            zombie_scale,
        );
        board.add_track_particle_scaled(
            seaweed,
            zombie_index as u32,
            "Zombie_outerarm_upper",
            5.0,
            5.0,
            zombie_scale,
        );
        board.add_track_particle_scaled(
            seaweed,
            zombie_index as u32,
            "Zombie_duckytube",
            77.0,
            20.0,
            zombie_scale,
        );
        // ref: 8241 -- PoolSplash(false)
        let render_order = board
            .zombies
            .get_at(zombie_index as u32)
            .map(|z| z.render_order)
            .unwrap_or(0);
        // ref: Zombie::PoolSplash (6897-6918) -- the rising zombie is not the
        // snorkel-in-pool phase, so the offsets are the 23/78 pair.
        let offset_x = 23.0f32;
        let offset_y = 78.0f32;
        board.add_particle(
            crate::enums::ParticleEffect::ParticlePlantingPool,
            pos_x + offset_x + 37.0,
            cpp_pos_y + offset_y + 42.0,
            render_order + 1,
        );
        board.pending_sounds.push("FOLEY_PLANT_WATER");
        return;
    }
    // ref: 8244-8262 -- the dirt burst and the rumble
    let particle_x = pos_x + 60.0;
    let mut particle_y = cpp_pos_y + 110.0;
    // ref: 8247-8250 -- IsOnHighGround() lifts the burst 30 px
    if high {
        particle_y -= crate::constants::HIGH_GROUND_HEIGHT as f32;
    }
    let render_order =
        Board::make_render_order(crate::enums::RenderLayer::RenderLayerParticle, grid_y, 0);
    if board.is_whack_a_zombie_level() {
        board.pending_sounds.push("FOLEY_DIRT_RISE");
        board.add_particle(
            crate::enums::ParticleEffect::ParticleWhackAZombieRise,
            particle_x,
            particle_y,
            render_order,
        );
    } else {
        board.pending_sounds.push("FOLEY_GRAVESTONE_RUMBLE");
        board.add_particle(
            crate::enums::ParticleEffect::ParticleZombieRise,
            particle_x,
            particle_y,
            render_order,
        );
    }
}

/// ref: Board::SetupBungeeDrop (Board.cpp:4765-4780)
pub fn setup_bungee_drop() -> Vec<(i32, i32, i32)> {
    let mut grid = Vec::new();
    for grid_x in 4..crate::board::MAX_GRID_SIZE_X as i32 {
        for grid_y in 0..=4 {
            grid.push((grid_x, grid_y, 10000));
        }
    }
    grid
}

/// ref: Board::BungeeDropZombie (Board.cpp:4782-4792) +
/// Zombie::BungeeDropZombie (Zombie.cpp:1148-1163).
pub fn bungee_drop_zombie(
    board: &mut Board,
    grid: &mut [(i32, i32, i32)],
    zombie_type: ZombieType,
) {
    let Some(pick) = crate::challenge::weighted_pick_index(grid, &mut board.rand) else {
        return;
    };
    let (grid_x, grid_y, _) = grid[pick];
    // ref: 4785 -- the picked square stays in the grid with weight 1.
    grid[pick].2 = 1;
    let wave = board.base.current_wave;
    let bungee_index = add_zombie(board, ZombieType::ZombieBungee, wave);
    let dropped_index = add_zombie(board, zombie_type, wave);
    let (Some(bungee_index), Some(dropped_index)) = (bungee_index, dropped_index) else {
        return;
    };

    let pos_x = board.grid_to_pixel_x(grid_x) as f32;
    // C++ BungeeDropZombie sets mPosY through Zombie::GetPosYBasedOnRow; the
    // port's pos_y is the board row line.
    let pos_y = board.pos_y_based_on_row(pos_x + 40.0, grid_y);
    let bungee_render_order = Board::zombie_render_order(grid_y, 4);
    let dropped_id = board.zombies.raw_id_at(dropped_index as u32).unwrap_or(0);

    if let Some(bungee) = board.zombies.get_at_mut(bungee_index as u32) {
        bungee.target_col = grid_x;
        bungee.set_row(grid_y);
        bungee.pos_x = pos_x;
        bungee.pos_y = pos_y;
        bungee.related_zombie_id = dropped_id;
    }
    if let Some(dropped) = board.zombies.get_at_mut(dropped_index as u32) {
        dropped.pos_x = pos_x - 15.0;
        dropped.set_row(grid_y);
        dropped.pos_y = pos_y;
        dropped.zombie_height = ZombieHeight::HeightGettingBungeeDropped;
        dropped.render_order = bungee_render_order + 1;
    }
}

/// ref: Board::SpawnZombiesFromPool (Board.cpp:4710-4763)
pub fn spawn_zombies_from_pool(board: &mut Board) {
    if board.base.ice_trap_counter > 0 {
        return;
    }
    let count = match board.base.level {
        21 | 22 | 31 | 32 => 2,
        23 | 24 | 25 | 33 | 34 | 35 => 3,
        _ => 3,
    };
    let mut grid: Vec<(i32, i32, i32)> = Vec::new();
    for grid_x in 5..crate::board::MAX_GRID_SIZE_X as i32 {
        for grid_y in 2..=3 {
            grid.push((grid_x, grid_y, 10000));
        }
    }
    for _ in 0..count {
        let Some(pick) = crate::challenge::weighted_pick_index(&grid, &mut board.rand) else {
            return;
        };
        let (grid_x, grid_y, _) = grid[pick];
        grid[pick].2 = 0;
        let zombie_type = pick_grave_rising_zombie_type(board);
        let wave = board.base.current_wave;
        let Some(index) = add_zombie_in_row(board, zombie_type, grid_y, wave) else {
            return;
        };
        rise_zombie_from_grave(board, index, grid_x, grid_y);
    }
}

/// ref: Board::SpawnZombiesFromSky (Board.cpp:4794-4830)
pub fn spawn_zombies_from_sky(board: &mut Board) {
    if board.base.ice_trap_counter > 0 {
        return;
    }
    let count = match board.base.level {
        41 | 42 => 2,
        43..=45 => 3,
        _ => 3,
    };
    let mut grid = setup_bungee_drop();
    let count = count.min(grid.len() as i32);
    if grid.is_empty() || count <= 0 {
        return;
    }
    for _ in 0..count {
        let zombie_type = pick_grave_rising_zombie_type(board);
        bungee_drop_zombie(board, &mut grid, zombie_type);
    }
}

/// ref: Board::SpawnZombiesFromGraves (Board.cpp:4832-4877) -- on the last
/// wave every fully-grown grave (counter >= 100) gives up a zombie. Grave
/// Danger rolls one wave number per grave first; roof/pool stages route to
/// their own bungee/pool spawners first.
pub fn spawn_zombies_from_graves(board: &mut Board) {
    use GameMode::*;
    if matches!(
        board.game_mode,
        GamemodeChallengeWarAndPeas | GamemodeChallengeWarAndPeas2
    ) {
        return;
    }
    if board.stage.has_roof() {
        // ref: 4837-4840 -- SpawnZombiesFromSky (no early return: the grave
        // loop still runs on a roof stage)
        spawn_zombies_from_sky(board);
    } else if board.stage.has_pool() {
        // ref: 4841-4845 -- SpawnZombiesFromPool then return
        spawn_zombies_from_pool(board);
        return;
    }

    // Walk the grid items in slot order, exactly like the C++ loop: the
    // Grave Danger roll, the zombie-type pick and AddZombie's row pick all
    // draw from the board RNG in this order, so hoisting any draw would change
    // the stream.
    for index in 0..board.grid_items.max_used_count() {
        let Some((grid_x, grid_y)) = ({
            let Some(item) = board.grid_items.get_at(index) else {
                continue;
            };
            if item.dead
                || item.grid_item_type != crate::enums::GridItemType::GriditemGravestone
                || item.grid_item_counter < 100
            {
                continue;
            }
            Some((item.grid_x, item.grid_y))
        }) else {
            continue;
        };
        // ref: 4856-4859 -- Grave Danger skips a grave when the roll is past
        // the current wave (the draw still happens for every eligible grave)
        if board.game_mode == GamemodeChallengeGraveDanger
            && board.rand.next_bounded(board.base.num_waves.max(1) as u32) as i32
                > board.base.current_wave
        {
            continue;
        }
        let zombie_type = pick_grave_rising_zombie_type(board);
        let wave = board.base.current_wave;
        let Some(index) = add_zombie(board, zombie_type, wave) else {
            return;
        };
        rise_zombie_from_grave(board, index, grid_x, grid_y);
    }
}

/// ref: Zombie::PickRandomSpeed (1165-1224)
pub(crate) fn pick_random_speed(board: &mut Board, zombie: &mut Zombie) {
    use ZombiePhase::*;
    use ZombieType::*;
    let speed = if zombie.zombie_phase == PhaseSnorkelWalkingInPool {
        // ref: 1167-1170
        0.3
    } else if zombie.zombie_phase == PhaseDiggerWalking {
        // ref: 1171-1181 -- the IZombie digger is faster
        if board.is_izombie_level() {
            0.23
        } else {
            0.12
        }
    } else if zombie.zombie_type == ZombieImp && board.is_izombie_level() {
        // ref: 1182-1185
        0.9
    } else if zombie.zombie_phase == PhaseYetiRunning {
        // ref: 1186-1189
        0.8
    } else if zombie.zombie_type == ZombieYeti {
        // ref: 1190-1193
        0.4
    } else if matches!(
        zombie.zombie_type,
        ZombieDancer | ZombieBackupDancer | ZombiePogo | ZombieFlag
    ) {
        // ref: 1194-1198
        0.45
    } else if matches!(
        zombie.zombie_phase,
        PhaseDiggerTunneling | PhasePolevaulterPreVault
    ) || matches!(
        zombie.zombie_type,
        ZombieFootball | ZombieSnorkel | ZombieJackInTheBox
    ) {
        // ref: 1199-1203
        0.66 + board.rand.next_f32(0.02)
    } else if zombie.zombie_phase == PhaseLadderCarrying || zombie.zombie_type == ZombieSquashHead {
        // ref: 1204-1207
        0.79 + board.rand.next_f32(0.02)
    } else if matches!(
        zombie.zombie_phase,
        PhaseNewspaperMad | PhaseDolphinWalking | PhaseDolphinWalkingWithoutDolphin
    ) {
        // ref: 1208-1212 -- the paper-less newspaper zombie charges at ~0.9
        0.89 + board.rand.next_f32(0.02)
    } else {
        // ref: 1213-1224 -- the ordinary walker, and the animation cadence
        // only changes in this branch (the special speeds keep the default)
        let speed = 0.23 + board.rand.next_f32(0.14);
        zombie.anim_ticks_per_frame = if speed < 0.3 { 12 } else { 15 };
        speed
    };
    zombie.vel_x = speed;
}

/// ref: the `switch (theType)` of ZombieInitialize (248-857) -- the fields the
/// port's logic and draw layers read.
fn apply_zombie_type_setup(board: &mut Board, zombie: &mut Zombie) {
    use ZombieType::*;
    match zombie.zombie_type {
        ZombieNormal | ZombieDuckyTube => {}
        ZombieTrafficCone => {
            zombie.helm_type = HelmType::HelmtypeTrafficCone;
            zombie.helm_health = 370;
        }
        ZombiePail => {
            zombie.helm_type = HelmType::HelmtypePail;
            zombie.helm_health = 1100;
        }
        ZombieDoor => {
            zombie.shield_type = ShieldType::ShieldtypeDoor;
            zombie.shield_health = 1100;
        }
        ZombieYeti => {
            zombie.body_health = 1350;
            zombie.has_object = true;
            zombie.zombie_attack_rect = Rect::new(20, 0, 50, 115);
        }
        ZombieLadder => {
            zombie.body_health = 500;
            zombie.shield_health = 500;
            zombie.shield_type = ShieldType::ShieldtypeLadder;
            zombie.zombie_attack_rect = Rect::new(10, 0, 50, 115);
            zombie.zombie_phase = ZombiePhase::PhaseLadderCarrying;
        }
        ZombieBungee => {
            zombie.body_health = 450;
            zombie.altitude =
                BUNGEE_ZOMBIE_HEIGHT as f32 + rand_range_int(&mut board.rand, 0, 150) as f32;
            zombie.vel_x = 0.0;
            zombie.zombie_phase = ZombiePhase::PhaseBungeeDiving;
            zombie.zombie_rect = Rect::new(-20, 22, 110, 94);
            zombie.zombie_attack_rect = Rect::new(0, 0, 0, 0);
        }
        ZombieFootball => {
            zombie.zombie_rect = Rect::new(50, 0, 57, 115);
            zombie.helm_type = HelmType::HelmtypeFootball;
            zombie.helm_health = 1400;
            zombie.anim_ticks_per_frame = 6;
        }
        ZombieDigger => {
            zombie.helm_type = HelmType::HelmtypeDigger;
            zombie.helm_health = 100;
            zombie.variant = false;
            zombie.has_object = true;
            zombie.zombie_rect = Rect::new(50, 0, 28, 115);
            if zombie.is_on_board() {
                zombie.zombie_phase = ZombiePhase::PhaseDiggerTunneling;
                // ref: ZombieInitialize (Zombie.cpp:369) -- aRenderOffset = 7
                zombie.render_order = Board::zombie_render_order(zombie.row, 7);
                pick_random_speed(board, zombie);
            } else {
                // ref: ZombieInitialize (Zombie.cpp:361-363) -- a cut-scene /
                // almanac prop digger never tunnels
                zombie.zombie_phase = ZombiePhase::PhaseDiggerCutscene;
            }
        }
        ZombiePolevaulter => {
            zombie.body_health = 500;
            zombie.anim_ticks_per_frame = 6;
            zombie.zombie_phase = ZombiePhase::PhasePolevaulterPreVault;
            zombie.has_object = true;
            zombie.pos_x = crate::constants::WIDE_BOARD_WIDTH as f32
                + 70.0
                + board.rand.next_bounded(10) as f32;
            zombie.zombie_attack_rect = Rect::new(-29, 0, 70, 115);
        }
        ZombieDolphinRider => {
            zombie.body_health = 500;
            zombie.anim_ticks_per_frame = 6;
            zombie.zombie_phase = ZombiePhase::PhaseDolphinWalking;
            // ref: 404-408 -- an on-board rider plays anim_walkdolphin and rerolls
            // its speed now that PHASE_DOLPHIN_WALKING is set (0.89-0.91).
            // Off-board (cut-scene/almanac) props keep the initial roll.
            if zombie.from_wave != crate::level_end::ZOMBIE_WAVE_CUTSCENE
                && zombie.from_wave != crate::level_end::ZOMBIE_WAVE_UI
            {
                pick_random_speed(board, zombie);
            }
        }
        ZombieGargantuar | ZombieRedeyeGargantuar => {
            zombie.width = 180;
            zombie.height = 180;
            zombie.body_health = 3000;
            zombie.anim_ticks_per_frame = 8;
            zombie.pos_x = crate::constants::WIDE_BOARD_WIDTH as f32
                + 45.0
                + board.rand.next_bounded(10) as f32;
            zombie.zombie_rect = Rect::new(-17, -38, 125, 154);
            zombie.zombie_attack_rect = Rect::new(-30, -38, 89, 154);
            zombie.has_object = true;
            if zombie.zombie_type == ZombieRedeyeGargantuar {
                zombie.body_health = 6000;
            }
        }
        ZombieZamboni => {
            zombie.body_health = 1350;
            zombie.anim_ticks_per_frame = 8;
            zombie.pos_x =
                crate::constants::WIDE_BOARD_WIDTH as f32 + board.rand.next_bounded(10) as f32;
            zombie.zombie_rect = Rect::new(0, -13, 153, 140);
            zombie.zombie_attack_rect = Rect::new(10, -13, 133, 140);
        }
        ZombieCatapult => {
            zombie.body_health = 850;
            zombie.pos_x = crate::constants::WIDE_BOARD_WIDTH as f32
                + 25.0
                + board.rand.next_bounded(10) as f32;
            zombie.zombie_rect = Rect::new(0, -13, 153, 140);
            zombie.zombie_attack_rect = Rect::new(10, -13, 133, 140);
        }
        ZombieSnorkel => {
            zombie.zombie_rect = Rect::new(12, 0, 62, 115);
            zombie.zombie_attack_rect = Rect::new(-5, 0, 55, 115);
            zombie.zombie_phase = ZombiePhase::PhaseSnorkelWalking;
        }
        ZombieJackInTheBox => {
            zombie.body_health = 500;
            zombie.anim_ticks_per_frame = 6;
            let mut distance = 450 + board.rand.next_bounded(300) as i32;
            if board.rand.next_bounded(20) == 0 {
                // ref: 502-505 -- the early-explosion roll
                distance /= 3;
            }
            zombie.zombie_attack_rect = Rect::new(20, 0, 50, 115);
            zombie.zombie_phase = ZombiePhase::PhaseJackInTheBoxRunning;
            // ref: 506 -- the explosion distance is converted to ticks using
            // the zombie's own walk speed (TRUNCATED, then doubled).
            zombie.phase_counter = (distance as f32 / zombie.vel_x) as i32
                * ZOMBIE_LIMP_SPEED_FACTOR;
            // ref: 509-512 -- in a vase-breaker level it pops almost at once.
            if board.is_scary_potter_level() {
                zombie.phase_counter = 10;
            }
        }
        ZombieBobsled => {
            zombie.pos_x = crate::constants::WIDE_BOARD_WIDTH as f32 + 80.0;
            zombie.zombie_rect = Rect::new(-50, 0, 275, 115);
            zombie.helm_type = HelmType::HelmtypeBobsled;
            zombie.helm_health = 300;
            zombie.altitude = -10.0;
            zombie.vel_x = 0.6;
            zombie.zombie_phase = ZombiePhase::PhaseBobsledSliding;
        }
        ZombieFlag => {
            zombie.has_object = true;
            zombie.pos_x = crate::constants::WIDE_BOARD_WIDTH as f32;
        }
        ZombiePogo => {
            zombie.zombie_phase = ZombiePhase::PhasePogoBouncing;
            // ref: 599-603 -- the first bounce is staggered by a random
            // 1..=POGO_BOUNCE_TIME ticks; mVariant is cleared for the type
            zombie.phase_counter =
                board.rand.next_bounded(POGO_BOUNCE_TIME as u32) as i32 + 1;
            zombie.variant = false;
            zombie.has_object = true;
            zombie.body_health = 500;
            zombie.zombie_attack_rect = Rect::new(10, 0, 30, 115);
        }
        ZombieNewspaper => {
            zombie.zombie_attack_rect = Rect::new(20, 0, 50, 115);
            zombie.zombie_phase = ZombiePhase::PhaseNewspaperReading;
            zombie.shield_type = ShieldType::ShieldtypeNewspaper;
            zombie.shield_health = 150;
        }
        ZombieBalloon => {
            zombie.altitude = 25.0;
            zombie.zombie_phase = ZombiePhase::PhaseBalloonFlying;
            zombie.flying_health = 20;
            zombie.zombie_rect = Rect::new(36, 30, 42, 115);
            zombie.zombie_attack_rect = Rect::new(20, 30, 50, 115);
        }
        ZombieDancer => {
            // ref: 648-649
            zombie.scale_zombie = 0.8;
            zombie.zombie_phase = ZombiePhase::PhaseDancerDancingIn;
            zombie.vel_x = 0.5;
            zombie.body_health = 500;
            // ref: 656-658 -- the moonwalk-in lasts 300 + Rand(12) ticks
            zombie.phase_counter = 300 + board.rand.next_bounded(12) as i32;
        }
        ZombieBackupDancer => {
            // ref: 665-666
            zombie.scale_zombie = 0.8;
            zombie.zombie_phase = ZombiePhase::PhaseDancerDancingLeft;
        }
        ZombieImp => {
            if board.is_izombie_level() {
                zombie.body_health = 70;
            }
        }
        ZombieBoss => {
            zombie.pos_x = 0.0;
            zombie.pos_y = 0.0;
            zombie.zombie_rect = Rect::new(700, 80, 90, 430);
            zombie.zombie_attack_rect = Rect::new(0, 0, 0, 0);
            zombie.body_health = if board.is_adventure_mode() {
                40000
            } else {
                60000
            };
            zombie.zombie_phase = ZombiePhase::PhaseBossEnter;
        }
        ZombieWallnutHead => {
            zombie.helm_type = HelmType::HelmtypeWallnut;
            zombie.helm_health = 1100;
        }
        ZombieTallnutHead => {
            zombie.helm_type = HelmType::HelmtypeTallnut;
            zombie.helm_health = 2200;
        }
        ZombieJalapenoHead => {
            zombie.body_health = 500;
        }
        _ => {}
    }

    // ref: ZombieInitialize (Zombie.cpp:337-849) -- these types force
    // `mVariant = false` in their setup branch: no tongue layer and no
    // brains voice. Without this the random 1/5 variant roll gave them the
    // tongue the render layer now shows for a variant zombie.
    if matches!(
        zombie.zombie_type,
        ZombieBungee
            | ZombieFootball
            | ZombieDigger
            | ZombiePolevaulter
            | ZombieDolphinRider
            | ZombieGargantuar
            | ZombieRedeyeGargantuar
            | ZombieZamboni
            | ZombieCatapult
            | ZombieSnorkel
            | ZombieBobsled
            | ZombiePogo
            | ZombieNewspaper
            | ZombieBalloon
            | ZombieDancer
            | ZombieBackupDancer
            | ZombiePeaHead
            | ZombieWallnutHead
            | ZombieTallnutHead
            | ZombieJalapenoHead
            | ZombieGatlingHead
            | ZombieSquashHead
    ) {
        zombie.variant = false;
    }
}

// =====================================================================
// Sun money
// =====================================================================

impl Board {
    /// ref: Board::AddSunMoney (8433-8439)
    pub fn add_sun_money(&mut self, amount: i32) {
        self.base.sun_money = (self.base.sun_money + amount).min(MAX_SUN_MONEY);
    }

    /// ref: Board::CountSunBeingCollected (8441-8454)
    pub fn count_sun_being_collected(&self) -> i32 {
        let mut count = 0;
        for (_, coin) in self.coins.iter() {
            if coin.dead || !coin.is_being_collected || !coin.is_sun() {
                continue;
            }
            count += crate::coin::sun_value(coin.coin_type);
        }
        count
    }

    /// ref: Board::CanTakeSunMoney (8484-8487)
    pub fn can_take_sun_money(&self, amount: i32) -> bool {
        amount <= self.base.sun_money + self.count_sun_being_collected()
    }

    /// ref: Board::TakeSunMoney (8471-8482) -- returns false and arms the
    /// flashing counter when the player cannot pay.
    pub fn take_sun_money(&mut self, amount: i32) -> bool {
        if self.can_take_sun_money(amount) {
            self.base.sun_money -= amount;
            return true;
        }
        self.base.out_of_money_counter = OUT_OF_MONEY_COUNTER;
        false
    }

    /// ref: Board::PlantUsesAcceleratedPricing (Board.cpp:9371-9374) -- only an
    /// upgrade bought in survival endless gets more expensive with each copy.
    pub fn plant_uses_accelerated_pricing(&self, seed_type: SeedType) -> bool {
        is_upgrade(seed_type) && is_survival_endless_mode(self.game_mode)
    }

    /// ref: Board::GetCurrentPlantCost (9376-9389)
    pub fn current_plant_cost(&self, seed_type: SeedType, imitater_type: SeedType) -> i32 {
        let mut cost = plant_cost(
            seed_type,
            imitater_type,
            matches!(
                self.game_mode,
                GameMode::GamemodeChallengeBeghouled | GameMode::GamemodeChallengeBeghouledTwist
            ),
        )
        .unwrap_or(0);
        // ref: 9379-9384 -- endless survival charges 50 more per copy on the lawn
        if self.plant_uses_accelerated_pricing(seed_type) {
            cost += self.count_plant_by_type(seed_type) * 50;
        }
        cost
    }

    /// ref: Board::CountPlantByType (Board.cpp:2249-2264)
    pub fn count_plant_by_type(&self, seed_type: SeedType) -> i32 {
        let mut count = 0;
        for (_, plant) in self.plants.iter() {
            if plant.dead {
                continue;
            }
            let planted = if plant.seed_type == SeedType::SeedImitater
                && plant.imitater_type != SeedType::SeedNone
            {
                plant.imitater_type
            } else {
                plant.seed_type
            };
            if planted == seed_type {
                count += 1;
            }
        }
        count
    }

    /// ref: Board::CountSunFlowers (Board.cpp:2249-2262) -- every live plant
    /// whose seed type makes sun (sunflower, twin sunflower, sun-shroom).
    pub fn count_sun_flowers(&self) -> i32 {
        self.plants
            .iter()
            .filter(|(_, plant)| !plant.dead && crate::plant_table::makes_sun(plant.seed_type))
            .count() as i32
    }
}

/// ref: LawnApp::IsSurvivalEndless -- the endless stages only.
fn is_survival_endless_mode(mode: GameMode) -> bool {
    (GameMode::GamemodeSurvivalEndlessStage1 as i32
        ..=GameMode::GamemodeSurvivalEndlessStage5 as i32)
        .contains(&(mode as i32))
}

// =====================================================================
// Planting
// =====================================================================

/// The plants already standing on one square.
/// // ref: struct PlantsOnLawn (Board.h)
#[derive(Debug, Clone, Copy, Default)]
pub struct PlantsOnLawn {
    pub under_plant: Option<usize>,
    pub pumpkin_plant: Option<usize>,
    pub flying_plant: Option<usize>,
    pub normal_plant: Option<usize>,
}

impl Board {
    /// ref: Board::GetPlantsOnLawn (2139-2206)
    pub fn plants_on_lawn(&self, grid_x: i32, grid_y: i32) -> PlantsOnLawn {
        let mut result = PlantsOnLawn::default();
        if !(0..MAX_GRID_SIZE_X as i32).contains(&grid_x)
            || !(0..MAX_GRID_SIZE_Y as i32).contains(&grid_y)
        {
            return result;
        }
        // ref: 2149-2150 -- a bowling level has no plants to hit-test, except
        // during the shovel tutorial, which is exactly how the level-5
        // peashooters get dug up
        if self.is_wallnut_bowling_level()
            && !crate::cutscene::Cutscene::is_in_shovel_tutorial(self.base.tutorial_state)
        {
            return result;
        }
        for (id, plant) in self.plants.iter() {
            if plant.dead || plant.row != grid_y {
                continue;
            }
            let seed = if plant.seed_type == SeedType::SeedImitater
                && plant.imitater_type != SeedType::SeedNone
            {
                plant.imitater_type
            } else {
                plant.seed_type
            };
            if seed == SeedType::SeedCobcannon {
                if plant.plant_col < grid_x - 1 || plant.plant_col > grid_x {
                    continue;
                }
            } else if plant.plant_col != grid_x {
                continue;
            }
            // ref: 2180-2183 -- a plant that is off the ground (squashed, a
            // squash mid-leap, or floating) is not on its square for lookups
            if plant.not_on_ground() {
                continue;
            }
            let index = id.index() as usize;
            if crate::plant_table::is_flying(seed) {
                result.flying_plant = Some(index);
            } else if seed == SeedType::SeedFlowerpot
                || (seed == SeedType::SeedLilypad
                    && self.game_mode != GameMode::GamemodeChallengeZenGarden)
            {
                result.under_plant = Some(index);
            } else if seed == SeedType::SeedPumpkinshell {
                result.pumpkin_plant = Some(index);
            } else {
                result.normal_plant = Some(index);
            }
        }
        result
    }

    /// ref: Board::GetTopPlantAt (Board.cpp:2208-2249) -- the top plant on a
    /// square under the given priority order. A bowling level returns nothing
    /// unless the shovel lesson is running.
    pub fn get_top_plant_at(
        &self,
        grid_x: i32,
        grid_y: i32,
        priority: crate::enums::PlantPriority,
    ) -> Option<usize> {
        use crate::enums::PlantPriority as P;
        if !(0..MAX_GRID_SIZE_X as i32).contains(&grid_x)
            || !(0..MAX_GRID_SIZE_Y as i32).contains(&grid_y)
        {
            return None;
        }
        if self.is_wallnut_bowling_level()
            && !crate::cutscene::Cutscene::is_in_shovel_tutorial(self.base.tutorial_state)
        {
            return None;
        }
        let on = self.plants_on_lawn(grid_x, grid_y);
        match priority {
            P::TopplantEatingOrder => on.pumpkin_plant.or(on.normal_plant).or(on.under_plant),
            P::TopplantDiggingOrder => on.normal_plant.or(on.under_plant),
            P::TopplantBungeeOrder | P::TopplantCatapultOrder | P::TopplantAny => {
                on.flying_plant
                    .or(on.normal_plant)
                    .or(on.pumpkin_plant)
                    .or(on.under_plant)
            }
            P::TopplantZenToolOrder => on
                .flying_plant
                .or(on.pumpkin_plant)
                .or(on.normal_plant)
                .or(on.under_plant),
            P::TopplantOnlyNormalPosition => on.normal_plant,
            P::TopplantOnlyFlying => on.flying_plant,
            P::TopplantOnlyPumpkin => on.pumpkin_plant,
            P::TopplantOnlyUnderPlant => on.under_plant,
        }
    }

    /// ref: Board::FindUmbrellaPlant (Board.cpp:9187-9197) -- a live umbrella
    /// leaf within one square of (theGridX, theGridY) in either direction.
    pub fn find_umbrella_plant(&self, grid_x: i32, grid_y: i32) -> Option<usize> {
        for (id, plant) in self.plants.iter() {
            if plant.dead {
                continue;
            }
            if plant.seed_type == SeedType::SeedUmbrella
                && !plant.not_on_ground()
                && (plant.plant_col - 1..=plant.plant_col + 1).contains(&grid_x)
                && (plant.row - 1..=plant.row + 1).contains(&grid_y)
            {
                return Some(id.index() as usize);
            }
        }
        None
    }

    /// ref: Board::OffsetYForPlanting (Board.cpp:8722-8736) -- the vertical
    /// nudge the planting cursor's grid lookup applies for flying plants,
    /// the grave buster, spiky plants and the zen greenhouse.
    pub fn offset_y_for_planting(&self, y: &mut i32, seed_type: SeedType) {
        if crate::plant_table::is_flying(seed_type) || seed_type == SeedType::SeedGravebuster {
            *y += 15;
        }
        if matches!(seed_type, SeedType::SeedSpikeweed | SeedType::SeedSpikerock) {
            *y -= 15;
        }
        if self.game_mode == GameMode::GamemodeChallengeZenGarden
            && self.base.background == crate::enums::BackgroundType::BackgroundGreenhouse
        {
            *y -= 25;
        }
    }

    /// ref: Board::PlantingPixelToGridX (8738-8742)
    pub fn planting_pixel_to_grid_x(&self, x: i32, y: i32, seed_type: SeedType) -> i32 {
        let mut y = y;
        self.offset_y_for_planting(&mut y, seed_type);
        self.pixel_to_grid_x(x)
    }

    /// ref: Board::PlantingPixelToGridY (8744-8780) -- the coffee bean snaps to
    /// a sleeping plant in the row below / above when the pointer is near it.
    pub fn planting_pixel_to_grid_y(&self, x: i32, y: i32, seed_type: SeedType) -> i32 {
        let mut y = y;
        self.offset_y_for_planting(&mut y, seed_type);
        let grid_y = self.pixel_to_grid_y(x, y);
        if seed_type == SeedType::SeedInstantCoffee {
            let grid_x = self.pixel_to_grid_x(x);
            let sleeping = |row: i32| {
                self.get_top_plant_at(
                    grid_x,
                    row,
                    crate::enums::PlantPriority::TopplantOnlyNormalPosition,
                )
                .and_then(|index| self.plants.get_at(index as u32))
                .is_some_and(|plant| plant.is_asleep)
            };
            if sleeping(grid_y) {
                return grid_y;
            }
            let down = self.pixel_to_grid_y(x, y + 30);
            if down != grid_y && sleeping(down) {
                return down;
            }
            let up = self.pixel_to_grid_y(x, y - 50);
            if up != grid_y && sleeping(up) {
                return up;
            }
        }
        grid_y
    }

    /// ref: Board::CanPlantAt (2688-2900) -- the adventure subset.
    ///
    /// The challenge layer's veto (mChallenge->CanPlantAt) and the
    /// grave/crater/scary-pot checks land with their own batches; the lawn,
    /// water, roof and upgrade rules are all here.
    pub fn can_plant_at(&self, grid_x: i32, grid_y: i32, seed_type: SeedType) -> PlantingReason {
        if !(0..MAX_GRID_SIZE_X as i32).contains(&grid_x)
            || !(0..MAX_GRID_SIZE_Y as i32).contains(&grid_y)
        {
            return PlantingReason::PlantingNotHere;
        }
        // ref: 2695 -> Challenge::CanPlantAt (2196-2201) -- a wall-nut bowling
        // level only lets the player bowl from the three left-hand columns
        if self.is_wallnut_bowling_level() && grid_x > 2 {
            return PlantingReason::PlantingNotPassedLine;
        }
        let on_lawn = self.plants_on_lawn(grid_x, grid_y);
        let square = self.base.grid_square_type[grid_x as usize][grid_y as usize];
        let under_plant = on_lawn
            .under_plant
            .and_then(|i| self.plants.get_at(i as u32));
        let has_lilypad = under_plant
            .map(|p| p.seed_type == SeedType::SeedLilypad)
            .unwrap_or(false);
        let has_flowerpot = under_plant
            .map(|p| p.seed_type == SeedType::SeedFlowerpot)
            .unwrap_or(false);

        if matches!(
            square,
            GridSquareType::GridsquareDirt | GridSquareType::GridsquareNone
        ) {
            return PlantingReason::PlantingNotHere;
        }
        let normal_plant = on_lawn
            .normal_plant
            .and_then(|i| self.plants.get_at(i as u32));
        // ref: 2717-2745 -- gravestones: a grave buster goes only on a grave
        // (and not on top of a normal plant); anything else may not be
        // planted on a grave unless it flies.
        let has_grave = self.get_grave_stone_at(grid_x, grid_y).is_some();
        if seed_type == SeedType::SeedGravebuster {
            if on_lawn.normal_plant.is_some() {
                return PlantingReason::PlantingNotHere;
            }
            return if has_grave {
                PlantingReason::PlantingOk
            } else {
                PlantingReason::PlantingOnlyOnGraves
            };
        }
        if seed_type == SeedType::SeedInstantCoffee {
            // ref: 2727-2741 -- the coffee bean only wakes a sleeping plant.
            // The C++ also rejects a plant being grabbed by a bungee; the
            // port's Plant does not carry mOnBungeeState yet.
            if on_lawn.flying_plant.is_some() {
                return PlantingReason::PlantingNotHere;
            }
            let Some(plant) = normal_plant else {
                return PlantingReason::PlantingNeedsSleeping;
            };
            if !plant.is_asleep || plant.wake_up_counter > 0 {
                return PlantingReason::PlantingNeedsSleeping;
            }
            return PlantingReason::PlantingOk;
        }
        if has_grave {
            return if crate::plant_table::is_flying(seed_type) {
                PlantingReason::PlantingOk
            } else {
                PlantingReason::PlantingNotOnGrave
            };
        }
        // ref: Board::CanPlantAt (Board.cpp:2759-2762) -- a blast crater
        // blocks every plant (the grave buster / coffee bean branches above
        // already returned).
        if self
            .grid_item_at_type(crate::enums::GridItemType::GriditemCrater, grid_x, grid_y)
            .is_some()
        {
            return PlantingReason::PlantingNotOnCrater;
        }
        // ref: Board::CanPlantAt (Board.cpp:2763-2766) -- the zamboni's ice
        // sheet blocks planting.
        if self.is_ice_at(grid_x, grid_y) {
            return PlantingReason::PlantingNotHere;
        }
        // ref: Board::CanPlantAt (Board.cpp:2763-2766) -- a scary pot blocks
        // the square until it is smashed.
        if self
            .grid_item_at_type(crate::enums::GridItemType::GriditemScaryPot, grid_x, grid_y)
            .is_some()
        {
            return PlantingReason::PlantingNotHere;
        }
        if matches!(
            seed_type,
            SeedType::SeedLilypad | SeedType::SeedTanglekelp | SeedType::SeedSeashroom
        ) {
            if !self.is_pool_square(grid_x, grid_y) {
                return PlantingReason::PlantingOnlyInPool;
            }
            return if normal_plant.is_some() || under_plant.is_some() {
                PlantingReason::PlantingNotHere
            } else {
                PlantingReason::PlantingOk
            };
        }
        if crate::plant_table::is_flying(seed_type) {
            return if on_lawn.flying_plant.is_some() {
                PlantingReason::PlantingNotHere
            } else {
                PlantingReason::PlantingOk
            };
        }
        if matches!(seed_type, SeedType::SeedSpikeweed | SeedType::SeedSpikerock)
            && (square == GridSquareType::GridsquarePool
                || self.stage.has_roof()
                || under_plant.is_some())
        {
            return PlantingReason::PlantingNeedsGround;
        }
        if square == GridSquareType::GridsquarePool
            && !has_lilypad
            && seed_type != SeedType::SeedCattail
        {
            let cattail_shell = normal_plant
                .map(|p| p.seed_type == SeedType::SeedCattail)
                .unwrap_or(false)
                && seed_type == SeedType::SeedPumpkinshell;
            if !cattail_shell {
                return PlantingReason::PlantingNotOnWater;
            }
        }
        if seed_type == SeedType::SeedFlowerpot {
            return if normal_plant.is_some()
                || under_plant.is_some()
                || on_lawn.pumpkin_plant.is_some()
            {
                PlantingReason::PlantingNotHere
            } else {
                PlantingReason::PlantingOk
            };
        }
        if self.stage.has_roof() && !has_flowerpot {
            return PlantingReason::PlantingNeedsPot;
        }
        let pumpkin_plant = on_lawn
            .pumpkin_plant
            .and_then(|i| self.plants.get_at(i as u32));
        if seed_type == SeedType::SeedPumpkinshell {
            if normal_plant
                .map(|p| p.seed_type == SeedType::SeedCobcannon)
                .unwrap_or(false)
            {
                return PlantingReason::PlantingNotHere;
            }
            if pumpkin_plant.is_none() {
                return PlantingReason::PlantingOk;
            }
            return PlantingReason::PlantingNotHere;
        }
        if has_lilypad && seed_type == SeedType::SeedPotatomine {
            return PlantingReason::PlantingOnlyOnGround;
        }
        if let Some(under) = under_plant {
            if seed_type == SeedType::SeedCattail {
                if normal_plant.is_some() {
                    return PlantingReason::PlantingNotHere;
                }
                if under.seed_type == SeedType::SeedLilypad {
                    return PlantingReason::PlantingOk;
                }
                if is_upgrade(seed_type) {
                    return PlantingReason::PlantingNeedsUpgrade;
                }
            } else if under.seed_type == SeedType::SeedImitater {
                return PlantingReason::PlantingNotHere;
            }
        }
        if let Some(plant) = normal_plant {
            if plant_can_upgrade_to(plant.seed_type, seed_type) {
                return PlantingReason::PlantingOk;
            }
            if is_upgrade(seed_type) {
                return PlantingReason::PlantingNeedsUpgrade;
            }
            return PlantingReason::PlantingNotHere;
        }
        if is_upgrade(seed_type) {
            return PlantingReason::PlantingNeedsUpgrade;
        }
        if seed_type == SeedType::SeedCattail && square != GridSquareType::GridsquarePool {
            return PlantingReason::PlantingNotHere;
        }
        PlantingReason::PlantingOk
    }

    /// ref: Board::PlantingRequirementsMet (Board.cpp:9276-9290) -- the
    /// board-wide prerequisite of an upgrade. CanPlantAt alone only looks at one
    /// square, so a card whose base plant is nowhere on the lawn still passed
    /// the packet's CanPickUp check.
    pub fn planting_requirements_met(&self, seed_type: SeedType) -> bool {
        match seed_type {
            SeedType::SeedGatlingpea => self.count_plant_by_type(SeedType::SeedRepeater) > 0,
            SeedType::SeedTwinsunflower => self.count_plant_by_type(SeedType::SeedSunflower) > 0,
            SeedType::SeedGloomshroom => self.count_plant_by_type(SeedType::SeedFumeshroom) > 0,
            SeedType::SeedCattail => self.count_empty_pots_or_lilies(SeedType::SeedLilypad) > 0,
            SeedType::SeedWintermelon => self.count_plant_by_type(SeedType::SeedMelonpult) > 0,
            SeedType::SeedGoldMagnet => self.count_plant_by_type(SeedType::SeedMagnetshroom) > 0,
            SeedType::SeedSpikerock => self.count_plant_by_type(SeedType::SeedSpikeweed) > 0,
            SeedType::SeedCobcannon => self.has_valid_cobcannon_spot(),
            _ => true,
        }
    }

    /// ref: Board::CountEmptyPotsOrLilies (Board.cpp:2279-2292) -- how many of
    /// the given seed type (a lily pad or a flower pot) still have their normal
    /// slot free.
    pub fn count_empty_pots_or_lilies(&self, seed_type: SeedType) -> i32 {
        let mut count = 0;
        for (_, plant) in self.plants.iter() {
            if plant.dead || plant.seed_type != seed_type {
                continue;
            }
            // ref: GetTopPlantAt(..., TOPPLANT_ONLY_NORMAL_POSITION)
            if self
                .plants_on_lawn(plant.plant_col, plant.row)
                .normal_plant
                .is_none()
            {
                count += 1;
            }
        }
        count
    }

    /// ref: Board::IsValidCobCannonSpotHelper (Board.cpp:2294-2305)
    fn cobcannon_spot_helper(&self, grid_x: i32, grid_y: i32) -> bool {
        let on_lawn = self.plants_on_lawn(grid_x, grid_y);
        if on_lawn.pumpkin_plant.is_some() {
            return false;
        }
        on_lawn
            .normal_plant
            .and_then(|index| self.plants.get_at(index as u32))
            .map(|plant| {
                let seed = if plant.seed_type == SeedType::SeedImitater
                    && plant.imitater_type != SeedType::SeedNone
                {
                    plant.imitater_type
                } else {
                    plant.seed_type
                };
                seed == SeedType::SeedKernelpult
            })
            .unwrap_or(false)
    }

    /// ref: Board::IsValidCobCannonSpot (Board.cpp:2307-2313)
    fn is_valid_cobcannon_spot(&self, grid_x: i32, grid_y: i32) -> bool {
        if !self.cobcannon_spot_helper(grid_x, grid_y)
            || !self.cobcannon_spot_helper(grid_x + 1, grid_y)
        {
            return false;
        }
        let pot = |x: i32| {
            self.plants_on_lawn(x, grid_y)
                .under_plant
                .and_then(|index| self.plants.get_at(index as u32))
                .map(|plant| plant.seed_type == SeedType::SeedFlowerpot)
                .unwrap_or(false)
        };
        pot(grid_x) == pot(grid_x + 1)
    }

    /// ref: Board::HasValidCobCannonSpot (Board.cpp:2315-2327)
    pub fn has_valid_cobcannon_spot(&self) -> bool {
        for (_, plant) in self.plants.iter() {
            if plant.dead || plant.seed_type != SeedType::SeedKernelpult {
                continue;
            }
            if self.is_valid_cobcannon_spot(plant.plant_col, plant.row) {
                return true;
            }
        }
        false
    }
}

/// ref: Plant::IsUpgradableTo (Plant.cpp)
pub fn plant_can_upgrade_to(from: SeedType, to: SeedType) -> bool {
    matches!(
        (from, to),
        (SeedType::SeedSunflower, SeedType::SeedTwinsunflower)
            | (SeedType::SeedPeashooter, SeedType::SeedGatlingpea)
            | (SeedType::SeedFumeshroom, SeedType::SeedGloomshroom)
            | (SeedType::SeedLilypad, SeedType::SeedCattail)
            | (SeedType::SeedMelonpult, SeedType::SeedWintermelon)
            | (SeedType::SeedMagnetshroom, SeedType::SeedGoldMagnet)
            | (SeedType::SeedSpikeweed, SeedType::SeedSpikerock)
            | (SeedType::SeedKernelpult, SeedType::SeedCobcannon)
    )
}

/// ref: Board::AddPlant (2071-2109) + Plant::PlantInitialize
/// (Plant.cpp:108-492) -- the logic half.
pub fn add_plant(
    board: &mut Board,
    grid_x: i32,
    grid_y: i32,
    seed_type: SeedType,
    imitater_type: SeedType,
) -> Option<usize> {
    let x = board.grid_to_pixel_x(grid_x);
    let y = board.grid_to_pixel_y(grid_x, grid_y);
    let mut plant = Plant::new(seed_type, grid_y, grid_x, x, y);
    plant.imitater_type = imitater_type;
    plant.render_order = board.plant_render_order(&plant);

    // ref: PlantInitialize Plant.cpp:186-187 -- a nocturnal plant sleeps on a
    // daytime board. The sleeping reanimation is view-only.
    if crate::plant_table::is_nocturnal(seed_type) && !board.stage.is_night {
        plant.set_sleeping(true);
    }

    // ref: 189-197 -- the first production timer
    let launch_rate = plant_def(seed_type).map(|d| d.launch_rate).unwrap_or(0);
    if launch_rate > 0 {
        plant.launch_counter = if crate::plant_table::makes_sun(seed_type) {
            rand_range_int(&mut board.rand, 300, launch_rate / 2)
        } else {
            rand_range_int(&mut board.rand, 0, launch_rate)
        };
    }

    // ref: 351-476 -- the per-seed opening state
    match seed_type {
        // ref: 337-355 -- a mine planted during play starts buried
        // (STATE_NOTREADY) with a 1500-tick arming countdown; UpdatePotato
        // rises it and arms it. The C++ arms a mine at once only in the zen
        // garden, which the port keeps in zen_garden.rs.
        SeedType::SeedPotatomine => plant.state_countdown = POTATO_ARM_DELAY,
        // ref: 356-370 -- the grave buster drops onto the grave: STATE_
        // GRAVEBUSTER_LANDING with the land animation and a chomp foley;
        // UpdateGraveBuster switches it to EATING once the land track loops.
        SeedType::SeedGravebuster => {
            plant.state = PlantState::GravebusterLanding;
            plant.state_countdown = GRAVEBUSTER_LANDING_TICKS;
            board.pending_sounds.push("FOLEY_GRAVEBUSTERCHOMP");
        }
        SeedType::SeedSunshroom => plant.state = PlantState::SunshroomSmall,
        SeedType::SeedCactus => plant.state = PlantState::CactusLow,
        // ref: 442-450 -- the cob cannon starts unarmed with a 500-tick arming
        // countdown
        SeedType::SeedCobcannon => {
            plant.state = PlantState::CobcannonArming;
            plant.state_countdown = 500;
        }
        // ref: 466-479 -- pot and lily pad are invulnerable for 100 ticks
        SeedType::SeedFlowerpot => {
            plant.state = PlantState::FlowerpotInvulnerable;
            plant.state_countdown = 100;
        }
        SeedType::SeedLilypad => {
            plant.state = PlantState::LilypadInvulnerable;
            plant.state_countdown = 100;
        }
        // ref: 315-319 -- the imitater waits 200 ticks before it morphs
        SeedType::SeedImitater => {
            plant.state = PlantState::Notready;
            plant.state_countdown = 200;
        }
        // ref: Plant.cpp:128 + 1483-1499 -- a freshly planted squash stays
        // NOTREADY; UpdateSquash starts from that state, so marking it READY
        // here (the port's generic default) kept it from ever looking around.
        SeedType::SeedSquash => plant.state = PlantState::Notready,
        // ref: 412-425 -- the plantern sets its 50-tick state delay; the
        // lantern-shine particle and plant sample follow after the add below.
        SeedType::SeedPlantern => {
            plant.state = PlantState::Ready;
            plant.state_countdown = 50;
        }
        _ => plant.state = PlantState::Ready,
    }

    // ref: 288-492 -- the per-seed health and the instant-effect fuses. The
    // wall-nut is the loud one: without this override every plant kept the
    // generic 300 health, so a wall-nut was chewed through in 75 bites
    // (300 / DAMAGE_PER_EAT = 4) instead of the original's thousand.
    apply_plant_type_setup(board, &mut plant);
    // ref: 492 -- mPlantMaxHealth latches the *final* health, so the damage
    // stages (the wall-nut cracks, the damage indexes) divide by it.
    plant.plant_max_health = plant.plant_health;

    // ref: 2077-2106 -- the profile counters AddPlant maintains
    if matches!(
        seed_type,
        SeedType::SeedPeashooter
            | SeedType::SeedSnowpea
            | SeedType::SeedRepeater
            | SeedType::SeedThreepeater
            | SeedType::SeedSplitpea
            | SeedType::SeedGatlingpea
    ) {
        board.base.pea_shooter_used = true;
    }
    if matches!(
        seed_type,
        SeedType::SeedCabbagepult
            | SeedType::SeedKernelpult
            | SeedType::SeedMelonpult
            | SeedType::SeedWintermelon
    ) {
        board.base.catapult_plants_used = true;
    }

    let id = board.add_plant(plant).ok()?;
    // ref: Plant::PlantInitialize (Plant.cpp:494-500) -- a plant standing on a
    // flower pot sets the pot's body reanimation rate to 0 (the pot freezes
    // under its occupant).
    if seed_type != SeedType::SeedFlowerpot {
        let pot_slot = board.plants.iter().find_map(|(id, p)| {
            (!p.dead
                && p.seed_type == SeedType::SeedFlowerpot
                && p.plant_col == grid_x
                && p.row == grid_y
                && !p.not_on_ground())
                .then_some(id.index())
        });
        if let Some(slot) = pot_slot {
            if let Some(pot) = board.plants.get_at_mut(slot) {
                pot.pot_anim_frozen = true;
            }
        }
    }
    let sun_plants = board.count_plant_by_type(SeedType::SeedSunshroom)
        + board.count_plant_by_type(SeedType::SeedSunflower);
    if sun_plants > board.base.max_sun_plants {
        board.base.max_sun_plants = sun_plants;
    }
    // ref: Plant.cpp:412-425 -- the plantern's lantern shine:
    // `AddAttachedParticle(mX + 40, mY + 40, RENDER_LAYER_FOG + 1,
    // PARTICLE_LANTERN_SHINE)` when not in the zen garden, then
    // `PlaySample(SOUND_PLANTERN)` while in play. The shine is a looping
    // particle system that lights the night fog, so its z sits just above
    // the fog veil. The plant keeps the attachment handle so `RemoveEffects`
    // (Die / Squish) can kill the same system.
    if seed_type == SeedType::SeedPlantern
        && board.game_mode != GameMode::GamemodeChallengeZenGarden
    {
        let index = id.index();
        let attachment = Board::plant_attachment_id(index as usize);
        let position = board.plants.get_at_mut(index).map(|plant| {
            plant.particle_attachment = Some(attachment);
            (plant.x as f32 + 40.0, plant.y as f32 + 40.0)
        });
        if let Some((x, y)) = position {
            let order = crate::enums::RenderLayer::RenderLayerFog as i32 + 1;
            board.add_attached_particle(
                attachment,
                crate::enums::ParticleEffect::ParticleLanternShine,
                x,
                y,
                order,
            );
            board.pending_sounds.push("SOUND_PLANTERN");
        }
    }
    // ref: Board::AddPlant (2071-2074) -- `NewPlant` then `DoPlantingEffects`
    do_planting_effects(board, grid_x, grid_y, seed_type);
    Some(id.index() as usize)
}

/// ref: Board::DoPlantingEffects (Board.cpp:2027-2069) -- the log the planting
/// kicks up.
///
/// The C++ plays a foley here too; the port's planting foley is driven from the
/// seed-packet path, so only the particle half lives here.
pub(crate) fn do_planting_effects(board: &mut Board, grid_x: i32, grid_y: i32, seed_type: SeedType) {
    let x = board.grid_to_pixel_x(grid_x) as f32 + 41.0;
    let mut y = board.grid_to_pixel_y(grid_x, grid_y) as f32 + 74.0;
    // ref: 2031-2041 -- the lily pad and the flower pot sit lower in the square
    match seed_type {
        SeedType::SeedLilypad => y += 15.0,
        SeedType::SeedFlowerpot => y += 30.0,
        _ => {}
    }
    // ref: 2043-2057 -- the greenhouse is ceramic, the aquarium is water and a
    // flying plant lands on nothing: none of them throw dirt
    if board.base.background == crate::enums::BackgroundType::BackgroundGreenhouse
        || board.base.background == crate::enums::BackgroundType::BackgroundZombiquarium
        || crate::plant_table::is_flying(seed_type)
    {
        return;
    }
    let effect = if board.is_pool_square(grid_x, grid_y) {
        crate::enums::ParticleEffect::ParticlePlantingPool
    } else {
        crate::enums::ParticleEffect::ParticlePlanting
    };
    let order = Board::make_render_order(crate::enums::RenderLayer::RenderLayerTop, 0, 0);
    board.add_particle(effect, x, y, order);
}

/// ref: the `switch (theSeedType)` of PlantInitialize (Plant.cpp:288-492) --
/// the fields the port's logic and draw layers read.
fn apply_plant_type_setup(board: &Board, plant: &mut Plant) {
    use SeedType::*;
    // ref: 288-310, 400-408, 460-461 -- the wall family's health. Tall-nut
    // takes twice the wall-nut's; garlic and spikerock are the odd ones.
    match plant.seed_type {
        SeedWallnut | SeedExplodeONut | SeedGiantWallnut => plant.plant_health = 4000,
        SeedTallnut => plant.plant_health = 8000,
        SeedGarlic => plant.plant_health = 400,
        SeedPumpkinshell => {
            plant.plant_health = 4000;
            // ref: 403 -- the pumpkin wraps a whole square
            plant.width = 120;
        }
        SeedSpikerock => plant.plant_health = 450,
        _ => {}
    }

    // ref: 203, 320-337, 437 -- the instant effects light their fuse when they
    // are planted: the cherry bomb and the jalapeno blow up after 100 ticks,
    // the blover after 50 and the instant coffee after 100.
    match plant.seed_type {
        SeedCherrybomb | SeedJalapeno | SeedInstantCoffee => plant.do_special_countdown = 100,
        SeedBlover => plant.do_special_countdown = 50,
        _ => {}
    }

    // ref: 487-491 -- BIG TIME doubles the wall-nut / sunflower / marigold
    if board.game_mode == GameMode::GamemodeChallengeBigTime
        && matches!(plant.seed_type, SeedWallnut | SeedSunflower | SeedMarigold)
    {
        plant.plant_health *= 2;
    }
}

// =====================================================================
// The cursor and the seed bank
// =====================================================================

impl Board {
    /// ref: Board::IsPlantInCursor (1967-1975)
    pub fn is_plant_in_cursor(&self) -> bool {
        self.cursor_plant.is_some()
    }

    /// ref: Board::GetSeedTypeInCursor (1977-1993)
    pub fn seed_type_in_cursor(&self) -> SeedType {
        match self.cursor_plant {
            Some(cursor) if cursor.seed_type == SeedType::SeedImitater => cursor.imitater_type,
            Some(cursor) => cursor.seed_type,
            None => SeedType::SeedNone,
        }
    }

    /// ref: SeedPacket::CanPickUp (SeedPacket.cpp:686-724) -- the packet is
    /// charged, affordable and legal on this level.
    ///
    /// The sun check is the one the port used to miss: without it a card the
    /// player could not pay for still left the bank and followed the pointer,
    /// and only the planting click refused it. The original buzzes (MouseDown's
    /// own copy of these checks, 749-771) and never lifts the card.
    pub fn packet_can_pick_up(&self, index: i32) -> bool {
        if index < 0 || index >= self.seed_bank.num_packets {
            return false;
        }
        let packet = &self.seed_packets[index as usize];
        if self.base.paused || packet.packet_type == SeedType::SeedNone {
            return false;
        }
        let use_seed_type = if packet.packet_type == SeedType::SeedImitater
            && packet.imitater_type != SeedType::SeedNone
        {
            packet.imitater_type
        } else {
            packet.packet_type
        };
        if self.is_slot_machine_level() {
            return false;
        }
        if !packet.active {
            return false;
        }
        // ref: 711-715 -- a conveyor level needs no sun
        let cost = self.current_plant_cost(packet.packet_type, packet.imitater_type);
        if !self.can_take_sun_money(cost) && !self.has_conveyor_belt_seed_bank() {
            return false;
        }
        // ref: 717-720 -- an upgrade needs its base plant already on the lawn
        self.planting_requirements_met(use_seed_type)
    }

    /// ref: Board::RefreshSeedPacketFromCursor (1995-2007) -- put the seed back.
    pub fn refresh_seed_packet_from_cursor(&mut self) {
        if let Some(cursor) = self.cursor_plant.take() {
            if let Some(coin_index) = self.cursor_usable_coin.take() {
                // ref: Board::RefreshSeedPacketFromCursor (1997-2000) ->
                // Coin::DroppedUsableSeed (1371-1381)
                if let Some(coin) = self.coins.get_at_mut(coin_index) {
                    coin.dropped_usable_seed();
                }
            } else if cursor.seed_bank_index >= 0
                && cursor.seed_bank_index < self.seed_bank.num_packets
            {
                let packet = &mut self.seed_packets[cursor.seed_bank_index as usize];
                packet.active = true;
            }
        }
    }
}

/// ref: `SeedPacket::FlashIfReady` (SeedPacket.cpp:109-132) -- a packet that
/// just became clickable blinks once so the player notices it, and a card that
/// comes off recharge can hand the seed tutorial the next step.
///
/// The C++ flashes on three occasions: the board's first tick
/// (`mMainCounter == 0`), when a recharge completes (Update, 172-181), and when
/// a packet is activated after planting (885-888).
fn flash_packet_if_ready(board: &mut Board, index: usize) -> Vec<TutorialEffect> {
    let bank_x = board.seed_bank.x;
    let bank_y = board.seed_bank.y;
    let Some(packet) = board.seed_packets.get(index) else {
        return Vec::new();
    };
    // ref: 686-724 -- `CanPickUp`: the packet is charged, the mode is not the
    // slot machine, and the player can pay for it
    if board.base.paused
        || packet.packet_type == SeedType::SeedNone
        || !packet.active
        || board.is_slot_machine_level()
        || board.has_conveyor_belt_seed_bank()
    {
        return Vec::new();
    }
    let use_seed = if packet.packet_type == SeedType::SeedImitater
        && packet.imitater_type != SeedType::SeedNone
    {
        packet.imitater_type
    } else {
        packet.packet_type
    };
    let packet_type = packet.packet_type;
    let cost = board.current_plant_cost(packet.packet_type, packet.imitater_type);
    if !board.can_take_sun_money(cost) {
        return Vec::new();
    }
    if plant_def(use_seed).is_none() {
        return Vec::new();
    }
    let x = packet.x as f32 + bank_x as f32;
    let y = packet.y as f32 + bank_y as f32;
    // ref: 116 -- the blink rides the bottom UI layer, just above the bank
    let order = Board::make_render_order(crate::enums::RenderLayer::RenderLayerUiBottom, 0, 2);
    board.add_particle(
        crate::enums::ParticleEffect::ParticleSeedPacketFlash,
        x,
        y,
        order,
    );
    // ref: 120-131 -- a sunflower card coming off recharge lets the tutorial
    // ask for it again. The C++ reads the packet the flash belongs to.
    let next = match board.base.tutorial_state {
        TutorialState::TutorialLevel1RefreshPeashooter => {
            Some(TutorialState::TutorialLevel1PickUpPeashooter)
        }
        TutorialState::TutorialLevel2RefreshSunflower if packet_type == SeedType::SeedSunflower => {
            Some(TutorialState::TutorialLevel2PickUpSunflower)
        }
        TutorialState::TutorialMoresunRefreshSunflower
            if packet_type == SeedType::SeedSunflower =>
        {
            Some(TutorialState::TutorialMoresunPickUpSunflower)
        }
        _ => None,
    };
    match next {
        // The arrow-position argument only matters for the shovel states, and
        // none of these transitions is one; the seed-packet arrow derives from
        // the bank below.
        Some(next) => set_tutorial_state(board, next, ShovelButtonRect::default()),
        None => Vec::new(),
    }
}

/// ref: SeedPacket::Update (SeedPacket.cpp:606-...) -- the recharge tick.
///
/// Returns the tutorial writes the newly ready cards trigger.
pub fn update_seed_packets(board: &mut Board) -> Vec<TutorialEffect> {
    let mut effects = Vec::new();
    let packets = board.seed_bank.num_packets.max(0) as usize;
    for index in 0..packets.min(board.seed_packets.len()) {
        let packet = &mut board.seed_packets[index];
        if !packet.refreshing {
            continue;
        }
        packet.refresh_counter += 1;
        if packet.refresh_counter >= packet.refresh_time {
            packet.refreshing = false;
            packet.active = true;
            packet.refresh_counter = 0;
            // ref: 180 -- a packet that just finished recharging blinks
            effects.extend(flash_packet_if_ready(board, index));
        }
    }
    // ref: 167-170 -- the board's very first tick blinks every ready packet
    if board.base.main_counter == 0 {
        for index in 0..packets.min(board.seed_packets.len()) {
            effects.extend(flash_packet_if_ready(board, index));
        }
    }
    effects
}

/// ref: SeedPacket::WasPlanted (SeedPacket.cpp) -- start the recharge.
pub fn packet_was_planted(board: &mut Board, index: i32) {
    if index < 0 || index >= board.seed_bank.num_packets {
        return;
    }
    // ref: SeedPacket::WasPlanted (SeedPacket.cpp:872-895) -- a conveyor level
    // does not recharge: the packet leaves the belt and the queue closes up.
    // Without this the ten slots filled once and never moved again, so a
    // bowling level ran out of wall-nuts after the first few plants.
    if board.has_conveyor_belt_seed_bank() {
        let mut bank = board.seed_bank;
        let mut packets = board.seed_packets;
        bank.remove_seed(&mut packets, index);
        board.seed_packets = packets;
        return;
    }
    let packet = &mut board.seed_packets[index as usize];
    // ref: SeedPacket::WasPlanted -- `mRefreshTime` is the gPlantDefs value
    // (750 for the peashooter), and `mRefreshCounter` counts logic ticks, so
    // the two are already in the same unit. The port multiplied by 100 here,
    // turning a 7.5 s recharge into 12.5 minutes: the packet looked like it
    // could never be used again.
    let refresh_time =
        crate::plant_table::plant_refresh_time(packet.packet_type, packet.imitater_type)
            .unwrap_or(0);
    packet.refresh_counter = 0;
    packet.refresh_time = refresh_time;
    packet.refreshing = refresh_time > 0;
    packet.active = refresh_time == 0;
}

// =====================================================================
// The player's clicks on the board
// =====================================================================

/// What a board click did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClickOutcome {
    /// nothing under the cursor
    Nothing,
    /// a seed packet was picked up
    PickedUp { packet: i32 },
    /// a plant went into the ground
    Planted { col: i32, row: i32 },
    /// the click was not a legal planting square
    NotHere,
    /// the player could not afford the seed
    NotEnoughSun,
    /// a sun or coin was clicked
    CollectedCoin,
    /// a plant was put back / the cursor cleared
    Dropped,
    /// the shovel left its plate (CURSOR_TYPE_SHOVEL is now in hand)
    PickedUpTool,
    /// the shovel dug a plant up
    Dug { col: i32, row: i32 },
    /// a whack-a-zombie hammer swing was consumed by the challenge layer
    /// (ref: Challenge::MouseDownWhackAZombie -- the click never reaches the
    /// planting logic, whether or not it found a zombie)
    Hammered,
    /// a ready cob cannon was clicked: the target cursor is now active
    /// (ref: Plant::MouseDown 4184-4201)
    CobcannonTargeted,
    /// the target cursor's click was consumed (fire or misclick guard)
    /// (ref: Board::MouseDownCobcannonFire 3564-3583)
    CobcannonFired,
    /// a usable seed-packet coin was clicked and is now in the plant cursor
    PickedUpUsableSeed,
    /// a scary pot was clicked; the hammer is swinging and the pot opens when
    /// the reanimation finishes (ref: Challenge::ScaryPotterMalletPot 3802-3813)
    MalletPot,
}

// =====================================================================
// The shovel and its tutorial (Board.cpp:3969-4024, 4257-4271, 5570-5629)
// =====================================================================

/// The shovel button's rect, in screen space.
/// // ref: Board::GetShovelButtonRect (1278-1286)
///
/// The core cannot read IMAGE_SHOVELBANK's size, so the shell fills the rect
/// in from the asset store; the tutorial arrow's offset from it (5602-5604) is
/// the rule this type owns.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ShovelButtonRect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl ShovelButtonRect {
    /// ref: 5602-5604 -- the arrow sits over the middle of the plate
    pub fn arrow_position(&self) -> (i32, i32) {
        (self.x + self.width / 2 - 25, self.y + self.height - 65)
    }
}

/// What a tutorial-state change asks the shell to do.
///
/// // ref: Board::SetTutorialState (5570-5629) -- the C++ writes the advice,
/// moves the tutorial arrow and, for the completed shovel tutorial, rewinds
/// the cut scene.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TutorialEffect {
    /// ref: DisplayAdvice -- the advice line at the bottom of the lawn
    Advice {
        label: &'static str,
        style: MessageStyle,
    },
    /// ref: ClearAdvice
    ClearAdvice,
    /// ref: TutorialArrowShow (3969-3974) -- a PARTICLE_SEED_PACKET_PICK at
    /// the button, which is what the flashing arrow in the original is
    ShowArrow { x: i32, y: i32 },
    /// ref: TutorialArrowRemove (3976-3980)
    RemoveArrow,
    /// ref: 5620-5621 -- the shovel tutorial is over: the intro rewinds and
    /// Dave's bowling pitch is re-armed
    RewindCutscene { time: i32, dave_dialog_start: i32 },
}

/// ref: Board::DisplayAdvice (Board.cpp:1918-1930) -- the board's advice writer.
///
/// A named advice fires only once (the C++ records it in `mHelpDisplayed`), while
/// `ADVICE_NONE` always replaces the current line; either way the board remembers
/// which advice is showing so `ClearAdvice` can test it. The port keeps that
/// bookkeeping in the core and reports the label/style as an effect, since the
/// message widget itself lives in the shell.
pub(crate) fn display_advice(
    board: &mut Board,
    label: &'static str,
    style: MessageStyle,
    advice_type: AdviceType,
) -> Option<TutorialEffect> {
    if advice_type != AdviceType::AdviceNone {
        let index = advice_type as usize;
        if board
            .base
            .help_displayed
            .get(index)
            .copied()
            .unwrap_or(false)
        {
            return None;
        }
        if let Some(shown) = board.base.help_displayed.get_mut(index) {
            *shown = true;
        }
    }
    board.base.help_index = advice_type;
    Some(TutorialEffect::Advice { label, style })
}

/// ref: Board::ClearAdvice (Board.cpp:1947-1954) -- clear the line when the
/// caller names its own advice, or always for `ADVICE_NONE`.
fn clear_advice(board: &mut Board, advice_type: AdviceType) -> Option<TutorialEffect> {
    if advice_type == AdviceType::AdviceNone || advice_type == board.base.help_index {
        board.base.help_index = AdviceType::AdviceNone;
        Some(TutorialEffect::ClearAdvice)
    } else {
        None
    }
}

/// Where the tutorial's flashing arrow points for a seed packet in the bank.
/// // ref: 5535-5537 / 5573 -- mSeedBank->mX + mSeedPackets[i].mX, same for Y
fn seed_packet_arrow_position(board: &Board, index: usize) -> (i32, i32) {
    let bank_x = board.seed_bank.x;
    let bank_y = board.seed_bank.y;
    match board.seed_packets.get(index) {
        Some(packet) => (bank_x + packet.x, bank_y + packet.y),
        None => (bank_x, bank_y),
    }
}

/// ref: Board::SetTutorialState (5528-5629) -- set the state and report the
/// advice/arrow/cut-scene writes that go with it.
///
/// This is the text half of the tutorial: the first two adventure levels teach
/// the peashooter and the sunflower through the advice line, and levels 3-4/6-7
/// add the "more sunflowers" reminder. The shovel and slot-machine states are
/// kept here too because they share the state field and timer.
pub fn set_tutorial_state(
    board: &mut Board,
    state: TutorialState,
    shovel: ShovelButtonRect,
) -> Vec<TutorialEffect> {
    use TutorialState::*;
    let mut effects = Vec::new();
    // ref: 5530-5626 -- the advice/arrow writes first, then the state write at 5628
    match state {
        // ref: 5532-5545 -- 1-1: ask for the packet; once a plant is down, the
        // next hint waits out the timer
        TutorialLevel1PickUpPeashooter => {
            if board.plants.size() == 0 {
                let (x, y) = seed_packet_arrow_position(board, 0);
                effects.push(TutorialEffect::ShowArrow { x, y });
                effects.extend(display_advice(
                    board,
                    "[ADVICE_CLICK_SEED_PACKET]",
                    MessageStyle::MessageStyleTutorialLevel1Stay,
                    AdviceType::AdviceNone,
                ));
            } else {
                effects.extend(display_advice(
                    board,
                    "[ADVICE_ENOUGH_SUN]",
                    MessageStyle::MessageStyleTutorialLevel1Stay,
                    AdviceType::AdviceNone,
                ));
                board.base.tutorial_timer = 400;
            }
        }
        // ref: 5547-5558 -- the packet is in hand: point at the lawn, or just
        // clear the old hint when a plant is already down
        TutorialLevel1PlantPeashooter => {
            board.base.tutorial_timer = -1;
            effects.push(TutorialEffect::RemoveArrow);
            if board.plants.size() == 0 {
                effects.extend(display_advice(
                    board,
                    "[ADVICE_CLICK_ON_GRASS]",
                    MessageStyle::MessageStyleTutorialLevel1Stay,
                    AdviceType::AdviceNone,
                ));
            } else {
                effects.extend(clear_advice(board, AdviceType::AdviceNone));
            }
        }
        // ref: 5560-5563 -- "nice plant", and make the next sky sun come soon
        TutorialLevel1RefreshPeashooter => {
            effects.extend(display_advice(
                board,
                "[ADVICE_PLANTED_PEASHOOTER]",
                MessageStyle::MessageStyleTutorialLevel1Stay,
                AdviceType::AdviceNone,
            ));
            board.base.sun_countdown = 400;
        }
        // ref: 5565-5569 -- two peashooters are enough: bring the first zombie
        TutorialLevel1Completed => {
            effects.extend(display_advice(
                board,
                "[ADVICE_ZOMBIE_ONSLAUGHT]",
                MessageStyle::MessageStyleTutorialLevel1,
                AdviceType::AdviceNone,
            ));
            board.base.zombie_countdown = 99;
            board.base.zombie_countdown_start = 99;
        }
        // ref: 5571-5574 -- the sunflower packet is the second card
        TutorialLevel2PickUpSunflower | TutorialMoresunPickUpSunflower => {
            let (x, y) = seed_packet_arrow_position(board, 1);
            effects.push(TutorialEffect::ShowArrow { x, y });
        }
        // ref: 5576-5581 -- a sunflower is in hand: the arrow goes away
        TutorialLevel2PlantSunflower
        | TutorialLevel2RefreshSunflower
        | TutorialMoresunPlantSunflower
        | TutorialMoresunRefreshSunflower => {
            effects.push(TutorialEffect::RemoveArrow);
        }
        // ref: 5583-5589 -- three sunflowers on the first wave: hold the zombies
        TutorialLevel2Completed => {
            if board.base.current_wave == 0 {
                board.base.zombie_countdown = 999;
                board.base.zombie_countdown_start = 999;
            }
        }
        // ref: 5591-5597
        TutorialSlotMachinePull => {
            effects.extend(display_advice(
                board,
                "[ADVICE_SLOT_MACHINE_PULL]",
                MessageStyle::MessageStyleSlotMachine,
                AdviceType::AdviceSlotMachinePull,
            ));
        }
        TutorialSlotMachineCompleted => {
            effects.extend(clear_advice(board, AdviceType::AdviceSlotMachinePull));
        }
        // ref: 5599-5607 -- "click on the shovel", with the arrow over it
        TutorialShovelPickup => {
            effects.extend(display_advice(
                board,
                "[ADVICE_CLICK_SHOVEL]",
                MessageStyle::MessageStyleHintStay,
                AdviceType::AdviceNone,
            ));
            let (x, y) = shovel.arrow_position();
            effects.push(TutorialEffect::ShowArrow { x, y });
        }
        // ref: 5609-5612
        TutorialShovelDig => {
            effects.extend(display_advice(
                board,
                "[ADVICE_CLICK_PLANT]",
                MessageStyle::MessageStyleHintStay,
                AdviceType::AdviceNone,
            ));
            effects.push(TutorialEffect::RemoveArrow);
        }
        // ref: 5614-5616
        TutorialShovelKeepDigging => {
            effects.extend(display_advice(
                board,
                "[ADVICE_KEEP_DIGGING]",
                MessageStyle::MessageStyleHintStay,
                AdviceType::AdviceNone,
            ));
        }
        // ref: 5618-5622 -- the lawn is clear: rewind the intro so Dave can
        // come back with the wall-nut
        TutorialShovelCompleted => {
            effects.extend(clear_advice(board, AdviceType::AdviceNone));
            effects.push(TutorialEffect::RewindCutscene {
                time: 1500,
                dave_dialog_start: 2410,
            });
        }
        _ => {}
    }
    board.base.tutorial_state = state;
    effects
}

/// ref: Board::UpdateGame's first playing tick (Board.cpp:5676-5688) -- the
/// first-time tutorials start here rather than in the cut scene, because the
/// advice and the arrow only appear once the lawn is interactive.
///
/// The shell calls this when the intro hands over to play; in the C++ the same
/// block sits behind `mMainCounter == 1 && IsFirstTimeAdventureMode()`.
pub fn start_playing_tutorial(board: &mut Board, shovel: ShovelButtonRect) -> Vec<TutorialEffect> {
    let mut effects = Vec::new();
    if !board.is_first_time_adventure_mode(board.finished_adventure) {
        return effects;
    }
    match board.base.level {
        1 => {
            effects.extend(set_tutorial_state(
                board,
                TutorialState::TutorialLevel1PickUpPeashooter,
                shovel,
            ));
        }
        2 => {
            effects.extend(set_tutorial_state(
                board,
                TutorialState::TutorialLevel2PickUpSunflower,
                shovel,
            ));
            effects.extend(display_advice(
                board,
                "[ADVICE_PLANT_SUNFLOWER1]",
                MessageStyle::MessageStyleTutorialLevel2,
                AdviceType::AdviceNone,
            ));
            board.base.tutorial_timer = 500;
        }
        _ => {}
    }
    effects
}

/// ref: Board::UpdateTutorial (Board.cpp:5481-5526) -- the tutorial's timed text.
///
/// Runs once per playing tick after the game's main counter has advanced. The
/// timer drives the second line of each lesson, and the last block starts the
/// "more sunflowers" reminder on a first-time run through levels 3-4/6-7.
pub fn update_tutorial(board: &mut Board, shovel: ShovelButtonRect) -> Vec<TutorialEffect> {
    use TutorialState::*;
    let mut effects = Vec::new();
    // ref: 5483-5484 -- the one-shot countdown
    if board.base.tutorial_timer > 0 {
        board.base.tutorial_timer -= 1;
    }
    let state = board.base.tutorial_state;
    // ref: 5486-5491 -- 1-1 asks for the peashooter again after the pause
    if state == TutorialLevel1PickUpPeashooter && board.base.tutorial_timer == 0 {
        effects.extend(display_advice(
            board,
            "[ADVICE_CLICK_PEASHOOTER]",
            MessageStyle::MessageStyleTutorialLevel1Stay,
            AdviceType::AdviceNone,
        ));
        let (x, y) = seed_packet_arrow_position(board, 0);
        effects.push(TutorialEffect::ShowArrow { x, y });
        board.base.tutorial_timer = -1;
    } else if matches!(
        state,
        TutorialLevel2PickUpSunflower
            | TutorialLevel2PlantSunflower
            | TutorialLevel2RefreshSunflower
    ) {
        // ref: 5492-5505 -- 1-2: the sunflower lesson, then a reminder as the
        // first wave is about to arrive
        if board.base.tutorial_timer == 0 {
            effects.extend(display_advice(
                board,
                "[ADVICE_PLANT_SUNFLOWER2]",
                MessageStyle::MessageStyleTutorialLevel2,
                AdviceType::AdviceNone,
            ));
            board.base.tutorial_timer = -1;
        } else if board.base.zombie_countdown == 750 && board.base.current_wave == 0 {
            effects.extend(display_advice(
                board,
                "[ADVICE_PLANT_SUNFLOWER3]",
                MessageStyle::MessageStyleTutorialLevel2,
                AdviceType::AdviceNone,
            ));
        }
    } else if matches!(
        state,
        TutorialMoresunPickUpSunflower
            | TutorialMoresunPlantSunflower
            | TutorialMoresunRefreshSunflower
    ) {
        // ref: 5506-5515 -- the "more sunflowers" reminder is a one-shot named
        // advice: DisplayAdvice records it in mHelpDisplayed so planting the
        // third sunflower does not replay the line.
        if board.base.tutorial_timer == 0 {
            effects.extend(display_advice(
                board,
                "[ADVICE_PLANT_SUNFLOWER5]",
                MessageStyle::MessageStyleTutorialLater,
                AdviceType::AdvicePlantSunflower5,
            ));
            board.base.tutorial_timer = -1;
        }
    }

    // ref: 5517-5525 -- first-time levels 3-4 and 6-7 nudge the player once,
    // once the fifth wave is up and they still have fewer than three sunflowers
    if board.is_first_time_adventure_mode(board.finished_adventure)
        && board.base.level >= 3
        && board.base.level != 5
        && board.base.level <= 7
        && board.base.tutorial_state == TutorialOff
        && board.base.current_wave >= 5
        && !board.shown_more_sun_tutorial
        && board.packet_can_pick_up(1)
        && board.count_plant_by_type(SeedType::SeedSunflower) < 3
    {
        effects.extend(display_advice(
            board,
            "[ADVICE_PLANT_SUNFLOWER4]",
            MessageStyle::MessageStyleTutorialLaterStay,
            AdviceType::AdviceNone,
        ));
        board.shown_more_sun_tutorial = true;
        effects.extend(set_tutorial_state(
            board,
            TutorialMoresunPickUpSunflower,
            shovel,
        ));
        board.base.tutorial_timer = 500;
    }
    effects
}

/// ref: Board::PickUpTool (4257-4271) -- the shovel leaves its plate.
pub fn pick_up_tool(
    board: &mut Board,
    tool: CursorTool,
    shovel: ShovelButtonRect,
) -> Vec<TutorialEffect> {
    let mut effects = Vec::new();
    if tool == CursorTool::Shovel {
        // ref: 4265-4268 -- the first pickup is what the tutorial waits for
        if board.base.tutorial_state == TutorialState::TutorialShovelPickup {
            effects.extend(set_tutorial_state(
                board,
                TutorialState::TutorialShovelDig,
                shovel,
            ));
        }
        board.cursor_tool = Some(CursorTool::Shovel);
        board.cursor_plant = None;
        // the single cursor-type field: picking a tool replaces any cob
        // cannon target (C++ CursorType is one field)
        board.cursor_cobcannon = None;
        // ref: 4270 PlayFoley(FOLEY_SHOVEL)
        board.pending_sounds.push("FOLEY_SHOVEL");
    }
    effects
}

/// ref: Board::SpecialPlantHitTest (Board.cpp:4026-4050) -- a pumpkin head is
/// hit by the ring around its centre (the hole radius is 25 once a normal
/// plant stands inside) and the flying coffee bean by a 15 px circle at its
/// floating body. These win over the grid lookup.
fn special_plant_hit_test(board: &Board, x: i32, y: i32) -> Option<usize> {
    for (id, plant) in board.plants.iter() {
        if plant.dead {
            continue;
        }
        if plant.seed_type == SeedType::SeedPumpkinshell {
            // ref: 4032-4039 -- the hole in the ring opens when a normal plant
            // stands inside it
            let min_dist = if board
                .get_top_plant_at(
                    plant.plant_col,
                    plant.row,
                    crate::enums::PlantPriority::TopplantOnlyNormalPosition,
                )
                .is_some()
            {
                25.0
            } else {
                0.0
            };
            let dx = (x - (plant.x + 40)) as f32;
            let dy = (y - (plant.y + 40)) as f32;
            let distance = (dx * dx + dy * dy).sqrt();
            if distance >= min_dist && distance <= 50.0 && y > plant.y + 25 {
                return Some(id.index() as usize);
            }
        } else if crate::plant_table::is_flying(plant.seed_type) {
            // ref: 4041-4047 -- the coffee bean's falling body, not its square
            let dx = (x - (plant.x + 40)) as f32;
            let dy = (y - plant.y) as f32;
            if (dx * dx + dy * dy).sqrt() < 15.0 {
                return Some(id.index() as usize);
            }
        }
    }
    None
}

/// ref: Board::MouseHitTestPlant (Board.cpp:4052-4106) -- the plant under the
/// pointer: the special pumpkin/coffee-bean hits first, then the square's
/// TOPPLANT_DIGGING_ORDER. A lily pad or flower pot inside a pumpkin is not
/// hit (a shovel reaches the pumpkin instead).
fn plant_at_for_cursor(board: &Board, x: i32, y: i32) -> Option<usize> {
    // ref: 4054-4055 -- these cursors do not hit plants at all
    if board.cursor_cobcannon.is_some() || board.cursor_tool == Some(CursorTool::Hammer) {
        return None;
    }
    if let Some(index) = special_plant_hit_test(board, x, y) {
        return Some(index);
    }
    let grid_x = board.pixel_to_grid_x(x);
    let grid_y = board.pixel_to_grid_y(x, y);
    if board.game_mode == GameMode::GamemodeChallengeZenGarden {
        return board.get_top_plant_at(
            grid_x,
            grid_y,
            crate::enums::PlantPriority::TopplantZenToolOrder,
        );
    }
    let plant = board.get_top_plant_at(
        grid_x,
        grid_y,
        crate::enums::PlantPriority::TopplantDiggingOrder,
    );
    // ref: 4083-4089 -- a pot or lily under a pumpkin is unreachable
    if let Some(index) = plant {
        let seed = board
            .plants
            .get_at(index as u32)
            .map(|p| p.seed_type)
            .unwrap_or(SeedType::SeedNone);
        if matches!(seed, SeedType::SeedLilypad | SeedType::SeedFlowerpot)
            && board
                .get_top_plant_at(
                    grid_x,
                    grid_y,
                    crate::enums::PlantPriority::TopplantOnlyPumpkin,
                )
                .is_some()
        {
            return None;
        }
    }
    plant
}

/// ref: Board::ToolHitTest (Board.cpp:3952-3967) -- the plant a tool targets.
/// The grave buster is not a tool target outside the zen garden: the shovel
/// cannot dig up a plant that is eating a grave.
fn tool_hit_test(board: &Board, x: i32, y: i32) -> Option<usize> {
    let index = plant_at_for_cursor(board, x, y)?;
    // ref: 3952-3956 ToolHitTestHelper -- mSeedType is the raw seed, so an
    // imitater grave buster is not excluded
    let is_gravebuster = board
        .plants
        .get_at(index as u32)
        .is_some_and(|p| p.seed_type == SeedType::SeedGravebuster);
    if is_gravebuster && board.game_mode != GameMode::GamemodeChallengeZenGarden {
        return None;
    }
    Some(index)
}

/// ref: Board::MouseDownWithTool (3982-4024) -- the shovel half: dig the plant
/// under the pointer up and advance the tutorial.
pub fn mouse_down_with_tool(
    board: &mut Board,
    x: i32,
    y: i32,
    shovel: ShovelButtonRect,
) -> (ClickOutcome, Vec<TutorialEffect>) {
    let mut effects = Vec::new();
    // ref: 3984-3988 -- only the shovel cursor takes this path (the hammer has
    // its own challenge click); anything else has no tool target
    if board.cursor_tool != Some(CursorTool::Shovel) {
        return (ClickOutcome::Nothing, effects);
    }
    // ref: 4002-4006 -- ToolHitTest, not the raw square
    let Some(index) = tool_hit_test(board, x, y) else {
        // ref: 4005-4006 -- an empty square drops the tool back; the
        // ClearCursor at 4023 then hands the lesson back to "click the shovel"
        board.pending_sounds.push("FOLEY_DROP");
        effects.extend(clear_cursor(board, shovel));
        return (ClickOutcome::Dropped, effects);
    };
    // ref: 4007-4011 -- the shovel takes the plant out
    board.pending_sounds.push("FOLEY_USE_SHOVEL");
    board.base.plants_shoveled = board.base.plants_shoveled.wrapping_add(1);
    let Some((seed_type, plant_col, row)) = board
        .plants
        .get_at(index as u32)
        .map(|p| (p.seed_type, p.plant_col, p.row))
    else {
        return (ClickOutcome::Nothing, effects);
    };
    if let Some(mut plant) = board.plants.get_at(index as u32).cloned() {
        plant.die(board);
        if let Some(slot) = board.plants.get_at_mut(index as u32) {
            *slot = plant;
        }
    }
    // ref: 4013-4016 -- a cattail standing in a pumpkin leaves a lily pad
    // behind, so the square still holds water for the replacement plant
    if seed_type == SeedType::SeedCattail
        && board
            .get_top_plant_at(
                plant_col,
                row,
                crate::enums::PlantPriority::TopplantOnlyPumpkin,
            )
            .is_some()
    {
        add_plant(
            board,
            plant_col,
            row,
            SeedType::SeedLilypad,
            SeedType::SeedNone,
        );
    }
    // ref: 4017-4020 -- the tutorial watches for the last peashooter
    if matches!(
        board.base.tutorial_state,
        TutorialState::TutorialShovelDig | TutorialState::TutorialShovelKeepDigging
    ) {
        let next = if board.count_plant_by_type(SeedType::SeedPeashooter) == 0 {
            TutorialState::TutorialShovelCompleted
        } else {
            TutorialState::TutorialShovelKeepDigging
        };
        effects.extend(set_tutorial_state(board, next, shovel));
    }
    // ref: 4023 ClearCursor
    effects.extend(clear_cursor(board, shovel));
    (
        ClickOutcome::Dug {
            col: plant_col,
            row,
        },
        effects,
    )
}

// =====================================================================
// The mouse pointer over the board (Board::UpdateCursor, Board.cpp:2902-3001)
// =====================================================================

/// ref: Challenge::MouseDownWhackAZombie (Challenge.cpp:945-991) -- one
/// swing of the hammer cursor.
///
/// The click always resets the cursor animation to 0.2 (the swing plays out
/// from there to the held last frame) and plays FOLEY_SWING. A circle of
/// radius 45 centred 20 px above the pointer picks the front-most live
/// zombie (highest render order). A helmet soaks 900 damage and pails /
/// traffic cones get their own clank; a bare zombie dies with loot, the
/// POW particle lands at the hit point, and ClearCursor runs -- which the
/// challenge level's own ClearCursor turns straight back into the hammer
/// unless the level award just dropped.
fn mouse_down_whack_a_zombie(
    board: &mut Board,
    x: i32,
    y: i32,
    shovel: ShovelButtonRect,
) -> (ClickOutcome, Vec<TutorialEffect>) {
    // ref: 947-948
    board.cursor_hammer_anim_time = 0.2;
    board.pending_sounds.push("FOLEY_SWING");

    // ref: 950-966 -- the top-most live zombie under the circle
    let mut top: Option<(usize, i32)> = None;
    for (id, zombie) in board.zombies.iter() {
        if zombie.dead {
            continue;
        }
        if !zombie.is_dead_or_dying()
            && Rect::circle_overlaps(x, y - 20, 45, &zombie.rect())
            && top.is_none_or(|(_, order)| zombie.render_order >= order)
        {
            top = Some((id.index() as usize, zombie.render_order));
        }
    }

    let Some((index, _)) = top else {
        return (ClickOutcome::Hammered, Vec::new());
    };

    let helm = board
        .zombies
        .get_at(index as u32)
        .map(|z| z.helm_type)
        .unwrap_or(HelmType::HelmtypeNone);
    if helm != HelmType::HelmtypeNone {
        // ref: 970-982 -- the armour takes the swing, the body does not
        match helm {
            HelmType::HelmtypePail => board.pending_sounds.push("FOLEY_SHIELD_HIT"),
            HelmType::HelmtypeTrafficCone => board.pending_sounds.push("FOLEY_PLASTIC_HIT"),
            _ => {}
        }
        board.damage_zombie_helm(index, 900);
        return (ClickOutcome::Hammered, Vec::new());
    }

    // ref: 983-989 -- FOLEY_BONK, the POW particle, DieWithLoot, ClearCursor
    board.pending_sounds.push("FOLEY_BONK");
    let order = Board::make_render_order(crate::enums::RenderLayer::RenderLayerAboveUi, 0, 0);
    board.add_particle(
        crate::enums::ParticleEffect::ParticlePow,
        (x - 3) as f32,
        (y + 9) as f32,
        order,
    );
    let finished = board.finished_adventure;
    let upgrades = board.packet_upgrades;
    // ref: Zombie::DieWithLoot (Zombie.cpp:7320-7324) = DieNoLoot + DropLoot
    crate::level_end::die_no_loot(board, index, finished);
    crate::level_end::drop_loot(board, index, finished, upgrades);
    let effects = clear_cursor(board, shovel);
    (ClickOutcome::Hammered, effects)
}

/// The pointer shapes the board itself asks for.
///
/// // ref: Board::UpdateCursor (2902-3001) -- the dragging cursor belongs to
/// beghouled; the hidden one is the whack-a-zombie hammer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CursorKind {
    /// ref: CURSOR_POINTER -- the plain arrow
    Arrow,
    /// ref: CURSOR_HAND -- something under the pointer can be clicked
    Hand,
    /// ref: CURSOR_NONE -- the whack-a-zombie hammer paints the pointer itself
    Hidden,
}

/// ref: Board::UpdateCursor (2902-3001) -- what the pointer should look like.
///
/// `over_menu_button` is the board menu plate's `IsMouseOver` and `shovel` is
/// the shovel plate's rect: both live in pvz-ui / the asset store, so the shell
/// answers them and the rule stays here.
pub fn cursor_kind(
    board: &Board,
    x: i32,
    y: i32,
    over_menu_button: bool,
    shovel: Option<Rect>,
) -> CursorKind {
    // ref: 2930-2932 -- the menu plate and the shovel plate
    let over_shovel = board.base.show_shovel
        && shovel
            .map(|rect| {
                x >= rect.x && x < rect.x + rect.width && y >= rect.y && y < rect.y + rect.height
            })
            .unwrap_or(false);
    if over_menu_button || over_shovel {
        return CursorKind::Hand;
    }
    // ref: 2946 -- a coin under the pointer
    if coin_at(board, x, y).is_some() {
        return CursorKind::Hand;
    }
    // ref: 2951-2953 -- a *charged* packet is clickable, a recharging one is not
    if let Some(index) = packet_at(board, x, y) {
        if board.packet_can_pick_up(index) {
            return CursorKind::Hand;
        }
    }
    // ref: 2966-2975 -- a ready cob cannon is clickable
    if let Some(index) = plant_at_for_click(board, x, y) {
        if board.plants.get_at(index as u32).is_some_and(|p| {
            p.seed_type == SeedType::SeedCobcannon && p.state == PlantState::CobcannonReady
        }) {
            return CursorKind::Hand;
        }
    }
    // ref: Board::UpdateCursor's scary-pot branch (3116-3133) -- a pot is
    // clickable while the cursor is normal.
    if crate::challenge::scary_potter_hit_test(board, x, y).is_some() {
        return CursorKind::Hand;
    }
    // ref: 2977-2982 -- the hammer hides the OS pointer everywhere else
    if board.cursor_tool == Some(CursorTool::Hammer) {
        return CursorKind::Hidden;
    }
    CursorKind::Arrow
}

/// ref: Board::UpdateCursor's scary-pot branch (Board.cpp:3116-3134) -- the
/// hovered pot is highlighted and every other pot cleared.
pub fn update_scary_pot_highlight(board: &mut Board, x: i32, y: i32) {
    if !board.is_scary_potter_level() {
        return;
    }
    let hit = crate::challenge::scary_potter_hit_test(board, x, y);
    for index in 0..board.grid_items.max_used_count() {
        let Some(item) = board.grid_items.get_at_mut(index) else {
            continue;
        };
        if item.grid_item_type == crate::enums::GridItemType::GriditemScaryPot {
            item.highlighted = hit.is_some_and(|id| id.index() == index);
        }
    }
}

/// ref: Board::ClearCursor (Board.cpp:4497-4559) -- drop whatever the cursor
/// holds and report the tutorial hand-backs that follow.
///
/// The C++ also clears the planting-warning advice and the challenge cursor;
/// the shell owns those labels today, so this port keeps the tutorial half and
/// the two cursor fields. Every caller that clears the cursor in the original
/// gets the same tutorial rewinds through this helper.
pub fn clear_cursor(board: &mut Board, shovel: ShovelButtonRect) -> Vec<TutorialEffect> {
    board.cursor_plant = None;
    if let Some(coin_index) = board.cursor_usable_coin.take() {
        if let Some(coin) = board.coins.get_at_mut(coin_index) {
            coin.dropped_usable_seed();
        }
    }
    board.cursor_tool = None;
    // ref: ClearCursor (Board.cpp:4524) -- mCobCannonPlantID = PLANTID_NULL
    board.cursor_cobcannon = None;
    use TutorialState::*;
    // ref: 4529-4558 -- the lesson steps that go back a step when the hand empties
    let next = match board.base.tutorial_state {
        TutorialLevel1PlantPeashooter => Some(TutorialLevel1PickUpPeashooter),
        TutorialLevel2PlantSunflower | TutorialLevel2RefreshSunflower => {
            Some(if board.packet_can_pick_up(1) {
                TutorialLevel2PickUpSunflower
            } else {
                TutorialLevel2RefreshSunflower
            })
        }
        TutorialMoresunPlantSunflower | TutorialMoresunRefreshSunflower => {
            Some(if board.packet_can_pick_up(1) {
                TutorialMoresunPickUpSunflower
            } else {
                TutorialMoresunRefreshSunflower
            })
        }
        TutorialShovelDig => Some(TutorialShovelPickup),
        _ => None,
    };
    let effects = match next {
        Some(next) => set_tutorial_state(board, next, shovel),
        None => Vec::new(),
    };
    // ref: Challenge::ClearCursor (Challenge.cpp:1120-1131) -- the
    // whack-a-zombie level puts the hammer back whenever the cursor would go
    // empty, until the level award is already in flight.
    if board.is_whack_a_zombie_level() && !crate::level_end::has_level_award_dropped(board) {
        board.cursor_tool = Some(CursorTool::Hammer);
    }
    effects
}

/// ref: Board::MouseDownWithPlant (3587-3592) + MouseDownWithTool (3984-3988)
/// -- a right click puts whatever the cursor holds back.
///
/// A seed returns to its packet still charged (`RefreshSeedPacketFromCursor`);
/// a tool leaves the hand through `ClearCursor`. Both clear the hand, which is
/// what can step the tutorial back a line, and both play FOLEY_DROP.
pub fn cancel_cursor_with_effects(
    board: &mut Board,
    shovel: ShovelButtonRect,
) -> (ClickOutcome, Vec<TutorialEffect>) {
    let mut effects = Vec::new();
    let mut dropped = false;
    // ref: MouseDownCobcannonFire with theClickCount < 0 (3566-3583) -- a right
    // click drops the target cursor without touching a seed or a tool and
    // without the drop foley.
    if board.cursor_cobcannon.is_some() {
        effects.extend(clear_cursor(board, shovel));
        return (ClickOutcome::Dropped, effects);
    }
    if board.cursor_plant.is_some() {
        // ref: 2001-2006 -- the packet becomes usable again, then ClearCursor
        board.refresh_seed_packet_from_cursor();
        effects.extend(clear_cursor(board, shovel));
        dropped = true;
    }
    if board.cursor_tool == Some(CursorTool::Shovel) {
        // ref: 3984-3988 -> ClearCursor (4519-4558). The hammer is not a
        // droppable tool: the C++ only clears the tools of MouseDownWithTool.
        effects.extend(clear_cursor(board, shovel));
        dropped = true;
    }
    if !dropped {
        return (ClickOutcome::Nothing, effects);
    }
    board.pending_sounds.push("FOLEY_DROP");
    (ClickOutcome::Dropped, effects)
}

/// ref: the right-click clear, outcome-only entry point used by tests and
/// callers that do not drive tutorial effects.
pub fn cancel_cursor(board: &mut Board) -> ClickOutcome {
    cancel_cursor_with_effects(board, ShovelButtonRect::default()).0
}
/// ref: Board::IsPlantInGoldWateringCanRange (Board.cpp:3039-3060) -- the
/// plant is the top of its square and its centre sits inside the 160x160
/// box around the pointer.
fn is_plant_in_gold_water_can_range(board: &Board, mouse_x: i32, mouse_y: i32, index: u32) -> bool {
    use crate::enums::PlantPriority;
    let Some(plant) = board.plants.get_at(index) else {
        return false;
    };
    if board.get_top_plant_at(plant.plant_col, plant.row, PlantPriority::TopplantZenToolOrder)
        != Some(index as usize)
    {
        return false;
    }
    let cx = plant.x + 40;
    let cy = plant.y + 40;
    cx >= mouse_x - 70 && cx < mouse_x + 90 && cy >= mouse_y - 80 && cy < mouse_y + 80
}

/// ref: Board::GetSeedTypeInCursor (Board.cpp:4251-4269) -- the seed the
/// cursor holds: the held zen potted plant's seed, else the plant in hand
/// (the imitater resolves to the copied type).
fn cursor_seed_type(board: &Board) -> SeedType {
    if board.game_mode == GameMode::GamemodeChallengeZenGarden
        && board.zen.cursor_tool == crate::zen_garden::ZenTool::WheelBarrow
    {
        if let Some(index) = crate::zen_garden::get_potted_plant_in_wheelbarrow(board) {
            if let Some(plant) = board.zen.plants.get(index) {
                return plant.seed_type;
            }
        }
    }
    if let Some(cursor) = board.cursor_plant {
        return if cursor.seed_type == SeedType::SeedImitater {
            cursor.imitater_type
        } else {
            cursor.seed_type
        };
    }
    SeedType::SeedNone
}

/// ref: Board::UpdateMousePosition (Board.cpp:3099-3193) + HighlightPlantsForMouse
/// (3062-3097) -- the per-tick plant highlight pass. `x`/`y` are board-local
/// mouse coordinates (mLastMouseX - mX).
pub fn update_plant_highlight(board: &mut Board, x: i32, y: i32) {
    use crate::enums::PlantPriority;
    use crate::zen_garden::ZenTool;
    // ref: 3109-3114 -- clear every live plant first
    for index in 0..board.plants.max_used_count() {
        if let Some(plant) = board.plants.get_at_mut(index) {
            if !plant.dead {
                plant.highlighted = false;
            }
        }
    }
    let in_zen = board.game_mode == GameMode::GamemodeChallengeZenGarden;
    let zen_tool = board.zen.cursor_tool;
    // ref: 3145-3157 -- the tool cursors that highlight their target
    let wheelbarrow_empty = in_zen
        && zen_tool == ZenTool::WheelBarrow
        && crate::zen_garden::get_potted_plant_in_wheelbarrow(board).is_none();
    let tool_cursor = board.cursor_tool == Some(CursorTool::Shovel)
        || (in_zen
            && match zen_tool {
                ZenTool::WateringCan
                | ZenTool::GoldWateringCan
                | ZenTool::Fertilizer
                | ZenTool::BugSpray
                | ZenTool::Phonograph
                | ZenTool::Chocolate
                | ZenTool::Glove
                | ZenTool::MoneySign => true,
                ZenTool::WheelBarrow => wheelbarrow_empty,
                ZenTool::Normal => false,
            });
    if tool_cursor {
        // ref: 3064-3080 -- the gold watering can lights up every plant in
        // its area; the pot under each highlighted plant lights up too
        let gold_can = in_zen
            && matches!(zen_tool, ZenTool::WateringCan | ZenTool::GoldWateringCan)
            && board
                .zen
                .purchases
                .get(crate::enums::StoreItem::StoreItemGoldWateringcan as usize)
                .copied()
                .unwrap_or(0)
                != 0;
        if gold_can {
            let hits: Vec<u32> = (0..board.plants.max_used_count())
                .filter(|index| is_plant_in_gold_water_can_range(board, x, y, *index))
                .collect();
            for index in hits {
                let cell = board.plants.get_at(index).map(|p| (p.plant_col, p.row));
                if let Some(plant) = board.plants.get_at_mut(index) {
                    plant.highlighted = true;
                }
                if let Some((col, row)) = cell {
                    // ref: 3073-3077 -- the flower pot under it highlights too
                    if let Some(pot) =
                        board.get_top_plant_at(col, row, PlantPriority::TopplantOnlyUnderPlant)
                    {
                        if let Some(plant) = board.plants.get_at_mut(pot as u32) {
                            plant.highlighted = true;
                        }
                    }
                }
            }
        } else if let Some(hit) = tool_hit_test(board, x, y) {
            // ref: 3083-3095 -- the tool's target; in the zen garden its pot
            // under the plant highlights too
            let cell = board
                .plants
                .get_at(hit as u32)
                .map(|p| (p.plant_col, p.row));
            if let Some(plant) = board.plants.get_at_mut(hit as u32) {
                plant.highlighted = true;
            }
            if in_zen {
                if let Some((col, row)) = cell {
                    if let Some(pot) =
                        board.get_top_plant_at(col, row, PlantPriority::TopplantOnlyUnderPlant)
                    {
                        if let Some(plant) = board.plants.get_at_mut(pot as u32) {
                            plant.highlighted = true;
                        }
                    }
                }
            }
        }
        return;
    }
    // ref: 3160-3192 -- the seed-cursor hints
    let seed = cursor_seed_type(board);
    let highlight_top = |board: &mut Board, grid_x: i32, grid_y: i32, priority: PlantPriority, wanted: Option<SeedType>, asleep: bool| {
        if board.can_plant_at(grid_x, grid_y, seed) != PlantingReason::PlantingOk {
            return;
        }
        if let Some(index) = board.get_top_plant_at(grid_x, grid_y, priority) {
            let matches = board
                .plants
                .get_at(index as u32)
                .is_some_and(|plant| {
                    wanted.map_or(true, |seed_type| plant.seed_type == seed_type)
                        && (!asleep || plant.is_asleep)
                });
            if matches {
                if let Some(plant) = board.plants.get_at_mut(index as u32) {
                    plant.highlighted = true;
                }
            }
        }
    };
    if seed == SeedType::SeedInstantCoffee {
        let grid_x = board.planting_pixel_to_grid_x(x, y, seed);
        let grid_y = board.planting_pixel_to_grid_y(x, y, seed);
        highlight_top(board, grid_x, grid_y, PlantPriority::TopplantOnlyNormalPosition, None, true);
    } else if matches!(seed, SeedType::SeedWallnut | SeedType::SeedTallnut) {
        let grid_x = board.planting_pixel_to_grid_x(x, y, seed);
        let grid_y = board.planting_pixel_to_grid_y(x, y, seed);
        highlight_top(board, grid_x, grid_y, PlantPriority::TopplantOnlyPumpkin, Some(seed), false);
    } else if seed == SeedType::SeedPumpkinshell {
        let grid_x = board.planting_pixel_to_grid_x(x, y, seed);
        let grid_y = board.planting_pixel_to_grid_y(x, y, seed);
        highlight_top(
            board,
            grid_x,
            grid_y,
            PlantPriority::TopplantOnlyNormalPosition,
            Some(seed),
            false,
        );
    }
}
/// ref: Board::MouseDown (4363-4460) -- a coin pick-up, a packet pick-up or a
/// planting, with the tutorial writes the packet click and the planting make.
///
/// `shovel` only feeds the shovel-tutorial arrow position; the seed-packet
/// arrows are derived from the bank.
pub fn board_mouse_down_with_effects(
    board: &mut Board,
    x: i32,
    y: i32,
    shovel: ShovelButtonRect,
) -> (ClickOutcome, Vec<TutorialEffect>) {
    // ref: 4415-4424 -- with the cob cannon target cursor active a click on
    // the lawn fires the picked cannon; the C++ hit test skips coins and
    // plants in that cursor state, so this branch runs before the coin test.
    if board.cursor_cobcannon.is_some() {
        let effects = mouse_down_cobcannon_fire(board, x, y, shovel);
        return (ClickOutcome::CobcannonFired, effects);
    }
    // ref: 4420-4440 -- a coin under the pointer starts its flight
    if let Some(index) = coin_at(board, x, y) {
        // ref: Coin::Collect's COIN_USABLE_SEED_PACKET branch (1246-1257) --
        // the packet becomes a plant cursor instead of flying to the bank.
        let usable_seed = board.coins.get_at(index as u32).and_then(|coin| {
            if coin.coin_type == CoinType::CoinUsableSeedPacket
                && !coin.is_being_collected
                && coin.fade_count == 0
            {
                Some(coin.usable_seed_type)
            } else {
                None
            }
        });
        if let Some(seed) = usable_seed {
            if let Some(coin) = board.coins.get_at_mut(index as u32) {
                coin.is_being_collected = true;
                coin.collect_x = coin.pos_x;
                coin.collect_y = coin.pos_y;
            }
            board.cursor_plant = Some(CursorPlant {
                seed_type: seed,
                imitater_type: SeedType::SeedNone,
                seed_bank_index: -1,
            });
            board.cursor_usable_coin = Some(index as u32);
            board.pending_sounds.push("SOUND_SEEDLIFT");
            return (ClickOutcome::PickedUpUsableSeed, Vec::new());
        }
        let mut collected_coin = None;
        if let Some(coin) = board.coins.get_at_mut(index as u32) {
            if !coin.is_being_collected && coin.fade_count == 0 {
                coin.is_being_collected = true;
                coin.collect_x = coin.pos_x;
                coin.collect_y = coin.pos_y;
                collected_coin = Some((coin.is_sun(), coin.coin_type));
            }
        }
        if let Some((is_sun, coin_type)) = collected_coin {
            let mut effects = Vec::new();
            // ref: Coin::Collect (1266-1277) -- a sun that makes a packet
            // affordable is what flashes it, and the same FlashIfReady call is
            // what advances a seed lesson waiting on that packet's recharge.
            if is_sun && !board.has_conveyor_belt_seed_bank() {
                let sun = crate::coin::sun_value(coin_type);
                let packets = board.seed_bank.num_packets.max(0) as usize;
                for i in 0..packets.min(board.seed_packets.len()) {
                    let packet_type = board.seed_packets[i].packet_type;
                    let imitater_type = board.seed_packets[i].imitater_type;
                    let cost = board.current_plant_cost(packet_type, imitater_type);
                    let profit = board.base.sun_money + board.count_sun_being_collected() - cost;
                    if profit >= 0 && profit < sun {
                        effects.extend(flash_packet_if_ready(board, i));
                    }
                }
            }
            // ref: Coin::MouseDown (1392-1393) -> Coin::PlayCollectSound
            // (1329-1369) -- the pickup sound depends on what was clicked.
            let sound = match coin_type {
                CoinType::CoinUsableSeedPacket => "SOUND_SEEDLIFT",
                CoinType::CoinSilver | CoinType::CoinGold => "FOLEY_COIN",
                CoinType::CoinDiamond => "SOUND_DIAMOND",
                CoinType::CoinSun | CoinType::CoinSmallsun | CoinType::CoinLargesun => "FOLEY_SUN",
                CoinType::CoinChocolate
                | CoinType::CoinPresentPlant
                | CoinType::CoinPresentMinigames
                | CoinType::CoinPresentPuzzleMode
                | CoinType::CoinPresentSurvivalMode
                | CoinType::CoinAwardPresent
                | CoinType::CoinAwardChocolate => "FOLEY_PRIZE",
                _ => "",
            };
            if !sound.is_empty() {
                board.pending_sounds.push(sound);
            }
            // ref: Coin::Collect (1259-1262) -- picking up money shows the
            // balance plaque for 1000 ticks (Board.h:347 default argument).
            if matches!(
                coin_type,
                CoinType::CoinSilver | CoinType::CoinGold | CoinType::CoinDiamond
            ) {
                board.show_coin_bank(1000);
            }
            // ref: Coin::Collect (1286-1289) -- first-time adventure 2-1 (level
            // 11) teaches the player that money is clickable, once.
            if board.is_first_time_adventure_mode(board.finished_adventure)
                && board.base.level == 11
                && matches!(coin_type, CoinType::CoinGold | CoinType::CoinSilver)
            {
                effects.extend(display_advice(
                    board,
                    "[ADVICE_CLICKED_ON_COIN]",
                    MessageStyle::MessageStyleHintFast,
                    AdviceType::AdviceClickedOnCoin,
                ));
            }
            // ref: Coin::MouseDown (1395-1398) -- the first level acknowledges
            // the sun click with its own one-shot advice line.
            if board.is_first_time_adventure_mode(board.finished_adventure) && board.base.level == 1
            {
                effects.extend(display_advice(
                    board,
                    "[ADVICE_CLICKED_ON_SUN]",
                    MessageStyle::MessageStyleTutorialLevel1Stay,
                    AdviceType::AdviceClickedOnSun,
                ));
            }
            return (ClickOutcome::CollectedCoin, effects);
        }
    }

    // ref: 4451 -- the seed in hand gets planted
    if board.cursor_plant.is_some() {
        return mouse_down_with_plant_with_effects(board, x, y, shovel);
    }

    // ref: Challenge::MouseDown's scary-pot branch (1091-1095) -- only the
    // normal cursor reaches here (the hit test rejects a held seed/tool).
    if let Some(pot_id) = crate::challenge::scary_potter_hit_test(board, x, y) {
        if crate::challenge::scary_potter_mallet_pot(board, pot_id) {
            return (ClickOutcome::MalletPot, Vec::new());
        }
    }

    // ref: 4460 -- a packet in the bank is picked up
    if let Some(index) = packet_at(board, x, y) {
        if board.packet_can_pick_up(index) {
            let packet = &mut board.seed_packets[index as usize];
            packet.active = false;
            let packet_type = packet.packet_type;
            let imitater_type = packet.imitater_type;
            // ref: SeedPacket::MouseDown (830-836) -- `mCursorType =
            // CURSOR_TYPE_PLANT_FROM_BANK`: the seed replaces the hammer in
            // the single cursor-type field.
            board.cursor_tool = None;
            board.cursor_cobcannon = None;
            board.cursor_plant = Some(CursorPlant {
                seed_type: packet_type,
                imitater_type,
                seed_bank_index: index,
            });
            // ref: SeedPacket::MouseDown (837-866) -- lifting the card advances
            // the lesson held by that card
            use TutorialState::*;
            let next = match board.base.tutorial_state {
                TutorialLevel1PickUpPeashooter => Some(TutorialLevel1PlantPeashooter),
                TutorialLevel2PickUpSunflower => Some(if packet_type == SeedType::SeedSunflower {
                    TutorialLevel2PlantSunflower
                } else {
                    TutorialLevel2RefreshSunflower
                }),
                TutorialMoresunPickUpSunflower => Some(if packet_type == SeedType::SeedSunflower {
                    TutorialMoresunPlantSunflower
                } else {
                    TutorialMoresunRefreshSunflower
                }),
                // ref: 863-866 -- whichever whack-a-zombie seed step is waiting
                TutorialWhackAZombiePickSeed | TutorialWhackAZombieBeforePickSeed => {
                    Some(TutorialWhackAZombieCompleted)
                }
                _ => None,
            };
            let effects = match next {
                Some(next) => set_tutorial_state(board, next, shovel),
                None => Vec::new(),
            };
            return (ClickOutcome::PickedUp { packet: index }, effects);
        }
        // ref: 749-771 -- a card that refuses the click answers with the buzzer,
        // and an unaffordable one also flashes the sun counter red so the
        // player can see why nothing happened
        board.pending_sounds.push("SOUND_BUZZER");
        let packet = &board.seed_packets[index as usize];
        let cost = board.current_plant_cost(packet.packet_type, packet.imitater_type);
        let unpaid = packet.active
            && !board.has_conveyor_belt_seed_bank()
            && !board.can_take_sun_money(cost);
        if unpaid {
            board.base.out_of_money_counter = OUT_OF_MONEY_COUNTER;
        }
    }
    // ref: 4486-4488 -- a plant click goes to Plant::MouseDown. The only
    // reaction the port needs is a READY cob cannon: Plant::MouseDown
    // (4184-4201) clears the cursor and enters the target mode with a
    // 30-tick misclick guard around the click position.
    if let Some(index) = plant_at_for_click(board, x, y) {
        if board.plants.get_at(index as u32).is_some_and(|p| {
            p.seed_type == SeedType::SeedCobcannon && p.state == PlantState::CobcannonReady
        }) {
            let effects = clear_cursor(board, shovel);
            board.cursor_cobcannon = Some(index);
            board.base.cob_cannon_cursor_delay_counter = 30;
            board.base.cob_cannon_mouse_x = x;
            board.base.cob_cannon_mouse_y = y;
            return (ClickOutcome::CobcannonTargeted, effects);
        }
    }
    (ClickOutcome::Nothing, Vec::new())
}

/// ref: Board::MouseHitTestPlant (4052-4106) with TOPPLANT_DIGGING_ORDER --
/// the plant under a click. The port only uses it for the cob cannon
/// selection; a cob cannon spans two columns and plants_on_lawn accounts for
/// that.
fn plant_at_for_click(board: &Board, x: i32, y: i32) -> Option<usize> {
    let grid_x = board.pixel_to_grid_x(x);
    let grid_y = board.pixel_to_grid_y(x, y);
    if !(0..crate::board::MAX_GRID_SIZE_X as i32).contains(&grid_x)
        || !(0..crate::board::MAX_GRID_SIZE_Y as i32).contains(&grid_y)
    {
        return None;
    }
    let on_lawn = board.plants_on_lawn(grid_x, grid_y);
    on_lawn.normal_plant.or(on_lawn.under_plant)
}

/// ref: Board::MouseDownCobcannonFire (3564-3583) -- the target cursor's
/// click. Only a click on the lawn (y >= 80) fires; a click within 100 px of
/// the crosshair while the 30-tick delay still runs is ignored (the misclick
/// guard), and the cursor is cleared either way.
fn mouse_down_cobcannon_fire(
    board: &mut Board,
    x: i32,
    y: i32,
    shovel: ShovelButtonRect,
) -> Vec<TutorialEffect> {
    if y >= 80 {
        let dx = x - board.base.cob_cannon_mouse_x;
        let dy = y - board.base.cob_cannon_mouse_y;
        let guarded = board.base.cob_cannon_cursor_delay_counter > 0
            && ((dx as f32) * (dx as f32) + (dy as f32) * (dy as f32)).sqrt() < 100.0;
        if !guarded {
            if let Some(index) = board.cursor_cobcannon {
                if let Some(mut plant) = board.plants.get_at(index as u32).cloned() {
                    plant.cobcannon_fire(x, y);
                    if let Some(slot) = board.plants.get_at_mut(index as u32) {
                        *slot = plant;
                    }
                }
            }
        }
    }
    clear_cursor(board, shovel)
}

/// ref: Board::MouseDown (4363-4460) -- outcome-only entry point for callers
/// that do not drive tutorial effects.
pub fn board_mouse_down(board: &mut Board, x: i32, y: i32) -> ClickOutcome {
    board_mouse_down_with_effects(board, x, y, ShovelButtonRect::default()).0
}

/// A board click with the tool half of `mCursorObject` considered.
///
/// // ref: Board::MouseDown (4363-4460) -- the C++ hit-tests the shovel plate
/// (4128-4140) and, with the tool in hand, digs through `MouseDownWithTool`
/// (3982-4024) before any of the packet logic runs. The rect comes from the
/// shell because its size is `IMAGE_SHOVELBANK`'s.
pub fn board_mouse_down_with_tool(
    board: &mut Board,
    x: i32,
    y: i32,
    shovel: ShovelButtonRect,
) -> (ClickOutcome, Vec<TutorialEffect>) {
    // ref: 4128-4140 -- whether the click lands on the shovel plate at all.
    // The plate needs mShowShovel; whether the board accepts the press is
    // checked below, because a tool in hand still gets its MouseDown first.
    let on_shovel_plate = board.base.show_shovel
        && x >= shovel.x
        && x < shovel.x + shovel.width
        && y >= shovel.y
        && y < shovel.y + shovel.height;
    // ref: Challenge::MouseDown (1074-1079) -- on a whack-a-zombie level a
    // hammer click whose hit test finds no object swings at the zombies. The
    // hammer's own hit test only finds the menu / store plates, seed packets
    // and coins (Board.cpp:4117-4165; MouseHitTestPlant returns false for the
    // hammer at 4054-4055); the shovel plate is another hit object, so a
    // swing is only allowed away from it. The shell already consumed the
    // menu click.
    if board.is_whack_a_zombie_level()
        && board.cursor_tool == Some(CursorTool::Hammer)
        && !on_shovel_plate
        && packet_at(board, x, y).is_none()
        && coin_at(board, x, y).is_none()
    {
        return mouse_down_whack_a_zombie(board, x, y, shovel);
    }
    // ref: 4436-4448 -- Board::MouseDown dispatches a tool in hand before the
    // hit object's switch. A shovel already in hand therefore never picks
    // itself up again: a click on its own plate is a dig at an empty square,
    // which drops it through MouseDownWithTool's ClearCursor.
    if board.cursor_tool == Some(CursorTool::Shovel) {
        return mouse_down_with_tool(board, x, y, shovel);
    }
    // ref: 4136-4140 + 4561-4579 -- the shovel plate takes the click only
    // while the board accepts button interaction. A seed in hand is
    // CURSOR_TYPE_PLANT_FROM_BANK, so the plate is inert and the click falls
    // through to MouseDownWithPlant (which puts the seed back when the
    // pointer is off the lawn).
    if on_shovel_plate && can_interact_with_board_buttons(board) {
        let effects = pick_up_tool(board, CursorTool::Shovel, shovel);
        return (ClickOutcome::PickedUpTool, effects);
    }
    board_mouse_down_with_effects(board, x, y, shovel)
}

/// ref: Board::CanInteractWithBoardButtons (Board.cpp:4561-4579) -- the
/// board-level gates on button interaction. The C++ also refuses while a
/// dialog is up and unless the mode is UPSELL or crazy Dave is OFF; the
/// dialog count and Dave's state live in the app shell (pvz-ui), which routes
/// its modal clicks before they reach the board, so the port checks the
/// board's own switches here.
pub fn can_interact_with_board_buttons(board: &Board) -> bool {
    if board.base.board_fade_out_counter >= 0 {
        return false;
    }
    if board.base.paused {
        return false;
    }
    // ref: 4570-4573 -- only the normal pointer, the hammer and the cob
    // cannon target cursor count as free hands
    let free_hand = board.cursor_plant.is_none()
        && matches!(board.cursor_tool, None | Some(CursorTool::Hammer));
    if !free_hand {
        return false;
    }
    if board.challenge.challenge_state == crate::enums::ChallengeState::StatechallengeZenFading {
        return false;
    }
    true
}

/// ref: the coin hit test of Board::MouseDown
fn coin_at(board: &Board, x: i32, y: i32) -> Option<usize> {
    for (id, coin) in board.coins.iter() {
        if coin.dead || coin.is_being_collected || coin.fade_count != 0 {
            continue;
        }
        // ref: Coin::MouseHitTest (1435-1441) -- a usable seed packet is not
        // clickable while another cursor is in hand.
        if coin.coin_type == CoinType::CoinUsableSeedPacket
            && !board.is_whack_a_zombie_level()
            && (board.cursor_plant.is_some()
                || board.cursor_tool.is_some()
                || board.cursor_cobcannon.is_some())
        {
            continue;
        }
        // ref: the C++ compares against the coin's own art-sized rect; the port
        // uses `hit_rect`, which widens a level award around its centre
        let rect = coin.hit_rect();
        if x >= rect.x && x < rect.x + rect.width && y >= rect.y && y < rect.y + rect.height {
            return Some(id.index() as usize);
        }
    }
    None
}

/// What the in-level seed packet tooltip shows.
/// // ref: Board::UpdateToolTip (Board.cpp:3282-3561), the seed-packet branch
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeedPacketTip {
    /// index into the board's packet array
    pub packet_index: i32,
    /// the resolved seed (an Imitater reports its mimic)
    pub use_seed_type: SeedType,
    /// the localized label key: the plant name, or the hand-written key the
    /// original uses for zombie seeds and the special challenge buttons
    pub label_key: String,
    /// what SetWarningText gets: "" when the card is ready, affordable and
    /// legal on this level
    pub warning_key: &'static str,
    /// the card's absolute top-left, so the caller can centre the box over it
    /// the way the original does (3359-3360)
    pub packet_x: i32,
    pub packet_y: i32,
}

/// ref: Board::UpdateToolTip (3349-3561) -- the tooltip facts for the packet
/// under the pointer, or None when no card is there.
pub fn seed_packet_tip(board: &Board, x: i32, y: i32) -> Option<SeedPacketTip> {
    let index = packet_at(board, x, y)?;
    let packet = &board.seed_packets[index as usize];
    let use_seed_type = if packet.packet_type == SeedType::SeedImitater
        && packet.imitater_type != SeedType::SeedNone
    {
        packet.imitater_type
    } else {
        packet.packet_type
    };

    // ref: 3478-3520 -- the warning ladder, in the original's order
    let cost = board.current_plant_cost(packet.packet_type, packet.imitater_type);
    let beghouled = matches!(
        board.game_mode,
        GameMode::GamemodeChallengeBeghouled | GameMode::GamemodeChallengeBeghouledTwist
    );
    let warning_key = if !packet.active && beghouled {
        if use_seed_type == SeedType::SeedBeghouledButtonCrater {
            "[BEGHOULED_NO_CRATERS]"
        } else {
            "[BEGHOULED_SEED_ALREADY_PURCHASED]"
        }
    } else if !packet.active {
        "[WAITING_FOR_SEED]"
    } else if !board.can_take_sun_money(cost)
        && !board.has_conveyor_belt_seed_bank()
        && !board.is_slot_machine_level()
    {
        "[NOT_ENOUGH_SUN]"
    } else if !board.planting_requirements_met(use_seed_type) {
        match use_seed_type {
            SeedType::SeedGatlingpea => "[REQUIRES_REPEATER]",
            SeedType::SeedWintermelon => "[REQUIRES_MELONPULT]",
            SeedType::SeedTwinsunflower => "[REQUIRES_SUNFLOWER]",
            SeedType::SeedSpikerock => "[REQUIRES_SPIKEWEED]",
            SeedType::SeedCobcannon => "[REQUIRES_KERNELPULTS]",
            SeedType::SeedGoldMagnet => "[REQUIRES_MAGNETSHROOM]",
            SeedType::SeedGloomshroom => "[REQUIRES_FUMESHROOM]",
            SeedType::SeedCattail => "[REQUIRES_LILY_PAD]",
            _ => "",
        }
    } else {
        ""
    };

    Some(SeedPacketTip {
        packet_index: index,
        use_seed_type,
        label_key: seed_label_key(use_seed_type),
        warning_key,
        packet_x: packet.x + board.seed_bank.x + packet.offset_x,
        packet_y: packet.y + board.seed_bank.y,
    })
}

/// The label the tooltip prints for a seed.
/// // ref: the aUseSeedType ladder of Board::UpdateToolTip (3374-3476)
fn seed_label_key(seed: SeedType) -> String {
    use SeedType::*;
    let key = match seed {
        SeedBeghouledButtonShuffle => "[BEGHOULED_SHUFFLE_TOOLTIP]",
        SeedBeghouledButtonCrater => "[BEGHOULED_CRATER_TOOLTIP]",
        SeedSlotMachineSun => "[SLOT_MACHINE_SUN_TOOLTIP]",
        SeedSlotMachineDiamond => "[SLOT_MACHINE_DIAMOND_TOOLTIP]",
        SeedZombiquariumSnorkle => "[ZOMBIQUARIUM_SNORKEL_TOOLTIP]",
        SeedZombiquariumTrophy => "[ZOMBIQUARIUM_TROPHY_TOOLTIP]",
        SeedZombieNormal => "[ZOMBIE]",
        SeedZombieTrafficCone => "[CONEHEAD_ZOMBIE]",
        SeedZombiePolevaulter => "[POLE_VAULTING_ZOMBIE]",
        SeedZombiePail => "[BUCKETHEAD_ZOMBIE]",
        SeedZombieLadder => "[LADDER_ZOMBIE]",
        SeedZombieDigger => "[DIGGER_ZOMBIE]",
        SeedZombieBungee => "[BUNGEE_ZOMBIE]",
        SeedZombieFootball => "[FOOTBALL_ZOMBIE]",
        SeedZombieBalloon => "[BALLOON_ZOMBIE]",
        SeedZombieScreenDoor => "[SCREEN_DOOR_ZOMBIE]",
        SeedZomboni => "[ZOMBONI]",
        SeedZombiePogo => "[POGO_ZOMBIE]",
        SeedZombieDancer => "[DANCING_ZOMBIE]",
        SeedZombieGargantuar => "[GARGANTUAR]",
        SeedZombieImp => "[IMP]",
        // ref: 3474-3476 -- everything else is the plant's own name
        other => {
            return match crate::plant_table::plant_def(other) {
                Some(def) => format!("[{}]", def.name),
                None => "[UNKNOWN]".to_string(),
            }
        }
    };
    key.to_string()
}

/// ref: the packet hit test of Board::MouseDown (SeedPacket::CanPickUp)
pub fn packet_at(board: &Board, x: i32, y: i32) -> Option<i32> {
    for index in 0..board.seed_bank.num_packets {
        if index >= board.seed_packets.len() as i32 {
            break;
        }
        let packet = &board.seed_packets[index as usize];
        if packet.packet_type == SeedType::SeedNone {
            continue;
        }
        let px = packet.x + board.seed_bank.x + packet.offset_x;
        let py = packet.y + board.seed_bank.y;
        if x >= px
            && x < px + crate::constants::SEED_PACKET_WIDTH
            && y >= py
            && y < py + crate::constants::SEED_PACKET_HEIGHT
        {
            return Some(index);
        }
    }
    None
}

/// ref: Board::MouseDownWithPlant (3585-3950) -- the planting itself, with the
/// tutorial writes the planting and the following ClearCursor make.
pub fn mouse_down_with_plant_with_effects(
    board: &mut Board,
    x: i32,
    y: i32,
    shovel: ShovelButtonRect,
) -> (ClickOutcome, Vec<TutorialEffect>) {
    let mut effects = Vec::new();
    let Some(cursor) = board.cursor_plant else {
        return (ClickOutcome::Nothing, effects);
    };
    let planting_seed = board.seed_type_in_cursor();

    // ref: 3601-3609 -- the square under the pointer. A click off the lawn
    // puts the packet back through RefreshSeedPacketFromCursor, whose own
    // ClearCursor (2006) steps the lesson back if it was waiting for a plant.
    let grid_x = board.pixel_to_grid_x(x);
    let grid_y = board.pixel_to_grid_y(x, y);
    if grid_x < 0
        || grid_x >= MAX_GRID_SIZE_X as i32
        || grid_y < 0
        || grid_y >= MAX_GRID_SIZE_Y as i32
    {
        board.refresh_seed_packet_from_cursor();
        effects.extend(clear_cursor(board, shovel));
        board.pending_sounds.push("FOLEY_DROP");
        return (ClickOutcome::Dropped, effects);
    }

    // ref: 3611-3612 -- the lawn rules
    if board.can_plant_at(grid_x, grid_y, planting_seed) != PlantingReason::PlantingOk {
        // ref: 3742-3746 -- the glove and every whack-a-zombie level put the
        // seed straight back on its packet (RefreshSeedPacketFromCursor
        // clears the cursor, so the challenge hands the hammer back) and
        // play the drop foley
        if board.is_whack_a_zombie_level() {
            board.refresh_seed_packet_from_cursor();
            effects.extend(clear_cursor(board, shovel));
            board.pending_sounds.push("FOLEY_DROP");
        }
        return (ClickOutcome::NotHere, effects);
    }

    // ref: 3774-3780 -> 3840-3846 -- only a seed lifted from the bank costs
    // sun; a plant taken out of a usable seed-packet coin is free.
    if !board.has_conveyor_belt_seed_bank() && board.cursor_usable_coin.is_none() {
        let cost = board.current_plant_cost(planting_seed, cursor.imitater_type);
        if !board.take_sun_money(cost) {
            return (ClickOutcome::NotEnoughSun, effects);
        }
    }

    // ref: 3782-3830 -- upgrades and same-type replacements free the square
    replace_plant_for(board, grid_x, grid_y, planting_seed);

    // ref: 3847-3860 -- the plant lands and the packet starts recharging
    add_plant(
        board,
        grid_x,
        grid_y,
        cursor.seed_type,
        cursor.imitater_type,
    );
    if let Some(coin_index) = board.cursor_usable_coin.take() {
        // ref: Board::MouseDownWithPlant (3840-3846) -- the coin dies with
        // the plant it paid for.
        if let Some(coin) = board.coins.get_at_mut(coin_index) {
            coin.die();
        }
    } else {
        packet_was_planted(board, cursor.seed_bank_index);
    }
    // ref: 3894-3942 -- the lesson follows the plant that just landed
    effects.extend(planting_tutorial_effects(board, planting_seed, shovel));
    // ref: 3944-3947 -- the wall-nut leaves the player's hand with the bowling
    // sound on a bowling board
    if board.is_wallnut_bowling_level() {
        board.pending_sounds.push("SOUND_BOWLING");
    }
    // ref: 3949 ClearCursor
    effects.extend(clear_cursor(board, shovel));
    (
        ClickOutcome::Planted {
            col: grid_x,
            row: grid_y,
        },
        effects,
    )
}

/// ref: Board::MouseDownWithPlant (3585-3864) -- outcome-only entry point for
/// callers that do not drive tutorial effects.
pub fn mouse_down_with_plant(board: &mut Board, x: i32, y: i32) -> ClickOutcome {
    mouse_down_with_plant_with_effects(board, x, y, ShovelButtonRect::default()).0
}

/// ref: MouseDownWithPlant (3894-3942) -- the seed-tutorial branches that run
/// after a plant lands and before ClearCursor.
fn planting_tutorial_effects(
    board: &mut Board,
    planting_seed: SeedType,
    shovel: ShovelButtonRect,
) -> Vec<TutorialEffect> {
    use TutorialState::*;
    let mut effects = Vec::new();
    match board.base.tutorial_state {
        // ref: 3894-3897 -- the second peashooter completes the lesson
        TutorialLevel1PlantPeashooter => {
            let next = if board.plants.size() >= 2 {
                TutorialLevel1Completed
            } else {
                TutorialLevel1RefreshPeashooter
            };
            effects.extend(set_tutorial_state(board, next, shovel));
        }
        // ref: 3898-3925 -- 1-2 counts sunflowers and waits for the next card
        TutorialLevel2PlantSunflower => {
            let sunflowers = board.count_sun_flowers();
            if planting_seed == SeedType::SeedSunflower && sunflowers == 2 {
                effects.extend(display_advice(
                    board,
                    "[ADVICE_MORE_SUNFLOWERS]",
                    MessageStyle::MessageStyleTutorialLevel2,
                    AdviceType::AdviceNone,
                ));
                let next = if board.packet_can_pick_up(1) {
                    TutorialLevel2PickUpSunflower
                } else {
                    TutorialLevel2RefreshSunflower
                };
                effects.extend(set_tutorial_state(board, next, shovel));
            } else if sunflowers >= 3 {
                effects.extend(set_tutorial_state(board, TutorialLevel2Completed, shovel));
            } else if board.packet_can_pick_up(1) {
                effects.extend(set_tutorial_state(
                    board,
                    TutorialLevel2PickUpSunflower,
                    shovel,
                ));
            } else {
                effects.extend(set_tutorial_state(
                    board,
                    TutorialLevel2RefreshSunflower,
                    shovel,
                ));
            }
        }
        // ref: 3926-3942 -- the level 3-4/6-7 reminder ends at three sunflowers
        TutorialMoresunPlantSunflower => {
            if board.count_sun_flowers() >= 3 {
                effects.extend(set_tutorial_state(board, TutorialMoresunCompleted, shovel));
                effects.extend(display_advice(
                    board,
                    "[ADVICE_PLANT_SUNFLOWER5]",
                    MessageStyle::MessageStyleTutorialLater,
                    AdviceType::AdvicePlantSunflower5,
                ));
                board.base.tutorial_timer = -1;
            } else if board.packet_can_pick_up(1) {
                effects.extend(set_tutorial_state(
                    board,
                    TutorialMoresunPickUpSunflower,
                    shovel,
                ));
            } else {
                effects.extend(set_tutorial_state(
                    board,
                    TutorialMoresunRefreshSunflower,
                    shovel,
                ));
            }
        }
        _ => {}
    }
    effects
}

/// ref: 3789-3830 -- the plants the new seed replaces.
fn replace_plant_for(board: &mut Board, grid_x: i32, grid_y: i32, seed_type: SeedType) {
    let on_lawn = board.plants_on_lawn(grid_x, grid_y);
    let mut doomed: Vec<usize> = Vec::new();
    if let Some(index) = on_lawn.normal_plant {
        if let Some(plant) = board.plants.get_at(index as u32) {
            let from = plant.seed_type;
            // ref: 3789-3797 (upgrades) and 3798-3804 (a same-type wall-nut
            // gets replaced rather than stacked)
            let upgrade = plant_can_upgrade_to(from, seed_type);
            let same_wall = matches!(seed_type, SeedType::SeedWallnut | SeedType::SeedTallnut)
                && from == seed_type;
            if upgrade || same_wall {
                doomed.push(index);
            }
        }
    }
    if seed_type == SeedType::SeedPumpkinshell {
        if let Some(index) = on_lawn.pumpkin_plant {
            let same = board
                .plants
                .get_at(index as u32)
                .map(|p| p.seed_type == SeedType::SeedPumpkinshell)
                .unwrap_or(false);
            if same {
                doomed.push(index);
            }
        }
    }
    if seed_type == SeedType::SeedCobcannon {
        let right = board.plants_on_lawn(grid_x + 1, grid_y);
        if let Some(index) = right.normal_plant {
            doomed.push(index);
        }
    }
    if seed_type == SeedType::SeedCattail {
        if let Some(index) = on_lawn.under_plant {
            doomed.push(index);
        }
        if let Some(index) = on_lawn.normal_plant {
            doomed.push(index);
        }
    }
    // ref: 3796-3829 -- the C++ calls `Die()` on each replaced plant. Die is
    // what removes the plant's view effects (the plantern's lantern shine),
    // so marking the slot dead directly left the glow behind.
    for index in doomed {
        let Some(mut plant) = board.plants.get_at(index as u32).cloned() else {
            continue;
        };
        if plant.dead {
            continue;
        }
        plant.die(board);
        if let Some(slot) = board.plants.get_at_mut(index as u32) {
            *slot = plant;
        }
    }
}

// =====================================================================
// Zombie eating
// =====================================================================

impl Zombie {
    /// ref: GetZombieAttackRect (8318-8340) -- the bite rect in board space.
    pub fn bite_rect(&self) -> Rect {
        let mut rect = if matches!(
            self.zombie_phase,
            ZombiePhase::PhasePolevaulterInVault | ZombiePhase::PhaseDolphinInJump
        ) {
            Rect::new(-40, 0, 100, 115)
        } else {
            self.zombie_attack_rect
        };
        if self.is_walking_backwards() {
            rect.x = self.width - rect.x - rect.width;
        }
        Rect::new(
            self.pos_x as i32 + rect.x,
            self.pos_y as i32 + rect.y,
            rect.width,
            rect.height,
        )
    }

    /// ref: IsTangleKelpTarget -- dragged under by a tangle kelp. The full
    /// check (including the live kelp's target id) lives on the board; this
    /// is only the height half.
    pub fn is_tangle_kelp_target(&self) -> bool {
        self.zombie_height == ZombieHeight::HeightDraggedUnder
    }

    /// ref: CheckIfPreyCaught (6817-6857) -- the types and phases that never
    /// bite.
    pub fn can_bite(&self, board: &Board, zombie_index: usize) -> bool {
        if matches!(
            self.zombie_type,
            ZombieType::ZombieBungee
                | ZombieType::ZombieGargantuar
                | ZombieType::ZombieRedeyeGargantuar
                | ZombieType::ZombieZamboni
                | ZombieType::ZombieCatapult
                | ZombieType::ZombieBoss
        ) {
            return false;
        }
        if self.is_flying()
            || self.is_bouncing_pogo()
            || !self.has_head
            || board.zombie_is_tangle_kelp_target(zombie_index)
        {
            return false;
        }
        if matches!(
            self.zombie_phase,
            ZombiePhase::PhasePolevaulterInVault
                | ZombiePhase::PhasePolevaulterPreVault
                | ZombiePhase::PhaseNewspaperMaddening
                | ZombiePhase::PhaseDiggerRising
                | ZombiePhase::PhaseDiggerTunnelingPauseWithoutAxe
                | ZombiePhase::PhaseDiggerRiseWithoutAxe
                | ZombiePhase::PhaseDiggerStunned
                | ZombiePhase::PhaseRisingFromGrave
                | ZombiePhase::PhaseImpGettingThrown
                | ZombiePhase::PhaseImpLanding
                | ZombiePhase::PhaseDancerRising
                | ZombiePhase::PhaseDancerSnappingFingers
                | ZombiePhase::PhaseDancerSnappingFingersWithLight
                | ZombiePhase::PhaseDancerSnappingFingersHold
                | ZombiePhase::PhaseDolphinWalking
                | ZombiePhase::PhaseDolphinWalkingWithoutDolphin
                | ZombiePhase::PhaseDolphinIntoPool
                | ZombiePhase::PhaseDolphinRiding
                | ZombiePhase::PhaseDolphinInJump
                | ZombiePhase::PhaseSnorkelIntoPool
                | ZombiePhase::PhaseSnorkelWalking
                | ZombiePhase::PhaseLadderPlacing
        ) {
            return false;
        }
        if matches!(
            self.zombie_height,
            ZombieHeight::HeightGettingBungeeDropped
                | ZombieHeight::HeightUpLadder
                | ZombieHeight::HeightInToPool
                | ZombieHeight::HeightOutOfPool
                | ZombieHeight::HeightFalling
        ) {
            return false;
        }
        true
    }
}

/// ref: Zombie::UpdateZombieEating (6817-6895) -- find a plant and chew it.
///
/// Returns the plant index that was bitten, if any.
pub fn zombie_eating(
    board: &mut Board,
    zombie_index: usize,
    events: &mut Vec<GameEvent>,
) -> Option<usize> {
    let zombie = board.zombies.get_at(zombie_index as u32)?.clone();
    if !zombie.can_bite(board, zombie_index) {
        return None;
    }
    // ref: 6859-6867 -- the bite cadence, doubled while chilled
    let mut ticks_between = TICKS_BETWEEN_EATS;
    if zombie.chilled_counter > 0 {
        ticks_between *= 2;
    }
    if zombie.zombie_age % ticks_between != 0 {
        return None;
    }

    // ref: 6869-6874 -- a zombie of the other side in reach is bitten first:
    // this is how a hypnotised zombie fights its former allies, and how they
    // fight it back.
    if let Some(target_index) = find_zombie_target(board, &zombie) {
        eat_zombie(board, zombie_index, target_index, events);
        return None;
    }

    // ref: 6876-6884 -- a hypnotised zombie no longer eats plants
    if !zombie.mind_controlled {
        if let Some(plant_index) = find_plant_target(board, &zombie, PlantAttack::Chew) {
            eat_plant(board, zombie_index, plant_index, events);
            // ref: AnimateChewSound (4831-4843) -- the bite callback for an
            // awake hypno-shroom: the plant dies and the chewer is hypnotised.
            // The port has no reanimation timed events, so the trigger rides
            // on the same bite tick as the bite itself.
            let trigger = board
                .plants
                .get_at(plant_index as u32)
                .is_some_and(|plant| {
                    plant.seed_type == SeedType::SeedHypnoshroom && !plant.is_asleep
                });
            if trigger {
                trigger_hypnoshroom(board, zombie_index, plant_index, events);
            }
            return Some(plant_index);
        }
    }

    // ref: 6886-6889 -- iZombie's brain target (challenge layer) is not ported
    // ref: 6891-6894 -- nothing to bite: stop eating
    stop_eating_and_walk(board, zombie_index);
    None
}

/// ref: Zombie::StopEating (6793-6815) -> StartWalkAnim (6747-6753) ->
/// PickRandomSpeed (1165-1227).
///
/// Stopping a meal restarts the walk animation, and the walk animation rerolls
/// the zombie's speed. That reroll is what restores a hypnotised zombie from
/// the slow 0.17 chew speed set at the hypno-shroom trigger (Zombie.cpp:4840)
/// to an ordinary walk speed as soon as it starts walking again.
fn stop_eating_and_walk(board: &mut Board, zombie_index: usize) {
    let Some(zombie) = board.zombies.get_at(zombie_index as u32).cloned() else {
        return;
    };
    if !zombie.is_eating {
        return;
    }
    if let Some(slot) = board.zombies.get_at_mut(zombie_index as u32) {
        slot.stop_eating();
    }
    // ref: 6801-6806 -- the digger's tunnel and the snorkel never restart the
    // walk animation from StopEating
    if zombie.zombie_phase == ZombiePhase::PhaseDiggerTunneling
        || zombie.zombie_type == ZombieType::ZombieSnorkel
    {
        return;
    }
    let Some(mut zombie) = board.zombies.get_at(zombie_index as u32).cloned() else {
        return;
    };
    pick_random_speed(board, &mut zombie);
    if let Some(slot) = board.zombies.get_at_mut(zombie_index as u32) {
        *slot = zombie;
    }
}

/// ref: `UpdateZombiePogo` (Zombie.cpp:1430-1520) -- the pogo stick's
/// per-tick bounce.
///
/// The C++ calls this from `Zombie::Update` (4359-4366), after
/// UpdatePlaying, so `phase_counter` has already been decremented by the
/// time the curve below is evaluated. The bounce height, the pogo sample at
/// phase counter 5, the high-ground lift, the tall-nut bonk and the
/// high/forward bounce choice are all here. The C++ also resets the body
/// reanimation at `phase_counter == 7`; the view derives that from the
/// counter (render.rs).
pub fn update_zombie_pogo(board: &mut Board, zombie: &mut Zombie) {
    use ZombieHeight::*;
    use ZombiePhase::*;

    if zombie.is_dead_or_dying()
        || zombie.is_immobilized()
        || !zombie.is_bouncing_pogo()
        || zombie.zombie_height == HeightInToChimney
    {
        return;
    }

    // ref: 1436-1447 -- the bounce peak of each pogo phase
    let phase = zombie.zombie_phase;
    let mut height = 40.0f32;
    if phase as i32 >= PhasePogoHighBounce1 as i32
        && phase as i32 <= PhasePogoHighBounce6 as i32
    {
        height = 50.0 + 20.0 * (phase as i32 - PhasePogoHighBounce1 as i32) as f32;
    } else if phase == PhasePogoForwardBounce2 {
        height = 90.0;
    } else if phase == PhasePogoForwardBounce7 {
        height = 170.0;
    }
    // ref: 1448 -- PvzpAnimateCurveFloat(POGO_BOUNCE_TIME, 0, mPhaseCounter,
    // 9.0f, aHeight + 9.0f, CURVE_BOUNCE_SLOW_MIDDLE)
    zombie.altitude = crate::curve::animate_curve_f32(
        POGO_BOUNCE_TIME,
        0,
        zombie.phase_counter,
        9.0,
        height + 9.0,
        crate::enums::PvzpCurves::CurveBounceSlowMiddle,
    );
    // ref: 1449 -- std::clamp(static_cast<int>(3 - mAltitude / 3), 0, 3)
    zombie.frame = ((3.0 - zombie.altitude / 3.0) as i32).clamp(0, 3);

    // ref: 1457-1460 -- the spring sample at phase counter 5 (on-board only)
    if zombie.is_on_board() && zombie.phase_counter == 5 {
        board.pending_sounds.push("FOLEY_POGO_ZOMBIE");
    }

    // ref: 1462-1475 -- the high ground is folded into the bounce altitude.
    // The per-height transitions are handled here for the pogo; the pogo
    // skips UpdateZombieHighGround (Zombie.cpp:3298).
    if zombie.zombie_height == HeightUpToHighGround {
        zombie.altitude += crate::constants::HIGH_GROUND_HEIGHT as f32;
        zombie.zombie_height = HeightZombieNormal;
    } else if zombie.zombie_height == HeightDownOffHighGround {
        zombie.on_high_ground = false;
        zombie.zombie_height = HeightZombieNormal;
    } else if zombie.on_high_ground {
        zombie.altitude += crate::constants::HIGH_GROUND_HEIGHT as f32;
    }

    // ref: 1477-1489 -- a forward bounce meeting a tall-nut snaps the pogo
    if phase == PhasePogoForwardBounce2 && zombie.phase_counter == 70 {
        if let Some(plant_index) = find_plant_target(board, zombie, PlantAttack::Vault) {
            if let Some((plant_x, plant_y)) = board
                .plants
                .get_at(plant_index as u32)
                .filter(|plant| plant.seed_type == SeedType::SeedTallnut)
                .map(|plant| (plant.x, plant.y))
            {
                board.pending_sounds.push("FOLEY_BONK");
                board.add_particle(
                    ParticleEffect::ParticleTallNutBlock,
                    plant_x as f32 + 60.0,
                    plant_y as f32 - 20.0,
                    zombie.render_order + 1,
                );
                zombie.shield_type = ShieldType::ShieldtypeNone;
                // ref: PogoBreak (1407-1410) -- the snapped stick also leaves
                // a PARTICLE_ZOMBIE_POGO at the Zombie_pogo_stick track,
                // 30 px below it, scaled by the zombie (OverrideParticleScale)
                board.add_particle_scaled(
                    ParticleEffect::ParticleZombiePogo,
                    zombie.pos_x + 8.0,
                    zombie.pos_y + crate::zombie::row_y_anchor(zombie.zombie_type) + 95.0,
                    zombie.render_order + 1,
                    zombie.scale_zombie,
                );
                zombie.pogo_break(0);
                // ref: PogoBreak (1397-1423) -> StartWalkAnim(0) ->
                // PickRandomSpeed (6753)
                pick_random_speed(board, zombie);
                return;
            }
        }
    }

    if zombie.phase_counter != 0 {
        return;
    }

    // ref: 1494-1498 -- the plant target is only searched on the board
    let plant = if zombie.is_on_board() {
        find_plant_target(board, zombie, PlantAttack::Vault)
    } else {
        None
    };
    let Some(plant_index) = plant else {
        // ref: 1499-1506 -- nothing to vault: bounce in place and walk again
        zombie.zombie_phase = PhasePogoBouncing;
        pick_random_speed(board, zombie);
        zombie.phase_counter = POGO_BOUNCE_TIME;
        return;
    };

    if zombie.zombie_phase == PhasePogoHighBounce1 {
        // ref: 1508-1513 -- off the high bounce into the forward one; the
        // horizontal speed spreads the jump over POGO_BOUNCE_TIME ticks
        let plant_x = board
            .plants
            .get_at(plant_index as u32)
            .map(|plant| plant.x)
            .unwrap_or(0);
        zombie.zombie_phase = PhasePogoForwardBounce2;
        zombie.vel_x =
            (zombie.pos_x as i32 - plant_x + 60) as f32 / POGO_BOUNCE_TIME as f32;
        zombie.phase_counter = POGO_BOUNCE_TIME;
    } else {
        // ref: 1514-1519 -- rise into the high bounce
        zombie.zombie_phase = PhasePogoHighBounce1;
        zombie.vel_x = 0.0;
        zombie.phase_counter = POGO_BOUNCE_TIME;
    }
}

/// ref: `UpdateZombiePolevaulter` (Zombie.cpp:1707-1795) -- the vault.
///
/// The C++ lands the zombie off the jump animation's own clock (`mAnimTime`
/// in the tall-nut window, `mLoopCount` for the landing). The logic layer has
/// no reanimation, so the port counts `POLEVAULTER_JUMP_TICKS` down in
/// `phase_counter`: `anim_jump` spans 43 frames at 24 fps, i.e. 43 / 24 * 100
/// ticks, which is exactly the `aAnimDuration` the C++ derives (1729).
pub const POLEVAULTER_JUMP_TICKS: i32 = 179;
/// ref: UpdateZombiePolevaulter (1770-1777) -- the `anim_jump` timed events at
/// 0.2 (`FOLEY_GRASSSTEP`) and 0.4 (`FOLEY_POLEVAULT`) land on these elapsed
/// ticks of the 179-tick jump (24 fps, 43 frames).
pub const POLEVAULTER_GRASSSTEP_TICK: i32 = 36;
pub const POLEVAULTER_POLEVAULT_TICK: i32 = 72;

/// ref: `UpdateZombiePolevaulter` (1707-1795) -- one tick of the vault.
///
/// The ladder branch (1714-1723) is not ported: the port has no ladder grid
/// item yet, so a plant with a ladder on it is simply vaulted.
pub fn update_zombie_polevaulter(board: &mut Board, zombie: &mut Zombie) {
    use ZombieHeight::HeightZombieNormal;
    use ZombiePhase::{
        PhasePolevaulterInVault, PhasePolevaulterPostVault, PhasePolevaulterPreVault,
    };

    if zombie.zombie_phase == PhasePolevaulterPreVault
        && zombie.has_head
        && zombie.zombie_height == HeightZombieNormal
    {
        // ref: 1711-1737 -- something in vaulting range: jump over it
        let Some(plant_index) = find_plant_target(board, zombie, PlantAttack::Vault) else {
            return;
        };
        let Some(plant) = board.plants.get_at(plant_index as u32) else {
            return;
        };
        // ref: 1725-1726 -- the jump animation, then the speed that spreads
        // the landing distance over its length
        zombie.zombie_phase = PhasePolevaulterInVault;
        let jump_distance = zombie.pos_x - plant.x as f32 - 80.0;
        zombie.vel_x = jump_distance / POLEVAULTER_JUMP_TICKS as f32;
        // ref: 1736 -- the pole is dropped as the jump starts
        zombie.has_object = false;
        zombie.is_eating = false;
        zombie.phase_counter = POLEVAULTER_JUMP_TICKS;
        return;
    }

    if zombie.zombie_phase != PhasePolevaulterInVault {
        return;
    }

    // ref: 1750-1762 -- a tall-nut met 60% into the jump stops it dead
    let elapsed = POLEVAULTER_JUMP_TICKS - zombie.phase_counter;
    let in_bonk_window =
        elapsed * 10 >= POLEVAULTER_JUMP_TICKS * 6 && elapsed * 10 <= POLEVAULTER_JUMP_TICKS * 7;
    if in_bonk_window {
        if let Some(plant_index) = find_plant_target(board, zombie, PlantAttack::Vault) {
            let tall = board
                .plants
                .get_at(plant_index as u32)
                .map(|plant| plant.seed_type == SeedType::SeedTallnut)
                .unwrap_or(false);
            if tall {
                // ref: 1755 -- FOLEY_BONK as the vault hits the tall-nut
                board.pending_sounds.push("FOLEY_BONK");
                // ref: 1753-1761 -- the bonk: the zombie drops at the wall and
                // the jump ends. The C++ then puts it into HEIGHT_FALLING and
                // lets UpdateZombieFalling drop it; that update is not ported,
                // so the port lands it here instead of leaving it in mid-air.
                let plant_x = board
                    .plants
                    .get_at(plant_index as u32)
                    .map(|plant| plant.x as f32)
                    .unwrap_or(zombie.pos_x);
                zombie.pos_x = plant_x;
                zombie.pos_y -= 30.0;
                zombie.zombie_phase = PhasePolevaulterPostVault;
                zombie.zombie_attack_rect = Rect::new(50, 0, 20, 115);
                zombie.phase_counter = 0;
                // ref: 1785 -- StartWalkAnim(0). The C++ derives a walking
                // zombie's speed from the `_ground` track, so the jump speed it
                // left in mVelX never mattered; the port drives the walk with
                // `vel_x`, so it picks the type's ordinary speed again here.
                pick_random_speed(board, zombie);
                return;
            }
        }
    }

    // ref: 1770-1777 -- the animation's timed events: the grass step at 0.2
    // and the pole-vault whoosh at 0.4
    if elapsed == POLEVAULTER_GRASSSTEP_TICK {
        board.pending_sounds.push("FOLEY_GRASSSTEP");
    }
    if elapsed == POLEVAULTER_POLEVAULT_TICK {
        board.pending_sounds.push("FOLEY_POLEVAULT");
    }

    // ref: 1765-1786 -- the animation's first full loop lands the zombie
    if zombie.phase_counter <= 0 {
        zombie.pos_x -= 150.0;
        zombie.zombie_phase = PhasePolevaulterPostVault;
        zombie.zombie_attack_rect = Rect::new(50, 0, 20, 115);
        // ref: 1785 -- StartWalkAnim(0); see the tall-nut branch above
        pick_random_speed(board, zombie);
    }
}

/// ref: `UpdateZombieDolphinRider` (Zombie.cpp:1812-1931) -- the dolphin
/// rider's pool entry, ride, jump and exit.
///
/// The C++ keys its phase changes off the body reanimation's clock
/// (`ShouldTriggerTimedEvent` / `mLoopCount`). The logic layer has no
/// reanimation, so the same instants are counted in `phase_counter` using the
/// layer frame counts read from the shipped files:
/// * `anim_jumpinpool`: 45 frames at 16 fps -> 281.25 ticks per loop; the
///   0.56 timed event fires on the 158th tick, the loop completes on the
///   282nd;
/// * `anim_dolphinjump`: 23 frames at 10 fps -> 230 ticks per loop; the 0.3
///   event fires on tick 70 and the 0.49 event on tick 113.
pub const DOLPHIN_INTO_POOL_TICKS: i32 = 282;
pub const DOLPHIN_INTO_POOL_SPLASH_TICK: i32 = 158;
pub const DOLPHIN_JUMP_TICKS: i32 = 230;
pub const DOLPHIN_JUMP_BONK_TICK: i32 = 70;
pub const DOLPHIN_JUMP_SPLASH_TICK: i32 = 113;
/// ref: DOLPHIN_JUMP_TIME (Zombie.cpp:61) -- the altitude curve's duration
pub const DOLPHIN_JUMP_TIME: i32 = 120;

/// Queue the pool-entry particle + foley of the dolphin/snorkel paths.
/// // ref: Zombie.cpp:1831-1834, 1897-1900, 1952-1955
fn zombie_water_splash(
    board: &mut Board,
    zombie: &Zombie,
    splash_dx: f32,
    particle_dx: f32,
    particle_dy: f32,
    sound: &'static str,
) {
    // C++ mX/mY are the truncated integer position; the port's pos_y is the
    // row line, so the C++ mY is pos_y + row_y_anchor
    let m_x = zombie.pos_x as i32 as f32;
    let m_y = (zombie.pos_y + crate::zombie::row_y_anchor(zombie.zombie_type)) as i32 as f32;
    // ref: 1831-1833 / 1897-1899 / 1952-1954 -- AddReanimation(REANIM_SPLASH)
    // at (mX + dx, mY + 73, mRenderOrder + 1) with OverrideScale(1.2, 0.8)
    board.add_splash_reanim(
        m_x + splash_dx,
        m_y + 73.0,
        zombie.render_order + 1,
        1.2,
        0.8,
    );
    board.add_particle(
        ParticleEffect::ParticlePlantingPool,
        m_x + particle_dx,
        m_y + particle_dy,
        zombie.render_order + 1,
    );
    board.pending_sounds.push(sound);
}

pub fn update_zombie_dolphin_rider(
    board: &mut Board,
    zombie_index: usize,
    zombie: &mut Zombie,
) {
    use ZombieHeight::*;
    use ZombiePhase::*;
    // ref: 1814 -- IsTangleKelpTarget (8424-8440), the height-aware variant
    if board.zombie_is_tangle_kelp_target(zombie_index) {
        return;
    }
    let backwards = zombie.is_walking_backwards();
    match zombie.zombie_phase {
        PhaseDolphinWalking if !backwards => {
            // ref: 1818-1825 -- at the pool's right lip the rider jumps in
            let x = zombie.pos_x as i32;
            if x > 700 && x <= 720 {
                zombie.zombie_phase = PhaseDolphinIntoPool;
                zombie.phase_counter = DOLPHIN_INTO_POOL_TICKS;
            }
        }
        PhaseDolphinIntoPool => {
            let elapsed = DOLPHIN_INTO_POOL_TICKS - zombie.phase_counter;
            if elapsed == DOLPHIN_INTO_POOL_SPLASH_TICK {
                // ref: 1829-1835 -- the splash at 0.56 of the jump
                zombie_water_splash(board, zombie, -83.0, -46.0, 115.0, "FOLEY_ZOMBIE_ENTERING_WATER");
            }
            if zombie.phase_counter <= 0 {
                // ref: 1837-1844 -- the loop ends: the rider is riding
                zombie.pos_x -= 70.0;
                zombie.zombie_phase = PhaseDolphinRiding;
                zombie.in_pool = true;
                zombie.zombie_attack_rect = Rect::new(-29, 0, 70, 115);
            }
        }
        PhaseDolphinRiding => {
            if (zombie.pos_x as i32) <= 10 {
                // ref: 1848-1858 -- reaches the house side: dismount and stand
                zombie.altitude = -40.0;
                zombie.zombie_height = HeightOutOfPool;
                zombie.zombie_phase = PhaseDolphinWalking;
                board.pool_splash(zombie, false);
                pick_random_speed(board, zombie);
                return;
            }
            if zombie.has_head && !board.zombie_is_tanglekelp_plant_target(zombie_index) {
                if let Some(_plant_index) = find_plant_target(board, zombie, PlantAttack::Vault) {
                    // ref: 1860-1872 -- a plant in vault range starts the jump
                    board.pending_sounds.push("FOLEY_DOLPHIN_BEFORE_JUMPING");
                    board.pending_sounds.push("FOLEY_PLANT_WATER");
                    zombie.vel_x = 0.5;
                    zombie.zombie_phase = PhaseDolphinInJump;
                    zombie.phase_counter = DOLPHIN_JUMP_TICKS;
                }
            }
        }
        PhaseDolphinInJump => {
            let elapsed = DOLPHIN_JUMP_TICKS - zombie.phase_counter;
            // ref: 1878 -- the jump arc rises 0..10 px over 120 ticks
            zombie.altitude =
                (elapsed.clamp(0, DOLPHIN_JUMP_TIME) as f32 / DOLPHIN_JUMP_TIME as f32) * 10.0;
            let mut jump_ends = false;
            if elapsed == DOLPHIN_JUMP_BONK_TICK {
                // ref: 1881-1894 -- a tall-nut stops the jump dead
                if let Some(plant_index) = find_plant_target(board, zombie, PlantAttack::Vault) {
                    let tallnut = board
                        .plants
                        .get_at(plant_index as u32)
                        .filter(|plant| plant.seed_type == SeedType::SeedTallnut)
                        .map(|plant| (plant.x, plant.y));
                    if let Some((plant_x, plant_y)) = tallnut {
                        board.pending_sounds.push("FOLEY_BONK");
                        jump_ends = true;
                        board.add_particle(
                            ParticleEffect::ParticleTallNutBlock,
                            plant_x as f32 + 60.0,
                            plant_y as f32 - 20.0,
                            zombie.render_order + 1,
                        );
                        zombie.zombie_height = HeightFalling;
                        zombie.pos_x = plant_x as f32 + 25.0;
                        zombie.altitude = 30.0;
                    }
                }
            } else if elapsed == DOLPHIN_JUMP_SPLASH_TICK {
                // ref: 1895-1902 -- the landing splash at 0.49
                zombie_water_splash(board, zombie, -63.0, -26.0, 115.0, "FOLEY_ZOMBIE_ENTERING_WATER");
                zombie.vel_x = 0.0;
            } else if elapsed >= DOLPHIN_JUMP_TICKS {
                // ref: 1903-1908 -- the loop ends: land inside the pool
                jump_ends = true;
                zombie.pos_x -= 94.0;
                zombie.altitude = 0.0;
            }
            if jump_ends {
                // ref: 1910-1916
                zombie.zombie_attack_rect = Rect::new(30, 0, 30, 115);
                zombie.zombie_rect = Rect::new(20, 0, 42, 115);
                zombie.zombie_phase = PhaseDolphinWalkingInPool;
                pick_random_speed(board, zombie);
            }
        }
        PhaseDolphinWalkingInPool => {
            // ref: 1918-1930 -- swims to the house end and climbs out
            let x = zombie.pos_x as i32;
            if (x <= 10 && !backwards) || (x > 680 && backwards) {
                zombie.altitude = -40.0;
                zombie.zombie_height = HeightOutOfPool;
                zombie.zombie_phase = PhaseDolphinWalkingWithoutDolphin;
                board.pool_splash(zombie, false);
                pick_random_speed(board, zombie);
            }
        }
        _ => {}
    }
}

/// ref: `UpdateZombieSnorkel` (Zombie.cpp:1933-2029) -- the snorkel's dive,
/// underwater walk and surfacing to eat.
///
/// Tick instants from the shipped layers: `anim_jumpinpool` is 19 frames at
/// 16 fps (118.75 ticks per loop; the 0.83 event fires on tick 99 and the loop
/// completes on tick 119); `anim_uptoeat` is 12 frames at 24 fps (50 ticks).
pub const SNORKEL_INTO_POOL_TICKS: i32 = 119;
pub const SNORKEL_INTO_POOL_SPLASH_TICK: i32 = 99;
pub const SNORKEL_UP_TO_EAT_TICKS: i32 = 50;

pub fn update_zombie_snorkel(board: &mut Board, zombie: &mut Zombie) {
    use ZombieHeight::*;
    use ZombiePhase::*;
    let backwards = zombie.is_walking_backwards();
    match zombie.zombie_phase {
        PhaseSnorkelWalking if !backwards => {
            // ref: 1936-1944
            let x = zombie.pos_x as i32;
            if x > 700 && x <= 720 {
                zombie.vel_x = 0.2;
                zombie.zombie_phase = PhaseSnorkelIntoPool;
                zombie.phase_counter = SNORKEL_INTO_POOL_TICKS;
            }
        }
        PhaseSnorkelIntoPool => {
            let elapsed = SNORKEL_INTO_POOL_TICKS - zombie.phase_counter;
            // ref: 1948 -- altitude follows the jump-in animation 0..10 px
            zombie.altitude =
                (elapsed.max(0) as f32 / SNORKEL_INTO_POOL_TICKS as f32) * 10.0;
            if elapsed == SNORKEL_INTO_POOL_SPLASH_TICK {
                // ref: 1950-1956 -- splash at 0.83
                zombie_water_splash(board, zombie, -47.0, -10.0, 115.0, "FOLEY_ZOMBIE_ENTERING_WATER");
            }
            if zombie.phase_counter <= 0 {
                // ref: 1958-1963 -- the loop ends: the snorkel swims
                zombie.zombie_phase = PhaseSnorkelWalkingInPool;
                zombie.in_pool = true;
            }
        }
        PhaseSnorkelWalkingInPool => {
            if !zombie.has_head {
                // ref: 1967-1970 -- TakeDamage(1800, 9U) runs in the board's
                // zombie loop (it needs the slot index)
            } else if (zombie.pos_x as i32) <= 25 && !backwards {
                // ref: 1971-1980 -- surfaces at the house end
                zombie.altitude = -90.0;
                zombie.pos_x -= 15.0;
                zombie.zombie_phase = PhaseSnorkelWalking;
                zombie.zombie_height = HeightOutOfPool;
                board.pool_splash(zombie, false);
                pick_random_speed(board, zombie);
            } else if (zombie.pos_x as i32) > 640 && backwards {
                // ref: 1981-1990 -- the mind-controlled swimmer exits backwards
                zombie.altitude = -90.0;
                zombie.pos_x += 15.0;
                zombie.zombie_phase = PhaseSnorkelWalking;
                zombie.zombie_height = HeightOutOfPool;
                board.pool_splash(zombie, false);
                pick_random_speed(board, zombie);
            } else if zombie.is_eating {
                // ref: 1991-1995 -- surfaces to eat
                zombie.zombie_phase = PhaseSnorkelUpToEat;
                zombie.phase_counter = SNORKEL_UP_TO_EAT_TICKS;
            }
        }
        PhaseSnorkelUpToEat => {
            if !zombie.is_eating {
                // ref: 2000-2004 -- the plant is gone: dive back down
                zombie.zombie_phase = PhaseSnorkelDownFromEat;
                zombie.phase_counter = SNORKEL_UP_TO_EAT_TICKS;
            } else if zombie.phase_counter <= 0 {
                // ref: 2005-2009 -- the up-to-eat loop completes
                zombie.zombie_phase = PhaseSnorkelEatingInPool;
            }
        }
        PhaseSnorkelEatingInPool => {
            if !zombie.is_eating {
                // ref: 2013-2017
                zombie.zombie_phase = PhaseSnorkelDownFromEat;
                zombie.phase_counter = SNORKEL_UP_TO_EAT_TICKS;
            }
        }
        PhaseSnorkelDownFromEat if zombie.phase_counter <= 0 => {
            // ref: 2019-2027
            zombie.zombie_phase = PhaseSnorkelWalkingInPool;
            pick_random_speed(board, zombie);
        }
        _ => {}
    }
}

/// ref: Zombie::UpdateZombieJackInTheBox (Zombie.cpp:2031-2078)
pub fn update_zombie_jack_in_the_box(
    board: &mut Board,
    zombie_index: usize,
    zombie: &mut Zombie,
) {
    match zombie.zombie_phase {
        ZombiePhase::PhaseJackInTheBoxRunning => {
            if zombie.phase_counter <= 0 && zombie.has_head {
                zombie.phase_counter = 110;
                zombie.zombie_phase = ZombiePhase::PhaseJackInTheBoxPopping;
                board.pending_sounds.push("SOUND_BOING");
            }
        }
        ZombiePhase::PhaseJackInTheBoxPopping => {
            if zombie.phase_counter == 80 {
                board.pending_sounds.push("FOLEY_JACK_SURPRISE");
            }
            if zombie.phase_counter <= 0 {
                board.pending_sounds.push("FOLEY_EXPLOSION");
                let pos_x = zombie.pos_x as i32 + zombie.width / 2;
                let pos_y = zombie.pos_y as i32 + zombie.height / 2;
                if zombie.mind_controlled {
                    kill_zombies_in_radius(
                        board,
                        zombie.row,
                        pos_x,
                        pos_y,
                        115,
                        1,
                        127,
                        zombie_index,
                    );
                } else {
                    kill_zombies_in_radius(
                        board,
                        zombie.row,
                        pos_x,
                        pos_y,
                        115,
                        1,
                        255,
                        zombie_index,
                    );
                    kill_plants_in_radius(board, pos_x, pos_y, 90);
                }
                board.add_particle(
                    ParticleEffect::ParticleJackexplode,
                    pos_x as f32,
                    pos_y as f32,
                    Board::make_render_order(
                        crate::enums::RenderLayer::RenderLayerTop,
                        0,
                        0,
                    ),
                );
                board.shake_board(4, -6);
                // ref: DieNoLoot -- the board's update loop resolves the award
                // after the clone is written back.
                zombie.dead = true;
                zombie.vel_x = 0.0;
                zombie.is_eating = false;
                if board.is_scary_potter_level() {
                    crate::challenge::scary_potter_jack_explode(board, pos_x, pos_y);
                }
            }
        }
        _ => {}
    }
}

/// ref: Board::KillAllZombiesInRadius's zombie loop (Board.cpp:9292-9322) with
/// the jack-in-the-box's burn damage.
#[allow(clippy::too_many_arguments)]
fn kill_zombies_in_radius(
    board: &mut Board,
    row: i32,
    x: i32,
    y: i32,
    radius: i32,
    row_range: i32,
    flags: u32,
    exclude_index: usize,
) {
    let bits = crate::zombie::DamageRangeBits(flags);
    for index in 0..board.zombies.max_used_count() {
        if index as usize == exclude_index {
            continue;
        }
        let Some(zombie) = board.zombies.get_at(index) else {
            continue;
        };
        if zombie.dead || !zombie.effected_by_damage(bits) {
            continue;
        }
        let row_dist = if zombie.zombie_type == ZombieType::ZombieBoss {
            0
        } else {
            zombie.row - row
        };
        if !(-row_range..=row_range).contains(&row_dist) {
            continue;
        }
        if !Rect::circle_overlaps(x, y, radius, &zombie.rect()) {
            continue;
        }
        board.apply_burn_to_zombie(index as usize);
    }
}

/// ref: Board::KillAllPlantsInRadius (Board.cpp:8954-8966)
fn kill_plants_in_radius(board: &mut Board, x: i32, y: i32, radius: i32) {
    for index in 0..board.plants.max_used_count() {
        let Some(mut plant) = board.plants.get_at(index).cloned() else {
            continue;
        };
        if plant.dead {
            continue;
        }
        if !Rect::circle_overlaps(x, y, radius, &plant.plant_rect()) {
            continue;
        }
        plant.die(board);
        if let Some(slot) = board.plants.get_at_mut(index) {
            *slot = plant;
        }
    }
}

/// ref: `UpdateZombieNewspaper` (Zombie.cpp:1688-1705) -- the gasp ends and
/// the paper-less zombie starts its mad walk.
///
/// The C++ keys the transition off `anim_gasp`'s loop count; the core has no
/// reanimation, so `DropShield` arms `phase_counter` with
/// [`NEWSPAPER_GASP_TICKS`](crate::zombie_move::NEWSPAPER_GASP_TICKS) and this
/// runs when it reaches zero.
pub fn update_zombie_newspaper(board: &mut Board, zombie: &mut Zombie) {
    if zombie.zombie_phase != ZombiePhase::PhaseNewspaperMaddening {
        return;
    }
    if zombie.phase_counter > 0 {
        return;
    }

    // ref: 1695 -- the gap is over
    zombie.zombie_phase = ZombiePhase::PhaseNewspaperMad;
    // ref: 1696-1699 -- the rarrgh line only when the screen is not crowded
    if zombie.has_head {
        let on_screen = board
            .zombies
            .iter()
            .filter(|(_, z)| {
                !z.dead
                    && z.has_head
                    && !z.is_dead_or_dying()
                    && !z.mind_controlled
                    && z.is_on_board()
            })
            .count();
        if on_screen <= 10 {
            board.pending_sounds.push("FOLEY_NEWSPAPER_RARRGH");
        }
    }
    // ref: 1701 -- StartWalkAnim(20): PickRandomSpeed now sees the MAD phase
    // (0.89-0.91) and the view picks `anim_walk_nopaper` from the phase. The
    // mad head override rides on the phase too (UpdateZombieNewspaper 1702).
    pick_random_speed(board, zombie);
}

/// ref: `UpdateZombieDigger` (Zombie.cpp:2712-2808) -- the digging zombie's
/// surface / stun / no-axe state machine.
///
/// The C++ starts each body animation through `PlayZombieReanim`; the port
/// derives the layer from the phase (and `phase_counter` for the rising
/// sub-steps) in `pvz-ui/entity_anim`. The C++ keys the STUNNED exit off the
/// body reanim's loop count (`mLoopCount > 1`); the core has no reanimation, so
/// entering STUNNED arms `phase_counter` with
/// [`DIGGER_STUNNED_TICKS`](crate::zombie_move::DIGGER_STUNNED_TICKS). The
/// C++ `StopZombieSound` (the looping FOLEY_DIGGER) is not modelled: the port
/// has no per-zombie playing-song state.
pub fn update_zombie_digger(board: &mut Board, zombie_index: usize, zombie: &mut Zombie) {
    use crate::enums::PvzpCurves;
    use ZombiePhase::*;
    match zombie.zombie_phase {
        PhaseDiggerTunneling => {
            if zombie.pos_x < 10.0 {
                // ref: 2716-2730 -- it broke the surface
                zombie.altitude = -120.0;
                zombie.zombie_phase = PhaseDiggerRising;
                zombie.phase_counter = 130;
                board.pending_sounds.push("FOLEY_DIRT_RISE");
                board.pending_sounds.push("FOLEY_WAKEUP");
                board.detach_particle_type(
                    Board::zombie_attachment_id(zombie_index),
                    ParticleEffect::ParticleDiggerTunnel,
                );
                digger_rise_effects(board, zombie);
            }
        }
        PhaseDiggerRising => {
            // ref: 2735-2742 -- the rise curve; integer PvzpAnimateCurve
            if zombie.phase_counter > 40 {
                zombie.altitude = crate::curve::animate_curve(
                    130,
                    40,
                    zombie.phase_counter,
                    -120,
                    20,
                    PvzpCurves::CurveEaseOut,
                ) as f32;
            } else {
                zombie.altitude = crate::curve::animate_curve(
                    30,
                    0,
                    zombie.phase_counter,
                    20,
                    0,
                    PvzpCurves::CurveEaseIn,
                ) as f32;
            }
            if zombie.phase_counter == 0 {
                // ref: 2749-2754 -- the body is up; dizzy
                zombie.altitude = 0.0;
                zombie.zombie_phase = PhaseDiggerStunned;
                zombie.phase_counter = crate::zombie_move::DIGGER_STUNNED_TICKS;
            }
        }
        PhaseDiggerTunnelingPauseWithoutAxe => {
            if zombie.phase_counter == 150 {
                // ref: 2758-2761 -- AddAttachedReanim(23, 93,
                // REANIM_ZOMBIE_SURPRISE)
                let m_x = zombie.pos_x as i32;
                let m_y =
                    (zombie.pos_y + crate::zombie::row_y_anchor(zombie.zombie_type)) as i32;
                board.add_effect_reanim(
                    crate::reanim_defs::ReanimationType::ReanimZombieSurprise,
                    m_x as f32 + 23.0,
                    m_y as f32 + 93.0,
                    zombie.render_order,
                    1.0,
                );
            }
            if zombie.phase_counter == 0 {
                // ref: 2763-2774 -- rise without the axe
                zombie.altitude = -120.0;
                zombie.zombie_phase = PhaseDiggerRiseWithoutAxe;
                zombie.phase_counter = 130;
                board.pending_sounds.push("FOLEY_DIRT_RISE");
                digger_rise_effects(board, zombie);
            }
        }
        PhaseDiggerRiseWithoutAxe => {
            // ref: 2778-2785 -- the same curve
            if zombie.phase_counter > 40 {
                zombie.altitude = crate::curve::animate_curve(
                    130,
                    40,
                    zombie.phase_counter,
                    -120,
                    20,
                    PvzpCurves::CurveEaseOut,
                ) as f32;
            } else {
                zombie.altitude = crate::curve::animate_curve(
                    30,
                    0,
                    zombie.phase_counter,
                    20,
                    0,
                    PvzpCurves::CurveEaseIn,
                ) as f32;
            }
            if zombie.phase_counter == 0 {
                // ref: 2792-2797 -- up and walking without the pickaxe
                zombie.altitude = 0.0;
                zombie.zombie_phase = PhaseDiggerWalkingWithoutAxe;
                // StartWalkAnim(20) -> PickRandomSpeed
                pick_random_speed(board, zombie);
            }
        }
        PhaseDiggerStunned => {
            if zombie.phase_counter == 0 {
                // ref: 2799-2806 -- anim_dizzy two loops done
                zombie.zombie_phase = PhaseDiggerWalking;
                // StartWalkAnim(20) -> PickRandomSpeed (the 0.12 digger walk)
                pick_random_speed(board, zombie);
            }
        }
        _ => {}
    }
}

/// The particle + dirt reanimation `UpdateZombieDigger` spawns when the digger
/// breaks the surface (Zombie.cpp:2728-2730 and 2771-2773).
fn digger_rise_effects(board: &mut Board, zombie: &Zombie) {
    // C++ mPosX/mPosY are the zombie's own float anchor; the port's pos_y is
    // the row line, so recover mPosY through the same row offset the draw uses.
    let m_pos_y = zombie.pos_y + crate::zombie::row_y_anchor(zombie.zombie_type);
    board.add_particle(
        ParticleEffect::ParticleDiggerRise,
        zombie.pos_x + 60.0,
        m_pos_y + 118.0,
        zombie.render_order + 1,
    );
    board.add_effect_reanim(
        crate::reanim_defs::ReanimationType::ReanimDiggerDirt,
        zombie.pos_x + 13.0,
        m_pos_y + 97.0,
        zombie.render_order + 1,
        // the definition's fps is 12 and the C++ overrides mAnimRate = 24
        2.0,
    );
}

/// ref: `UpdateZombieFlyer` (Zombie.cpp:1661-1686) -- the balloon zombie's
/// high-gravity sink, the pop-to-walk transition and the IZombie landing.
///
/// The C++ waits for `anim_pop`'s first loop (`mLoopCount > 0`) before it
/// calls `StartWalkAnim(0)`; `LandFlyer` arms `phase_counter` with
/// [`BALLOON_POP_TICKS`](crate::zombie_move::BALLOON_POP_TICKS) for the same
/// 28-frame one-shot, and this branch turns PHASE_BALLOON_POPPING into
/// PHASE_BALLOON_WALKING when it reaches zero.
pub fn update_zombie_flyer(board: &mut Board, zombie_index: usize, zombie: &mut Zombie) {
    // ref: 1663-1670 -- HIGH GRAVITY: the balloon sinks until it pops
    if board.game_mode == GameMode::GamemodeChallengeHighGravity && zombie.pos_x < 720.0 {
        zombie.altitude -= 0.1;
        if zombie.altitude < -35.0 {
            // ref: LandFlyer(0U) -- the pop sample, then the pool / falling branch
            let mut events = Vec::new();
            zombie.land_flyer(ZombieDamageFlags(0), &mut events);
            if events.contains(&crate::zombie::ZombieDamageEvent::FlyerLanded) {
                board.pending_sounds.push("SOUND_BALLOON_POP");
            }
            if events.contains(&crate::zombie::ZombieDamageEvent::FlyerLanding) {
                if board.plant_row(zombie.row) == crate::enums::PlantRowType::PlantrowPool {
                    board.die_with_loot(zombie_index);
                    // `update_zombies` writes this local copy back after the
                    // tick; keep it dead so the DieWithLoot is not undone.
                    zombie.dead = true;
                } else {
                    zombie.zombie_height = ZombieHeight::HeightFalling;
                }
            }
        }
    }
    // ref: 1672-1680 -- the pop animation's first loop is over: the zombie
    // walks with the balloon gone (StartWalkAnim(0) -> PickRandomSpeed)
    if zombie.zombie_phase == ZombiePhase::PhaseBalloonPopping && zombie.phase_counter <= 0 {
        zombie.zombie_phase = ZombiePhase::PhaseBalloonWalking;
        pick_random_speed(board, zombie);
    }
    // ref: 1682-1685 -- an IZombie balloon that reached its brain lands.
    // The port has no IZombieGetBrainTarget yet, so this branch is not ported.
}

/// ref: NUM_BACKUP_DANCERS (Zombie.h:31) -- the four follower slots the
/// dancing zombie keeps.
pub const NUM_BACKUP_DANCERS: usize = 4;
/// ref: ZOMBIE_BACKUP_DANCER_RISE_HEIGHT (Zombie.cpp:65)
pub const ZOMBIE_BACKUP_DANCER_RISE_HEIGHT: f32 = -200.0;

/// How long the `anim_point` loop the dancer waits for takes.
///
/// // ref: UpdateZombieDancer (2983-2996) waits for `anim_point`'s first loop
/// at 24 fps. `SetFramesForLayer("anim_point")` (Reanimator.cpp:1061-1069)
/// narrows the range to the layer's own frames -- Zombie_disco.reanim's
/// anim_point is frames 27..=35, i.e. **9** frames, not the whole 164-frame
/// timeline, so the loop completes after 9 / 24 * 100 = 37.5 ticks (rounded
/// up, like `NEWSPAPER_GASP_TICKS`).
pub const DANCER_POINT_TICKS: i32 = 38;

/// ref: Zombie::GetDancerFrame (6160-6185).
///
/// The C++ reads `mApp->mAppCounter`; the port has no app-wide counter in the
/// logic layer, so the board's own `mMainCounter` (the `DO_FIX_BUGS` branch)
/// plays that role. The moonwalk-in uses a shorter 11-frame cycle.
pub fn dancer_frame(board: &Board, zombie: &Zombie) -> i32 {
    if zombie.from_wave == crate::level_end::ZOMBIE_WAVE_UI || zombie.is_immobilized() {
        return 0;
    }
    let (frame_length, frames_count) = if zombie.zombie_phase == ZombiePhase::PhaseDancerDancingIn {
        (10, 11)
    } else {
        (20, 23)
    };
    let counter = board.base.main_counter as i32 % (frame_length * frames_count);
    counter / frame_length
}

/// ref: Zombie::GetDancerPhase (6187-6196)
pub fn dancer_phase_for_frame(frame: i32) -> ZombiePhase {
    if frame <= 11 {
        ZombiePhase::PhaseDancerDancingLeft
    } else if frame <= 12 {
        ZombiePhase::PhaseDancerWalkToRaise
    } else if frame <= 18 {
        ZombiePhase::PhaseDancerRaiseLeft1
    } else {
        ZombiePhase::PhaseDancerRaiseLeft2
    }
}

/// ref: Zombie::NeedsMoreBackupDancers (2870-2891).
fn needs_more_backup_dancers(board: &Board, leader: &Zombie) -> bool {
    for i in 0..NUM_BACKUP_DANCERS {
        let id = leader.follower_zombie_id[i];
        let alive = id != 0
            && board
                .zombies
                .try_get(crate::data_array::DataArrayId(id))
                .is_some();
        if alive {
            continue;
        }
        // the two side rows only count when a zombie may actually spawn there
        if i == 0
            && !crate::level_init::row_can_have_zombie_type(
                board,
                leader.row - 1,
                ZombieType::ZombieBackupDancer,
            )
        {
            continue;
        }
        if i == 1
            && !crate::level_init::row_can_have_zombie_type(
                board,
                leader.row + 1,
                ZombieType::ZombieBackupDancer,
            )
        {
            continue;
        }
        return true;
    }
    false
}

/// ref: Zombie::SummonBackupDancer (2810-2844).
fn summon_backup_dancer(
    board: &mut Board,
    leader: &Zombie,
    leader_id: u32,
    row: i32,
    pos_x: f32,
) -> u32 {
    if !crate::level_init::row_can_have_zombie_type(board, row, ZombieType::ZombieBackupDancer) {
        return 0;
    }
    let Some(index) = add_zombie(board, ZombieType::ZombieBackupDancer, leader.from_wave) else {
        return 0;
    };
    let id = board.zombies.raw_id_at(index as u32).unwrap_or(0);
    let pos_y = board.pos_y_based_on_row(pos_x + 40.0, row);
    if let Some(backup) = board.zombies.get_at_mut(index as u32) {
        backup.pos_x = pos_x;
        backup.pos_y = pos_y;
        backup.set_row(row);
        backup.altitude = ZOMBIE_BACKUP_DANCER_RISE_HEIGHT;
        backup.zombie_phase = ZombiePhase::PhaseDancerRising;
        backup.phase_counter = 150;
        backup.related_zombie_id = leader_id;
        backup.mind_controlled = leader.mind_controlled;
        // ref: 2830 -- SetAnimRate(0.0f): the dancer stays frozen in the
        // ground until its rise phase transitions. The port's logic layer has
        // no reanim rate, and PhaseDancerRising keeps `zombie_not_walking`.
    }
    let on_high = board
        .zombies
        .get_at(index as u32)
        .map(|z| z.is_on_high_ground(board))
        .unwrap_or(false);
    let particle_x = pos_x + 60.0;
    // the port's pos_y is the board row line; the C++ particle anchor is in
    // its mPosY space, which sits 30 px above (see rise_zombie_from_grave)
    let mut particle_y = (pos_y - 30.0) + 110.0;
    if on_high {
        particle_y -= crate::constants::HIGH_GROUND_HEIGHT as f32;
    }
    let render_order =
        Board::make_render_order(crate::enums::RenderLayer::RenderLayerParticle, row, 0);
    board.add_particle(
        crate::enums::ParticleEffect::ParticleDancerRise,
        particle_x,
        particle_y,
        render_order,
    );
    board.pending_sounds.push("FOLEY_GRAVESTONE_RUMBLE");
    id
}

/// ref: Zombie::SummonBackupDancers (2846-2868) -- fill the missing follower
/// slots: up one row, down one row, behind and in front of the leader.
fn summon_backup_dancers(board: &mut Board, leader: &mut Zombie, leader_id: u32) {
    if !leader.has_head {
        return;
    }
    for i in 0..NUM_BACKUP_DANCERS {
        let id = leader.follower_zombie_id[i];
        let alive = id != 0
            && board
                .zombies
                .try_get(crate::data_array::DataArrayId(id))
                .is_some();
        if alive {
            continue;
        }
        let (row, pos_x) = match i {
            0 => (leader.row - 1, leader.pos_x),
            1 => (leader.row + 1, leader.pos_x),
            2 => (leader.row, leader.pos_x - 100.0),
            3 => (leader.row, leader.pos_x + 100.0),
            _ => continue,
        };
        let id = summon_backup_dancer(board, leader, leader_id, row, pos_x);
        leader.follower_zombie_id[i] = id;
    }
}

/// ref: `UpdateZombieBackupDancer` (Zombie.cpp:2907-2950).
///
/// The backup dancer rises out of the lawn (150 ticks), then mirrors the
/// leader's dance cycle via the shared `GetDancerPhase` clock.
pub fn update_zombie_backup_dancer(board: &Board, zombie: &mut Zombie) {
    if zombie.is_eating || zombie.is_immobilized() {
        return;
    }
    if zombie.zombie_phase == ZombiePhase::PhaseDancerRising {
        // ref: 2914 -- linear rise over the 150 phase ticks
        zombie.altitude = crate::curve::animate_curve_f32(
            150,
            0,
            zombie.phase_counter,
            ZOMBIE_BACKUP_DANCER_RISE_HEIGHT,
            0.0,
            crate::enums::PvzpCurves::CurveLinear,
        );
        if zombie.phase_counter != 0 {
            return;
        }
        if zombie.is_on_high_ground(board) {
            zombie.altitude = crate::constants::HIGH_GROUND_HEIGHT as f32;
        }
    }
    let dancer_phase = dancer_phase_for_frame(dancer_frame(board, zombie));
    if dancer_phase != zombie.zombie_phase
        && matches!(
            dancer_phase,
            ZombiePhase::PhaseDancerDancingLeft
                | ZombiePhase::PhaseDancerWalkToRaise
                | ZombiePhase::PhaseDancerRaiseLeft1
                | ZombiePhase::PhaseDancerRaiseLeft2
        )
    {
        zombie.zombie_phase = dancer_phase;
    }
}

/// ref: `UpdateZombieDancer` (Zombie.cpp:2952-3040) -- the dancing zombie's
/// moonwalk-in, finger-snap, and summon cycle.
///
/// The `PlayZombieReanim` calls are view state; the phases and the loop
/// timing are reproduced here with `phase_counter` standing in for the
/// reanimation's loop count (see [`DANCER_POINT_TICKS`]).
pub fn update_zombie_dancer(board: &mut Board, index: usize, zombie: &mut Zombie) {
    use ZombiePhase::*;
    // ref: 4642-4650 -- UpdateActions does not run while the zombie is frozen
    // in place (ice trap / butter), so no phase change or summon happens then
    if zombie.is_eating || zombie.is_immobilized() {
        return;
    }
    let leader_id = board.zombies.raw_id_at(index as u32).unwrap_or(0);

    // ref: 2957-2972 -- a pending summon waits for frame 12 of the cycle
    if zombie.summon_counter > 0 {
        zombie.summon_counter -= 1;
        if zombie.summon_counter == 0 {
            if dancer_frame(board, zombie) == 12 && zombie.has_head && zombie.pos_x < 700.0 {
                zombie.zombie_phase = PhaseDancerSnappingFingersWithLight;
                zombie.phase_counter = DANCER_POINT_TICKS;
            } else {
                zombie.summon_counter = 1;
            }
        }
    }

    if zombie.zombie_phase == PhaseDancerDancingIn {
        // ref: 2974-2982 -- the moonwalk ends; the zombie snaps its fingers
        if zombie.has_head && zombie.phase_counter == 0 {
            zombie.zombie_phase = PhaseDancerSnappingFingers;
            zombie.phase_counter = DANCER_POINT_TICKS;
            pick_random_speed(board, zombie);
        }
    } else if matches!(
        zombie.zombie_phase,
        PhaseDancerSnappingFingers | PhaseDancerSnappingFingersWithLight
    ) {
        // ref: 2983-2997 -- when anim_point's first loop completes: call the
        // backup dancers and hold the pose for 200 ticks
        if zombie.phase_counter > 0 {
            return;
        }
        if zombie.zombie_phase == PhaseDancerSnappingFingers {
            let on_screen = board
                .zombies
                .iter()
                .filter(|(_, z)| !z.dead && !z.is_dead_or_dying())
                .count();
            if on_screen <= 15 {
                board.pending_sounds.push("FOLEY_DANCER");
            }
        }
        summon_backup_dancers(board, zombie, leader_id);
        zombie.zombie_phase = PhaseDancerSnappingFingersHold;
        zombie.phase_counter = 200;
    } else {
        // ref: 3000-3007 -- after the hold the walk/dance cycle resumes
        if zombie.zombie_phase == PhaseDancerSnappingFingersHold {
            if zombie.phase_counter != 0 {
                return;
            }
            zombie.zombie_phase = PhaseDancerDancingLeft;
        }
        let dancer_phase = dancer_phase_for_frame(dancer_frame(board, zombie));
        if dancer_phase != zombie.zombie_phase
            && matches!(
                dancer_phase,
                PhaseDancerDancingLeft
                    | PhaseDancerWalkToRaise
                    | PhaseDancerRaiseLeft1
                    | PhaseDancerRaiseLeft2
            )
        {
            zombie.zombie_phase = dancer_phase;
        }
        // ref: 3035-3038 -- summon more whenever the band is incomplete
        if zombie.has_head && zombie.summon_counter == 0 && needs_more_backup_dancers(board, zombie)
        {
            zombie.summon_counter = 100;
        }
    }
}
/// Which attack the target search runs for.
/// // ref: enum ZombieAttackType (Zombie.h:34)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PlantAttack {
    /// ref: ATTACKTYPE_CHEW -- the ordinary bite
    Chew,
    /// ref: ATTACKTYPE_VAULT -- the pole vaulter / dolphin rider
    Vault,
    /// ref: ATTACKTYPE_DRIVE_OVER -- the zamboni / catapult running a plant
    /// over (CheckForZombieStep -> CheckSquish).
    DriveOver,
}

/// ref: Zombie::FindPlantTarget (6422-6441) -- the first plant of the row
/// overlapping the attack rect by at least 20 px that the zombie can target.
fn find_plant_target(board: &Board, zombie: &Zombie, attack: PlantAttack) -> Option<usize> {
    let attack_rect = zombie.bite_rect();
    for (id, plant) in board.plants.iter() {
        if plant.dead || plant.row != zombie.row {
            continue;
        }
        let plant_rect = plant.plant_rect();
        if Rect::overlap(&attack_rect, &plant_rect) >= 20
            && can_target_plant(board, zombie, id.index() as usize, attack)
        {
            return Some(id.index() as usize);
        }
    }
    None
}

/// ref: Zombie::CanTargetPlant (Zombie.cpp:6343-6420) -- the close-range
/// target rules that matter to the pool and the common lawn plants.
pub(crate) fn can_target_plant(
    board: &Board,
    zombie: &Zombie,
    plant_index: usize,
    attack: PlantAttack,
) -> bool {
    let Some(plant) = board.plants.get_at(plant_index as u32) else {
        return false;
    };
    if plant.dead {
        return false;
    }
    // ref: 6345-6346 -- bowling levels have no plant targets except vaults
    if board.is_wallnut_bowling_level() && attack != PlantAttack::Vault {
        return false;
    }
    // ref: 6348-6349
    if plant.not_on_ground() || plant.seed_type == SeedType::SeedTanglekelp {
        return false;
    }
    // ref: 6351-6352 -- a zombie on land never targets a plant in the pool
    if !zombie.in_pool && board.is_pool_square(plant.plant_col, plant.row) {
        return false;
    }
    // ref: 6354-6357 -- the digger only eats a potato mine that is still armed
    if zombie.zombie_phase == ZombiePhase::PhaseDiggerTunneling {
        return plant.seed_type == SeedType::SeedPotatomine
            && plant.state == crate::plant::PlantState::Notready;
    }
    // ref: 6359-6367 -- spiky plants are only eaten by the gargantuar/zamboni
    // or when the square is in the pool or carries a flower pot
    if crate::plant_table::is_spiky(plant.seed_type) {
        let flower_pot = board.plants.iter().any(|(_, other)| {
            !other.dead
                && other.row == plant.row
                && other.plant_col == plant.plant_col
                && other.seed_type == SeedType::SeedFlowerpot
                && !other.not_on_ground()
        });
        return matches!(
            zombie.zombie_type,
            ZombieType::ZombieGargantuar
                | ZombieType::ZombieRedeyeGargantuar
                | ZombieType::ZombieZamboni
        ) || board.is_pool_square(plant.plant_col, plant.row)
            || flower_pot;
    }
    // ref: 6369-6380 -- a car cannot run over the plants that trigger on
    // contact during the day; a sleeping doom shroom / ice-shroom can be
    // flattened, an awake one goes off instead.
    if attack == PlantAttack::DriveOver {
        if matches!(
            plant.seed_type,
            SeedType::SeedCherrybomb
                | SeedType::SeedJalapeno
                | SeedType::SeedBlover
                | SeedType::SeedSquash
        ) {
            return false;
        }
        if matches!(plant.seed_type, SeedType::SeedDoomshroom | SeedType::SeedIceshroom) {
            return plant.is_asleep;
        }
    }
    // ref: 6401-6408 -- Chew only reaches the top plant in eating order
    let on_lawn = board.plants_on_lawn(plant.plant_col, plant.row);
    if attack == PlantAttack::Chew {
        let top = on_lawn
            .pumpkin_plant
            .or(on_lawn.normal_plant)
            .or(on_lawn.under_plant);
        if let Some(top) = top {
            if top != plant_index && can_target_plant(board, zombie, top, attack) {
                return false;
            }
        }
    }
    // ref: 6410-6417 -- Vault only reaches the normal-position plant
    if attack == PlantAttack::Vault {
        if let Some(top) = on_lawn.normal_plant {
            if top != plant_index && can_target_plant(board, zombie, top, attack) {
                return false;
            }
        }
    }
    true
}

/// ref: Zombie::EatPlant (7026-7125) -- the logic half.
fn eat_plant(
    board: &mut Board,
    zombie_index: usize,
    plant_index: usize,
    events: &mut Vec<GameEvent>,
) {
    let Some(plant) = board.plants.get_at(plant_index as u32) else {
        return;
    };
    let seed_type = plant.seed_type;
    let plant_state = plant.state;
    let plant_is_asleep = plant.is_asleep;

    // ref: 7050 -- StartEating happens before the special-plant checks: a
    // zombie that stops at an instant-effect plant still plays the eat loop.
    if let Some(slot) = board.zombies.get_at_mut(zombie_index as u32) {
        slot.start_eating();
    }

    // ref: 7051-7065 -- the instant-effect plants are not chewed while awake;
    // a sleeping one (a hypno-shroom or ice-shroom in daylight) is still
    // bitten normally. The same gate covers the invulnerable pot / lilypad
    // and the squash's wind-up.
    let guarded = matches!(
        seed_type,
        SeedType::SeedJalapeno
            | SeedType::SeedCherrybomb
            | SeedType::SeedDoomshroom
            | SeedType::SeedIceshroom
            | SeedType::SeedHypnoshroom
    ) || matches!(
        plant_state,
        PlantState::FlowerpotInvulnerable
            | PlantState::LilypadInvulnerable
            | PlantState::SquashLook
            | PlantState::SquashPreLaunch
    );
    if guarded && !plant_is_asleep {
        return;
    }
    if seed_type == SeedType::SeedPotatomine && plant_state != PlantState::Notready {
        return;
    }
    // ref: 7071-7084 -- the blover and an awake ice-shroom go off instead of
    // being chewed. The awake ice-shroom already returned above (7051-7065), so
    // only the blover branch could reach here; its DoSpecial is not ported yet
    // and falls through to the ordinary bite for now.
    // ref: 7086-7087 -- a chilled zombie chews at half rate
    let (chilled, age) = board
        .zombies
        .get_at(zombie_index as u32)
        .map(|z| (z.chilled_counter > 0, z.zombie_age))
        .unwrap_or((false, 0));
    if chilled && age % 2 == 1 {
        return;
    }

    // ref: 7099-7114 -- the bite. The C++ calls `thePlant->Die()` when the
    // bite empties the plant, and Die's RemoveEffects kills the plant's
    // view-side effects -- for the plantern that is its lantern-shine
    // particle. Setting `dead` directly left the shine hanging in the fog
    // (and skipped Die's ladder / tangle-kelp side effects).
    let mut died = false;
    let mut plant = board.plants.get_at(plant_index as u32).cloned();
    if let Some(slot) = plant.as_mut() {
        slot.plant_health -= DAMAGE_PER_EAT;
        slot.recently_eaten_countdown = 50;
        if slot.plant_health <= 0 {
            slot.plant_health = 0;
            slot.die(board);
            died = true;
        }
    }
    if let Some(plant) = plant {
        if let Some(slot) = board.plants.get_at_mut(plant_index as u32) {
            *slot = plant;
        }
    }
    if died {
        // ref: 7113-7114 -- the eaten-plant counter
        board.base.plants_eaten += 1;
        events.push(GameEvent::PlantEaten);
    }
}

/// ref: Zombie::FindZombieTarget (6443-6474) -- the first zombie of the other
/// side overlapping the bite rect by at least 20 px (or merely touching one
/// that is already eating).
fn find_zombie_target(board: &Board, zombie: &Zombie) -> Option<usize> {
    if zombie.zombie_phase == ZombiePhase::PhaseDiggerTunneling {
        return None;
    }
    let attack_rect = zombie.bite_rect();
    for (id, other) in board.zombies.iter() {
        if other.dead {
            continue;
        }
        // ref: 6454 -- mind_controlled differs: only the other side is food
        if zombie.mind_controlled == other.mind_controlled {
            continue;
        }
        // ref: 6455 -- IsFlying() is the balloon's two flight phases, not the
        // type: a balloon zombie that lost its balloon walks and can be eaten.
        if matches!(
            other.zombie_phase,
            ZombiePhase::PhaseBalloonFlying | ZombiePhase::PhaseBalloonPopping
        ) {
            continue;
        }
        if matches!(
            other.zombie_phase,
            ZombiePhase::PhaseDiggerTunneling
                | ZombiePhase::PhaseBungeeDiving
                | ZombiePhase::PhaseBungeeDivingScreaming
                | ZombiePhase::PhaseBungeeRising
        ) {
            continue;
        }
        if other.zombie_height == ZombieHeight::HeightGettingBungeeDropped
            || other.is_dead_or_dying()
            || other.row != zombie.row
        {
            continue;
        }
        let overlap = Rect::overlap(&attack_rect, &other.rect());
        if overlap >= 20 || (overlap >= 0 && other.is_eating) {
            return Some(id.index() as usize);
        }
    }
    None
}

/// ref: Zombie::EatZombie (7127-7135) -- a bite on a zombie of the other side.
fn eat_zombie(
    board: &mut Board,
    zombie_index: usize,
    target_index: usize,
    events: &mut Vec<GameEvent>,
) {
    // ref: 7129 -- TakeDamage(DAMAGE_PER_EAT, 9U): 9 is
    // DAMAGE_BYPASSES_SHIELD (bit 0) + DAMAGE_DOESNT_CAUSE_FLASH (bit 3)
    let mut flags = ZombieDamageFlags(0);
    flags.set(DamageFlags::DamageBypassesShield);
    flags.set(DamageFlags::DamageDoesntCauseFlash);
    board.damage_zombie(target_index, DAMAGE_PER_EAT, flags.0);
    // ref: 7130 -- StartEating
    if let Some(slot) = board.zombies.get_at_mut(zombie_index as u32) {
        slot.start_eating();
    }
    // ref: 7131-7134 -- the gulp once the bitten zombie's body is gone
    if board
        .zombies
        .get_at(target_index as u32)
        .is_some_and(|target| target.body_health <= 0)
    {
        events.push(GameEvent::ZombieEaten);
    }
}

/// ref: Zombie::StartMindControlled (6984-7024) -- the logic half; the sound
/// is reported as [GameEvent::MindControl].
///
/// The dancer pair's follower links (`mFollowerZombieID`) and the bungee's
/// `mRelatedZombieID` are cleared the way the C++ clears them.
pub fn start_mind_controlled(
    board: &mut Board,
    zombie_index: usize,
    events: &mut Vec<GameEvent>,
) {
    // ref: 6986 PlaySample(SOUND_MINDCONTROLLED)
    events.push(GameEvent::MindControl);
    let Some(zombie) = board.zombies.get_at(zombie_index as u32) else {
        return;
    };
    let zombie_type = zombie.zombie_type;
    let related = zombie.related_zombie_id;
    if let Some(slot) = board.zombies.get_at_mut(zombie_index as u32) {
        // ref: 6987-6988 -- mMindControlled = true; mLastPortalX = -1 (the
        // port's Zombie has no mLastPortalX field)
        slot.mind_controlled = true;
    }
    match zombie_type {
        ZombieType::ZombieDancer => {
            // ref: 6990-6996 -- drop the follower links
            if let Some(slot) = board.zombies.get_at_mut(zombie_index as u32) {
                slot.follower_zombie_id = [0; NUM_BACKUP_DANCERS];
            }
        }
        ZombieType::ZombieBackupDancer => {
            // ref: 6997-7014 -- remove this dancer from its leader's follower
            // list, then drop the back-link.
            let this_id = board.zombies.raw_id_at(zombie_index as u32).unwrap_or(0);
            if let Some(leader) = board
                .zombies
                .try_get_mut(crate::data_array::DataArrayId(related))
            {
                for slot in leader.follower_zombie_id.iter_mut() {
                    if *slot == this_id {
                        *slot = 0;
                        break;
                    }
                }
            }
            if let Some(slot) = board.zombies.get_at_mut(zombie_index as u32) {
                slot.related_zombie_id = 0;
            }
        }
        _ => {
            // ref: 7015-7023 -- unlink the pair only while the partner exists
            if related != 0 {
                let partner_exists = board
                    .zombies
                    .try_get(crate::data_array::DataArrayId(related))
                    .is_some();
                if partner_exists {
                    if let Some(partner) = board
                        .zombies
                        .try_get_mut(crate::data_array::DataArrayId(related))
                    {
                        partner.related_zombie_id = 0;
                    }
                    if let Some(slot) = board.zombies.get_at_mut(zombie_index as u32) {
                        slot.related_zombie_id = 0;
                    }
                }
            }
        }
    }
}

/// ref: Zombie::AnimateChewSound (4823-4877) -- which foley plays when the
/// chewing animation's hand comes down on the plant.
///
/// The awake hypno-shroom branch (`FOLEY_FLOOP`, then the plant dies and the
/// chewer flips side) is carried by the bite tick in `zombie_eating` /
/// `trigger_hypnoshroom`; this reports the ordinary chewing foley for the
/// shell's reanimation timed-event check (`Zombie::Animate` 4993-4997).
pub fn zombie_chew_sound(board: &Board, zombie: &Zombie) -> Option<&'static str> {
    // ref: 4825-4826 -- a snorkel surfacing to eat makes no chew sound yet
    if zombie.zombie_phase == ZombiePhase::PhaseSnorkelUpToEat {
        return None;
    }
    if let Some(plant_index) = find_plant_target(board, zombie, PlantAttack::Chew) {
        let Some(plant) = board.plants.get_at(plant_index as u32) else {
            return None;
        };
        if plant.seed_type == SeedType::SeedHypnoshroom && !plant.is_asleep {
            // ref: 4831-4843 -- FOLEY_FLOOP; the bite tick already pushes it
            return None;
        }
        if plant.seed_type == SeedType::SeedGarlic {
            // ref: 4844-4853 -- the yucky face: FOLEY_CHOMP. The port does not
            // model mYuckyFace, so the first-bite-only gate is not applied.
            return Some("FOLEY_CHOMP");
        }
        // ref: 4854-4864 -- the hard-shelled plants get the softer chomp
        if matches!(
            plant.seed_type,
            SeedType::SeedWallnut | SeedType::SeedTallnut | SeedType::SeedPumpkinshell
        ) {
            return Some("FOLEY_CHOMP_SOFT");
        }
        return Some("FOLEY_CHOMP");
    }
    // ref: 4866-4876 -- nothing in reach: a hypnotised zombie chews softly
    if zombie.mind_controlled {
        Some("FOLEY_CHOMP_SOFT")
    } else {
        Some("FOLEY_CHOMP")
    }
}

/// ref: Zombie::AnimateChewSound (4823-4843) / StartMindControlled
/// (6984-7024) -- an awake hypno-shroom stops the chewer and hypnotises it.
///
/// The C++ runs this from the chewing reanimation's timed event; the port has
/// no animation timeline, so the bite tick in `zombie_eating` runs it.
fn trigger_hypnoshroom(
    board: &mut Board,
    zombie_index: usize,
    plant_index: usize,
    events: &mut Vec<GameEvent>,
) {
    // ref: 4833 PlayFoley(FOLEY_FLOOP)
    events.push(GameEvent::Floop);
    // ref: 4834 aPlant->Die()
    if let Some(mut plant) = board.plants.get_at(plant_index as u32).cloned() {
        plant.die(board);
        if let Some(slot) = board.plants.get_at_mut(plant_index as u32) {
            *slot = plant;
        }
    }
    // ref: 4836 StartMindControlled()
    start_mind_controlled(board, zombie_index, events);
    // ref: 4837 AddPvzpParticle(mPosX + 60, mPosY + 40, mRenderOrder + 1,
    // PARTICLE_MIND_CONTROL)
    let Some((x, y, render_order)) = board.zombies.get_at(zombie_index as u32).map(|z| {
        (z.pos_x + 60.0, z.pos_y + 40.0, z.render_order + 1)
    }) else {
        return;
    };
    board.add_particle(ParticleEffect::ParticleMindControl, x, y, render_order);
    // ref: 4838 TrySpawnLevelAward()
    let finished_adventure = board.finished_adventure;
    crate::level_end::try_spawn_level_award(board, zombie_index, finished_adventure);
    // ref: 4840-4842 -- mVelX = 0.17f, mAnimTicksPerFrame = 18, UpdateAnimSpeed
    // (the port's walking cadence reads anim_ticks_per_frame directly). These
    // are the chew-loop values: as soon as the zombie stops eating, the
    // StopEating -> StartWalkAnim -> PickRandomSpeed path restores a normal
    // walk speed, exactly like the original.
    if let Some(slot) = board.zombies.get_at_mut(zombie_index as u32) {
        slot.vel_x = 0.17;
        slot.anim_ticks_per_frame = 18;
    }
}

// =====================================================================
// The progress meter
// =====================================================================

/// ref: Board::UpdateProgressMeter (5419-5479).
pub fn update_progress_meter(board: &mut Board) {
    if board.is_final_boss_level() {
        let boss = board
            .zombies
            .iter()
            .find(|(_, z)| z.zombie_type == ZombieType::ZombieBoss && !z.is_dead_or_dying())
            .map(|(_, z)| z.clone());
        board.base.progress_meter_width = match boss {
            Some(boss) if boss.body_max_health > 0 => {
                150 * (boss.body_max_health - boss.body_health) / boss.body_max_health
            }
            _ => 150,
        };
        return;
    }
    if board.base.current_wave == 0 {
        return;
    }
    // ref: 5435-5436 -- the flag animation
    if board.base.flag_raise_counter > 0 {
        board.base.flag_raise_counter -= 1;
    }

    let total_width = 150;
    let per_flag =
        crate::level_init::num_waves_per_flag(board.first_time_adventure, board.base.num_waves)
            .max(1);
    let has_flags = progress_meter_has_flags(board);
    let mut total = total_width;
    if has_flags {
        total -= 12 * board.base.num_waves / per_flag;
    }
    let denominator = (board.base.num_waves - 1).max(1);
    let mut current_length = (board.base.current_wave - 1) * total / denominator;
    let mut next_length = board.base.current_wave * total / denominator;
    if has_flags {
        let extra = board.base.current_wave / per_flag * 12;
        current_length += extra;
        next_length += extra;
    }

    // ref: 5456-5469 -- the timer fraction, raised by the wave's health drain
    let mut fraction = if board.base.zombie_countdown_start > 0 {
        (board.base.zombie_countdown_start - board.base.zombie_countdown) as f32
            / board.base.zombie_countdown_start as f32
    } else {
        0.0
    };
    if board.base.zombie_health_to_next_wave != -1 {
        let health_current = total_zombies_health_in_wave(board, board.base.current_wave - 1);
        let damage_target =
            (board.base.zombie_health_wave_start - board.base.zombie_health_to_next_wave).max(1);
        let health_fraction = (damage_target - health_current
            + board.base.zombie_health_to_next_wave) as f32
            / damage_target as f32;
        fraction = fraction.max(health_fraction);
    }

    let length =
        (current_length as f32 + (next_length - current_length) as f32 * fraction).round() as i32;
    let length = length.clamp(1, 150);
    let delta = length - board.base.progress_meter_width;
    let wave_length = total / denominator;
    if (delta > wave_length && board.base.main_counter.is_multiple_of(5))
        || (delta > 0 && board.base.main_counter.is_multiple_of(20))
    {
        board.base.progress_meter_width += 1;
    }
}

/// ref: Board::ProgressMeterHasFlags (Board.cpp:6510-6525) -- whether the
/// meter draws a flag at each flag wave. The level-1 tutorial lawn has none,
/// and neither do the modes that put their own score text on the meter
/// (beghouled, slot machine, squirrel, izombie, the final boss).
///
/// The HUD reads the same answer (`pvz_ui::board_hud`), so it stays public.
pub fn progress_meter_has_flags(board: &Board) -> bool {
    // ref: 6512-6513 -- the first lawn has no flags to raise
    if board.first_time_adventure && board.base.level == 1 {
        return false;
    }
    if board.is_whack_a_zombie_level()
        || board.is_final_boss_level()
        || matches!(
            board.game_mode,
            GameMode::GamemodeChallengeBeghouled | GameMode::GamemodeChallengeBeghouledTwist
        )
        || board.is_slot_machine_level()
        || board.is_squirrel_level()
        || board.is_izombie_level()
    {
        return false;
    }
    true
}
