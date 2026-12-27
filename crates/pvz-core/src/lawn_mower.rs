//! Lawn mower logic.
//!
//! Clean-room translation of `src/Lawn/LawnMower.{h,cpp}` — the state
//! machine, movement and collision (Update/StartMower/SquishMower/Die/
//! UpdatePool), leaving the reanimation attachment hooks as a `MowerView`
//! trait so the render layer (M5) plugs in without touching the logic.
//!
//! Coordinates stay f32 board pixels (C++ float), counters stay i32.

use crate::curve::animate_curve_f32;
use crate::enums::{
    LawnMowerState, LawnMowerType, MowerHeight, PlantRowType, PvzpCurves, ZombiePhase, ZombieType,
};
use crate::rect::Rect;

/// Board geometry the mower needs (subset of Board helpers, deterministic).
/// The full Board arrives in a later M3 batch; tests implement this trait.
pub trait MowerBoard {
    /// ref: Board::GetPosYBasedOnRow (Board.cpp:8863-8877)
    fn pos_y_based_on_row(&self, pos_x: f32, row: i32) -> f32;
    /// ref: mPlantRow[row]
    fn plant_row(&self, row: i32) -> PlantRowType;
    /// ref: (Die) (LawnMower.cpp:369-380) -- the board side of a mower going
    /// away: a purchased bonus mower spawns rolling in from the left while
    /// `mBonusLawnMowersRemaining > 0` and the level award is not out.
    fn mower_died(&mut self, row: i32);
    /// ref: mWaveRowGotLawnMowered/mTriggeredLawnMowers side effects
    fn mower_triggered(&mut self, row: i32);
    /// Zombies of this row overlapping the mower get mowed (callback style).
    /// Returns the ids/rects handled by the board layer.
    fn collect_mowable_zombies(&mut self, row: i32, attack_rect: &Rect) -> Vec<ZombieRef>;
    /// ref: `MowZombie` (LawnMower.cpp:143-176) -- the zombie under the blade.
    ///
    /// `with_loot` is the pool cleaner's branch: it calls `DieWithLoot`
    /// (169), while the lawn mower runs `MowDown`, which drops the loot only
    /// after the mowered animation has played (Zombie.cpp:8644).
    fn mow_zombie_died(&mut self, zombie_index: usize, with_loot: bool);

    /// ref: StartMower (LawnMower.cpp:382-404) -- the start foley differs by
    /// mower type (FOLEY_POOL_CLEANER for the pool cleaner, FOLEY_LAWNMOWER for
    /// the wheeled mower). Default no-op so a logic-only test board can ignore
    /// the view half.
    fn mower_started_foley(&mut self, _mower_type: LawnMowerType) {}

    /// ref: UpdatePool (LawnMower.cpp:98-124) -- the splash reanimation, the
    /// PARTICLE_PLANTING_POOL request and the water foley that fire when the
    /// pool cleaner enters (`entering = true`: FOLEY_ZOMBIESPLASH) or leaves
    /// (FOLEY_PLANT_WATER) the pool. `x`/`y`/`render_order` are the mower's
    /// own values; the board places the splash at `(x, y + 25)` and the
    /// particle at `(x + 50, y + 42)`.
    fn mower_pool_splash(&mut self, _x: f32, _y: f32, _render_order: i32, _entering: bool) {}
}

/// The pool cleaner's reanimation state.
///
/// // ref: LawnMower.cpp:74-79, 111, 124, 155-167, 137-140 -- the C++ drives
/// the layer imperatively through the reanim: `anim_land` at rest,
/// `anim_water` while submerged, `anim_suck` / `anim_landsuck` while a
/// zombie is being vacuumed (`PLAY_ONCE_AND_HOLD`; the pool branch falls back
/// to `anim_water` once the one-shot completes, the land branch holds the
/// final frame). The port keeps that state on the mower so the renderer can
/// derive the layer from logic state, like the plant/zombie body animations.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PoolCleanerAnim {
    #[default]
    Land,
    Water,
    Suck,
    LandSuck,
}

