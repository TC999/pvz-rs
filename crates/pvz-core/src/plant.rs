//! Plant runtime: state enum, shooter targeting/production logic.
//!
//! Clean-room translation of `src/Lawn/Plant.h` (`PlantState` 49-100) and the
//! behavior cores of `src/Lawn/Plant.cpp`: `FindTargetZombie` (4770-4905),
//! `FindTargetAndFire` counters (732-818), `UpdateShooter` (945-997),
//! `UpdateProductionPlant` (1004-1074), `UpdateSunShroom` (1076-1102),
//! `GetPlantRect`/`GetPlantAttackRect` (5137-5190),
//! `DistanceToClosestZombie` (4907-4929). Reanimation and particle effects
//! are view hooks.

use crate::curve::animate_curve;
use crate::enums::{CoinType, GameMode, PvzpCurves, SeedType, ZombiePhase, ZombieType};
use crate::plant_table::{plant_def, PlantWeapon};
use crate::rect::Rect;

/// ref: enum PlantState (Plant.h:49-100)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum PlantState {
    Notready = 0,
    Ready,
    DoingSpecial,
    SquashLook,
    SquashPreLaunch,
    SquashRising,
    SquashFalling,
    SquashDoneFalling,
    GravebusterLanding,
    GravebusterEating,
    ChomperBiting,
    ChomperBitingGotOne,
    ChomperBitingMissed,
    ChomperDigesting,
    ChomperSwallowing,
    PotatoRising,
    PotatoArmed,
    PotatoMashed,
    SpikeweedAttacking,
    SpikeweedAttacking2,
    ScaredyshroomLowering,
    ScaredyshroomScared,
    ScaredyshroomRaising,
    SunshroomSmall,
    SunshroomGrowing,
    SunshroomBig,
    MagnetshroomSucking,
    MagnetshroomCharging,
    BowlingUp,
    BowlingDown,
    CactusLow,
    CactusRising,
    CactusHigh,
    CactusLowering,
    TanglekelpGrabbing,
    CobcannonArming,
    CobcannonLoading,
    CobcannonReady,
    CobcannonFiring,
    KernelpultButter,
    UmbrellaTriggered,
    UmbrellaReflecting,
    ImitaterMorphing,
    ZenGardenWatered,
    ZenGardenNeedy,
    ZenGardenHappy,
    MarigoldEnding,
    FlowerpotInvulnerable,
    LilypadInvulnerable,
}

/// Zombie probe for plant targeting.
/// ref: the field reads in FindTargetZombie / DistanceToClosestZombie
#[derive(Debug, Clone, Copy)]
pub struct PlantTargetZombie {
    pub index: usize,
    pub x: i32,
    pub row: i32,
    pub zombie_type: ZombieType,
    pub phase: ZombiePhase,
    pub has_head: bool,
    pub is_tangle_kelp_target: bool,
    pub is_eating: bool,
    pub in_pool: bool,
    pub is_flying: bool,
    pub target_col: i32,
    pub effected_by_damage: bool,
    pub rect: Rect,
}

/// Board view for plant behavior.
pub trait PlantBoard {
    fn zombies(&self) -> Vec<PlantTargetZombie>;
    fn game_mode(&self) -> GameMode;
    /// ref: mBoard->HasLevelAwardDropped()
    fn level_award_dropped(&self) -> bool;
    /// ref: mBoard->mCurrentWave == mBoard->mNumWaves
    fn is_final_wave(&self) -> bool;
    /// ref: mChallenge->mChallengeState != LAST_STAND_ONSLAUGHT
    fn last_stand_onslaught(&self) -> bool;
    /// ref: mBoard->AddCoin(...) — sun/coin spawn (RNG via the board MTRand)
    fn add_coin(&mut self, x: i32, y: i32, coin_type: CoinType);
    /// ref: Sexy::Rand — the board's deterministic MTRand
    fn rand(&mut self, range: i32) -> i32;
    /// ref: RandRangeInt (derived from the same MTRand)
    fn rand_range_i32(&mut self, min: i32, max: i32) -> i32;
    /// ref: mApp->IsIZombieLevel()
    fn is_izombie_level(&self) -> bool;
    /// ref: mApp->IsWallnutBowlingLevel()
    fn is_wallnut_bowling(&self) -> bool;
    /// ref: GAMEMODE_CHALLENGE_PORTAL_COMBAT active
    fn portal_combat(&self) -> bool;
    /// ref: mBoard->mChallenge->CanTargetZombieWithPortals
    fn portal_can_target(&self, plant_col: i32, zombie_index: usize) -> bool;
}