/// reanim/PoolCleaner.reanim: `anim_suck` spans 24 frames (23..47) played at
/// 35 fps by PlayReanim (LawnMower.cpp:161) -> 24 / 35 s = 68.57 ticks.
const POOL_SUCK_TICKS: i32 = 69;
/// reanim/PoolCleaner.reanim: `anim_landsuck` spans 23 frames (47..70) at
/// 35 fps (LawnMower.cpp:166) -> 23 / 35 s = 65.71 ticks.
const POOL_LAND_SUCK_TICKS: i32 = 66;

/// Minimal zombie view the mower logic needs.
/// ref: the field reads in Update (mDead/mZombieType/mRow/mZombiePhase/...)
#[derive(Debug, Clone, Copy)]
pub struct ZombieRef {
    /// the zombie's DataArray slot -- the board resolves the damage through it
    pub index: usize,
    pub zombie_type: ZombieType,
    pub phase: ZombiePhase,
    pub has_head: bool,
    pub effected_by_damage: bool,
    pub is_tangle_kelp_target: bool,
    /// ref: GetZombieRect()
    pub rect: Rect,
}

/// ref: class LawnMower fields
#[derive(Debug, Clone)]
pub struct LawnMower {
    pub pos_x: f32,
    pub pos_y: f32,
    pub render_order: i32,
    pub row: i32,
    pub anim_ticks_per_frame: i32,
    pub chomp_counter: i32,
    pub rolling_in_counter: i32,
    pub squished_counter: i32,
    pub mower_state: LawnMowerState,
    pub dead: bool,
    pub visible: bool,
    pub mower_type: LawnMowerType,
    pub altitude: f32,
    pub mower_height: MowerHeight,
    pub last_portal_x: i32,
    /// ref: the pool cleaner reanim layer (LawnMower.cpp:111/124/155-167) --
    /// runtime-only, never serialized (the C++ reanim is rebuilt on load).
    pub pool_anim: PoolCleanerAnim,
    /// Ticks left in the pool cleaner's one-shot vacuum animation
    /// (`anim_suck` / `anim_landsuck`). Runtime-only.
    pub pool_suck_counter: i32,
}

impl Default for LawnMower {
    fn default() -> Self {
        Self {
            pos_x: 0.0,
            pos_y: 0.0,
            render_order: 0,
            row: 0,
            anim_ticks_per_frame: 0,
            chomp_counter: 0,
            rolling_in_counter: 0,
            squished_counter: 0,
            mower_state: LawnMowerState::MowerReady,
            dead: false,
            visible: false,
            mower_type: LawnMowerType::LawnmowerLawn,
            altitude: 0.0,
            mower_height: MowerHeight::MowerHeightLand,
            last_portal_x: 0,
            pool_anim: PoolCleanerAnim::Land,
            pool_suck_counter: 0,
        }
    }
}

impl LawnMower {
    /// ref: LawnMowerInitialize (LawnMower.cpp:30-85) — the logic half;
    /// mower type selection needs board state, so the caller passes it.
    pub fn initialize(&mut self, row: i32, mower_type: LawnMowerType, board: &mut dyn MowerBoard) {
        self.row = row;
        self.pos_x = -160.0;
        // ref: mPosY = mBoard->GetPosYBasedOnRow(mPosX + 40.0f, theRow) + 23.0f
        self.pos_y = board.pos_y_based_on_row(self.pos_x + 40.0, row) + 23.0;
        self.dead = false;
        self.mower_state = LawnMowerState::MowerReady;
        self.visible = true;
        self.chomp_counter = 0;
        self.rolling_in_counter = 0;
        self.squished_counter = 0;
        self.last_portal_x = -1;
        self.mower_type = mower_type;
        // ref: LawnMower.cpp:74-79 -- the pool cleaner starts on anim_land
        self.pool_anim = PoolCleanerAnim::Land;
        self.pool_suck_counter = 0;
    }