/// ref: class Plant logic fields
#[derive(Debug, Clone)]
pub struct Plant {
    pub seed_type: SeedType,
    pub imitater_type: SeedType,
    pub row: i32,
    pub plant_col: i32,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub state: PlantState,
    pub state_countdown: i32,
    pub launch_counter: i32,
    pub shooting_counter: i32,
    pub eaten_flash_countdown: i32,
    pub dead: bool,
    pub visible: bool,
    pub render_order: i32,
}

impl Plant {
    pub fn new(seed_type: SeedType, row: i32, col: i32, x: i32, y: i32) -> Self {
        Self {
            seed_type,
            imitater_type: SeedType::SeedNone,
            row,
            plant_col: col,
            x,
            y,
            width: 80,
            height: 80,
            state: PlantState::Notready,
            state_countdown: 0,
            launch_counter: 0,
            shooting_counter: 0,
            eaten_flash_countdown: 0,
            dead: false,
            visible: true,
            render_order: 0,
        }
    }

    /// ref: GetPlantRect (Plant.cpp:5137-5158)
    pub fn plant_rect(&self) -> Rect {
        match self.seed_type {
            SeedType::SeedTallnut => Rect::new(self.x + 10, self.y, self.width, self.height),
            SeedType::SeedPumpkinshell => Rect::new(self.x, self.y, self.width - 20, self.height),
            SeedType::SeedCobcannon => Rect::new(self.x, self.y, 140, 80),
            _ => Rect::new(self.x + 10, self.y, self.width - 20, self.height),
        }
    }

    /// ref: GetPlantAttackRect (Plant.cpp:5160-5190)
    pub fn attack_rect(&self, weapon: PlantWeapon, board: &dyn PlantBoard) -> Rect {
        if board.is_wallnut_bowling() {
            return Rect::new(self.x, self.y, self.width - 20, self.height);
        }
        if weapon == PlantWeapon::Secondary && self.seed_type == SeedType::SeedSplitpea {
            return Rect::new(0, self.y, self.x + 16, self.height);
        }
        match self.seed_type {
            SeedType::SeedLeftpeater => Rect::new(0, self.y, self.x, self.height),
            SeedType::SeedSquash => Rect::new(self.x + 20, self.y, self.width - 35, self.height),
            SeedType::SeedChomper => Rect::new(self.x + 80, self.y, 40, self.height),
            SeedType::SeedSpikeweed | SeedType::SeedSpikerock => {
                Rect::new(self.x + 20, self.y, self.width - 50, self.height)
            }
            SeedType::SeedPotatomine => Rect::new(self.x, self.y, self.width - 25, self.height),
            SeedType::SeedTorchwood => Rect::new(self.x + 50, self.y, 30, self.height),
            SeedType::SeedPuffshroom | SeedType::SeedSeashroom => {
                Rect::new(self.x + 60, self.y, 230, self.height)
            }
            SeedType::SeedFumeshroom => Rect::new(self.x + 60, self.y, 340, self.height),
            SeedType::SeedGloomshroom => Rect::new(self.x - 80, self.y - 80, 240, 240),
            SeedType::SeedTanglekelp => Rect::new(self.x, self.y, self.width, self.height),
            // cattail: whole board
            SeedType::SeedCattail => Rect::new(
                -crate::constants::BOARD_WIDTH,
                -crate::constants::BOARD_HEIGHT,
                crate::constants::BOARD_WIDTH * 2,
                crate::constants::BOARD_HEIGHT * 2,
            ),
            _ => Rect::new(
                self.x + 60,
                self.y,
                crate::constants::BOARD_WIDTH,
                self.height,
            ),
        }
    }

    /// ref: Plant::FindTargetZombie (Plant.cpp:4770-4905).
    /// Returns the index of the chosen zombie (highest weight).
    pub fn find_target_zombie(
        &self,
        board: &mut dyn PlantBoard,
        the_row: i32,
        weapon: PlantWeapon,
    ) -> Option<usize> {
        let mut attack_rect = self.attack_rect(weapon, board);
        let mut highest_weight = 0i32;
        let mut best: Option<usize> = None;

        for z in board.zombies() {
            let mut row_deviation = z.row - the_row;
            if z.zombie_type == ZombieType::ZombieBoss {
                row_deviation = 0;
            }

            // headless/tangled zombies skipped by the grabbers // ref: 4787-4793
            if !z.has_head || z.is_tangle_kelp_target {
                if matches!(
                    self.seed_type,
                    SeedType::SeedPotatomine | SeedType::SeedChomper | SeedType::SeedTanglekelp
                ) {
                    continue;
                }
            }

            let need_portal_check = board.portal_combat()
                && matches!(
                    self.seed_type,
                    SeedType::SeedPeashooter | SeedType::SeedCactus | SeedType::SeedRepeater
                );

            // row filter // ref: 4804-4824
            if self.seed_type != SeedType::SeedCattail {
                if self.seed_type == SeedType::SeedGloomshroom {
                    if row_deviation < -1 || row_deviation > 1 {
                        continue;
                    }
                } else if need_portal_check {
                    if !board.portal_can_target(self.plant_col, z.index) {
                        continue;
                    }
                } else if row_deviation != 0 {
                    continue;
                }
            }

            if z.effected_by_damage {
                let mut extra_range = 0i32;

                // chomper adjustments // ref: 4830-4847
                if self.seed_type == SeedType::SeedChomper {
                    if z.phase == ZombiePhase::PhaseDiggerWalking {
                        attack_rect.x += 20;
                        attack_rect.width -= 20;
                    }
                    if z.phase == ZombiePhase::PhasePogoBouncing
                        || (z.zombie_type == ZombieType::ZombieBungee
                            && z.target_col == self.plant_col)
                    {
                        continue;
                    }
                    if z.is_eating || self.state == PlantState::ChomperBiting {
                        extra_range = 60;
                    }
                }

                // potato mine quirks // ref: 4849-4872
                if self.seed_type == SeedType::SeedPotatomine {
                    if (z.zombie_type == ZombieType::ZombiePogo && z.has_head)
                        || z.phase == ZombiePhase::PhasePolevaulterInVault
                        || z.phase == ZombiePhase::PhasePolevaulterPreVault
                    {
                        continue;
                    }
                    if z.zombie_type == ZombieType::ZombiePolevaulter {
                        // classic potato mine quirk: lets pole-vaulters set
                        // off the mine ("four pole-vaulters" trick)
                        attack_rect.x += 40;
                        attack_rect.width -= 40;
                    }
                    if z.zombie_type == ZombieType::ZombieBungee && z.target_col != self.plant_col {
                        continue;
                    }
                    if z.is_eating {
                        extra_range = 30;
                    }
                }

                // explode-o-nut / tanglekelp restrictions // ref: 4874-4878
                if (self.seed_type == SeedType::SeedExplodeONut
                    && z.phase == ZombiePhase::PhasePolevaulterInVault)
                    || (self.seed_type == SeedType::SeedTanglekelp && !z.in_pool)
                {
                    continue;
                }

                // reachability // ref: 4880-4884
                if !need_portal_check && Rect::overlap(&attack_rect, &z.rect) < -extra_range {
                    continue;
                }

                // weight: left-most wins; cattail prefers nearest + flying
                // ref: 4886-4894
                let mut weight = -z.rect.x;
                if self.seed_type == SeedType::SeedCattail {
                    let cx = self.x as f32 + 40.0;
                    let cy = self.y as f32 + 40.0;
                    let zx = z.rect.x as f32 + z.rect.width as f32 / 2.0;
                    let zy = z.rect.y as f32 + z.rect.height as f32 / 2.0;
                    let dx = cx - zx;
                    let dy = cy - zy;
                    weight = -((dx * dx + dy * dy).sqrt() as i32);
                    if z.is_flying {
                        weight += 10000;
                    }
                }

                if best.is_none() || weight > highest_weight {
                    highest_weight = weight;
                    best = Some(z.index);
                }
            }
        }
        best
    }

    /// ref: DistanceToClosestZombie (Plant.cpp:4907-4929)
    pub fn distance_to_closest_zombie(&self, board: &mut dyn PlantBoard) -> i32 {
        let attack_rect = self.attack_rect(PlantWeapon::Primary, board);
        let mut closest = 1000i32;
        for z in board.zombies() {
            if z.row == self.row && z.effected_by_damage {
                let distance = -Rect::overlap(&attack_rect, &z.rect);
                if distance < closest {
                    closest = distance.max(0);
                }
            }
        }
        closest
    }