    /// ref: GetLawnMowerAttackRect (LawnMower.cpp:417-420)
    pub fn attack_rect(&self) -> Rect {
        Rect::new(self.pos_x as i32, self.pos_y as i32, 50, 80)
    }

    /// ref: StartMower (LawnMower.cpp:382-404)
    pub fn start_mower(&mut self, board: &mut dyn MowerBoard) {
        if self.mower_state == LawnMowerState::MowerTriggered {
            return;
        }
        // ref: 390-399 -- the pool cleaner plays FOLEY_POOL_CLEANER and runs
        // its reanim at 35 fps; the wheeled mower plays FOLEY_LAWNMOWER at 70.
        board.mower_started_foley(self.mower_type);
        board.mower_triggered(self.row);
        self.mower_state = LawnMowerState::MowerTriggered;
    }

    /// ref: MowZombie (LawnMower.cpp:143-176) -- one zombie under the blade.
    ///
    /// A ready mower starts rolling (25-tick chomp); a triggered one just
    /// re-arms its chomp (50). The pool cleaner kills with loot instead of
    /// mowing, which is the only branch that hands out money.
    pub fn mow_zombie(&mut self, board: &mut dyn MowerBoard, zombie: &ZombieRef) {
        if self.mower_state == LawnMowerState::MowerReady {
            self.start_mower(board);
            self.chomp_counter = 25;
        } else if self.mower_state == LawnMowerState::MowerTriggered {
            self.chomp_counter = 50;
        }

        if self.mower_type == LawnMowerType::LawnmowerPool {
            // ref: 155-167 -- the vacuum layer depends on whether the cleaner
            // is submerged (anim_suck) or on land (anim_landsuck). Both are
            // PLAY_ONCE_AND_HOLD at 35 fps; the pool branch returns to
            // anim_water once the one-shot completes (137-140).
            if self.mower_height == MowerHeight::MowerHeightInPool {
                self.pool_anim = PoolCleanerAnim::Suck;
                self.pool_suck_counter = POOL_SUCK_TICKS;
            } else {
                self.pool_anim = PoolCleanerAnim::LandSuck;
                self.pool_suck_counter = POOL_LAND_SUCK_TICKS;
            }
            board.mow_zombie_died(zombie.index, true);
        } else {
            board.mow_zombie_died(zombie.index, false);
        }
    }

    /// ref: SquishMower (LawnMower.cpp:406-415)
    pub fn squish_mower(&mut self) {
        self.mower_state = LawnMowerState::MowerSquished;
        self.squished_counter = 500;
    }

    /// ref: Die (LawnMower.cpp:369-380)
    pub fn die(&mut self, board: &mut dyn MowerBoard) {
        self.dead = true;
        board.mower_died(self.row);
    }