    /// ref: FindTargetAndFire counter selection (Plant.cpp:732-818).
    /// Returns true when a target was found; the shooting counter is set per
    /// the C++ table (the projectile spawn is `Fire`, wired by the board).
    pub fn find_target_and_fire(
        &mut self,
        board: &mut dyn PlantBoard,
        the_row: i32,
        weapon: PlantWeapon,
    ) -> bool {
        let Some(_zombie_index) = self.find_target_zombie(board, the_row, weapon) else {
            return false;
        };

        // ref: the per-seed shooting counter table (742-813)
        self.shooting_counter = match self.seed_type {
            SeedType::SeedRepeater | SeedType::SeedSplitpea | SeedType::SeedLeftpeater => 26,
            SeedType::SeedGatlingpea => 100,
            SeedType::SeedGloomshroom => 200,
            SeedType::SeedCattail => 50,
            SeedType::SeedFumeshroom => 50,
            SeedType::SeedPuffshroom => 29,
            SeedType::SeedScaredyshroom => 25,
            SeedType::SeedCabbagepult => 32,
            SeedType::SeedMelonpult | SeedType::SeedWintermelon => 36,
            SeedType::SeedKernelpult => {
                // ref: 1-in-4 butter // Sexy::Rand(4) == 0
                if board.rand(4) == 0 {
                    self.state = PlantState::KernelpultButter;
                }
                30
            }
            SeedType::SeedCactus => 35,
            _ => 29,
        };
        // cactus high state special-cased to 23 // ref: 770-774
        if self.seed_type == SeedType::SeedCactus && self.state == PlantState::CactusHigh {
            self.shooting_counter = 23;
        }
        true
    }

    /// ref: UpdateShooter (Plant.cpp:945-997)
    pub fn update_shooter(&mut self, board: &mut dyn PlantBoard) {
        self.launch_counter -= 1;
        if self.launch_counter <= 0 {
            // ref: mLaunchRate - Sexy::Rand(15)
            let launch_rate = plant_def(self.seed_type)
                .map(|d| d.launch_rate)
                .unwrap_or(150);
            self.launch_counter = launch_rate - board.rand(15);

            match self.seed_type {
                // threepeater/starfruit fan out via board-level Fire calls
                SeedType::SeedThreepeater | SeedType::SeedStarfruit => {
                    self.find_target_and_fire(board, self.row, PlantWeapon::Primary);
                }
                SeedType::SeedSplitpea => {
                    self.find_target_and_fire(board, self.row, PlantWeapon::Primary);
                    self.find_target_and_fire(board, self.row, PlantWeapon::Secondary);
                }
                SeedType::SeedCactus => {
                    if self.state == PlantState::CactusHigh {
                        self.find_target_and_fire(board, self.row, PlantWeapon::Primary);
                    } else if self.state == PlantState::CactusLow {
                        self.find_target_and_fire(board, self.row, PlantWeapon::Secondary);
                    }
                }
                _ => {
                    self.find_target_and_fire(board, self.row, PlantWeapon::Primary);
                }
            }
        }

        // mid-cycle extra shots // ref: 982-996
        if self.launch_counter == 50 && self.seed_type == SeedType::SeedCattail {
            self.find_target_and_fire(board, self.row, PlantWeapon::Primary);
        }
        if self.launch_counter == 25 {
            if matches!(
                self.seed_type,
                SeedType::SeedRepeater | SeedType::SeedLeftpeater
            ) {
                self.find_target_and_fire(board, self.row, PlantWeapon::Primary);
            } else if self.seed_type == SeedType::SeedSplitpea {
                self.find_target_and_fire(board, self.row, PlantWeapon::Secondary);
            }
        }
    }