    /// ref: Update (LawnMower.cpp:178-273)
    /// Returns true when the mower is still alive after this tick.
    pub fn update(&mut self, board: &mut dyn MowerBoard, scene_playing: bool) -> bool {
        if self.mower_state == LawnMowerState::MowerSquished {
            self.squished_counter -= 1;
            if self.squished_counter <= 0 {
                self.die(board);
                return !self.dead;
            }
            // ref: 178-188 -- a squished mower whose countdown has not run out
            // still falls through to the collision and movement half below
            // (C++ line 236 accepts MOWER_SQUISHED as a moving state too).
        }

        if self.mower_state == LawnMowerState::MowerRollingIn {
            self.rolling_in_counter += 1;
            // ref: PvzpAnimateCurveFloat(0, 100, mRollingInCounter, -160, -21, EASE_IN_OUT)
            self.pos_x = animate_curve_f32(
                0,
                100,
                self.rolling_in_counter,
                -160.0,
                -21.0,
                PvzpCurves::CurveEaseInOut,
            );
            if self.rolling_in_counter == 100 {
                self.mower_state = LawnMowerState::MowerReady;
            }
            return true;
        }

        if !scene_playing {
            return true;
        }

        // ref: UpdatePool (137-140) -- the pool cleaner's one-shot vacuum
        // animation runs on its own clock, independent of the zombie scan.
        if self.mower_type == LawnMowerType::LawnmowerPool && self.pool_suck_counter > 0 {
            self.pool_suck_counter -= 1;
        }

        // zombie collision // ref: lines 206-234
        let attack_rect = self.attack_rect();
        let overlaps = board.collect_mowable_zombies(self.row, &attack_rect);
        for z in overlaps {
            // ref: the overlap threshold (balloon 20, others 0) and the
            // "bungee/dead cannot trigger" condition
            let threshold = if z.zombie_type == ZombieType::ZombieBalloon {
                20
            } else {
                0
            };
            let overlap = Rect::overlap(&attack_rect, &z.rect);
            if overlap > threshold
                && z.phase != ZombiePhase::PhaseZombieMowered
                && !z.is_tangle_kelp_target
                && z.effected_by_damage
                && (self.mower_state != LawnMowerState::MowerReady
                    || (z.zombie_type != ZombieType::ZombieBungee && z.has_head))
            {
                // ref: MowZombie (143-176) -- the chomp counter re-arms per
                // hit and the pool cleaner kills instead of mowing
                self.mow_zombie(board, &z);
            }
        }

        // movement // ref: lines 236-270 -- both the triggered and the squished
        // mower keep rolling
        if self.mower_state != LawnMowerState::MowerTriggered
            && self.mower_state != LawnMowerState::MowerSquished
        {
            return true;
        }

        let mut speed = 3.33f32;
        if self.mower_type == LawnMowerType::LawnmowerPool {
            speed = 2.5;
        }
        if self.chomp_counter > 0 {
            self.chomp_counter -= 1;
            speed = animate_curve_f32(
                50,
                0,
                self.chomp_counter,
                speed,
                1.0,
                PvzpCurves::CurveBounceSlowMiddle,
            );
        }
        self.pos_x += speed;
        self.pos_y = board.pos_y_based_on_row(self.pos_x + 40.0, self.row) + 23.0;

        // ref: 254-257 -- only the pool cleaner runs the pool height machine
        if self.mower_type == LawnMowerType::LawnmowerPool {
            match self.update_pool() {
                PoolTransition::EnteringWater => {
                    // ref: 96-102 -- splash at (mPosX, mPosY + 25), particle at
                    // (mPosX + 50, mPosY + 42), render order + 1, ZOMBIESPLASH
                    board.mower_pool_splash(self.pos_x, self.pos_y, self.render_order, true);
                }
                PoolTransition::Submerged => {
                    // ref: 110-111 -- the submerged cleaner loops anim_water
                    self.pool_anim = PoolCleanerAnim::Water;
                }
                PoolTransition::ExitingWater => {
                    // ref: 118-124 -- same splash, FOLEY_PLANT_WATER, anim_land
                    board.mower_pool_splash(self.pos_x, self.pos_y, self.render_order, false);
                    self.pool_anim = PoolCleanerAnim::Land;
                }
                PoolTransition::Landed | PoolTransition::None => {}
            }
            // ref: 137-140 -- when the one-shot vacuum animation has finished
            // while submerged, the loop falls back to anim_water. Out of the
            // pool the C++ holds the anim_landsuck frame instead.
            if self.mower_height == MowerHeight::MowerHeightInPool
                && self.pool_anim == PoolCleanerAnim::Suck
                && self.pool_suck_counter <= 0
            {
                self.pool_anim = PoolCleanerAnim::Water;
            }
        }

        // water entry kills lawn mowers // ref: lines 258-266
        if self.mower_type == LawnMowerType::LawnmowerLawn
            && board.plant_row(self.row) == PlantRowType::PlantrowPool
            && self.pos_x > 50.0
        {
            self.die(board);
            return false;
        }
        if self.pos_x > crate::constants::WIDE_BOARD_WIDTH as f32 {
            self.die(board);
            return false;
        }
        true
    }