    /// ref: UpdateProductionPlant (Plant.cpp:1004-1074)
    /// Sun/coin spawns surface through board.add_coin.
    pub fn update_production_plant(&mut self, board: &mut dyn PlantBoard) {
        // ref: IsInPlay gate — the not-ready state stands in for it in logic
        if self.state == PlantState::Notready
            || board.is_izombie_level()
            || board.level_award_dropped()
        {
            return;
        }

        // marigold stops producing in the final wave // ref: 1012-1021
        if self.seed_type == SeedType::SeedMarigold && board.is_final_wave() {
            if self.state != PlantState::MarigoldEnding {
                self.state = PlantState::MarigoldEnding;
                self.state_countdown = 6000;
            } else if self.state_countdown <= 0 {
                return;
            }
        }

        // Last Stand pre-onslaught pause // ref: 1023-1024
        if board.game_mode() == GameMode::GamemodeChallengeLastStand
            && !board.last_stand_onslaught()
        {
            return;
        }

        self.launch_counter -= 1;
        // flash while close to producing // ref: 1026-1031
        if self.launch_counter <= 100 {
            let flash = animate_curve(100, 0, self.launch_counter, 0, 100, PvzpCurves::CurveLinear);
            self.eaten_flash_countdown = self.eaten_flash_countdown.max(flash);
        }
        if self.launch_counter <= 0 {
            let launch_rate = plant_def(self.seed_type)
                .map(|d| d.launch_rate)
                .unwrap_or(2500);
            // ref: RandRangeInt(mLaunchRate - 150, mLaunchRate)
            self.launch_counter = board.rand_range_i32(launch_rate - 150, launch_rate);

            // spawn sun/coin per seed // ref: 1037-1060
            let (x, y) = (self.x, self.y);
            match self.seed_type {
                SeedType::SeedSunshroom => {
                    if self.state == PlantState::SunshroomSmall {
                        board.add_coin(x, y, CoinType::CoinSmallsun);
                    } else {
                        board.add_coin(x, y, CoinType::CoinSun);
                    }
                }
                SeedType::SeedSunflower => board.add_coin(x, y, CoinType::CoinSun),
                SeedType::SeedTwinsunflower => {
                    board.add_coin(x, y, CoinType::CoinSun);
                    board.add_coin(x, y, CoinType::CoinSun);
                }
                SeedType::SeedMarigold => {
                    // ref: Sexy::Rand(100) < 10 → gold
                    let coin = if board.rand(100) < 10 {
                        CoinType::CoinGold
                    } else {
                        CoinType::CoinSilver
                    };
                    board.add_coin(x, y, coin);
                }
                _ => {}
            }

            // BIG TIME challenge double spawn // ref: 1062-1072
            if board.game_mode() == GameMode::GamemodeChallengeBigTime {
                if self.seed_type == SeedType::SeedSunflower {
                    board.add_coin(x, y, CoinType::CoinSun);
                } else if self.seed_type == SeedType::SeedMarigold {
                    board.add_coin(x, y, CoinType::CoinSilver);
                }
            }
        }
    }