    /// ref: UpdatePool (LawnMower.cpp:87-141) — altitude state machine;
    /// splash/particle/foley effects belong to the view, so the returned
    /// enum tells the caller which transition happened.
    pub fn update_pool(&mut self) -> PoolTransition {
        let is_pool_range = self.pos_x > 26.0 && self.pos_x < 660.0;
        if is_pool_range && self.mower_height == MowerHeight::MowerHeightLand {
            self.mower_height = MowerHeight::MowerHeightDownToPool;
            return PoolTransition::EnteringWater;
        } else if self.mower_height == MowerHeight::MowerHeightDownToPool {
            self.altitude -= 2.0;
            if self.altitude <= -28.0 {
                self.altitude = 0.0;
                self.mower_height = MowerHeight::MowerHeightInPool;
                return PoolTransition::Submerged;
            }
        } else if self.mower_height == MowerHeight::MowerHeightInPool {
            if !is_pool_range {
                self.altitude = -28.0;
                self.mower_height = MowerHeight::MowerHeightUpToLand;
                return PoolTransition::ExitingWater;
            }
        } else if self.mower_height == MowerHeight::MowerHeightUpToLand {
            self.altitude += 2.0;
            if self.altitude >= 0.0 {
                self.altitude = 0.0;
                self.mower_height = MowerHeight::MowerHeightLand;
                return PoolTransition::Landed;
            }
        }
        PoolTransition::None
    }
}

/// View-layer transitions from UpdatePool (splash/particle/sound triggers).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PoolTransition {
    None,
    EnteringWater,
    Submerged,
    ExitingWater,
    Landed,
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TestBoard {
        rows: Vec<PlantRowType>,
        triggered: Vec<i32>,
        deaths: Vec<i32>,
        zombies: Vec<ZombieRef>,
        /// (zombie index, with_loot) for every mow callback
        mowed: Vec<(usize, bool)>,
        /// (mower type) for every start foley request
        start_foleys: Vec<LawnMowerType>,
        /// (pos x, pos y, render order, entering) for every splash request
        splashes: Vec<(f32, f32, i32, bool)>,
    }

    impl TestBoard {
        fn new() -> Self {
            // default lawn rows
            Self {
                rows: vec![
                    PlantRowType::PlantrowNormal,
                    PlantRowType::PlantrowNormal,
                    PlantRowType::PlantrowNormal,
                    PlantRowType::PlantrowNormal,
                    PlantRowType::PlantrowNormal,
                ],
                triggered: Vec::new(),
                deaths: Vec::new(),
                zombies: Vec::new(),
                mowed: Vec::new(),
                start_foleys: Vec::new(),
                splashes: Vec::new(),
            }
        }

        fn pos_y(&self, row: i32) -> f32 {
            // lawn layout: row * 100 + LAWN_YMIN
            (row * 100 + crate::constants::LAWN_YMIN) as f32
        }
    }

    impl MowerBoard for TestBoard {
        fn pos_y_based_on_row(&self, _pos_x: f32, row: i32) -> f32 {
            self.pos_y(row)
        }

        fn plant_row(&self, row: i32) -> PlantRowType {
            self.rows[row as usize]
        }

        fn mower_died(&mut self, row: i32) {
            self.deaths.push(row);
        }

        fn mower_triggered(&mut self, row: i32) {
            self.triggered.push(row);
        }

        fn collect_mowable_zombies(&mut self, _row: i32, _rect: &Rect) -> Vec<ZombieRef> {
            self.zombies.clone()
        }

        fn mow_zombie_died(&mut self, zombie_index: usize, with_loot: bool) {
            self.mowed.push((zombie_index, with_loot));
        }

        fn mower_started_foley(&mut self, mower_type: LawnMowerType) {
            self.start_foleys.push(mower_type);
        }

        fn mower_pool_splash(&mut self, x: f32, y: f32, render_order: i32, entering: bool) {
            self.splashes.push((x, y, render_order, entering));
        }
    }

    fn zombie(rect_x: f32) -> ZombieRef {
        ZombieRef {
            index: 0,
            zombie_type: ZombieType::ZombieNormal,
            phase: ZombiePhase::PhaseZombieNormal,
            has_head: true,
            effected_by_damage: true,
            is_tangle_kelp_target: false,
            rect: Rect::new(rect_x as i32, 0, 40, 80),
        }
    }

    #[test]
    fn initialize_parks_at_minus_160() {
        let mut board = TestBoard::new();
        let mut mower = LawnMower::default();
        mower.initialize(1, LawnMowerType::LawnmowerLawn, &mut board);
        assert!((mower.pos_x - (-160.0)).abs() < 1e-5);
        assert_eq!(mower.mower_state, LawnMowerState::MowerReady);
        assert!(!mower.dead);
    }

    #[test]
    fn rolling_in_animates_over_100_ticks() {
        let mut board = TestBoard::new();
        let mut mower = LawnMower::default();
        mower.initialize(0, LawnMowerType::LawnmowerLawn, &mut board);
        mower.mower_state = LawnMowerState::MowerRollingIn;
        for _ in 0..99 {
            mower.update(&mut board, true);
            assert_eq!(mower.mower_state, LawnMowerState::MowerRollingIn);
        }
        mower.update(&mut board, true);
        assert_eq!(mower.mower_state, LawnMowerState::MowerReady);
        assert!((mower.pos_x - (-21.0)).abs() < 1e-3);
    }

    #[test]
    fn zombie_overlap_triggers_then_moves() {
        let mut board = TestBoard::new();
        board.zombies = vec![zombie(-10.0)]; // overlaps the parked mower rect
        let mut mower = LawnMower::default();
        mower.initialize(0, LawnMowerType::LawnmowerLawn, &mut board);
        mower.pos_x = -21.0; // ready position
        mower.pos_y = board.pos_y(0) + 23.0;

        mower.update(&mut board, true);
        assert_eq!(mower.mower_state, LawnMowerState::MowerTriggered);
        assert_eq!(board.triggered, vec![0]);

        // triggered mower advances ~3.33 px/tick
        let x0 = mower.pos_x;
        mower.update(&mut board, true);
        assert!(mower.pos_x > x0);
    }

    #[test]
    fn ready_mower_ignores_headless_and_bungee() {
        let mut board = TestBoard::new();
        let mut headless = zombie(-10.0);
        headless.has_head = false;
        board.zombies = vec![headless];
        let mut mower = LawnMower::default();
        mower.initialize(0, LawnMowerType::LawnmowerLawn, &mut board);
        mower.pos_x = -21.0;
        mower.update(&mut board, true);
        assert_eq!(mower.mower_state, LawnMowerState::MowerReady);
    }

    #[test]
    fn lawn_mower_dies_entering_pool_row() {
        let mut board = TestBoard::new();
        board.rows = vec![
            PlantRowType::PlantrowPool,
            PlantRowType::PlantrowPool,
            PlantRowType::PlantrowPool,
            PlantRowType::PlantrowPool,
            PlantRowType::PlantrowPool,
            PlantRowType::PlantrowPool,
        ];
        let mut mower = LawnMower::default();
        mower.initialize(0, LawnMowerType::LawnmowerLawn, &mut board);
        mower.pos_x = 49.0;
        mower.mower_state = LawnMowerState::MowerTriggered;
        let alive = mower.update(&mut board, true);
        assert!(!alive);
        assert!(mower.dead);
        assert_eq!(board.deaths.len(), 1);
    }

    #[test]
    fn pool_mower_survives_water() {
        let mut board = TestBoard::new();
        board.rows = vec![
            PlantRowType::PlantrowPool,
            PlantRowType::PlantrowPool,
            PlantRowType::PlantrowPool,
            PlantRowType::PlantrowPool,
            PlantRowType::PlantrowPool,
            PlantRowType::PlantrowPool,
        ];
        let mut mower = LawnMower::default();
        mower.initialize(0, LawnMowerType::LawnmowerPool, &mut board);
        mower.pos_x = 49.0;
        mower.mower_state = LawnMowerState::MowerTriggered;
        let alive = mower.update(&mut board, true);
        assert!(alive);
        assert!(!mower.dead);
    }

    #[test]
    fn squished_counts_down_to_death() {
        let mut board = TestBoard::new();
        let mut mower = LawnMower::default();
        mower.initialize(0, LawnMowerType::LawnmowerLawn, &mut board);
        mower.squish_mower();
        assert_eq!(mower.mower_state, LawnMowerState::MowerSquished);
        assert_eq!(mower.squished_counter, 500);
        for _ in 0..500 {
            mower.update(&mut board, true);
            if mower.dead {
                break;
            }
        }
        assert!(mower.dead);
    }

    #[test]
    fn pool_height_transitions() {
        let mut mower = LawnMower::default();
        mower.mower_height = MowerHeight::MowerHeightLand;
        mower.pos_x = 100.0;
        assert_eq!(mower.update_pool(), PoolTransition::EnteringWater);
        // descend to -28 over 14 ticks
        let mut saw_submerged = false;
        for _ in 0..20 {
            if mower.update_pool() == PoolTransition::Submerged {
                saw_submerged = true;
                break;
            }
        }
        assert!(saw_submerged);
        assert!((mower.altitude - 0.0).abs() < 1e-5);
        // leave the pool range → exit
        mower.pos_x = 20.0;
        assert_eq!(mower.update_pool(), PoolTransition::ExitingWater);
        let mut landed = false;
        for _ in 0..20 {
            if mower.update_pool() == PoolTransition::Landed {
                landed = true;
                break;
            }
        }
        assert!(landed);
    }

    fn pool_rows_board() -> TestBoard {
        let mut board = TestBoard::new();
        board.rows = vec![PlantRowType::PlantrowPool; 6];
        board
    }

    #[test]
    fn pool_cleaner_runs_the_pool_height_machine() {
        // ref: LawnMower.cpp:254-257 -- UpdatePool only runs for the pool
        // cleaner; without the call the mower stayed on land while crossing
        // the water and never produced the splash or the anim_water state.
        let mut board = pool_rows_board();
        let mut mower = LawnMower::default();
        mower.initialize(0, LawnMowerType::LawnmowerPool, &mut board);
        mower.pos_x = 24.0;
        mower.mower_state = LawnMowerState::MowerTriggered;

        // first tick: pos_x crosses 26 -> enters the pool
        mower.update(&mut board, true);
        assert_eq!(mower.mower_height, MowerHeight::MowerHeightDownToPool);
        assert_eq!(board.splashes.len(), 1);
        let (_, _, _, entering) = board.splashes[0];
        assert!(entering, "entering the pool uses FOLEY_ZOMBIESPLASH");

        // descend: altitude -2 per tick until it reaches -28
        let mut submerged_at = None;
        for tick in 0..20 {
            mower.update(&mut board, true);
            if mower.mower_height == MowerHeight::MowerHeightInPool {
                submerged_at = Some(tick);
                break;
            }
        }
        assert!(submerged_at.is_some(), "the cleaner submerges");
        assert_eq!(mower.pool_anim, PoolCleanerAnim::Water);
        assert!((mower.altitude - 0.0).abs() < 1e-5);

        // leave the pool range -> exit splash + land animation
        mower.pos_x = 659.0;
        mower.update(&mut board, true);
        assert_eq!(mower.mower_height, MowerHeight::MowerHeightUpToLand);
        assert_eq!(mower.pool_anim, PoolCleanerAnim::Land);
        assert_eq!(board.splashes.len(), 2);
        assert!(!board.splashes[1].3, "leaving uses FOLEY_PLANT_WATER");
    }

    #[test]
    fn pool_cleaner_vacuums_in_pool_then_returns_to_water() {
        let mut board = pool_rows_board();
        let mut mower = LawnMower::default();
        mower.initialize(0, LawnMowerType::LawnmowerPool, &mut board);
        mower.pos_x = 100.0;
        mower.mower_height = MowerHeight::MowerHeightInPool;
        mower.pool_anim = PoolCleanerAnim::Water;
        board.zombies = vec![zombie(100.0)];

        mower.update(&mut board, true);
        assert_eq!(mower.mower_state, LawnMowerState::MowerTriggered);
        assert_eq!(board.start_foleys, vec![LawnMowerType::LawnmowerPool]);
        assert_eq!(board.mowed, vec![(0, true)]);
        assert_eq!(mower.pool_anim, PoolCleanerAnim::Suck);
        assert_eq!(mower.pool_suck_counter, POOL_SUCK_TICKS);

        // keep the zombie out of the way so the animation can play out
        board.zombies.clear();
        for _ in 0..POOL_SUCK_TICKS {
            mower.update(&mut board, true);
        }
        assert_eq!(mower.pool_suck_counter, 0);
        assert_eq!(
            mower.pool_anim,
            PoolCleanerAnim::Water,
            "the one-shot vacuum falls back to anim_water while submerged"
        );
    }

    #[test]
    fn pool_cleaner_landsuck_holds_on_land() {
        let mut board = TestBoard::new();
        let mut mower = LawnMower::default();
        mower.initialize(0, LawnMowerType::LawnmowerPool, &mut board);
        // out of the pool range (> 660): the cleaner is on land here, and
        // UpdatePool leaves it alone (LawnMower.cpp:89-93)
        mower.pos_x = 700.0;
        mower.mower_height = MowerHeight::MowerHeightLand;
        board.zombies = vec![zombie(700.0)];

        mower.update(&mut board, true);
        assert_eq!(mower.pool_anim, PoolCleanerAnim::LandSuck);
        assert_eq!(mower.pool_suck_counter, POOL_LAND_SUCK_TICKS);
        assert_eq!(board.mowed, vec![(0, true)], "the pool cleaner drops loot");

        board.zombies.clear();
        // finish the one-shot; out of the pool the final anim_landsuck frame
        // is held (the C++ only switches back to anim_water in UpdatePool's
        // IN_POOL branch, LawnMower.cpp:137-140)
        mower.pool_suck_counter = 1;
        mower.update(&mut board, true);
        assert_eq!(mower.pool_suck_counter, 0);
        assert_eq!(
            mower.pool_anim,
            PoolCleanerAnim::LandSuck,
            "out of the pool the C++ holds the final anim_landsuck frame"
        );
    }

    #[test]
    fn lawn_mower_start_plays_the_lawnmower_foley() {
        let mut board = TestBoard::new();
        let mut mower = LawnMower::default();
        mower.initialize(0, LawnMowerType::LawnmowerLawn, &mut board);
        mower.start_mower(&mut board);
        assert_eq!(board.start_foleys, vec![LawnMowerType::LawnmowerLawn]);
        assert_eq!(board.triggered, vec![0]);
    }

    #[test]
    fn squished_mower_keeps_rolling() {
        // ref: LawnMower.cpp:178-188 + 236-239 -- a squished mower only dies
        // once the 500-tick countdown runs out; until then it still moves.
        let mut board = TestBoard::new();
        let mut mower = LawnMower::default();
        mower.initialize(0, LawnMowerType::LawnmowerLawn, &mut board);
        mower.squish_mower();
        let x0 = mower.pos_x;
        mower.update(&mut board, true);
        assert!(mower.pos_x > x0, "a squished mower still rolls");
        assert!(!mower.dead);
    }
}