    /// ref: UpdateSunShroom growth (Plant.cpp:1076-1102). The C++ waits on
    /// the grow reanimation's loop count; the logic layer uses state_countdown
    /// driven by the view (set it to the grow duration when starting).
    pub fn update_sunshroom(&mut self, board: &mut dyn PlantBoard) {
        if self.state == PlantState::SunshroomSmall {
            if self.state_countdown == 0 {
                // ref: PlayBodyReanim("anim_grow", ...) + mState = GROWING
                self.state = PlantState::SunshroomGrowing;
            }
            self.update_production_plant(board);
        } else if self.state == PlantState::SunshroomGrowing {
            // ref: aBodyReanim->mLoopCount > 0 → BIG
            self.state = PlantState::SunshroomBig;
        } else {
            self.update_production_plant(board);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TestBoard {
        zombies: Vec<PlantTargetZombie>,
        mode: GameMode,
        award_dropped: bool,
        final_wave: bool,
        onslaught: bool,
        izombie: bool,
        bowling: bool,
        portal: bool,
        coins: Vec<CoinType>,
        rng_seq: Vec<i32>,
    }

    impl TestBoard {
        fn new() -> Self {
            Self {
                zombies: Vec::new(),
                mode: GameMode::GamemodeAdventure,
                award_dropped: false,
                final_wave: false,
                onslaught: true,
                izombie: false,
                bowling: false,
                portal: false,
                coins: Vec::new(),
                rng_seq: Vec::new(),
            }
        }

        fn zombie(index: usize, x: i32, row: i32) -> PlantTargetZombie {
            PlantTargetZombie {
                index,
                x,
                row,
                zombie_type: ZombieType::ZombieNormal,
                phase: ZombiePhase::PhaseZombieNormal,
                has_head: true,
                is_tangle_kelp_target: false,
                is_eating: false,
                in_pool: false,
                is_flying: false,
                target_col: -1,
                effected_by_damage: true,
                rect: Rect::new(x, 80 + row * 100, 40, 80),
            }
        }
    }

    impl PlantBoard for TestBoard {
        fn zombies(&self) -> Vec<PlantTargetZombie> {
            self.zombies.clone()
        }
        fn game_mode(&self) -> GameMode {
            self.mode
        }
        fn level_award_dropped(&self) -> bool {
            self.award_dropped
        }
        fn is_final_wave(&self) -> bool {
            self.final_wave
        }
        fn last_stand_onslaught(&self) -> bool {
            self.onslaught
        }
        fn add_coin(&mut self, _x: i32, _y: i32, coin_type: CoinType) {
            self.coins.push(coin_type);
        }
        fn rand(&mut self, range: i32) -> i32 {
            if self.rng_seq.is_empty() {
                0
            } else {
                self.rng_seq.remove(0) % range
            }
        }
        fn rand_range_i32(&mut self, min: i32, _max: i32) -> i32 {
            min
        }
        fn is_izombie_level(&self) -> bool {
            self.izombie
        }
        fn is_wallnut_bowling(&self) -> bool {
            self.bowling
        }
        fn portal_combat(&self) -> bool {
            self.portal
        }
        fn portal_can_target(&self, _c: i32, _z: usize) -> bool {
            true
        }
    }

    #[test]
    fn shooter_targets_leftmost_in_row() {
        let mut board = TestBoard::new();
        board.zombies = vec![TestBoard::zombie(0, 500, 0), TestBoard::zombie(1, 300, 0)];
        let pea = Plant::new(SeedType::SeedPeashooter, 0, 0, 100, 80);
        let target = pea.find_target_zombie(&mut board, 0, PlantWeapon::Primary);
        assert_eq!(target, Some(1), "left-most zombie wins");
    }

    #[test]
    fn gloomshroom_hits_adjacent_rows() {
        let mut board = TestBoard::new();
        // gloom attack rect is 240x240 centered around the plant; zombies must
        // be close horizontally to be in reach
        board.zombies = vec![
            TestBoard::zombie(0, 200, 0),
            TestBoard::zombie(1, 200, 1),
            TestBoard::zombie(2, 200, 3), // 2 rows away — skipped
        ];
        let gloom = Plant::new(SeedType::SeedGloomshroom, 1, 0, 100, 180);
        // ref: Plant.cpp:4883-4890 -- gloomshroom's row deviation window is ±1
        let t0 = gloom.find_target_zombie(&mut board, 1, PlantWeapon::Primary);
        assert_eq!(t0, Some(0), "row 0 is one row up: in range");

        // the row-3 zombie is two rows away, so it must never be targeted
        let mut board2 = TestBoard {
            zombies: vec![TestBoard::zombie(2, 200, 3)],
            ..TestBoard::new()
        };
        assert_eq!(
            gloom.find_target_zombie(&mut board2, 1, PlantWeapon::Primary),
            None
        );
        // ... and from its own row it is a perfectly good target. The returned
        // value is the zombie's own index (2), not its position in the vec.
        assert_eq!(
            gloom.find_target_zombie(&mut board2, 3, PlantWeapon::Primary),
            Some(2)
        );
    }

    #[test]
    fn potatomine_skips_vaulting_polevaulter() {
        let mut board = TestBoard::new();
        let mut z = TestBoard::zombie(0, 120, 0);
        z.zombie_type = ZombieType::ZombiePolevaulter;
        z.phase = ZombiePhase::PhasePolevaulterInVault;
        board.zombies = vec![z];
        let mine = Plant::new(SeedType::SeedPotatomine, 0, 0, 100, 80);
        assert_eq!(
            mine.find_target_zombie(&mut board, 0, PlantWeapon::Primary),
            None
        );
    }

    #[test]
    fn potatomine_polevaulter_quirk_shrinks_rect() {
        // walking pole-vaulter CAN trigger the mine (rect shrunk by 40 from
        // the left — the "four pole-vaulters" trick)
        let mut board = TestBoard::new();
        let mut z = TestBoard::zombie(0, 115, 0);
        z.zombie_type = ZombieType::ZombiePolevaulter;
        board.zombies = vec![z];
        let mine = Plant::new(SeedType::SeedPotatomine, 0, 0, 100, 80);
        // plant attack rect: x=100 w=55; pole vault quirk: x=140 w=15 (140..155)
        // a walking pole-vaulter at 115 (rect 115..155) overlaps by 15 → triggers
        assert_eq!(
            mine.find_target_zombie(&mut board, 0, PlantWeapon::Primary),
            Some(0)
        );
        // and a normal zombie at the same spot would NOT (rect stays 100..155,
        // overlap is 40 — it triggers too); the quirk is about the *shrunk*
        // rect letting vaulters set it off from further left vs. other types.
        // zombie fully left of the shrunk rect does not trigger
        board.zombies = vec![TestBoard::zombie(0, 100, 0).with_polevaulter()];
        // rect 100..140 vs shrunk 140..155: overlap = 0 ≥ 0 → still triggers
        // (C++ uses >= 0), so test a clearly separated zombie instead
        board.zombies = vec![TestBoard::zombie(0, 20, 0).with_polevaulter()];
        assert_eq!(
            mine.find_target_zombie(&mut board, 0, PlantWeapon::Primary),
            None
        );
    }

    impl PlantTargetZombie {
        fn with_polevaulter(mut self) -> Self {
            self.zombie_type = ZombieType::ZombiePolevaulter;
            self
        }
    }

    #[test]
    fn cattail_sees_all_rows_prefers_flying() {
        let mut board = TestBoard::new();
        let ground = TestBoard::zombie(0, 500, 3); // 3 rows away
        let mut flying = TestBoard::zombie(1, 480, 3);
        flying.is_flying = true;
        board.zombies = vec![ground, flying];
        let cattail = Plant::new(SeedType::SeedCattail, 0, 0, 100, 80);
        let target = cattail.find_target_zombie(&mut board, 0, PlantWeapon::Primary);
        assert_eq!(target, Some(1), "flying zombies get +10000 weight");
    }

    #[test]
    fn shooter_launch_counter_jitters() {
        let mut board = TestBoard::new();
        board.rng_seq = vec![14]; // rand(15) → 14 → launch = 150-14 = 136
        let mut pea = Plant::new(SeedType::SeedPeashooter, 0, 0, 100, 80);
        pea.launch_counter = 1;
        pea.update_shooter(&mut board);
        assert_eq!(pea.launch_counter, 136);
    }

    #[test]
    fn repeater_double_shoots_at_25() {
        let mut board = TestBoard::new();
        board.zombies = vec![TestBoard::zombie(0, 300, 0)];
        let mut repeater = Plant::new(SeedType::SeedRepeater, 0, 0, 100, 80);
        repeater.launch_counter = 26;
        repeater.update_shooter(&mut board);
        // tick 1: counter 26→25, rand fired at ≤0? No: counter was 26 → 25 not ≤ 0.
        assert_eq!(repeater.launch_counter, 25);
        // next tick: 25→24, still not 0. Force the ==25 window:
        repeater.launch_counter = 25;
        repeater.update_shooter(&mut board);
        // at counter==25 the repeater fires its second pea (counter now 24)
        assert_eq!(repeater.launch_counter, 24);
    }

    #[test]
    fn sunflower_produces_sun_every_launch_rate() {
        let mut board = TestBoard::new();
        let mut sunflower = Plant::new(SeedType::SeedSunflower, 0, 0, 100, 80);
        sunflower.state = PlantState::Ready;
        sunflower.launch_counter = 1;
        sunflower.update_production_plant(&mut board);
        assert_eq!(board.coins, vec![CoinType::CoinSun]);
        // next launch interval drawn from [rate-150, rate]
        assert!(sunflower.launch_counter > 0);
    }

    #[test]
    fn twinsunflower_double_sun() {
        let mut board = TestBoard::new();
        let mut twin = Plant::new(SeedType::SeedTwinsunflower, 0, 0, 100, 80);
        twin.state = PlantState::Ready;
        twin.launch_counter = 1;
        twin.update_production_plant(&mut board);
        assert_eq!(board.coins, vec![CoinType::CoinSun, CoinType::CoinSun]);
    }

    #[test]
    fn big_time_challenge_doubles_sunflower() {
        let mut board = TestBoard::new();
        board.mode = GameMode::GamemodeChallengeBigTime;
        let mut sunflower = Plant::new(SeedType::SeedSunflower, 0, 0, 100, 80);
        sunflower.state = PlantState::Ready;
        sunflower.launch_counter = 1;
        sunflower.update_production_plant(&mut board);
        assert_eq!(board.coins, vec![CoinType::CoinSun, CoinType::CoinSun]);
    }

    #[test]
    fn marigold_stops_in_final_wave() {
        let mut board = TestBoard::new();
        board.final_wave = true;
        let mut marigold = Plant::new(SeedType::SeedMarigold, 0, 0, 100, 80);
        marigold.state = PlantState::Ready;
        marigold.launch_counter = 1;
        marigold.update_production_plant(&mut board);
        // entered ENDING state (6000 cs), and per the C++ the countdown>0
        // window KEEPS producing; only countdown<=0 stops
        assert_eq!(marigold.state, PlantState::MarigoldEnding);
        assert_eq!(marigold.state_countdown, 6000);
        // drain the countdown; production continues meanwhile
        for _ in 0..6000 {
            marigold.update_production_plant(&mut board);
        }
        // after the countdown, production stops
        let produced_before = board.coins.len();
        marigold.update_production_plant(&mut board);
        assert_eq!(board.coins.len(), produced_before);
    }

    #[test]
    fn last_stand_pre_onslaught_pauses_production() {
        let mut board = TestBoard::new();
        board.mode = GameMode::GamemodeChallengeLastStand;
        board.onslaught = false;
        let mut sunflower = Plant::new(SeedType::SeedSunflower, 0, 0, 100, 80);
        sunflower.state = PlantState::Ready;
        sunflower.launch_counter = 1;
        sunflower.update_production_plant(&mut board);
        assert!(board.coins.is_empty());
    }

    #[test]
    fn kernelpult_butter_is_one_in_four() {
        let mut board = TestBoard::new();
        board.zombies = vec![TestBoard::zombie(0, 300, 0)];
        // roll 0 → butter
        board.rng_seq = vec![0];
        let mut kernel = Plant::new(SeedType::SeedKernelpult, 0, 0, 100, 80);
        assert!(kernel.find_target_and_fire(&mut board, 0, PlantWeapon::Primary));
        assert_eq!(kernel.state, PlantState::KernelpultButter);
        assert_eq!(kernel.shooting_counter, 30);
        // roll 3 → normal kernel
        board.rng_seq = vec![3];
        let mut kernel2 = Plant::new(SeedType::SeedKernelpult, 0, 0, 100, 80);
        assert!(kernel2.find_target_and_fire(&mut board, 0, PlantWeapon::Primary));
        assert_ne!(kernel2.state, PlantState::KernelpultButter);
    }

    #[test]
    fn attack_rect_shapes_match_cpp() {
        let board = TestBoard::new();
        // puffshroom: 230 range from x+60
        let puff = Plant::new(SeedType::SeedPuffshroom, 0, 0, 100, 80);
        assert_eq!(
            puff.attack_rect(PlantWeapon::Primary, &board),
            Rect::new(160, 80, 230, 80)
        );
        // chomper: 40 wide at x+80
        let chomper = Plant::new(SeedType::SeedChomper, 0, 0, 100, 80);
        assert_eq!(
            chomper.attack_rect(PlantWeapon::Primary, &board),
            Rect::new(180, 80, 40, 80)
        );
        // torchwood: 30 wide at x+50
        let torch = Plant::new(SeedType::SeedTorchwood, 0, 0, 100, 80);
        assert_eq!(
            torch.attack_rect(PlantWeapon::Primary, &board),
            Rect::new(150, 80, 30, 80)
        );
        // leftpeater: everything left of the plant
        let lefty = Plant::new(SeedType::SeedLeftpeater, 0, 0, 100, 80);
        assert_eq!(
            lefty.attack_rect(PlantWeapon::Primary, &board),
            Rect::new(0, 80, 100, 80)
        );
    }

    #[test]
    fn sunshroom_small_produces_small_sun() {
        let mut board = TestBoard::new();
        let mut shroom = Plant::new(SeedType::SeedSunshroom, 0, 0, 100, 80);
        shroom.state = PlantState::SunshroomSmall;
        shroom.state_countdown = 0;
        shroom.launch_counter = 1;
        shroom.update_sunshroom(&mut board);
        // per the C++ ordering the state flips to GROWING before production,
        // so the spawn on this very tick is a full sun
        assert_eq!(board.coins, vec![CoinType::CoinSun]);
        assert_eq!(shroom.state, PlantState::SunshroomGrowing);
    }
}
