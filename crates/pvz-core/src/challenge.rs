//! Challenge mode: the level-init timing table, the Beghouled board logic
//! and the art-challenge targets.
//!
//! Clean-room translation of `src/Lawn/Challenge.{h,cpp}` (5320 lines) in
//! behaviour clusters (AGENTS.md 6). This first batch covers the parts that
//! are pure decisions over the board state:
//!
//! 1. **state** -- the `Challenge` record's fields and its constructor
//!    defaults (Challenge.cpp:68-105),
//! 2. **level init / start** -- `InitLevel` (118-183) and `StartLevel`
//!    (185-322), which only write counters, seed-bank contents, advice
//!    strings and cursor state; every such write surfaces as a
//!    [`ChallengeEvent`] so the shell applies it,
//! 3. **Beghouled** -- the match-3 board: `BeghouledBoardState`, the
//!    horizontal/vertical match walks, drag validity, falling and crater
//!    bookkeeping (107-116, 324-604, 675-889),
//! 4. **art challenge** -- the three target layouts and the completion scan
//!    (1988-2058).
//!
//! The board/reanimation/music halves stay in the shell; `pvz-core` never
//! touches a GPU or a window (AGENTS.md 3). Every item cites its C++ line
//! range.

use crate::board::{Board, MAX_GRID_SIZE_X, MAX_GRID_SIZE_Y};
use crate::enums::{
    ChallengeState, GameMode, GameScenes, GridItemState, PlantRowType, SeedType, TutorialState,
    ZombieType,
};
use crate::rng::MTRand;

// =====================================================================
// Constants (Challenge.cpp:59-66, Challenge.h:32-35)
// =====================================================================

/// ref: BEGHOULED_MAX_GRIDSIZEX (Challenge.h:32) -- the playable 8x5 area
pub const BEGHOULED_MAX_GRIDSIZEX: i32 = 8;
/// ref: BEGHOULED_MAX_GRIDSIZEY (Challenge.h:33)
pub const BEGHOULED_MAX_GRIDSIZEY: i32 = 5;
/// ref: the board-state array is [9][6] so the +1 match walks stay in bounds
pub const BEGHOULED_STATE_X: usize = 9;
pub const BEGHOULED_STATE_Y: usize = 6;
/// ref: BEGHOULED_WINNING_SCORE (Challenge.cpp:59)
pub const BEGHOULED_WINNING_SCORE: i32 = 75;
/// ref: SLOT_MACHINE_WINNING_SCORE (60)
pub const SLOT_MACHINE_WINNING_SCORE: i32 = 2000;
/// ref: ZOMBIQUARIUM_WINNING_SCORE (61)
pub const ZOMBIQUARIUM_WINNING_SCORE: i32 = 1000;
/// ref: I_ZOMBIE_WINNING_SCORE (62)
pub const I_ZOMBIE_WINNING_SCORE: i32 = 5;
/// ref: MAX_PORTALS (63)
pub const MAX_PORTALS: usize = 4;
/// ref: MAX_SQUIRRELS (64)
pub const MAX_SQUIRRELS: i32 = 7;
/// ref: MAX_SCARY_POTS (65)
pub const MAX_SCARY_POTS: i32 = 54;
/// ref: STORM_FLASH_TIME (66)
pub const STORM_FLASH_TIME: i32 = 150;
/// ref: ART_CHALLEGE_SIZE_X (Challenge.h:34)
pub const ART_CHALLENGE_SIZE_X: usize = MAX_GRID_SIZE_X;
/// ref: MAX_PICK_GRID_SIZE (Challenge.h:35)
pub const MAX_PICK_GRID_SIZE: usize = 50;

/// ref: enum BeghouledUpgrade (Challenge.h:48-54)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(usize)]
pub enum BeghouledUpgrade {
    Repeater = 0,
    Fumeshroom = 1,
    Tallnut = 2,
}

/// ref: NUM_BEGHOULED_UPGRADES
pub const NUM_BEGHOULED_UPGRADES: usize = 3;

// =====================================================================
// Beghouled board state
// =====================================================================

/// ref: struct BeghouledBoardState (Challenge.h:56-59) -- `mSeedType[9][6]`,
/// indexed `[grid_x][grid_y]`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BeghouledBoardState {
    pub seed_type: [[SeedType; BEGHOULED_STATE_Y]; BEGHOULED_STATE_X],
}

impl Default for BeghouledBoardState {
    fn default() -> Self {
        Self {
            seed_type: [[SeedType::SeedNone; BEGHOULED_STATE_Y]; BEGHOULED_STATE_X],
        }
    }
}

impl BeghouledBoardState {
    pub fn new() -> Self {
        Self::default()
    }

    /// ref: BeghouledGetPlantAt (503-509) -- out-of-range reads return
    /// SEED_NONE so the match walks terminate at the border.
    pub fn get(&self, grid_x: i32, grid_y: i32) -> SeedType {
        if grid_x < 0
            || grid_x > BEGHOULED_MAX_GRIDSIZEX
            || grid_y < 0
            || grid_y > BEGHOULED_MAX_GRIDSIZEY
        {
            return SeedType::SeedNone;
        }
        self.seed_type[grid_x as usize][grid_y as usize]
    }

    /// Direct in-bounds write; the C++ writes `mSeedType[x][y]` unchecked.
    pub fn set(&mut self, grid_x: i32, grid_y: i32, seed: SeedType) {
        self.seed_type[grid_x as usize][grid_y as usize] = seed;
    }
}

// =====================================================================
// Beghouled match walks (698-734)
// =====================================================================

/// ref: BeghouledHorizontalMatchLength (698-708)
///
/// Returns 0 when the cell is empty **or when the cell to its left holds the
/// same seed** — the walk only fires at the start of a run, which is what
/// keeps `BeghouledRemoveMatches` from removing a run twice.
pub fn beghouled_horizontal_match_length(
    grid_x: i32,
    grid_y: i32,
    state: &BeghouledBoardState,
) -> i32 {
    let seed = state.get(grid_x, grid_y);
    if seed == SeedType::SeedNone || state.get(grid_x - 1, grid_y) == seed {
        return 0;
    }
    let mut length = 1;
    while state.get(grid_x + length, grid_y) == seed {
        length += 1;
    }
    length
}

/// ref: BeghouledVerticalMatchLength (710-720)
pub fn beghouled_vertical_match_length(
    grid_x: i32,
    grid_y: i32,
    state: &BeghouledBoardState,
) -> i32 {
    let seed = state.get(grid_x, grid_y);
    if seed == SeedType::SeedNone || state.get(grid_x, grid_y - 1) == seed {
        return 0;
    }
    let mut length = 1;
    while state.get(grid_x, grid_y + length) == seed {
        length += 1;
    }
    length
}

/// ref: BeghouledBoardHasMatch (722-734) -- the scan is the fixed 8x5 window
/// (not MAX_GRID_SIZE), so the sentinel column/row never counts.
pub fn beghouled_board_has_match(state: &BeghouledBoardState) -> bool {
    for col in 0..8 {
        for row in 0..5 {
            if beghouled_horizontal_match_length(col, row, state) >= 3
                || beghouled_vertical_match_length(col, row, state) >= 3
            {
                return true;
            }
        }
    }
    false
}

// =====================================================================
// Drag / twist validity (324-440, 736-781, 849-879)
// =====================================================================

/// ref: BeghouledIsValidMove (419-440) — swap two neighbours and see whether
/// the board then holds a match. The state is restored before returning.
pub fn beghouled_is_valid_move(
    from_x: i32,
    from_y: i32,
    to_x: i32,
    to_y: i32,
    state: &mut BeghouledBoardState,
    eated: &[[bool; BEGHOULED_STATE_Y]; BEGHOULED_STATE_X],
) -> bool {
    if from_x < 0
        || from_x > BEGHOULED_MAX_GRIDSIZEX
        || to_x < 0
        || to_x > BEGHOULED_MAX_GRIDSIZEX
        || from_y < 0
        || from_y > BEGHOULED_MAX_GRIDSIZEY
        || to_y < 0
        || to_y > BEGHOULED_MAX_GRIDSIZEY
        || eated[from_x as usize][from_y as usize]
        || eated[to_x as usize][to_y as usize]
    {
        return false;
    }

    let seed_from = state.get(from_x, from_y);
    let seed_to = state.get(to_x, to_y);
    if seed_from == SeedType::SeedNone {
        return false;
    }

    state.set(from_x, from_y, seed_to);
    state.set(to_x, to_y, seed_from);

    let valid = beghouled_board_has_match(state);

    state.set(from_x, from_y, seed_from);
    state.set(to_x, to_y, seed_to);

    valid
}

/// ref: BeghouledTwistValidMove (324-334) -- the twist mode's 2x2 must be
/// fully planted, and the anchor is clamped to column 6 / row 3.
pub fn beghouled_twist_valid_move(grid_x: i32, grid_y: i32, state: &BeghouledBoardState) -> bool {
    if grid_y == -1 || grid_x > 6 || grid_y > 3 {
        return false;
    }

    state.get(grid_x, grid_y) != SeedType::SeedNone
        && state.get(grid_x + 1, grid_y) != SeedType::SeedNone
        && state.get(grid_x, grid_y + 1) != SeedType::SeedNone
        && state.get(grid_x + 1, grid_y + 1) != SeedType::SeedNone
}

/// ref: BeghouledTwistMoveCausesMatch (336-359) — rotate the 2x2 clockwise
/// (a1 -> a2 -> a4 -> a3 -> a1), test, then restore.
pub fn beghouled_twist_move_causes_match(
    grid_x: i32,
    grid_y: i32,
    state: &mut BeghouledBoardState,
) -> bool {
    if !beghouled_twist_valid_move(grid_x, grid_y, state) {
        return false;
    }

    let seed1 = state.get(grid_x, grid_y);
    let seed2 = state.get(grid_x + 1, grid_y);
    let seed3 = state.get(grid_x, grid_y + 1);
    let seed4 = state.get(grid_x + 1, grid_y + 1);

    // ref: 346-349 -- the rotation direction is load-bearing: (x+1,y) gets
    // a1, (x+1,y+1) gets a2, (x,y+1) gets a4, (x,y) gets a3.
    state.set(grid_x + 1, grid_y, seed1);
    state.set(grid_x + 1, grid_y + 1, seed2);
    state.set(grid_x, grid_y + 1, seed4);
    state.set(grid_x, grid_y, seed3);

    let has_match = beghouled_board_has_match(state);

    state.set(grid_x, grid_y, seed1);
    state.set(grid_x + 1, grid_y, seed2);
    state.set(grid_x, grid_y + 1, seed3);
    state.set(grid_x + 1, grid_y + 1, seed4);

    has_match
}

/// ref: BeghouledCheckForPossibleMoves (849-879) — the mode selects the move
/// test; any other mode reports "no moves".
pub fn beghouled_check_for_possible_moves(
    game_mode: GameMode,
    state: &mut BeghouledBoardState,
    eated: &[[bool; BEGHOULED_STATE_Y]; BEGHOULED_STATE_X],
) -> bool {
    for row in 0..BEGHOULED_MAX_GRIDSIZEY {
        for col in 0..BEGHOULED_MAX_GRIDSIZEX {
            if game_mode == GameMode::GamemodeChallengeBeghouled {
                if beghouled_is_valid_move(col, row, col + 1, row, state, eated)
                    || beghouled_is_valid_move(col, row, col, row + 1, state, eated)
                {
                    return true;
                }
            } else if game_mode == GameMode::GamemodeChallengeBeghouledTwist {
                if beghouled_twist_move_causes_match(col, row, state) {
                    return true;
                }
            } else {
                return false;
            }
        }
    }
    false
}

// =====================================================================
// Seed picking / hole filling / falling (540-572, 736-847)
// =====================================================================

/// ref: PvzpPickFromArray (PvzpCommon.h:72-77) — `theArray[Sexy::Rand(count)]`,
/// i.e. the plain MTRand modulo pick.
pub fn pick_from_array<T: Copy>(array: &[T], rng: &mut MTRand) -> Option<T> {
    if array.is_empty() {
        return None;
    }
    let index = rng.next_bounded(array.len() as u32) as usize;
    array.get(index).copied()
}

/// ref: BeghouledPickSeed (736-781) — try the six base seeds in a fixed order,
/// apply the purchased upgrades, and keep only the ones that do not create a
/// match (unless `allow_matches`). The cell is left as SEED_NONE.
pub fn beghouled_pick_seed(
    grid_x: i32,
    grid_y: i32,
    state: &mut BeghouledBoardState,
    allow_matches: bool,
    upgrades: &[bool; NUM_BEGHOULED_UPGRADES],
    rng: &mut MTRand,
) -> SeedType {
    let mut picks: [SeedType; 6] = [SeedType::SeedNone; 6];
    let mut count = 0usize;

    for (i, base) in [
        SeedType::SeedPuffshroom,
        SeedType::SeedStarfruit,
        SeedType::SeedMagnetshroom,
        SeedType::SeedSnowpea,
        SeedType::SeedWallnut,
        SeedType::SeedPeashooter,
    ]
    .into_iter()
    .enumerate()
    {
        let mut seed_type = base;
        // ref: 757-768 -- the upgrades swap the base seed for its upgrade
        if upgrades[BeghouledUpgrade::Repeater as usize] && seed_type == SeedType::SeedPeashooter {
            seed_type = SeedType::SeedRepeater;
        }
        if upgrades[BeghouledUpgrade::Fumeshroom as usize] && seed_type == SeedType::SeedPuffshroom
        {
            seed_type = SeedType::SeedFumeshroom;
        }
        if upgrades[BeghouledUpgrade::Tallnut as usize] && seed_type == SeedType::SeedWallnut {
            seed_type = SeedType::SeedTallnut;
        }

        state.set(grid_x, grid_y, seed_type);

        if allow_matches || !beghouled_board_has_match(state) {
            picks[count] = seed_type;
            count += 1;
        }
        let _ = i;
    }

    state.set(grid_x, grid_y, SeedType::SeedNone);
    pick_from_array(&picks[..count], rng).unwrap_or(SeedType::SeedNone)
}

/// ref: BeghouledFillHoles (783-795) — walk column-major and fill every empty,
/// non-crater cell.
pub fn beghouled_fill_holes(
    state: &mut BeghouledBoardState,
    allow_matches: bool,
    upgrades: &[bool; NUM_BEGHOULED_UPGRADES],
    eated: &[[bool; BEGHOULED_STATE_Y]; BEGHOULED_STATE_X],
    rng: &mut MTRand,
) {
    for col in 0..BEGHOULED_MAX_GRIDSIZEX {
        for row in 0..BEGHOULED_MAX_GRIDSIZEY {
            if state.seed_type[col as usize][row as usize] == SeedType::SeedNone
                && !eated[col as usize][row as usize]
            {
                let seed = beghouled_pick_seed(col, row, state, allow_matches, upgrades, rng);
                state.set(col, row, seed);
            }
        }
    }
}

/// One plant move the shell must apply (the C++ writes `Plant` fields
/// directly).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BeghouledPlantMove {
    pub from_col: i32,
    pub from_row: i32,
    pub to_col: i32,
    pub to_row: i32,
}

/// One new plant the shell must spawn. `fall_y` is the C++ `mY` the plant is
/// created at before it slides down (797-813).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BeghouledSpawn {
    pub col: i32,
    pub row: i32,
    pub seed_type: SeedType,
    pub fall_y: i32,
}

/// ref: BeghouledFallIntoSquare (540-558) — pull the nearest plant above down
/// into the hole. Returns the move to apply, if any.
pub fn beghouled_fall_into_square(
    grid_x: i32,
    grid_y: i32,
    state: &mut BeghouledBoardState,
    eated: &[[bool; BEGHOULED_STATE_Y]; BEGHOULED_STATE_X],
    occupied: &dyn Fn(i32, i32) -> Option<SeedType>,
) -> Option<BeghouledPlantMove> {
    if eated[grid_x as usize][grid_y as usize] {
        return None;
    }

    let mut fall = None;
    for above in (0..grid_y).rev() {
        if let Some(seed) = occupied(grid_x, above) {
            // ref: 550-554
            state.set(grid_x, grid_y, seed);
            state.set(grid_x, above, SeedType::SeedNone);
            fall = Some(BeghouledPlantMove {
                from_col: grid_x,
                from_row: above,
                to_col: grid_x,
                to_row: grid_y,
            });
            break;
        }
    }
    fall
}

/// ref: BeghouledMakePlantsFall (560-572) — bottom row first, so a column
/// collapses one step per call.
pub fn beghouled_make_plants_fall(
    state: &mut BeghouledBoardState,
    eated: &[[bool; BEGHOULED_STATE_Y]; BEGHOULED_STATE_X],
    occupied: &dyn Fn(i32, i32) -> Option<SeedType>,
) -> Vec<BeghouledPlantMove> {
    let mut moves = Vec::new();
    for row in (0..BEGHOULED_MAX_GRIDSIZEY).rev() {
        for col in 0..BEGHOULED_MAX_GRIDSIZEX {
            if state.get(col, row) == SeedType::SeedNone {
                if let Some(fall) = beghouled_fall_into_square(col, row, state, eated, occupied) {
                    moves.push(fall);
                }
            }
        }
    }
    moves
}

/// ref: BeghouledCreatePlants (797-813) — spawn a plant for every cell that
/// was empty before the fill and is planted now. `fall_y` starts at 80 and
/// drops 100 per spawn within the column, walking rows bottom-up.
pub fn beghouled_create_plants(
    old_state: &BeghouledBoardState,
    new_state: &BeghouledBoardState,
) -> Vec<BeghouledSpawn> {
    let mut spawns = Vec::new();
    for col in 0..BEGHOULED_MAX_GRIDSIZEX {
        let mut fall_y = 80;
        for row in (0..BEGHOULED_MAX_GRIDSIZEY).rev() {
            let seed_type = new_state.seed_type[col as usize][row as usize];
            if old_state.seed_type[col as usize][row as usize] == SeedType::SeedNone
                && seed_type != SeedType::SeedNone
            {
                fall_y -= 100;
                spawns.push(BeghouledSpawn {
                    col,
                    row,
                    seed_type,
                    fall_y,
                });
            }
        }
    }
    spawns
}

/// ref: BeghouledMakeStartBoard (815-829) — fill an empty board without
/// matches. Returns the spawns to create (empty when the fill produced a
/// match, which the C++ treats as a failure and skips).
pub fn beghouled_make_start_board(
    current: &BeghouledBoardState,
    upgrades: &[bool; NUM_BEGHOULED_UPGRADES],
    eated: &[[bool; BEGHOULED_STATE_Y]; BEGHOULED_STATE_X],
    rng: &mut MTRand,
) -> (BeghouledBoardState, Vec<BeghouledSpawn>) {
    let empty = *current;
    let mut board = *current;
    beghouled_fill_holes(&mut board, false, upgrades, eated, rng);

    if !beghouled_board_has_match(&board) {
        let spawns = beghouled_create_plants(&empty, &board);
        (board, spawns)
    } else {
        (board, Vec::new())
    }
}

/// ref: BeghouledPopulateBoard (831-847) — fill, retry once when the result
/// has no legal move, then create the plants.
pub fn beghouled_populate_board(
    current: &BeghouledBoardState,
    game_mode: GameMode,
    upgrades: &[bool; NUM_BEGHOULED_UPGRADES],
    eated: &[[bool; BEGHOULED_STATE_Y]; BEGHOULED_STATE_X],
    rng: &mut MTRand,
) -> (BeghouledBoardState, Vec<BeghouledSpawn>) {
    let empty = *current;
    let allow_cascades = beghouled_board_has_match(&empty);

    let mut board = *current;
    for _ in 0..2 {
        board = *current;
        beghouled_fill_holes(&mut board, allow_cascades, upgrades, eated, rng);
        // ref: 842-843 -- refill once if the fill leaves no possible moves
        if beghouled_check_for_possible_moves(game_mode, &mut board, eated) {
            break;
        }
    }

    let spawns = beghouled_create_plants(&empty, &board);
    (board, spawns)
}

// =====================================================================
// Scoring (606-673)
// =====================================================================

/// What a match scores, for the shell to apply.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BeghouledScore {
    /// ref: mChallengeScore after the increment
    pub score: i32,
    /// ref: 622-636 -- the first match fills the seed bank (4 or 5 packets)
    pub seed_bank_fill: bool,
    /// ref: 632 -- whether the 5th (crater) packet is included
    pub seed_bank_has_crater: bool,
    /// ref: 654 -- the level award drops
    pub level_award: bool,
    /// ref: 659-669 -- how many sun coins to spawn, and where the first goes
    pub sun_coins: i32,
    pub sun_pos_x: f32,
    pub sun_pos_y: f32,
    /// ref: 645-648 -- the "almost there" advice
    pub almost_there: bool,
}

/// ref: BeghouledScore (606-673) — the pure half: score, advice thresholds,
/// sun drops and the winning check. The foley/advice/coin calls become the
/// returned [`BeghouledScore`] facts.
pub fn beghouled_score(
    grid_x: i32,
    grid_y: i32,
    num_plants: i32,
    is_horizontal: bool,
    score: i32,
    seed_bank_packets: i32,
    matches_this_move: i32,
    can_clear_crater: bool,
    board: &Board,
) -> BeghouledScore {
    let mut pos_x = board.grid_to_pixel_x(grid_x) as f32;
    let mut pos_y = board.grid_to_pixel_y(grid_x, grid_y) as f32;
    let offset = match num_plants {
        3 => 80.0,
        4 => 120.0,
        _ => 160.0,
    };
    if is_horizontal {
        pos_x += offset;
    } else {
        pos_y += offset;
    }

    let mut new_score = score + 1;
    let seed_bank_fill = seed_bank_packets == 0;
    let mut seed_bank_has_crater = false;
    let mut almost_there = false;

    if seed_bank_fill {
        // ref: 624-636
        seed_bank_has_crater = can_clear_crater;
    } else if new_score >= BEGHOULED_WINNING_SCORE - 5 {
        // ref: 645-648
        almost_there = true;
    }

    let mut sun_coins = 0;
    let mut level_award = false;
    if new_score >= BEGHOULED_WINNING_SCORE {
        new_score = BEGHOULED_WINNING_SCORE;
        level_award = true;
    } else {
        // ref: 659-669
        let mut num_suns = num_plants - 2 + matches_this_move;
        if num_plants >= 5 {
            num_suns += 2;
        }
        sun_coins = num_suns.clamp(1, 5);
    }

    BeghouledScore {
        score: new_score,
        seed_bank_fill,
        seed_bank_has_crater,
        level_award,
        sun_coins,
        sun_pos_x: pos_x,
        sun_pos_y: pos_y,
        almost_there,
    }
}

// =====================================================================
// Art challenge (1988-2058, Challenge.h:487-512)
// =====================================================================

/// ref: gArtChallengeWallnut (Challenge.h:487-494) — indexed [row][col].
pub const ART_CHALLENGE_WALLNUT: [[SeedType; MAX_GRID_SIZE_X]; MAX_GRID_SIZE_Y] = [
    [
        SeedType::SeedNone,
        SeedType::SeedNone,
        SeedType::SeedNone,
        SeedType::SeedNone,
        SeedType::SeedWallnut,
        SeedType::SeedWallnut,
        SeedType::SeedWallnut,
        SeedType::SeedNone,
        SeedType::SeedNone,
    ],
    [
        SeedType::SeedNone,
        SeedType::SeedNone,
        SeedType::SeedNone,
        SeedType::SeedWallnut,
        SeedType::SeedNone,
        SeedType::SeedNone,
        SeedType::SeedNone,
        SeedType::SeedWallnut,
        SeedType::SeedNone,
    ],
    [
        SeedType::SeedNone,
        SeedType::SeedNone,
        SeedType::SeedNone,
        SeedType::SeedWallnut,
        SeedType::SeedNone,
        SeedType::SeedNone,
        SeedType::SeedNone,
        SeedType::SeedWallnut,
        SeedType::SeedNone,
    ],
    [
        SeedType::SeedNone,
        SeedType::SeedNone,
        SeedType::SeedNone,
        SeedType::SeedWallnut,
        SeedType::SeedNone,
        SeedType::SeedNone,
        SeedType::SeedNone,
        SeedType::SeedWallnut,
        SeedType::SeedNone,
    ],
    [
        SeedType::SeedNone,
        SeedType::SeedNone,
        SeedType::SeedNone,
        SeedType::SeedNone,
        SeedType::SeedWallnut,
        SeedType::SeedWallnut,
        SeedType::SeedWallnut,
        SeedType::SeedNone,
        SeedType::SeedNone,
    ],
    [
        SeedType::SeedNone,
        SeedType::SeedNone,
        SeedType::SeedNone,
        SeedType::SeedNone,
        SeedType::SeedNone,
        SeedType::SeedNone,
        SeedType::SeedNone,
        SeedType::SeedNone,
        SeedType::SeedNone,
    ],
];

/// ref: gArtChallengeSunFlower (Challenge.h:496-503) — despite the name the
/// layout is made of starfruit/wallnut/umbrella.
pub const ART_CHALLENGE_SUNFLOWER: [[SeedType; MAX_GRID_SIZE_X]; MAX_GRID_SIZE_Y] = [
    [
        SeedType::SeedNone,
        SeedType::SeedNone,
        SeedType::SeedStarfruit,
        SeedType::SeedStarfruit,
        SeedType::SeedStarfruit,
        SeedType::SeedNone,
        SeedType::SeedNone,
        SeedType::SeedNone,
        SeedType::SeedNone,
    ],
    [
        SeedType::SeedNone,
        SeedType::SeedStarfruit,
        SeedType::SeedWallnut,
        SeedType::SeedWallnut,
        SeedType::SeedWallnut,
        SeedType::SeedStarfruit,
        SeedType::SeedNone,
        SeedType::SeedNone,
        SeedType::SeedNone,
    ],
    [
        SeedType::SeedNone,
        SeedType::SeedNone,
        SeedType::SeedStarfruit,
        SeedType::SeedStarfruit,
        SeedType::SeedStarfruit,
        SeedType::SeedNone,
        SeedType::SeedNone,
        SeedType::SeedNone,
        SeedType::SeedNone,
    ],
    [
        SeedType::SeedNone,
        SeedType::SeedNone,
        SeedType::SeedNone,
        SeedType::SeedUmbrella,
        SeedType::SeedNone,
        SeedType::SeedNone,
        SeedType::SeedNone,
        SeedType::SeedNone,
        SeedType::SeedNone,
    ],
    [
        SeedType::SeedNone,
        SeedType::SeedNone,
        SeedType::SeedUmbrella,
        SeedType::SeedUmbrella,
        SeedType::SeedUmbrella,
        SeedType::SeedNone,
        SeedType::SeedNone,
        SeedType::SeedNone,
        SeedType::SeedNone,
    ],
    [
        SeedType::SeedNone,
        SeedType::SeedNone,
        SeedType::SeedNone,
        SeedType::SeedNone,
        SeedType::SeedNone,
        SeedType::SeedNone,
        SeedType::SeedNone,
        SeedType::SeedNone,
        SeedType::SeedNone,
    ],
];

/// ref: gArtChallengeStarFruit (Challenge.h:505-512)
pub const ART_CHALLENGE_STARFRUIT: [[SeedType; MAX_GRID_SIZE_X]; MAX_GRID_SIZE_Y] = [
    [
        SeedType::SeedNone,
        SeedType::SeedNone,
        SeedType::SeedNone,
        SeedType::SeedStarfruit,
        SeedType::SeedNone,
        SeedType::SeedNone,
        SeedType::SeedNone,
        SeedType::SeedNone,
        SeedType::SeedNone,
    ],
    [
        SeedType::SeedNone,
        SeedType::SeedNone,
        SeedType::SeedNone,
        SeedType::SeedStarfruit,
        SeedType::SeedStarfruit,
        SeedType::SeedNone,
        SeedType::SeedNone,
        SeedType::SeedNone,
        SeedType::SeedNone,
    ],
    [
        SeedType::SeedNone,
        SeedType::SeedStarfruit,
        SeedType::SeedStarfruit,
        SeedType::SeedStarfruit,
        SeedType::SeedStarfruit,
        SeedType::SeedStarfruit,
        SeedType::SeedStarfruit,
        SeedType::SeedNone,
        SeedType::SeedNone,
    ],
    [
        SeedType::SeedNone,
        SeedType::SeedNone,
        SeedType::SeedNone,
        SeedType::SeedStarfruit,
        SeedType::SeedStarfruit,
        SeedType::SeedStarfruit,
        SeedType::SeedNone,
        SeedType::SeedNone,
        SeedType::SeedNone,
    ],
    [
        SeedType::SeedNone,
        SeedType::SeedNone,
        SeedType::SeedNone,
        SeedType::SeedStarfruit,
        SeedType::SeedNone,
        SeedType::SeedNone,
        SeedType::SeedStarfruit,
        SeedType::SeedNone,
        SeedType::SeedNone,
    ],
    [
        SeedType::SeedNone,
        SeedType::SeedNone,
        SeedType::SeedNone,
        SeedType::SeedNone,
        SeedType::SeedNone,
        SeedType::SeedNone,
        SeedType::SeedNone,
        SeedType::SeedNone,
        SeedType::SeedNone,
    ],
];

/// ref: GetArtChallengeSeed (1988-2000) — note the table is read [gridY][gridX]
/// and only for rows below 6.
pub fn art_challenge_seed(game_mode: GameMode, grid_x: i32, grid_y: i32) -> SeedType {
    if grid_y < 6 {
        let table = match game_mode {
            GameMode::GamemodeChallengeArtChallengeWallnut => &ART_CHALLENGE_WALLNUT,
            GameMode::GamemodeChallengeArtChallengeSunflower => &ART_CHALLENGE_SUNFLOWER,
            GameMode::GamemodeChallengeSeeingStars => &ART_CHALLENGE_STARFRUIT,
            _ => return SeedType::SeedNone,
        };
        if grid_x >= 0 && (grid_x as usize) < ART_CHALLENGE_SIZE_X && grid_y >= 0 {
            return table[grid_y as usize][grid_x as usize];
        }
    }
    SeedType::SeedNone
}

/// ref: CheckForCompleteArtChallenge (2037-2058) — every non-NONE target cell
/// must hold exactly that seed; `plant_at` returns the seed of the normal
/// plant in a cell (TOPPLANT_ONLY_NORMAL_POSITION).
pub fn check_for_complete_art_challenge(
    game_mode: GameMode,
    plant_at: &dyn Fn(i32, i32) -> Option<SeedType>,
) -> bool {
    for grid_y in 0..MAX_GRID_SIZE_Y as i32 {
        for grid_x in 0..MAX_GRID_SIZE_X as i32 {
            let seed_type = art_challenge_seed(game_mode, grid_x, grid_y);
            if seed_type != SeedType::SeedNone {
                match plant_at(grid_x, grid_y) {
                    Some(planted) if planted == seed_type => {}
                    _ => return false,
                }
            }
        }
    }
    true
}

// =====================================================================
// Challenge state record (Challenge.h:61-87, Challenge.cpp:68-105)
// =====================================================================

/// The challenge's mutable state. // ref: class Challenge (Challenge.h:61-87)
#[derive(Debug, Clone, PartialEq)]
pub struct Challenge {
    pub beghouled_mouse_capture: bool,
    pub beghouled_mouse_down_x: i32,
    pub beghouled_mouse_down_y: i32,
    /// ref: mBeghouledEated[9][6]
    pub beghouled_eated: [[bool; BEGHOULED_STATE_Y]; BEGHOULED_STATE_X],
    /// ref: mBeghouledPurcasedUpgrade[NUM_BEGHOULED_UPGRADES] (sic)
    pub beghouled_purchased_upgrade: [bool; NUM_BEGHOULED_UPGRADES],
    pub beghouled_matches_this_move: i32,
    pub challenge_state: ChallengeState,
    pub challenge_state_counter: i32,
    pub conveyor_belt_counter: i32,
    pub challenge_score: i32,
    pub show_bowling_line: bool,
    pub last_conveyor_seed_type: SeedType,
    pub survival_stage: i32,
    pub slot_machine_roll_count: i32,
    /// ref: mCloudsCounter[6]
    pub clouds_counter: [i32; 6],
    pub challenge_grid_x: i32,
    pub challenge_grid_y: i32,
    pub scary_potter_pots: i32,
    pub rain_counter: i32,
    pub tree_of_wisdom_talk_index: i32,
}

impl Default for Challenge {
    fn default() -> Self {
        // ref: Challenge::Challenge (68-105) — every field's initial value
        Self {
            beghouled_mouse_capture: false,
            beghouled_mouse_down_x: 0,
            beghouled_mouse_down_y: 0,
            beghouled_eated: [[false; BEGHOULED_STATE_Y]; BEGHOULED_STATE_X],
            beghouled_purchased_upgrade: [false; NUM_BEGHOULED_UPGRADES],
            beghouled_matches_this_move: 0,
            challenge_state: ChallengeState::StatechallengeNormal,
            challenge_state_counter: 0,
            conveyor_belt_counter: 0,
            challenge_score: 0,
            show_bowling_line: false,
            last_conveyor_seed_type: SeedType::SeedNone,
            survival_stage: 0,
            slot_machine_roll_count: 0,
            clouds_counter: [0; 6],
            challenge_grid_x: 0,
            challenge_grid_y: 0,
            scary_potter_pots: 0,
            rain_counter: 0,
            tree_of_wisdom_talk_index: 0,
        }
    }
}

/// ref: the `mBeghouledEated` write in BeghouledClearCrater (584-604)
impl Challenge {
    /// ref: BeghouledDragStart (881-889)
    pub fn beghouled_drag_start(&mut self, x: i32, y: i32, level_award_dropped: bool) {
        if !level_award_dropped {
            self.beghouled_mouse_capture = true;
            self.beghouled_mouse_down_x = x;
            self.beghouled_mouse_down_y = y;
        }
    }

    /// ref: BeghouledDragCancel (Challenge.h:102)
    pub fn beghouled_drag_cancel(&mut self) {
        self.beghouled_mouse_capture = false;
    }

    /// ref: BeghouledStartFalling (412-417) — sets the state and a 100-frame
    /// counter; the advice clear is the shell's job.
    pub fn beghouled_start_falling(&mut self, state: ChallengeState) {
        self.challenge_state = state;
        self.challenge_state_counter = 100;
    }

    /// ref: BeghouledClearCrater (584-604) — un-eat `count` craters in
    /// column-major order and report how many were cleared. The caller runs
    /// BeghouledUpdateCraters when the loop returns early.
    pub fn beghouled_clear_crater(&mut self, count: i32) -> i32 {
        let mut remaining = count;
        let mut cleared = 0;
        for column in self.beghouled_eated.iter_mut() {
            for cell in column.iter_mut().take(BEGHOULED_MAX_GRIDSIZEY as usize) {
                if *cell {
                    *cell = false;
                    cleared += 1;
                    remaining -= 1;
                    if remaining == 0 {
                        return cleared;
                    }
                }
            }
        }
        cleared
    }

    /// ref: BeghouledCanClearCrater (3291-3305)
    pub fn beghouled_can_clear_crater(&self) -> bool {
        self.beghouled_eated.iter().any(|column| {
            column[..BEGHOULED_MAX_GRIDSIZEY as usize]
                .iter()
                .any(|&cell| cell)
        })
    }

    /// ref: SlotMachineGetHandleRect (1100-1103) — the seed bank offset.
    pub fn slot_machine_handle_rect(seed_bank_x: i32, seed_bank_y: i32) -> (i32, i32, i32, i32) {
        (seed_bank_x + 473, seed_bank_y, 55, 80)
    }
}

// =====================================================================
// Level init / start: the effect lists (118-322)
// =====================================================================

/// A side effect `InitLevel` / `StartLevel` asks the shell to apply.
///
/// The C++ mutates `mBoard`, `mApp` and the seed bank directly; this port
/// returns the same writes as a list so the logic stays testable headlessly
/// and the shell applies them in order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChallengeEffect {
    /// ref: PlayFoley — the foley id surfaces as its C++ name
    Foley(&'static str),
    /// ref: mBoard->mSeedBank->AddSeed
    AddSeed(SeedType),
    /// ref: mChallengeState = ...
    SetState(ChallengeState),
    /// ref: mChallengeStateCounter = ...
    SetStateCounter(i32),
    /// ref: mConveyorBeltCounter = ...
    SetConveyorBeltCounter(i32),
    /// ref: mBoard->mZombieCountDown / mZombieCountDownStart = ...
    SetZombieCountdown(i32),
    /// ref: mBoard->mCurrentWave = ...
    SetCurrentWave(i32),
    /// ref: mBoard->mSeedBank->mSeedPackets[i].SetPacketType + mNumPackets = n
    /// (the first match's 4/5 packets, 622-636)
    FillSeedBank {
        packets: Vec<SeedType>,
        has_crater: bool,
    },
    /// ref: mBoard->DisplayAdvice(key, style, advice)
    DisplayAdvice(&'static str),
    /// ref: mBoard->NewPlant(col, row, seed, SEED_NONE)
    NewPlant { col: i32, row: i32, seed: SeedType },
    /// ref: mBoard->mCursorObject->mCursorType = CURSOR_TYPE_HAMMER
    SetCursorHammer,
    /// ref: mApp->mZenGarden->ZenGardenInitLevel() with GARDEN_MAIN
    ZenGardenInitLevel,
    /// ref: TreeOfWisdomInit()
    TreeOfWisdomInit,
    /// ref: ScaryPotterPopulate() / ScaryPotterStart() / IZombieInitLevel() ...
    Subsystem(&'static str),
    /// ref: mChallengeGridX / mChallengeGridY = -1
    SetChallengeGrid(i32, i32),
    /// ref: mShowBowlingLine = true
    ShowBowlingLine,
    /// ref: mBoard->mIceMinX[row] = 400; mIceTimer[row] = INT_MAX (205-211)
    FreezeRow(i32),
    /// ref: mBoard->SetTutorialState(TUTORIAL_SLOT_MACHINE_PULL)
    SetTutorialSlotMachinePull,
    /// ref: mBoard->mAdvice->IsBeingDisplayed() gate on the 640-644 advice
    AdviceIfIdle(&'static str),
}

/// ref: Challenge::InitLevel (118-183) — everything it writes, in order.
///
/// `finished_adventure` is the profile's flag (mApp->HasFinishedAdventure()),
/// needed by the level-5 tutorial check at 169-174.
pub fn challenge_init_level(board: &Board, finished_adventure: bool) -> Vec<ChallengeEffect> {
    let mut effects = Vec::new();
    let mode = board.game_mode;

    // ref: 120-124
    if mode == GameMode::GamemodeChallengeRainingSeeds {
        effects.push(ChallengeEffect::SetStateCounter(100));
        effects.push(ChallengeEffect::Foley("FOLEY_RAIN"));
    }
    // ref: 125-130
    if board.is_stormy_night_level() {
        effects.push(ChallengeEffect::SetState(
            ChallengeState::StatechallengeStormFlash2,
        ));
        effects.push(ChallengeEffect::SetStateCounter(100));
        effects.push(ChallengeEffect::Foley("FOLEY_RAIN"));
    }
    // ref: 131-138
    if board.is_final_boss_level() {
        for seed in [
            SeedType::SeedCabbagepult,
            SeedType::SeedJalapeno,
            SeedType::SeedCabbagepult,
            SeedType::SeedIceshroom,
        ] {
            effects.push(ChallengeEffect::AddSeed(seed));
        }
        effects.push(ChallengeEffect::SetConveyorBeltCounter(1000));
    }
    // ref: 139-143
    if mode == GameMode::GamemodeChallengeZenGarden {
        effects.push(ChallengeEffect::ZenGardenInitLevel);
    }
    // ref: 144-154
    if mode == GameMode::GamemodeChallengeColumn {
        for seed in [
            SeedType::SeedPotatomine,
            SeedType::SeedTallnut,
            SeedType::SeedMelonpult,
            SeedType::SeedMagnetshroom,
            SeedType::SeedInstantCoffee,
            SeedType::SeedMelonpult,
        ] {
            effects.push(ChallengeEffect::AddSeed(seed));
        }
        effects.push(ChallengeEffect::SetConveyorBeltCounter(1000));
    }
    // ref: 155-160
    if mode == GameMode::GamemodeChallengeInvisighoul {
        effects.push(ChallengeEffect::AddSeed(SeedType::SeedPeashooter));
        effects.push(ChallengeEffect::AddSeed(SeedType::SeedIceshroom));
        effects.push(ChallengeEffect::SetConveyorBeltCounter(1000));
    }
    // ref: 161-164
    if board.is_izombie_level() {
        effects.push(ChallengeEffect::Subsystem("IZombieInitLevel"));
    }
    // ref: 165-168
    if board.is_scary_potter_level() {
        effects.push(ChallengeEffect::Subsystem("ScaryPotterPopulate"));
    }
    // ref: 169-174 -- the level-5 tutorial peashooters. The caller supplies
    // "has finished adventure" through the board's own first-time check.
    if board.is_first_time_adventure_mode(finished_adventure) && board.level() == 5 {
        effects.push(ChallengeEffect::NewPlant {
            col: 5,
            row: 1,
            seed: SeedType::SeedPeashooter,
        });
        effects.push(ChallengeEffect::NewPlant {
            col: 7,
            row: 2,
            seed: SeedType::SeedPeashooter,
        });
        effects.push(ChallengeEffect::NewPlant {
            col: 6,
            row: 3,
            seed: SeedType::SeedPeashooter,
        });
    }
    // ref: 175-179
    if mode == GameMode::GamemodeChallengeBeghouledTwist {
        effects.push(ChallengeEffect::SetChallengeGrid(-1, -1));
    }
    // ref: 180-183
    if mode == GameMode::GamemodeTreeOfWisdom {
        effects.push(ChallengeEffect::TreeOfWisdomInit);
    }

    effects
}

/// ref: Challenge::StartLevel (185-322) — everything it writes, in order.
pub fn challenge_start_level(board: &Board) -> Vec<ChallengeEffect> {
    let mut effects = Vec::new();
    let mode = board.game_mode;

    // ref: 187-199
    if board.is_whack_a_zombie_level() {
        effects.push(ChallengeEffect::SetCursorHammer);
        effects.push(ChallengeEffect::SetZombieCountdown(200));
        effects.push(ChallengeEffect::Subsystem("REANIM_HAMMER cursor"));
    }
    // ref: 200-204
    if board.is_stormy_night_level() {
        effects.push(ChallengeEffect::SetState(
            ChallengeState::StatechallengeStormFlash1,
        ));
        effects.push(ChallengeEffect::SetStateCounter(400));
    }
    // ref: 206-213
    if mode == GameMode::GamemodeChallengeBobsledBonanza {
        for row in 0..MAX_GRID_SIZE_Y as i32 {
            if board.plant_row(row) != PlantRowType::PlantrowPool {
                effects.push(ChallengeEffect::FreezeRow(row));
            }
        }
    }
    // ref: 214-221
    if board.is_wallnut_bowling_level() {
        effects.push(ChallengeEffect::SetZombieCountdown(200));
        effects.push(ChallengeEffect::AddSeed(SeedType::SeedWallnut));
        effects.push(ChallengeEffect::SetConveyorBeltCounter(400));
        effects.push(ChallengeEffect::ShowBowlingLine);
    }
    // ref: 222-225
    if mode == GameMode::GamemodeChallengeShovel || mode == GameMode::GamemodeChallengeSquirrel {
        effects.push(ChallengeEffect::Subsystem("ShovelAddWallnuts"));
    }
    // ref: 226-229
    if board.is_scary_potter_level() {
        effects.push(ChallengeEffect::Subsystem("ScaryPotterStart"));
    }
    // ref: 230-235
    if board.is_little_trouble_level()
        || board.is_stormy_night_level()
        || board.is_bungee_blitz_level()
        || mode == GameMode::GamemodeChallengeInvisighoul
    {
        effects.push(ChallengeEffect::SetZombieCountdown(200));
        effects.push(ChallengeEffect::SetConveyorBeltCounter(200));
    }
    // ref: 236-247 -- the survival flag advice, only on the first stage
    if board.is_survival_mode() {
        effects.push(ChallengeEffect::AdviceIfIdle("SURVIVAL_FLAGS"));
    }
    // ref: 248-251
    if mode == GameMode::GamemodeChallengeLastStand {
        effects.push(ChallengeEffect::AdviceIfIdle("LAST_STAND_FLAGS"));
    }
    // ref: 252-263 -- the three art-challenge hints
    match mode {
        GameMode::GamemodeChallengeArtChallengeWallnut => {
            effects.push(ChallengeEffect::DisplayAdvice("ADVICE_FILL_IN_WALLNUTS"))
        }
        GameMode::GamemodeChallengeArtChallengeSunflower => {
            effects.push(ChallengeEffect::DisplayAdvice("ADVICE_FILL_IN_SPACES"))
        }
        GameMode::GamemodeChallengeSeeingStars => {
            effects.push(ChallengeEffect::DisplayAdvice("ADVICE_FILL_IN_STARFRUIT"))
        }
        _ => {}
    }
    // ref: 264-267
    if board.is_slot_machine_level() {
        effects.push(ChallengeEffect::SetTutorialSlotMachinePull);
    }
    // ref: 268-285
    if mode == GameMode::GamemodeChallengeBeghouled
        || mode == GameMode::GamemodeChallengeBeghouledTwist
    {
        effects.push(ChallengeEffect::SetZombieCountdown(200));
        effects.push(ChallengeEffect::SetStateCounter(1500));
        effects.push(ChallengeEffect::Subsystem("BeghouledMakeStartBoard"));
        effects.push(ChallengeEffect::Subsystem("BeghouledUpdateCraters"));
        effects.push(ChallengeEffect::DisplayAdvice(
            if mode == GameMode::GamemodeChallengeBeghouled {
                "ADVICE_BEGHOULED_DRAG_TO_MATCH_3"
            } else {
                "ADVICE_BEGHOULED_TWIST_TO_MATCH_3"
            },
        ));
    }
    // ref: 286-291
    if board.is_mini_boss_level() {
        effects.push(ChallengeEffect::SetZombieCountdown(100));
        effects.push(ChallengeEffect::SetConveyorBeltCounter(200));
    }
    // ref: 292-295
    if mode == GameMode::GamemodeChallengePortalCombat {
        effects.push(ChallengeEffect::Subsystem("PortalStart"));
    }
    // ref: 296-300
    if mode == GameMode::GamemodeChallengeColumn {
        effects.push(ChallengeEffect::SetCurrentWave(9));
        effects.push(ChallengeEffect::SetZombieCountdown(2400));
    }
    // ref: 301-304
    if mode == GameMode::GamemodeChallengeAirRaid
        || mode == GameMode::GamemodeChallengeBobsledBonanza
    {
        effects.push(ChallengeEffect::SetZombieCountdown(4500));
    }
    // ref: 305-308
    if mode == GameMode::GamemodeChallengePogoParty {
        effects.push(ChallengeEffect::SetZombieCountdown(5500));
    }
    // ref: 309-314
    if mode == GameMode::GamemodeChallengeZombiquarium {
        effects.push(ChallengeEffect::DisplayAdvice(
            "ADVICE_ZOMBIQUARIUM_CLICK_TO_FEED",
        ));
        effects.push(ChallengeEffect::Subsystem("ZombiquariumSpawnSnorkle"));
        effects.push(ChallengeEffect::Subsystem("ZombiquariumSpawnSnorkle"));
    }
    // ref: 315-318
    if board.is_izombie_level() {
        effects.push(ChallengeEffect::Subsystem("IZombieStart"));
    }
    // ref: 319-322
    if board.is_squirrel_level() {
        effects.push(ChallengeEffect::Subsystem("SquirrelStart"));
    }

    effects
}

// =====================================================================
// The conveyor belt (1378-1679)
// =====================================================================

/// The level's conveyor-belt seed table.
/// // ref: Challenge::UpdateConveyorBelt's pick arrays (1408-1612)
///
/// One entry per candidate: the seed and its starting weight. A conveyor
/// level never uses the seed bank's recharge -- the belt is the whole seed
/// supply, so the table is what decides which packets appear.
fn conveyor_seed_picks(board: &Board) -> Vec<(SeedType, i32)> {
    let level = board.level();
    let mode = board.game_mode;
    // ref: 1410-1427 -- the mini-boss stages each hand out a themed set
    if level == 10 {
        return vec![
            (SeedType::SeedPeashooter, 20),
            (SeedType::SeedCherrybomb, 20),
            (SeedType::SeedWallnut, 15),
            (SeedType::SeedRepeater, 20),
            (SeedType::SeedSnowpea, 10),
            (SeedType::SeedChomper, 5),
            (SeedType::SeedPotatomine, 10),
        ];
    }
    // ref: 1428-1445
    if level == 20 {
        return vec![
            (SeedType::SeedGravebuster, 20),
            (SeedType::SeedIceshroom, 15),
            (SeedType::SeedDoomshroom, 15),
            (SeedType::SeedHypnoshroom, 10),
            (SeedType::SeedScaredyshroom, 15),
            (SeedType::SeedFumeshroom, 15),
            (SeedType::SeedPuffshroom, 10),
        ];
    }
    // ref: 1446-1465
    if level == 30 {
        return vec![
            (SeedType::SeedLilypad, 25),
            (SeedType::SeedSquash, 5),
            (SeedType::SeedThreepeater, 25),
            (SeedType::SeedTanglekelp, 5),
            (SeedType::SeedJalapeno, 10),
            (SeedType::SeedSpikeweed, 10),
            (SeedType::SeedTorchwood, 10),
            (SeedType::SeedTallnut, 10),
        ];
    }
    // ref: 1466-1485
    if level == 40 {
        return vec![
            (SeedType::SeedLilypad, 25),
            (SeedType::SeedSeashroom, 10),
            (SeedType::SeedMagnetshroom, 5),
            (SeedType::SeedBlover, 5),
            (SeedType::SeedCactus, 15),
            (SeedType::SeedStarfruit, 25),
            (SeedType::SeedSplitpea, 5),
            (SeedType::SeedPumpkinshell, 10),
        ];
    }
    // ref: 1486-1501
    if board.is_final_boss_level() {
        return vec![
            (SeedType::SeedFlowerpot, 55),
            (SeedType::SeedMelonpult, 10),
            (SeedType::SeedJalapeno, 12),
            (SeedType::SeedCabbagepult, 10),
            (SeedType::SeedKernelpult, 5),
            (SeedType::SeedIceshroom, 8),
        ];
    }
    // ref: 1502-1507
    if board.is_shovel_level() {
        return vec![(SeedType::SeedPeashooter, 100)];
    }
    // ref: 1508-1517
    if mode == GameMode::GamemodeChallengeWallnutBowling2 {
        return vec![
            (SeedType::SeedWallnut, 85),
            (SeedType::SeedExplodeONut, 15),
            (SeedType::SeedGiantWallnut, 15),
        ];
    }
    // ref: 1518-1525 -- the bowling level, adventure 1-5 included
    if board.is_wallnut_bowling_level() {
        return vec![(SeedType::SeedWallnut, 85), (SeedType::SeedExplodeONut, 15)];
    }
    // ref: 1526-1537
    if board.is_little_trouble_level() {
        return vec![
            (SeedType::SeedLilypad, 25),
            (SeedType::SeedWallnut, 15),
            (SeedType::SeedPeashooter, 25),
            (SeedType::SeedCherrybomb, 35),
        ];
    }
    // ref: 1538-1551
    if board.is_stormy_night_level() {
        return vec![
            (SeedType::SeedLilypad, 30),
            (SeedType::SeedCactus, 10),
            (SeedType::SeedPeashooter, 20),
            (SeedType::SeedPuffshroom, 15),
            (SeedType::SeedCherrybomb, 25),
        ];
    }
    // ref: 1552-1563
    if board.is_bungee_blitz_level() {
        return vec![
            (SeedType::SeedFlowerpot, 50),
            (SeedType::SeedChomper, 25),
            (SeedType::SeedPumpkinshell, 15),
            (SeedType::SeedCherrybomb, 10),
        ];
    }
    // ref: 1564-1579
    if mode == GameMode::GamemodeChallengePortalCombat {
        return vec![
            (SeedType::SeedPeashooter, 25),
            (SeedType::SeedRepeater, 20),
            (SeedType::SeedTorchwood, 10),
            (SeedType::SeedCactus, 15),
            (SeedType::SeedWallnut, 15),
            (SeedType::SeedCherrybomb, 15),
        ];
    }
    // ref: 1580-1595
    if mode == GameMode::GamemodeChallengeColumn {
        return vec![
            (SeedType::SeedFlowerpot, 155),
            (SeedType::SeedMelonpult, 5),
            (SeedType::SeedChomper, 5),
            (SeedType::SeedPumpkinshell, 15),
            (SeedType::SeedJalapeno, 10),
            (SeedType::SeedSquash, 10),
        ];
    }
    // ref: 1596-1611
    if mode == GameMode::GamemodeChallengeInvisighoul {
        return vec![
            (SeedType::SeedPeashooter, 25),
            (SeedType::SeedWallnut, 15),
            (SeedType::SeedKernelpult, 5),
            (SeedType::SeedSquash, 15),
            (SeedType::SeedLilypad, 30),
            (SeedType::SeedIceshroom, 10),
        ];
    }
    // ref: 1612 -- the C++ asserts; a level without a table gets nothing
    Vec::new()
}

/// ref: Challenge::UpdateConveyorBelt (1378-1679) -- the belt timer, the
/// weighted pick and the new packet.
///
/// Runs once per playing tick for every conveyor level (`Challenge::Update`
/// 1911-1914). Without it the belt stayed empty for the whole level: the
/// packets are only ever created here.
pub fn update_conveyor_belt(board: &mut Board) {
    if crate::level_end::has_level_award_dropped(board) {
        return;
    }
    // ref: 1383 -- the belt art and the slide-in offsets
    let bank = &mut board.seed_bank;
    bank.update_conveyor_belt(&mut board.seed_packets);

    // ref: 1384-1386 -- the spawn timer
    board.challenge.conveyor_belt_counter -= 1;
    if board.challenge.conveyor_belt_counter > 0 {
        return;
    }

    // ref: 1388-1404 -- the belt runs slower on the final boss and faster in
    // the modes that hand out seeds quickly
    let multiplier = if board.is_final_boss_level() {
        0.875_f32
    } else if board.is_shovel_level() || board.game_mode == GameMode::GamemodeChallengePortalCombat
    {
        1.5
    } else if board.game_mode == GameMode::GamemodeChallengeInvisighoul {
        2.0
    } else if board.game_mode == GameMode::GamemodeChallengeColumn {
        3.0
    } else {
        1.0
    };
    // ref: 1405-1406 -- a crowded belt is refilled more slowly
    let on_belt = board.seed_bank.num_seeds_on_conveyor(&board.seed_packets);
    let base = if on_belt > 8 {
        1000
    } else if on_belt > 6 {
        500
    } else if on_belt > 4 {
        425
    } else {
        400
    };
    // the C++ assigns the float product straight into an int
    board.challenge.conveyor_belt_counter = (multiplier * base as f32) as i32;

    // ref: 1408-1612 -- the level's table
    let picks = conveyor_seed_picks(board);
    if picks.is_empty() {
        return;
    }
    let mut weighted: Vec<(i32, i32, i32)> = picks
        .iter()
        .map(|(seed, weight)| (*seed as i32, 0, *weight))
        .collect();

    // ref: 1614-1674 -- the per-seed weight adjustments
    // `skip_stacking` mirrors the C++ `continue` of the grave buster branch:
    // it leaves the loop before the "same seed" adjustment, so that pass must
    // not revive a zeroed weight.
    let mut skip_stacking = vec![false; weighted.len()];
    for (index, entry) in weighted.iter_mut().enumerate() {
        let seed = SeedType::try_from(entry.0).unwrap_or(SeedType::SeedNone);
        let in_bank = board
            .seed_bank
            .count_of_type_on_conveyor(&board.seed_packets, seed);
        let total = board.count_plant_by_type(seed) + in_bank;
        match seed {
            // ref: 1621-1628 -- a grave buster is only worth handing out while
            // graves are left: once GetGraveStonesCount() <= planted + on-belt
            // the weight drops to 0 and the C++ continues to the next seed.
            SeedType::SeedGravebuster => {
                if board.get_grave_stones_count() <= total {
                    entry.2 = 0;
                    skip_stacking[index] = true;
                    continue;
                }
            }
            // ref: 1629-1632 -- lily pads dwindle as the lawn fills up
            SeedType::SeedLilypad => {
                entry.2 = animate_curve(0, 18, total, entry.2 as f32, 1.0, false) as i32;
            }
            // ref: 1633-1636 -- flower pots, with the column mode's higher cap
            SeedType::SeedFlowerpot => {
                let cap = if board.game_mode == GameMode::GamemodeChallengeColumn {
                    45
                } else {
                    35
                };
                entry.2 = animate_curve(0, cap, total, entry.2 as f32, 1.0, false) as i32;
            }
            _ => {}
        }
    }
    // ref: 1659-1673 -- a belt with several candidates avoids stacking the
    // same seed; the two-seed bowling tables skip the whole block
    if picks.len() > 2 {
        for (index, entry) in weighted.iter_mut().enumerate() {
            if skip_stacking[index] {
                continue;
            }
            let seed = SeedType::try_from(entry.0).unwrap_or(SeedType::SeedNone);
            let in_bank = board
                .seed_bank
                .count_of_type_on_conveyor(&board.seed_packets, seed);
            if in_bank >= 4 {
                entry.2 = 1;
            } else if in_bank >= 3 {
                entry.2 = 5;
            } else if seed == board.challenge.last_conveyor_seed_type {
                entry.2 /= 2;
            }
        }
    }

    // ref: 1676-1678 -- pick and push it onto the belt
    let Some(index) = weighted_pick_index(&weighted, &mut board.rand) else {
        return;
    };
    let seed = SeedType::try_from(weighted[index].0).unwrap_or(SeedType::SeedNone);
    board
        .seed_bank
        .add_seed(&mut board.seed_packets, seed, false);
    board.challenge.last_conveyor_seed_type = seed;
}

/// Apply the board writes an InitLevel / StartLevel effect list asks for.
///
/// The C++ mutates the board, the seed bank and the app directly. The port
/// returns the writes as a list so the logic stays headless; this helper
/// performs the ones that belong to the board and hands back the rest (the
/// foley ids, the advice lines and the subsystems a shell still owns).
pub fn apply_board_effects(board: &mut Board, effects: &[ChallengeEffect]) -> Vec<ChallengeEffect> {
    let mut for_shell = Vec::new();
    for effect in effects {
        match effect {
            ChallengeEffect::AddSeed(seed) => {
                board
                    .seed_bank
                    .add_seed(&mut board.seed_packets, *seed, false);
            }
            ChallengeEffect::SetState(state) => board.challenge.challenge_state = *state,
            ChallengeEffect::SetStateCounter(counter) => {
                board.challenge.challenge_state_counter = *counter
            }
            ChallengeEffect::SetConveyorBeltCounter(counter) => {
                board.challenge.conveyor_belt_counter = *counter
            }
            ChallengeEffect::SetZombieCountdown(countdown) => {
                board.base.zombie_countdown = *countdown;
                board.base.zombie_countdown_start = *countdown;
            }
            ChallengeEffect::SetCurrentWave(wave) => board.base.current_wave = *wave,
            ChallengeEffect::ShowBowlingLine => board.challenge.show_bowling_line = true,
            ChallengeEffect::SetChallengeGrid(x, y) => {
                board.challenge.challenge_grid_x = *x;
                board.challenge.challenge_grid_y = *y;
            }
            ChallengeEffect::NewPlant { col, row, seed } => {
                crate::gameplay::add_plant(board, *col, *row, *seed, SeedType::SeedNone);
            }
            ChallengeEffect::FreezeRow(_row) => {
                // ref: 205-211 -- mIceMinX/mIceTimer per row. The ice system
                // belongs to the bobsled/bobsled-bonanza batch, so the row
                // freeze is reported to the shell instead of being dropped.
                for_shell.push(effect.clone());
            }
            ChallengeEffect::FillSeedBank {
                packets,
                has_crater,
            } => {
                let _ = has_crater;
                // ref: 622-636 -- the first match's packets, fully charged
                board.seed_bank.num_packets = packets.len() as i32;
                for (index, seed) in packets.iter().enumerate() {
                    if index < board.seed_packets.len() {
                        board.seed_packets[index].set_packet_type(
                            *seed,
                            SeedType::SeedNone,
                            false,
                            true,
                        );
                    }
                }
            }
            ChallengeEffect::SetTutorialSlotMachinePull => {
                for_shell.push(effect.clone());
            }
            // ref: Schedule 187-189 -- `mCursorObject->mCursorType =
            // CURSOR_TYPE_HAMMER`; the reanimation that rides the cursor is
            // the shell's half.
            ChallengeEffect::SetCursorHammer => {
                board.cursor_tool = Some(crate::board::CursorTool::Hammer);
                // ref: Challenge.cpp:198 -- `aHammerReanim->mAnimTime = 1.0f`
                board.cursor_hammer_anim_time = 1.0;
            }
            // ref: Challenge::InitLevel (139-143) -- the zen garden init:
            // place the main-garden plants and put Stinky down
            ChallengeEffect::ZenGardenInitLevel => {
                crate::zen_runtime::zen_init_level(board);
            }
            // ref: 164-167 -- ScaryPotterPopulate() during InitLevel
            ChallengeEffect::Subsystem("ScaryPotterPopulate") => {
                scary_potter_populate_board(board);
            }
            // ref: 230-233 -- ScaryPotterStart() during StartLevel (the shell
            // drives it through `scary_potter_start` so the advice reaches
            // the message widget)
            ChallengeEffect::Subsystem("ScaryPotterStart") => {}
            other => for_shell.push(other.clone()),
        }
    }
    for_shell
}

// =====================================================================
// Drag / twist input (361-501)
// =====================================================================

/// ref: BeghouledTwistSquareFromMouse (361-372) — the C++ samples the grid at
/// `(x-40, y-40)` and rejects anything outside the 7x4 twist window.
pub fn beghouled_twist_square_from_mouse(board: &Board, x: i32, y: i32) -> Option<(i32, i32)> {
    let grid_x = board.pixel_to_grid_x(x - 40);
    let grid_y = board.pixel_to_grid_y(x - 40, y - 40);
    if grid_x == -1 || grid_y == -1 || grid_x > 6 || grid_y > 3 {
        None
    } else {
        Some((grid_x, grid_y))
    }
}

/// What a Beghouled drag update resolved to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BeghouledDrag {
    /// ref: 446 — under 10 px in both axes, the drag is still pending
    Pending,
    /// ref: 468-479 — the move is illegal: the plant bounces by this pixel
    /// offset and the foley plays
    Reject {
        from_x: i32,
        from_y: i32,
        offset: (i32, i32),
    },
    /// ref: 480-499 — the two plants swap grid cells
    Swap { from: (i32, i32), to: (i32, i32) },
}

/// ref: BeghouledDragUpdate (442-501) — the pure half. `eated` is the crater
/// map; the shell applies the swap/reject to the plant entities.
pub fn beghouled_drag_update(
    mouse_down: (i32, i32),
    mouse: (i32, i32),
    state: &mut BeghouledBoardState,
    eated: &[[bool; BEGHOULED_STATE_Y]; BEGHOULED_STATE_X],
    board: &Board,
) -> BeghouledDrag {
    let delta_x = mouse.0 - mouse_down.0;
    let delta_y = mouse.1 - mouse_down.1;
    if delta_x.abs() < 10 && delta_y.abs() < 10 {
        return BeghouledDrag::Pending;
    }

    let from_x = board.pixel_to_grid_x(mouse_down.0);
    let from_y = board.pixel_to_grid_y(mouse_down.0, mouse_down.1);

    // ref: 454-463 -- the dominant axis picks the neighbour
    let (to_x, to_y) = if delta_x.abs() > delta_y.abs() {
        (from_x + if delta_x > 0 { 1 } else { -1 }, from_y)
    } else {
        (from_x, from_y + if delta_y > 0 { 1 } else { -1 })
    };

    if !beghouled_is_valid_move(from_x, from_y, to_x, to_y, state, eated) {
        // ref: 472-475 -- the bounce direction follows the target cell
        let offset = if to_x > from_x {
            (30, 0)
        } else if to_x < from_x {
            (-30, 0)
        } else if to_y > from_y {
            (0, 30)
        } else {
            (0, -30)
        };
        return BeghouledDrag::Reject {
            from_x,
            from_y,
            offset,
        };
    }

    BeghouledDrag::Swap {
        from: (from_x, from_y),
        to: (to_x, to_y),
    }
}

// =====================================================================
// Zombie wave tables (2248-2489)
// =====================================================================

/// ref: NUM_ZOMBIE_TYPES - the array size the survival picker rolls against
pub const NUM_ZOMBIE_TYPES: u32 = 33;

/// ref: InitZombieWavesFromList (2281-2287) - mark each listed type allowed.
pub fn init_zombie_waves_from_list(allowed: &mut [bool], list: &[ZombieType]) {
    for &zombie in list {
        allowed[zombie as usize] = true;
    }
}

/// ref: InitZombieWavesSurvival (2248-2279) - the endless/survival stage
/// roster: always normal, then a coin flip between newspaper and cone, then
/// min(stage + 1, 9) extra types from the level RNG with the stage rules.
#[derive(Debug, Clone, Copy)]
pub struct SurvivalWaveFacts {
    pub stage: i32,
    /// ref: mBoard->GetLevelRandSeed()
    pub level_rand_seed: u32,
    pub stage_has_pool: bool,
    pub stage_has_roof: bool,
    pub stage_has_grave_stones: bool,
    /// ref: mBoard->GetSurvivalFlagsCompleted()
    pub flags_completed: i32,
    /// ref: mApp->IsSurvivalEndless(mGameMode)
    pub survival_endless: bool,
    /// ref: mApp->IsSurvivalNormal(mGameMode)
    pub survival_normal: bool,
}

/// ref: Board::IsZombieTypePoolOnly
pub fn is_zombie_type_pool_only(zombie: ZombieType) -> bool {
    matches!(
        zombie,
        ZombieType::ZombieDuckyTube | ZombieType::ZombieSnorkel | ZombieType::ZombieDolphinRider
    )
}

/// ref: Board::IsZombieTypeSpawnedOnly
pub fn is_zombie_type_spawned_only(zombie: ZombieType) -> bool {
    matches!(
        zombie,
        ZombieType::ZombieImp
            | ZombieType::ZombieBungee
            | ZombieType::ZombieCatapult
            | ZombieType::ZombieBoss
            | ZombieType::ZombiePeaHead
            | ZombieType::ZombieWallnutHead
            | ZombieType::ZombieJalapenoHead
            | ZombieType::ZombieGatlingHead
            | ZombieType::ZombieSquashHead
            | ZombieType::ZombieTallnutHead
            | ZombieType::ZombieRedeyeGargantuar
    )
}

/// ref: Zombie::IsZombotany
pub fn is_zombotany(zombie: ZombieType) -> bool {
    matches!(
        zombie,
        ZombieType::ZombiePeaHead
            | ZombieType::ZombieWallnutHead
            | ZombieType::ZombieJalapenoHead
            | ZombieType::ZombieGatlingHead
            | ZombieType::ZombieSquashHead
            | ZombieType::ZombieTallnutHead
    )
}

/// ref: InitZombieWavesSurvival (2248-2279)
pub fn init_zombie_waves_survival(allowed: &mut [bool], facts: &SurvivalWaveFacts) {
    allowed[ZombieType::ZombieNormal as usize] = true;

    // ref: 2253-2260 -- the level RNG is a fresh MTRand seeded from the
    // board's level seed, so the survival roster is reproducible per level.
    let mut level_rng = MTRand::with_seed(facts.level_rand_seed);
    if level_rng.next_bounded(5) == 0 {
        allowed[ZombieType::ZombieNewspaper as usize] = true;
    } else {
        allowed[ZombieType::ZombieTrafficCone as usize] = true;
    }

    let mut capacity = (facts.stage + 1).min(9);
    // ref: 2263-2278 -- the C++ relies on the continue clauses eventually
    // accepting a type; the guard only bounds pathological inputs.
    let mut guard = 0;
    while capacity > 0 && guard < 100_000 {
        guard += 1;
        let roll = level_rng.next_bounded(NUM_ZOMBIE_TYPES) as i32;
        let Ok(candidate) = ZombieType::try_from(roll) else {
            continue;
        };
        if allowed[candidate as usize] {
            continue;
        }
        if is_zombie_type_pool_only(candidate) && !facts.stage_has_pool {
            continue;
        }
        if facts.stage_has_roof
            && matches!(
                candidate,
                ZombieType::ZombieDigger | ZombieType::ZombieDancer
            )
        {
            continue;
        }
        if facts.stage_has_grave_stones && candidate == ZombieType::ZombieZamboni {
            continue;
        }
        if !facts.stage_has_roof && !facts.survival_endless && candidate == ZombieType::ZombieBungee
        {
            continue;
        }
        if facts.flags_completed < 10 && candidate == ZombieType::ZombieRedeyeGargantuar {
            continue;
        }
        if facts.survival_normal && roll > ZombieType::ZombieSnorkel as i32 {
            continue;
        }
        if is_zombie_type_spawned_only(candidate)
            || is_zombotany(candidate)
            || candidate == ZombieType::ZombieDuckyTube
            || candidate == ZombieType::ZombieYeti
        {
            continue;
        }

        allowed[candidate as usize] = true;
        capacity -= 1;
    }
}
/// The roster facts InitZombieWaves reads from the board/app.
#[derive(Debug, Clone, Copy)]
pub struct WaveFacts {
    pub game_mode: GameMode,
    pub survival_stage: i32,
    pub is_survival_mode: bool,
    pub survival_normal: bool,
    pub level: i32,
    pub is_bungee_blitz: bool,
    pub is_little_trouble: bool,
    pub is_whack_a_zombie: bool,
    pub is_shovel: bool,
    pub is_wallnut_bowling: bool,
    pub is_stormy_night: bool,
    pub can_spawn_yetis: bool,
    /// ref: mBoard->GetLevelRandSeed() for the survival roster
    pub level_rand_seed: u32,
    pub stage_has_pool: bool,
    pub stage_has_roof: bool,
    pub stage_has_grave_stones: bool,
    pub flags_completed: i32,
    pub survival_endless: bool,
}

/// ref: InitZombieWaves (2289-2489) - the per-mode allowed-zombie roster, in
/// the order the C++ sets them.
pub fn init_zombie_waves(facts: &WaveFacts) -> Vec<ZombieType> {
    use ZombieType::*;
    let mut list: Vec<ZombieType> = Vec::new();
    fn push(list: &mut Vec<ZombieType>, types: &[ZombieType]) {
        for &t in types {
            if !list.contains(&t) {
                list.push(t);
            }
        }
    }

    let mode = facts.game_mode;
    if facts.is_survival_mode {
        if facts.survival_stage == 0 {
            if facts.survival_normal {
                push(&mut list, &[ZombieNormal, ZombieTrafficCone]);
            } else {
                push(&mut list, &[ZombieNormal, ZombieTrafficCone, ZombiePail]);
            }
        } else {
            let mut allowed = [false; 40];
            let survival = SurvivalWaveFacts {
                stage: facts.survival_stage,
                level_rand_seed: facts.level_rand_seed,
                stage_has_pool: facts.stage_has_pool,
                stage_has_roof: facts.stage_has_roof,
                stage_has_grave_stones: facts.stage_has_grave_stones,
                flags_completed: facts.flags_completed,
                survival_endless: facts.survival_endless,
                survival_normal: facts.survival_normal,
            };
            init_zombie_waves_survival(&mut allowed, &survival);
            for (index, &is_allowed) in allowed.iter().enumerate() {
                if is_allowed {
                    if let Ok(zombie) = ZombieType::try_from(index as i32) {
                        push(&mut list, &[zombie]);
                    }
                }
            }
        }
    } else if mode == GameMode::GamemodeChallengeSpeed {
        push(
            &mut list,
            &[
                ZombieNormal,
                ZombieTrafficCone,
                ZombieDolphinRider,
                ZombiePolevaulter,
            ],
        );
    } else if mode == GameMode::GamemodeChallengePogoParty {
        push(&mut list, &[ZombiePogo]);
    } else if facts.is_bungee_blitz {
        push(
            &mut list,
            &[ZombieNormal, ZombieTrafficCone, ZombiePail, ZombieLadder],
        );
    } else if mode == GameMode::GamemodeChallengeSunnyDay {
        push(
            &mut list,
            &[
                ZombieNormal,
                ZombiePail,
                ZombieTrafficCone,
                ZombieFootball,
                ZombiePolevaulter,
                ZombieJackInTheBox,
            ],
        );
    } else if mode == GameMode::GamemodeChallengePortalCombat {
        push(
            &mut list,
            &[ZombieNormal, ZombiePail, ZombieFootball, ZombieBalloon],
        );
    } else if facts.is_little_trouble {
        push(
            &mut list,
            &[
                ZombieNormal,
                ZombieTrafficCone,
                ZombieFootball,
                ZombieSnorkel,
            ],
        );
    } else if mode == GameMode::GamemodeChallengeBigTime {
        push(
            &mut list,
            &[
                ZombieNormal,
                ZombieTrafficCone,
                ZombiePail,
                ZombieDoor,
                ZombieFootball,
                ZombieJackInTheBox,
            ],
        );
    } else if mode == GameMode::GamemodeChallengeRainingSeeds {
        push(
            &mut list,
            &[
                ZombieNormal,
                ZombieTrafficCone,
                ZombiePail,
                ZombieDoor,
                ZombieFootball,
                ZombieNewspaper,
                ZombieJackInTheBox,
                ZombieBungee,
            ],
        );
    } else if mode == GameMode::GamemodeChallengeHighGravity {
        push(
            &mut list,
            &[
                ZombieNormal,
                ZombieTrafficCone,
                ZombiePail,
                ZombieDoor,
                ZombieBalloon,
            ],
        );
    } else if facts.is_whack_a_zombie {
        push(&mut list, &[ZombieNormal, ZombieTrafficCone, ZombiePail]);
    } else if mode == GameMode::GamemodeChallengeBobsledBonanza {
        push(&mut list, &[ZombieBobsled, ZombieZamboni]);
    } else if mode == GameMode::GamemodeChallengeAirRaid {
        push(&mut list, &[ZombieBalloon]);
    } else if mode == GameMode::GamemodeChallengeBeghouled
        || mode == GameMode::GamemodeChallengeBeghouledTwist
    {
        push(
            &mut list,
            &[
                ZombieNormal,
                ZombieTrafficCone,
                ZombiePail,
                ZombieDoor,
                ZombieFootball,
                ZombieNewspaper,
            ],
        );
    } else if mode == GameMode::GamemodeChallengeLastStand {
        push(
            &mut list,
            &[
                ZombieNormal,
                ZombieTrafficCone,
                ZombiePail,
                ZombieDoor,
                ZombieFootball,
                ZombieNewspaper,
                ZombieJackInTheBox,
                ZombiePolevaulter,
                ZombieDolphinRider,
                ZombieLadder,
            ],
        );
    } else if mode == GameMode::GamemodeChallengeColumn {
        push(
            &mut list,
            &[ZombieNormal, ZombieTrafficCone, ZombiePail, ZombieFootball],
        );
    } else if mode == GameMode::GamemodeChallengeInvisighoul {
        push(
            &mut list,
            &[
                ZombieNormal,
                ZombieTrafficCone,
                ZombiePail,
                ZombieDolphinRider,
                ZombieZamboni,
                ZombieJackInTheBox,
            ],
        );
    } else if mode == GameMode::GamemodeChallengeWarAndPeas {
        push(&mut list, &[ZombiePeaHead, ZombieWallnutHead]);
    } else if mode == GameMode::GamemodeChallengeWarAndPeas2 {
        push(
            &mut list,
            &[
                ZombiePeaHead,
                ZombieWallnutHead,
                ZombieJalapenoHead,
                ZombieGatlingHead,
                ZombieSquashHead,
                ZombieTallnutHead,
            ],
        );
    } else if facts.is_shovel {
        push(&mut list, &[ZombieNormal, ZombieTrafficCone]);
    } else if facts.is_wallnut_bowling {
        if mode == GameMode::GamemodeChallengeWallnutBowling || mode == GameMode::GamemodeAdventure
        {
            push(
                &mut list,
                &[
                    ZombieNormal,
                    ZombieTrafficCone,
                    ZombiePail,
                    ZombiePolevaulter,
                    ZombieNewspaper,
                ],
            );
        } else if mode == GameMode::GamemodeChallengeWallnutBowling2 {
            push(
                &mut list,
                &[
                    ZombieNormal,
                    ZombieTrafficCone,
                    ZombiePail,
                    ZombiePolevaulter,
                    ZombieNewspaper,
                    ZombieDancer,
                    ZombieDoor,
                ],
            );
        }
    } else if facts.is_stormy_night {
        push(
            &mut list,
            &[
                ZombieNormal,
                ZombieTrafficCone,
                ZombieDolphinRider,
                ZombieBalloon,
            ],
        );
    } else {
        push(&mut list, &[ZombieNormal, ZombieTrafficCone, ZombiePail]);
    }

    // ref: 2487-2488 -- the yeti is an extra on top of any roster
    if facts.can_spawn_yetis && !facts.is_whack_a_zombie && !facts.is_little_trouble {
        push(&mut list, &[ZombieYeti]);
    }

    let _ = facts.level;
    list
}
// =====================================================================
// Whack a Zombie spawning (2491-2649)
// =====================================================================

/// ref: PvzpAnimateCurve - the EASE_IN / LINEAR variants used here.
pub fn animate_curve(start: i32, end: i32, time: i32, from: f32, to: f32, ease_in: bool) -> f32 {
    if time <= start {
        return from;
    }
    if time >= end {
        return to;
    }
    let t = (time - start) as f32 / (end - start) as f32;
    let t = if ease_in { t * t } else { t };
    from + (to - from) * t
}

/// ref: RandRangeFloat - lo + Rand(hi - lo)
pub fn rand_range_float(lo: f32, hi: f32, rng: &mut MTRand) -> f32 {
    lo + rng.next_f32(hi - lo)
}

/// ref: RandRangeInt - lo + Rand(hi - lo + 1)
pub fn rand_range_int(lo: i32, hi: i32, rng: &mut MTRand) -> i32 {
    if hi <= lo {
        return lo;
    }
    lo + rng.next_bounded((hi - lo + 1) as u32) as i32
}

/// ref: PvzpPickArrayItemFromWeightedArray (PvzpCommon.cpp:118-146) - the
/// modulo roll over the total weight, then the first entry that drives the
/// accumulator negative. Entries are (x, y, weight).
pub fn weighted_pick_index(weights: &[(i32, i32, i32)], rng: &mut MTRand) -> Option<usize> {
    let total: i32 = weights.iter().map(|w| w.2).sum();
    if total <= 0 {
        return None;
    }
    let mut remaining = rng.next_bounded(total as u32) as i32;
    for (index, entry) in weights.iter().enumerate() {
        remaining -= entry.2;
        if remaining < 0 {
            return Some(index);
        }
    }
    None
}

/// ref: WhackAZombiePlaceGraves (2491-2532) - pick gravestone cells from
/// columns 3..8, preferring cells that already hold a plant (weight 100000
/// vs 1). Returns the cells to place graves at, in pick order.
pub fn whack_a_zombie_place_graves(
    grave_count: i32,
    can_add_grave_at: &dyn Fn(i32, i32) -> bool,
    has_plant_at: &dyn Fn(i32, i32) -> bool,
    rng: &mut MTRand,
) -> Vec<(i32, i32)> {
    let mut picks: Vec<(i32, i32, i32)> = Vec::new();
    for col in 3..MAX_GRID_SIZE_X as i32 {
        for row in 0..MAX_GRID_SIZE_Y as i32 {
            if !can_add_grave_at(col, row) {
                continue;
            }
            let weight = if has_plant_at(col, row) { 1 } else { 100_000 };
            picks.push((col, row, weight));
        }
    }

    let count = grave_count.min(picks.len() as i32);
    if picks.is_empty() || count <= 0 {
        return Vec::new();
    }

    let mut placed = Vec::new();
    for _ in 0..count {
        let Some(index) = weighted_pick_index(&picks, rng) else {
            break;
        };
        placed.push((picks[index].0, picks[index].1));
        picks[index].2 = 0;
    }
    placed
}

/// ref: Challenge::GraveDangerSpawnGraveAt (Challenge.cpp:2671-2689) -- kill
/// every plant on the square, turn the gravestone growth on, drop a stone and
/// puff its dirt.
pub fn grave_danger_spawn_grave_at(board: &mut Board, grid_x: i32, grid_y: i32) {
    for index in 0..board.plants.max_used_count() {
        let kill = board
            .plants
            .get_at(index)
            .map(|p| !p.dead && p.plant_col == grid_x && p.row == grid_y)
            .unwrap_or(false);
        if kill {
            // ref: 2679 -- `aPlant->Die()`, which also removes the plant's
            // view effects (the plantern's lantern shine) instead of only
            // setting mDead.
            let Some(mut plant) = board.plants.get_at(index).cloned() else {
                continue;
            };
            plant.die(board);
            if let Some(slot) = board.plants.get_at_mut(index) {
                *slot = plant;
            }
        }
    }
    board.base.enable_gravestones = true;
    if let Some(id) = board.add_a_grave_stone(grid_x, grid_y) {
        let item = board.grid_items.get_at(id.index()).cloned();
        if let Some(item) = item {
            board.add_grave_stone_particles(&item);
        }
    }
}

/// ref: Challenge::GraveDangerSpawnRandomGrave (Challenge.cpp:2691-2716) --
/// pick one square from columns 4..8 (weight 1 if it holds any plant, 100000
/// otherwise) and raise a grave there.
pub fn grave_danger_spawn_random_grave(board: &mut Board) {
    let mut picks: Vec<(i32, i32, i32)> = Vec::new();
    for col in 4..MAX_GRID_SIZE_X as i32 {
        for row in 0..MAX_GRID_SIZE_Y as i32 {
            if board.can_add_grave_stone_at(col, row) {
                let on_lawn = board.plants_on_lawn(col, row);
                let has_plant = on_lawn.flying_plant.is_some()
                    || on_lawn.normal_plant.is_some()
                    || on_lawn.pumpkin_plant.is_some()
                    || on_lawn.under_plant.is_some();
                picks.push((col, row, if has_plant { 1 } else { 100_000 }));
            }
        }
    }
    if let Some(index) = weighted_pick_index(&picks, &mut board.rand) {
        let (col, row, _) = picks[index];
        grave_danger_spawn_grave_at(board, col, row);
    }
}

/// ref: Challenge::SpawnZombieWave (Challenge.cpp:2718-2762) -- the
/// gravestone half: Grave Danger turns flag waves into a grave-rise and adds
/// a random grave on the later non-flag waves; a survival night's final wave
/// tops the lawn up to its grave limit (8 normal / 12 hard).
pub fn challenge_spawn_graves_for_wave(board: &mut Board) {
    let current_wave = board.base.current_wave;
    let num_waves = board.base.num_waves;
    let flag = crate::level_init::is_flag_wave(
        board.first_time_adventure,
        board.base.level,
        num_waves,
        current_wave,
    );
    // ref: 2738-2748
    if board.game_mode == GameMode::GamemodeChallengeGraveDanger && current_wave != num_waves - 1 {
        if flag {
            crate::gameplay::spawn_zombies_from_graves(board);
        } else if current_wave > 5 {
            grave_danger_spawn_random_grave(board);
        }
    }
    // ref: 2749-2757
    if board.is_survival_mode()
        && board.base.background == crate::enums::BackgroundType::Background2Night
        && current_wave == num_waves - 1
    {
        let num_graves = board.get_grave_stones_count();
        let limit = if crate::challenge_defs::is_survival_normal(board.game_mode) {
            8
        } else {
            12
        };
        if num_graves < limit {
            grave_danger_spawn_random_grave(board);
        }
    }
}

/// One zombie the Whack-a-Zombie spawner wants placed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WhackSpawn {
    pub zombie_type: ZombieType,
    pub grid_x: i32,
    pub grid_y: i32,
    /// ref: mVelX = RandRangeFloat(0.5, aMaxSpeed)
    pub vel_x: f32,
}

/// The board facts WhackAZombieSpawning reads and writes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WhackBoardState {
    pub current_wave: i32,
    pub num_waves: i32,
    pub zombie_countdown: i32,
}

/// What one WhackAZombieSpawning tick produced.
#[derive(Debug, Clone, PartialEq)]
pub struct WhackTick {
    pub state: WhackBoardState,
    pub challenge_state_counter: i32,
    /// ref: 2543-2544 - place this many graves (max(1, 5 - existing))
    pub graves_to_place: Option<i32>,
    /// ref: 2547 - NextWaveComing()
    pub next_wave_coming: bool,
    pub spawns: Vec<WhackSpawn>,
}
/// ref: WhackAZombieSpawning (2534-2649)
pub fn whack_a_zombie_spawning(
    state: &mut WhackBoardState,
    challenge_state_counter: &mut i32,
    graves: &[(i32, i32)],
    blocked_by_gravebuster: &dyn Fn(i32, i32) -> bool,
    rng: &mut MTRand,
) -> WhackTick {
    let mut tick = WhackTick {
        state: state.clone(),
        challenge_state_counter: *challenge_state_counter,
        graves_to_place: None,
        next_wave_coming: false,
        spawns: Vec::new(),
    };

    // ref: 2536-2537
    if state.current_wave == state.num_waves && state.zombie_countdown == 0 {
        return tick;
    }

    state.zombie_countdown -= 1;

    // ref: 2540-2544 -- one grave-spawn step before the wave: top the lawn
    // back up to five gravestones, but always place at least one
    if state.zombie_countdown == 100 && state.current_wave > 0 {
        let missing = 5 - graves.len() as i32;
        tick.graves_to_place = Some(missing.max(1));
    }
    // ref: 2545-2548
    if state.zombie_countdown == 5 {
        tick.next_wave_coming = true;
    }
    // ref: 2549-2555
    if state.zombie_countdown == 0 {
        state.zombie_countdown = 2000;
        if state.current_wave < state.num_waves {
            state.current_wave += 1;
        }
        *challenge_state_counter = if state.current_wave == state.num_waves {
            300
        } else {
            1
        };
    } else if state.zombie_countdown < 300 {
        // ref: 2556-2559 -- the early return skips the spawn logic entirely
        tick.state = state.clone();
        tick.challenge_state_counter = *challenge_state_counter;
        return tick;
    }

    // ref: 2561
    *challenge_state_counter -= 1;
    if *challenge_state_counter != 0 {
        tick.state = state.clone();
        tick.challenge_state_counter = *challenge_state_counter;
        return tick;
    }

    let phase = (((state.current_wave - 1) * 6) / 12).clamp(0, 5) as usize;
    const DOUBLE_CHANCE: [i32; 6] = [0, 30, 10, 10, 15, 18];
    const TRIPLE_CHANCE: [i32; 6] = [0, 0, 0, 0, 10, 13];
    const PAIL_CHANCE: [i32; 6] = [0, 0, 0, 10, 15, 15];
    const CONE_CHANCE: [i32; 6] = [0, 0, 30, 30, 30, 30];

    let mut zombie_count = 1;
    let mut zombie_type = ZombieType::ZombieNormal;
    // ref: 2571-2572 -- both rolls happen even when unused, so the RNG stream
    // must consume them in this order.
    let num_hit = rng.next_bounded(100) as i32;
    let type_hit = rng.next_bounded(100) as i32;
    let is_final_wave = state.current_wave == state.num_waves;

    if is_final_wave {
        zombie_count = 20;
    } else if num_hit < TRIPLE_CHANCE[phase] {
        zombie_count = 3;
    } else if num_hit < TRIPLE_CHANCE[phase] + DOUBLE_CHANCE[phase] {
        zombie_count = 2;
    }

    if type_hit < PAIL_CHANCE[phase] && zombie_count < 3 {
        zombie_type = ZombieType::ZombiePail;
    } else if type_hit < PAIL_CHANCE[phase] + CONE_CHANCE[phase] {
        zombie_type = ZombieType::ZombieTrafficCone;
    }

    // ref: 2597-2614 -- the usable graves
    let mut grave_picks: Vec<(i32, i32, i32)> = Vec::new();
    for &(grid_x, grid_y) in graves {
        if !blocked_by_gravebuster(grid_x, grid_y) {
            grave_picks.push((grid_x, grid_y, 1));
        }
    }

    let mut max_speed = animate_curve(1, 12, state.current_wave, 1.0, 3.0, true);
    zombie_count = zombie_count.min(grave_picks.len() as i32);

    for _ in 0..zombie_count {
        let Some(index) = weighted_pick_index(&grave_picks, rng) else {
            break;
        };
        let (grid_x, grid_y, _) = grave_picks[index];
        grave_picks[index].2 = 0;

        if is_final_wave {
            // ref: 2624-2628
            zombie_type = if rng.next_bounded(2) == 0 {
                ZombieType::ZombieTrafficCone
            } else {
                ZombieType::ZombiePail
            };
            max_speed = 2.0;
        }

        let vel_x = rand_range_float(0.5, max_speed, rng);
        tick.spawns.push(WhackSpawn {
            zombie_type,
            grid_x,
            grid_y,
            vel_x,
        });
    }

    // ref: 2640-2647
    let counter_min = animate_curve(1, 12, state.current_wave, 100.0, 30.0, false) as i32;
    let counter_max = animate_curve(1, 12, state.current_wave, 200.0, 60.0, false) as i32;
    *challenge_state_counter = rand_range_int(counter_min, counter_max, rng);
    if is_final_wave {
        state.zombie_countdown = 0;
        *challenge_state_counter = 0;
    }

    tick.state = state.clone();
    tick.challenge_state_counter = *challenge_state_counter;
    tick
}

/// ref: UpdateZombieSpawning (2651-2669) - which modes bypass the normal
/// wave spawner.
pub fn update_zombie_spawning_is_custom(board: &Board) -> bool {
    let mode = board.game_mode;
    board.is_whack_a_zombie_level()
        || board.is_final_boss_level()
        || mode == GameMode::GamemodeChallengeIce
        || mode == GameMode::GamemodeChallengeZenGarden
        || mode == GameMode::GamemodeTreeOfWisdom
        || mode == GameMode::GamemodeChallengeZombiquarium
        || board.is_izombie_level()
        || board.is_squirrel_level()
        || board.is_scary_potter_level()
        || last_stand_suppresses_spawning(mode, board.challenge.challenge_state)
}

/// ref: LastStandUpdate's onslaught gate (2668)
pub fn last_stand_suppresses_spawning(mode: GameMode, state: ChallengeState) -> bool {
    mode == GameMode::GamemodeChallengeLastStand
        && state != ChallengeState::StatechallengeLastStandOnslaught
}

/// ref: Challenge::WhackAZombieSpawning (Challenge.cpp:2534-2649) on a live
/// board. The pure `whack_a_zombie_spawning` below carries the same rules for
/// headless tests; this version interleaves the board RNG draws in the C++
/// order (AddZombie and RiseFromGrave draw between the grave pick and the
/// velocity roll) and plants the zombies.
pub fn whack_a_zombie_spawning_on_board(
    board: &mut Board,
    events: &mut Vec<crate::gameplay::GameEvent>,
) {
    // ref: 2536-2537
    if board.base.current_wave == board.base.num_waves && board.base.zombie_countdown == 0 {
        return;
    }

    board.base.zombie_countdown -= 1;
    // ref: 2540-2544 -- top the lawn up to five graves, at least one
    if board.base.zombie_countdown == 100 && board.base.current_wave > 0 {
        let num_graves = 5 - board.get_grave_stones_count();
        crate::level_init::whack_a_zombie_place_graves_on_board(board, num_graves.max(1));
    }
    // ref: 2545-2548
    if board.base.zombie_countdown == 5 {
        crate::gameplay::next_wave_coming(board, events);
    }
    // ref: 2549-2559
    if board.base.zombie_countdown == 0 {
        board.base.zombie_countdown = 2000;
        board.base.zombie_countdown_start = 2000;
        if board.base.current_wave < board.base.num_waves {
            board.base.current_wave += 1;
        }
        board.challenge.challenge_state_counter = if board.base.current_wave == board.base.num_waves
        {
            300
        } else {
            1
        };
    } else if board.base.zombie_countdown < 300 {
        return;
    }

    // ref: 2561
    board.challenge.challenge_state_counter -= 1;
    if board.challenge.challenge_state_counter != 0 {
        return;
    }

    let current_wave = board.base.current_wave;
    let num_waves = board.base.num_waves;
    let phase = (((current_wave - 1) * 6) / 12).clamp(0, 5) as usize;
    const DOUBLE_CHANCE: [i32; 6] = [0, 30, 10, 10, 15, 18];
    const TRIPLE_CHANCE: [i32; 6] = [0, 0, 0, 0, 10, 13];
    const PAIL_CHANCE: [i32; 6] = [0, 0, 0, 10, 15, 15];
    const CONE_CHANCE: [i32; 6] = [0, 0, 30, 30, 30, 30];

    let mut zombie_count = 1i32;
    let mut zombie_type = ZombieType::ZombieNormal;
    // ref: 2571-2572 -- both rolls happen even when unused
    let num_hit = board.rand.next_bounded(100) as i32;
    let type_hit = board.rand.next_bounded(100) as i32;
    let is_final_wave = current_wave == num_waves;
    if is_final_wave {
        zombie_count = 20;
    } else if num_hit < TRIPLE_CHANCE[phase] {
        zombie_count = 3;
    } else if num_hit < TRIPLE_CHANCE[phase] + DOUBLE_CHANCE[phase] {
        zombie_count = 2;
    }
    if type_hit < PAIL_CHANCE[phase] && zombie_count < 3 {
        zombie_type = ZombieType::ZombiePail;
    } else if type_hit < PAIL_CHANCE[phase] + CONE_CHANCE[phase] {
        zombie_type = ZombieType::ZombieTrafficCone;
    }

    // ref: 2597-2614 -- every live gravestone whose top normal plant is not a
    // grave buster, in grid-item slot order
    let mut grave_picks: Vec<(i32, i32, i32)> = Vec::new();
    for n in 0..board.grid_items.max_used_count() {
        let Some(item) = board.grid_items.get_at(n) else {
            continue;
        };
        if !item.dead && item.grid_item_type == crate::enums::GridItemType::GriditemGravestone {
            let top = board
                .plants_on_lawn(item.grid_x, item.grid_y)
                .normal_plant
                .and_then(|index| board.plants.get_at(index as u32))
                .map(|plant| plant.seed_type == SeedType::SeedGravebuster)
                .unwrap_or(false);
            if !top {
                grave_picks.push((item.grid_x, item.grid_y, 1));
            }
        }
    }

    let mut max_speed = animate_curve(1, 12, current_wave, 1.0, 3.0, true);
    zombie_count = zombie_count.min(grave_picks.len() as i32);
    for _ in 0..zombie_count {
        // ref: 2620-2637 -- pick, final-wave Rand(2), AddZombie (draws its own
        // RNG), RiseFromGrave, then the speed roll
        let Some(index) = weighted_pick_index(&grave_picks, &mut board.rand) else {
            break;
        };
        let (grid_x, grid_y, _) = grave_picks[index];
        grave_picks[index].2 = 0;
        if is_final_wave {
            zombie_type = if board.rand.next_bounded(2) == 0 {
                ZombieType::ZombieTrafficCone
            } else {
                ZombieType::ZombiePail
            };
            max_speed = 2.0;
        }
        let Some(zombie_index) = crate::gameplay::add_zombie(board, zombie_type, current_wave)
        else {
            break;
        };
        crate::gameplay::rise_zombie_from_grave(board, zombie_index, grid_x, grid_y);
        let vel_x = rand_range_float(0.5, max_speed, &mut board.rand);
        if let Some(zombie) = board.zombies.get_at_mut(zombie_index as u32) {
            zombie.phase_counter = 50;
            zombie.vel_x = vel_x;
        }
    }

    // ref: 2640-2647
    let counter_min = animate_curve(1, 12, current_wave, 100.0, 30.0, false) as i32;
    let counter_max = animate_curve(1, 12, current_wave, 200.0, 60.0, false) as i32;
    board.challenge.challenge_state_counter =
        rand_range_int(counter_min, counter_max, &mut board.rand);
    if is_final_wave {
        board.base.zombie_countdown = 0;
        board.challenge.challenge_state_counter = 0;
    }
}

/// ref: Challenge::WhackAZombieUpdate (Challenge.cpp:4905-4921) -- the
/// three-step seed-bank lesson: once the player has any sun, the seed bank
/// slides in and the level waits 1500 ticks, then turns the seed packets
/// into the actual lesson and waits 400 more before completing it.
///
/// `SetTutorialState` has no whack-a-zombie arm (Board.cpp:5570-5629), so
/// the state and timer writes are the whole of it -- no advice line, no
/// flashing arrow.
pub fn whack_a_zombie_update(board: &mut Board) {
    use TutorialState::*;
    // ref: 4907-4911
    if board.base.sun_money > 0 && board.base.tutorial_state == TutorialOff {
        board.base.tutorial_state = TutorialWhackAZombieBeforePickSeed;
        board.base.tutorial_timer = 1500;
    }
    // ref: 4912-4916
    if board.base.tutorial_state == TutorialWhackAZombieBeforePickSeed
        && board.base.tutorial_timer == 0
    {
        board.base.tutorial_state = TutorialWhackAZombiePickSeed;
        board.base.tutorial_timer = 400;
    }
    // ref: 4917-4920
    if board.base.tutorial_state == TutorialWhackAZombiePickSeed && board.base.tutorial_timer == 0 {
        board.base.tutorial_state = TutorialWhackAZombieCompleted;
    }
}

/// ref: Challenge::Update (Challenge.cpp:1923-1933) -- the hidden seed bank
/// of a scary-potter / whack-a-zombie level slides down two pixels a tick
/// once the player has any sun coming in. The C++ guard also tests
/// `mSeedBank->mY > IMAGE_SEEDBANK->mWidth`, which can never hold while
/// `mY < 0`, so the sun condition is the whole gate.
pub fn update_challenge_seed_bank(board: &mut Board) {
    if !(board.is_scary_potter_level() || board.is_whack_a_zombie_level()) || board.seed_bank.y >= 0
    {
        return;
    }
    if board.base.sun_money + board.count_sun_being_collected() > 0 {
        board.seed_bank.y += 2;
        if board.seed_bank.y > 0 {
            board.seed_bank.y = 0;
        }
    }
}
// =====================================================================
// Scary Potter (3456-3837)
// =====================================================================

/// ref: ScaryPotType (ConstEnums.h)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScaryPotType {
    Seed,
    Zombie,
    Sun,
}

/// One pot the population step wants created.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScaryPotSpawn {
    pub grid_x: i32,
    pub grid_y: i32,
    pub pot_type: ScaryPotType,
    /// ref: mGridItemState -- question until ScaryPotterChangePotType hints it
    pub state: GridItemState,
    pub zombie_type: ZombieType,
    pub seed_type: SeedType,
    /// ref: SCARYPOT_SUN rolls Rand(3) + 1
    pub sun_count: i32,
}

/// ref: ScaryPotterDontPlaceInCol (3456-3465) - zero the weight of a column.
pub fn scary_potter_dont_place_in_col(col: i32, grid_array: &mut [(i32, i32, i32)]) {
    for entry in grid_array.iter_mut() {
        if entry.0 == col {
            entry.2 = 0;
        }
    }
}

/// ref: ScaryPotterPopulate's grid array (3536-3549) - every cell of the
/// 9x5 board with weight 1.
pub fn scary_potter_grid_array() -> Vec<(i32, i32, i32)> {
    let mut array = Vec::with_capacity(MAX_SCARY_POTS as usize);
    for grid_x in 0..MAX_GRID_SIZE_X as i32 {
        for grid_y in 0..(MAX_GRID_SIZE_Y as i32 - 1) {
            array.push((grid_x, grid_y, 1));
        }
    }
    array
}

/// ref: ScaryPotterPlacePot (3481-3502) - pop count weighted cells.
pub fn scary_potter_place_pot(
    pot_type: ScaryPotType,
    zombie_type: ZombieType,
    seed_type: SeedType,
    count: i32,
    grid_array: &mut [(i32, i32, i32)],
    rng: &mut MTRand,
) -> Vec<ScaryPotSpawn> {
    let mut spawns = Vec::new();
    let mut remaining = count;
    while remaining > 0 {
        let Some(index) = weighted_pick_index(grid_array, rng) else {
            break;
        };
        let (grid_x, grid_y, _) = grid_array[index];
        grid_array[index].2 = 0;
        // ref: 3496-3499 -- the sun pots roll 1..3 suns
        let sun_count = if pot_type == ScaryPotType::Sun {
            rng.next_bounded(3) as i32 + 1
        } else {
            0
        };
        spawns.push(ScaryPotSpawn {
            grid_x,
            grid_y,
            pot_type,
            state: GridItemState::GriditemStateScaryPotQuestion,
            zombie_type,
            seed_type,
            sun_count,
        });
        remaining -= 1;
    }
    spawns
}

/// ref: ScaryPotterChangePotType (3504-3532) - convert up to count of the
/// matching pots, picked without replacement. Returns the indices to convert.
pub fn scary_potter_change_pot_type(
    pot_state: GridItemState,
    count: i32,
    pots: &[(ScaryPotType, ZombieType)],
    rng: &mut MTRand,
) -> Vec<usize> {
    let mut candidates: Vec<(i32, i32, i32)> = Vec::new();
    for (index, (pot_type, zombie_type)) in pots.iter().enumerate() {
        let matches = match pot_state {
            GridItemState::GriditemStateScaryPotLeaf => *pot_type == ScaryPotType::Seed,
            GridItemState::GriditemStateScaryPotZombie => {
                *zombie_type == ZombieType::ZombieGargantuar
            }
            _ => false,
        };
        if matches {
            candidates.push((index as i32, 0, 1));
        }
    }

    let total = count.min(candidates.len() as i32);
    let mut converted = Vec::new();
    for _ in 0..total {
        let Some(pick) = weighted_pick_index(&candidates, rng) else {
            break;
        };
        converted.push(candidates[pick].0 as usize);
        candidates[pick].2 = 0;
    }
    converted
}

/// ref: ScaryPotterCountSunInPot (3868-3871)
pub fn scary_potter_count_sun_in_pot(sun_count: i32) -> i32 {
    sun_count
}

/// ref: ScaryPotterIsCompleted (3765-3778) - no live pots left and no enemy
/// zombies on screen.
pub fn scary_potter_is_completed(live_pots: usize, enemies_on_screen: bool) -> bool {
    if live_pots > 0 {
        return false;
    }
    !enemies_on_screen
}

/// ref: PuzzleIsAwardStage (3830-3837)
pub fn puzzle_is_award_stage(mode: GameMode, survival_stage: i32, adventure_mode: bool) -> bool {
    if adventure_mode {
        return false;
    }
    let goal = if mode == GameMode::GamemodePuzzleIZombieEndless {
        3
    } else if mode == GameMode::GamemodeScaryPotterEndless {
        10
    } else {
        1
    };
    survival_stage % goal == 0
}

/// ref: the coin types PuzzlePhaseComplete can pick (Coin.h)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PuzzleCoin {
    AwardPresent,
    AwardChocolate,
    AwardMoneyBag,
    AwardBagDiamond,
}

/// ref: PuzzlePhaseComplete's coin roll (3839-3866)
pub fn puzzle_phase_complete_coin(
    can_drop_potted_plant: bool,
    can_drop_chocolate: bool,
    rng: &mut MTRand,
) -> PuzzleCoin {
    let hit = rng.next_bounded(100) as i32;
    if hit < 15 {
        if can_drop_potted_plant {
            PuzzleCoin::AwardPresent
        } else {
            PuzzleCoin::AwardMoneyBag
        }
    } else if hit < 30 {
        if can_drop_chocolate {
            PuzzleCoin::AwardChocolate
        } else {
            PuzzleCoin::AwardMoneyBag
        }
    } else {
        PuzzleCoin::AwardBagDiamond
    }
}

/// ref: IZombieSeedTypeToZombieType (4001-4024) - the I-Zombie packet roster.
pub fn izombie_seed_type_to_zombie_type(seed_type: SeedType) -> Option<ZombieType> {
    use SeedType as S;
    use ZombieType as Z;
    Some(match seed_type {
        S::SeedZombieNormal => Z::ZombieNormal,
        S::SeedZombieTrafficCone => Z::ZombieTrafficCone,
        S::SeedZombiePolevaulter => Z::ZombiePolevaulter,
        S::SeedZombiePail => Z::ZombiePail,
        S::SeedZombieLadder => Z::ZombieLadder,
        S::SeedZombieDigger => Z::ZombieDigger,
        S::SeedZombieBungee => Z::ZombieBungee,
        S::SeedZombieFootball => Z::ZombieFootball,
        S::SeedZombieBalloon => Z::ZombieBalloon,
        S::SeedZombieScreenDoor => Z::ZombieDoor,
        S::SeedZomboni => Z::ZombieZamboni,
        S::SeedZombiePogo => Z::ZombiePogo,
        S::SeedZombieDancer => Z::ZombieDancer,
        S::SeedZombieGargantuar => Z::ZombieGargantuar,
        S::SeedZombieImp => Z::ZombieImp,
        _ => return None,
    })
}

// =====================================================================
// Last Stand (4855-4903)
// =====================================================================

/// ref: LastStandUpdate (4855-4877)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LastStandUpdate {
    /// ref: 4859-4872 -- show the store button with this label and rect
    pub show_button: Option<LastStandButton>,
    /// ref: 4875-4876 -- the onslaught counter increments
    pub counter_incremented: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LastStandButton {
    /// ref: START_ONSLAUGHT for stage 0, CONTINUE_ONSLAUGHT afterwards
    pub label: &'static str,
    /// ref: Resize(300,559,210,46) / Resize(270,559,257,46)
    pub rect: (i32, i32, i32, i32),
}

/// ref: LastStandUpdate (4855-4877)
pub fn last_stand_update(
    next_survival_stage_counter: i32,
    state: ChallengeState,
    survival_stage: i32,
    store_button_hidden: bool,
    playing: bool,
) -> LastStandUpdate {
    let mut update = LastStandUpdate {
        show_button: None,
        counter_incremented: false,
    };

    if next_survival_stage_counter == 0
        && state == ChallengeState::StatechallengeNormal
        && store_button_hidden
    {
        update.show_button = Some(if survival_stage == 0 {
            LastStandButton {
                label: "START_ONSLAUGHT",
                rect: (300, 559, 210, 46),
            }
        } else {
            LastStandButton {
                label: "CONTINUE_ONSLAUGHT",
                rect: (270, 559, 257, 46),
            }
        });
    }

    if state == ChallengeState::StatechallengeLastStandOnslaught && playing {
        update.counter_incremented = true;
    }

    update
}

/// ref: LastStandCompletedStage (4879-4894) - the plant countdown clamp.
pub fn last_stand_completed_stage(
    plant_state: crate::plant::PlantState,
    state_countdown: i32,
) -> Option<i32> {
    use crate::plant::PlantState as P;
    if matches!(
        plant_state,
        P::ChomperDigesting | P::CobcannonArming | P::MagnetshroomSucking | P::MagnetshroomCharging
    ) {
        Some(state_countdown.min(200))
    } else {
        None
    }
}
/// One pot line in the population spec: (pot type, zombie, seed, count).
type PotLine = (ScaryPotType, ZombieType, SeedType, i32);

/// ref: ScaryPotterPopulate (3534-3755) - the full pot layout for a mode.
///
/// The C++ is one long switch of `ScaryPotterDontPlaceInCol` +
/// `ScaryPotterPlacePot` calls; the same data is expressed here as
/// (blocked columns, pot lines) so the ordering that matters - which cells
/// are excluded before the weighted picks - is preserved exactly.
pub fn scary_potter_populate(
    board: &Board,
    survival_stage: i32,
    rng: &mut MTRand,
) -> Vec<ScaryPotSpawn> {
    use ScaryPotType::*;
    use SeedType as S;
    use ZombieType as Z;

    let mut blocked: Vec<i32> = Vec::new();
    let mut pot_lines: Vec<PotLine> = Vec::new();

    if board.is_adventure_mode() && board.level() == 35 {
        // ref: 3551-3596 -- the three adventure stages
        match survival_stage {
            0 => {
                blocked.extend(0..=5);
                pot_lines = vec![
                    (Seed, Z::ZombieInvalid, S::SeedPeashooter, 5),
                    (Seed, Z::ZombieInvalid, S::SeedSquash, 5),
                    (Zombie, Z::ZombieNormal, S::SeedNone, 4),
                    (Zombie, Z::ZombiePail, S::SeedNone, 1),
                ];
            }
            1 => {
                blocked.extend(0..=4);
                pot_lines = vec![
                    (Seed, Z::ZombieInvalid, S::SeedPeashooter, 4),
                    (Seed, Z::ZombieInvalid, S::SeedSnowpea, 5),
                    (Seed, Z::ZombieInvalid, S::SeedSquash, 4),
                    (Zombie, Z::ZombieNormal, S::SeedNone, 5),
                    (Zombie, Z::ZombiePail, S::SeedNone, 1),
                    (Zombie, Z::ZombieFootball, S::SeedNone, 1),
                ];
            }
            2 => {
                blocked.extend(0..=3);
                pot_lines = vec![
                    (Seed, Z::ZombieInvalid, S::SeedPeashooter, 5),
                    (Seed, Z::ZombieInvalid, S::SeedSnowpea, 5),
                    (Seed, Z::ZombieInvalid, S::SeedHypnoshroom, 5),
                    (Zombie, Z::ZombieNormal, S::SeedNone, 6),
                    (Zombie, Z::ZombiePail, S::SeedNone, 2),
                    (Zombie, Z::ZombieDancer, S::SeedNone, 1),
                    (Zombie, Z::ZombieJackInTheBox, S::SeedNone, 1),
                ];
            }
            _ => {}
        }
    } else {
        // ref: 3599-3751 -- the puzzle-mode layouts
        match board.game_mode {
            GameMode::GamemodeScaryPotter1 => {
                blocked.extend(0..=3);
                pot_lines = vec![
                    (Seed, Z::ZombieInvalid, S::SeedPeashooter, 5),
                    (Seed, Z::ZombieInvalid, S::SeedSnowpea, 5),
                    (Seed, Z::ZombieInvalid, S::SeedSquash, 5),
                    (Zombie, Z::ZombieNormal, S::SeedNone, 6),
                    (Zombie, Z::ZombiePail, S::SeedNone, 3),
                    (Zombie, Z::ZombieJackInTheBox, S::SeedNone, 1),
                ];
            }
            GameMode::GamemodeScaryPotter2 => {
                blocked.extend([0, 1, 2, 8]);
                pot_lines = vec![
                    (Seed, Z::ZombieInvalid, S::SeedLeftpeater, 7),
                    (Seed, Z::ZombieInvalid, S::SeedSnowpea, 3),
                    (Seed, Z::ZombieInvalid, S::SeedWallnut, 3),
                    (Seed, Z::ZombieInvalid, S::SeedPotatomine, 2),
                    (Zombie, Z::ZombieNormal, S::SeedNone, 6),
                    (Zombie, Z::ZombiePail, S::SeedNone, 3),
                    (Zombie, Z::ZombieJackInTheBox, S::SeedNone, 1),
                ];
            }
            GameMode::GamemodeScaryPotter3 => {
                blocked.extend(0..=2);
                pot_lines = vec![
                    (Seed, Z::ZombieInvalid, S::SeedLeftpeater, 6),
                    (Seed, Z::ZombieInvalid, S::SeedSnowpea, 4),
                    (Seed, Z::ZombieInvalid, S::SeedSquash, 2),
                    (Seed, Z::ZombieInvalid, S::SeedHypnoshroom, 3),
                    (Seed, Z::ZombieInvalid, S::SeedWallnut, 3),
                    (Zombie, Z::ZombieNormal, S::SeedNone, 8),
                    (Zombie, Z::ZombiePail, S::SeedNone, 2),
                    (Zombie, Z::ZombieDancer, S::SeedNone, 1),
                    (Zombie, Z::ZombieJackInTheBox, S::SeedNone, 1),
                ];
            }
            GameMode::GamemodeScaryPotter4 => {
                blocked.extend(0..=1);
                pot_lines = vec![
                    (Seed, Z::ZombieInvalid, S::SeedPuffshroom, 11),
                    (Seed, Z::ZombieInvalid, S::SeedHypnoshroom, 4),
                    (Seed, Z::ZombieInvalid, S::SeedLeftpeater, 4),
                    (Zombie, Z::ZombieJackInTheBox, S::SeedNone, 8),
                    (Zombie, Z::ZombieNormal, S::SeedNone, 7),
                    (Zombie, Z::ZombieFootball, S::SeedNone, 1),
                ];
            }
            GameMode::GamemodeScaryPotter5 => {
                blocked.extend(0..=1);
                pot_lines = vec![
                    (Seed, Z::ZombieInvalid, S::SeedLeftpeater, 6),
                    (Seed, Z::ZombieInvalid, S::SeedPumpkinshell, 3),
                    (Seed, Z::ZombieInvalid, S::SeedSquash, 4),
                    (Seed, Z::ZombieInvalid, S::SeedHypnoshroom, 2),
                    (Seed, Z::ZombieInvalid, S::SeedSnowpea, 2),
                    (Seed, Z::ZombieInvalid, S::SeedMagnetshroom, 3),
                    (Zombie, Z::ZombieNormal, S::SeedNone, 6),
                    (Zombie, Z::ZombiePail, S::SeedNone, 5),
                    (Zombie, Z::ZombieJackInTheBox, S::SeedNone, 1),
                    (Zombie, Z::ZombieFootball, S::SeedNone, 3),
                ];
            }
            GameMode::GamemodeScaryPotter6 => {
                blocked.extend(0..=1);
                pot_lines = vec![
                    (Seed, Z::ZombieInvalid, S::SeedLeftpeater, 7),
                    (Seed, Z::ZombieInvalid, S::SeedSquash, 2),
                    (Seed, Z::ZombieInvalid, S::SeedTallnut, 5),
                    (Seed, Z::ZombieInvalid, S::SeedThreepeater, 2),
                    (Seed, Z::ZombieInvalid, S::SeedTorchwood, 4),
                    (Zombie, Z::ZombieNormal, S::SeedNone, 7),
                    (Zombie, Z::ZombiePolevaulter, S::SeedNone, 5),
                    (Zombie, Z::ZombieFootball, S::SeedNone, 2),
                    (Zombie, Z::ZombieJackInTheBox, S::SeedNone, 1),
                ];
            }
            GameMode::GamemodeScaryPotter7 => {
                blocked.extend(0..=2);
                pot_lines = vec![
                    (Seed, Z::ZombieInvalid, S::SeedSpikeweed, 13),
                    (Seed, Z::ZombieInvalid, S::SeedWallnut, 3),
                    (Seed, Z::ZombieInvalid, S::SeedSquash, 3),
                    (Zombie, Z::ZombieNormal, S::SeedNone, 10),
                    (Zombie, Z::ZombiePail, S::SeedNone, 1),
                ];
            }
            GameMode::GamemodeScaryPotter8 => {
                blocked.extend(0..=1);
                pot_lines = vec![
                    (Seed, Z::ZombieInvalid, S::SeedPuffshroom, 7),
                    (Seed, Z::ZombieInvalid, S::SeedTallnut, 3),
                    (Seed, Z::ZombieInvalid, S::SeedSquash, 5),
                    (Seed, Z::ZombieInvalid, S::SeedLeftpeater, 4),
                    (Zombie, Z::ZombieJackInTheBox, S::SeedNone, 8),
                    (Zombie, Z::ZombieNormal, S::SeedNone, 4),
                    (Zombie, Z::ZombiePogo, S::SeedNone, 4),
                ];
            }
            GameMode::GamemodeScaryPotter9 => {
                blocked.extend(0..=1);
                pot_lines = vec![
                    (Seed, Z::ZombieInvalid, S::SeedLeftpeater, 6),
                    (Seed, Z::ZombieInvalid, S::SeedSnowpea, 2),
                    (Seed, Z::ZombieInvalid, S::SeedPeashooter, 2),
                    (Seed, Z::ZombieInvalid, S::SeedThreepeater, 2),
                    (Seed, Z::ZombieInvalid, S::SeedSquash, 5),
                    (Seed, Z::ZombieInvalid, S::SeedPotatomine, 1),
                    (Seed, Z::ZombieInvalid, S::SeedWallnut, 1),
                    (Seed, Z::ZombieInvalid, S::SeedPlantern, 1),
                    (Zombie, Z::ZombieNormal, S::SeedNone, 8),
                    (Zombie, Z::ZombiePail, S::SeedNone, 5),
                    (Zombie, Z::ZombieJackInTheBox, S::SeedNone, 1),
                    (Zombie, Z::ZombieGargantuar, S::SeedNone, 1),
                ];
            }
            GameMode::GamemodeScaryPotterEndless => {
                // ref: 3725 -- the extra gargantuars scale with the stage
                let extra = (survival_stage / 10).clamp(0, 8);
                blocked.extend(0..=1);
                pot_lines = vec![
                    (Seed, Z::ZombieInvalid, S::SeedLeftpeater, 6),
                    (Seed, Z::ZombieInvalid, S::SeedSnowpea, 2),
                    (Seed, Z::ZombieInvalid, S::SeedPeashooter, 1),
                    (Seed, Z::ZombieInvalid, S::SeedThreepeater, 2),
                    (Seed, Z::ZombieInvalid, S::SeedSquash, 5),
                    (Seed, Z::ZombieInvalid, S::SeedPotatomine, 1),
                    (Seed, Z::ZombieInvalid, S::SeedWallnut, 1),
                    (Seed, Z::ZombieInvalid, S::SeedPlantern, 1),
                    (Sun, Z::ZombieInvalid, S::SeedNone, 1),
                    (Zombie, Z::ZombieNormal, S::SeedNone, 8 - extra),
                    (Zombie, Z::ZombiePail, S::SeedNone, 5),
                    (Zombie, Z::ZombieJackInTheBox, S::SeedNone, 1),
                    (Zombie, Z::ZombieGargantuar, S::SeedNone, 1 + extra),
                ];
            }
            _ => {}
        }
    }

    let mut grid = scary_potter_grid_array();
    for col in blocked {
        scary_potter_dont_place_in_col(col, &mut grid);
    }

    let mut spawns: Vec<ScaryPotSpawn> = Vec::new();
    for (pot_type, zombie_type, seed_type, count) in pot_lines {
        if count <= 0 {
            continue;
        }
        let placed =
            scary_potter_place_pot(pot_type, zombie_type, seed_type, count, &mut grid, rng);
        spawns.extend(placed);
    }

    // ref: 3579-3741 -- the leaf hints ScaryPotterChangePotType places after
    // the layout is built (adventure stage 1 hides 2, stage 2 hides 3; the
    // puzzle modes hide 2).
    let leaf_count = if board.is_adventure_mode() && board.level() == 35 {
        match survival_stage {
            0 => 0,
            1 => 2,
            _ => 3,
        }
    } else if board.is_scary_potter_level() {
        2
    } else {
        0
    };
    if leaf_count > 0 {
        let pots: Vec<(ScaryPotType, ZombieType)> = spawns
            .iter()
            .map(|spawn| (spawn.pot_type, spawn.zombie_type))
            .collect();
        for index in scary_potter_change_pot_type(
            GridItemState::GriditemStateScaryPotLeaf,
            leaf_count,
            &pots,
            rng,
        ) {
            if let Some(spawn) = spawns.get_mut(index) {
                spawn.state = GridItemState::GriditemStateScaryPotLeaf;
            }
        }
    }
    spawns
}

/// ref: ScaryPotterCountPots (3815-3828)
pub fn scary_potter_count_pots(board: &Board) -> usize {
    board
        .grid_items
        .iter()
        .filter(|(_, item)| {
            !item.dead && item.grid_item_type == crate::enums::GridItemType::GriditemScaryPot
        })
        .count()
}

/// ref: ScaryPotterPopulate (3534-3755) -- create the GridItems on a live
/// board and update `mScaryPotterPots`.
pub fn scary_potter_populate_board(board: &mut Board) {
    let survival_stage = board.challenge.survival_stage;
    let mut rng = board.rand.clone();
    let spawns = scary_potter_populate(board, survival_stage, &mut rng);
    board.rand = rng;
    for spawn in spawns {
        let mut item = crate::grid_item::GridItem::default();
        item.grid_item_type = crate::enums::GridItemType::GriditemScaryPot;
        item.grid_item_state = spawn.state;
        item.grid_x = spawn.grid_x;
        item.grid_y = spawn.grid_y;
        item.render_order = Board::make_render_order(
            crate::enums::RenderLayer::RenderLayerPlant,
            spawn.grid_y,
            0,
        );
        item.zombie_type = if spawn.zombie_type == ZombieType::ZombieInvalid {
            None
        } else {
            Some(spawn.zombie_type)
        };
        item.seed_type = if spawn.seed_type == SeedType::SeedNone {
            None
        } else {
            Some(spawn.seed_type)
        };
        item.scary_pot_type = match spawn.pot_type {
            ScaryPotType::Seed => crate::enums::ScaryPotType::ScarypotSeed,
            ScaryPotType::Zombie => crate::enums::ScaryPotType::ScarypotZombie,
            ScaryPotType::Sun => crate::enums::ScaryPotType::ScarypotSun,
        };
        item.sun_count = spawn.sun_count;
        let _ = board.add_grid_item(item);
    }
    board.challenge.scary_potter_pots = scary_potter_count_pots(board) as i32;
}

/// ref: ScaryPotterStart (3757-3763) -- the adventure tutorial advice.
pub fn scary_potter_start(board: &mut Board) -> Vec<crate::gameplay::TutorialEffect> {
    if !board.is_adventure_mode() {
        return Vec::new();
    }
    crate::gameplay::display_advice(
        board,
        "[ADVICE_USE_SHOVEL_ON_POTS]",
        crate::enums::MessageStyle::MessageStyleHintStay,
        crate::enums::AdviceType::AdviceUseShovelOnPots,
    )
    .into_iter()
    .collect()
}

/// ref: Board::MouseHitTest's scary-pot branch (Board.cpp:4226-4240).
///
/// Only a normal cursor can hit a pot; while the hammer is swinging, while
/// the board fades or while the player holds a seed/tool the pot stays out of
/// reach, exactly like the C++ hit test.
pub fn scary_potter_hit_test(
    board: &Board,
    x: i32,
    y: i32,
) -> Option<crate::data_array::DataArrayId> {
    if !board.is_scary_potter_level()
        || board.challenge.challenge_state
            == ChallengeState::StatechallengeScaryPotterMalleting
        || board.base.paused
        || board.base.board_fade_out_counter >= 0
    {
        return None;
    }
    if board.cursor_plant.is_some()
        || board.cursor_tool.is_some()
        || board.cursor_cobcannon.is_some()
    {
        return None;
    }
    let grid_x = board.pixel_to_grid_x(x);
    let grid_y = board.pixel_to_grid_y(x, y);
    if grid_x < 0 || grid_y < 0 {
        return None;
    }
    board.get_scary_pot_at(grid_x, grid_y)
}

/// ref: Challenge::ScaryPotterMalletPot (3802-3813) -- remember the pot and
/// start the hammer swing (the shell adds the REANIM_HAMMER at that square).
pub fn scary_potter_mallet_pot(
    board: &mut Board,
    pot_id: crate::data_array::DataArrayId,
) -> bool {
    let Some(pot) = board.grid_items.get_at(pot_id.index()) else {
        return false;
    };
    if pot.dead || pot.grid_item_type != crate::enums::GridItemType::GriditemScaryPot {
        return false;
    }
    board.challenge.challenge_grid_x = pot.grid_x;
    board.challenge.challenge_grid_y = pot.grid_y;
    board.challenge.challenge_state = ChallengeState::StatechallengeScaryPotterMalleting;
    board.pending_sounds.push("FOLEY_SWING");
    true
}

/// ref: Challenge::ScaryPotterUpdate (3780-3800) -- the hammer reanimation
/// has played through its first loop, so the pot it hit opens now.
pub fn scary_potter_update(
    board: &mut Board,
    mallet_loop_count: i32,
) -> Vec<crate::gameplay::TutorialEffect> {
    let mut effects = Vec::new();
    if board.challenge.challenge_state != ChallengeState::StatechallengeScaryPotterMalleting
        || mallet_loop_count <= 0
    {
        return effects;
    }
    let grid_x = board.challenge.challenge_grid_x;
    let grid_y = board.challenge.challenge_grid_y;
    if let Some(pot_id) = board.get_scary_pot_at(grid_x, grid_y) {
        effects.extend(scary_potter_open_pot(board, pot_id));
    }
    board.challenge.challenge_grid_x = 0;
    board.challenge.challenge_grid_y = 0;
    board.challenge.challenge_state = ChallengeState::StatechallengeNormal;
    effects
}

/// ref: Challenge::ScaryPotterOpenPot (3873-3924) -- reveal the payload, die
/// the pot, switch the hint and check whether the stage is cleared.
pub fn scary_potter_open_pot(
    board: &mut Board,
    pot_id: crate::data_array::DataArrayId,
) -> Vec<crate::gameplay::TutorialEffect> {
    let mut effects = Vec::new();
    let Some(pot) = board.grid_items.get_at(pot_id.index()).cloned() else {
        return effects;
    };
    if pot.dead || pot.grid_item_type != crate::enums::GridItemType::GriditemScaryPot {
        return effects;
    }
    let x = board.grid_to_pixel_x(pot.grid_x);
    let y = board.grid_to_pixel_y(pot.grid_x, pot.grid_y);
    match pot.scary_pot_type {
        crate::enums::ScaryPotType::ScarypotSeed => {
            if let Some(coin_id) = board.add_coin_at(
                x + 20,
                y,
                crate::enums::CoinType::CoinUsableSeedPacket,
                crate::enums::CoinMotion::CoinMotionFromPlant,
            ) {
                if let Some(coin) = board.coins.get_at_mut(coin_id.index()) {
                    coin.usable_seed_type = pot.seed_type.unwrap_or(SeedType::SeedNone);
                }
            }
        }
        crate::enums::ScaryPotType::ScarypotZombie => {
            if let Some(zombie_type) = pot.zombie_type {
                if let Some(index) =
                    crate::gameplay::add_zombie_in_row(board, zombie_type, pot.grid_y, 0)
                {
                    if let Some(slot) = board.zombies.get_at_mut(index as u32) {
                        slot.pos_x = x as f32;
                    }
                }
            }
        }
        crate::enums::ScaryPotType::ScarypotSun => {
            for i in 0..pot.sun_count {
                board.add_coin_at(
                    x + 15 * i,
                    y,
                    crate::enums::CoinType::CoinSun,
                    crate::enums::CoinMotion::CoinMotionFromPlant,
                );
            }
        }
        crate::enums::ScaryPotType::ScarypotNone => {}
    }
    if let Some(slot) = board.grid_items.get_at_mut(pot_id.index()) {
        slot.dead = true;
    }
    if board.base.help_index == crate::enums::AdviceType::AdviceUseShovelOnPots {
        effects.extend(crate::gameplay::display_advice(
            board,
            "[ADVICE_DESTROY_POTS_TO_FINISH_LEVEL]",
            crate::enums::MessageStyle::MessageStyleHintFast,
            crate::enums::AdviceType::AdviceDestoryPotsToFinisihLevel,
        ));
    }
    if scary_potter_is_completed_on_board(board) {
        if board.is_scary_potter_level() && !board.is_final_scary_potter_stage() {
            puzzle_phase_complete(board, pot.grid_x, pot.grid_y);
        } else {
            spawn_level_award(board, pot.grid_x, pot.grid_y);
        }
    }
    board.pending_sounds.push("SOUND_BONK");
    board.pending_sounds.push("FOLEY_VASE_BREAKING");
    let effect = match pot.grid_item_state {
        GridItemState::GriditemStateScaryPotLeaf => {
            crate::enums::ParticleEffect::ParticleVaseShatterLeaf
        }
        GridItemState::GriditemStateScaryPotZombie => {
            crate::enums::ParticleEffect::ParticleVaseShatterZombie
        }
        _ => crate::enums::ParticleEffect::ParticleVaseShatter,
    };
    board.add_particle(
        effect,
        (x + 20) as f32,
        y as f32,
        Board::make_render_order(crate::enums::RenderLayer::RenderLayerGround, 0, 0),
    );
    effects
}

/// ref: ScaryPotterIsCompleted (3765-3778)
pub fn scary_potter_is_completed_on_board(board: &Board) -> bool {
    scary_potter_is_completed(
        scary_potter_count_pots(board),
        crate::level_end::are_enemy_zombies_on_screen(board),
    )
}

/// ref: Challenge::PuzzlePhaseComplete (3839-3866)
pub fn puzzle_phase_complete(board: &mut Board, grid_x: i32, grid_y: i32) {
    if puzzle_is_award_stage(
        board.game_mode,
        board.challenge.survival_stage,
        board.is_adventure_mode(),
    ) {
        let roll = puzzle_phase_complete_coin(false, false, &mut board.rand);
        let coin_type = match roll {
            PuzzleCoin::AwardPresent => crate::enums::CoinType::CoinAwardPresent,
            PuzzleCoin::AwardChocolate => crate::enums::CoinType::CoinAwardChocolate,
            PuzzleCoin::AwardMoneyBag => crate::enums::CoinType::CoinAwardMoneyBag,
            PuzzleCoin::AwardBagDiamond => crate::enums::CoinType::CoinAwardBagDiamond,
        };
        let x = board.grid_to_pixel_x(grid_x) + 40;
        let y = board.grid_to_pixel_y(grid_x, grid_y) + 40;
        board.add_coin_at(
            x,
            y,
            coin_type,
            crate::enums::CoinMotion::CoinMotionCoin,
        );
    } else {
        let events = crate::level_end::fade_out_level(board, board.finished_adventure);
        board.pending_level_end_events.extend(events);
    }
}

/// ref: Challenge::PuzzleNextStageClear (3942-3999)
pub fn puzzle_next_stage_clear(board: &mut Board) -> Vec<crate::level_end::LevelEndEvent> {
    let mut events = Vec::new();
    board.pending_sounds.push("SOUND_HUGE_WAVE");
    board.base.next_survival_stage_counter = 0;
    board.base.progress_meter_width = 0;
    let finished = board.finished_adventure;
    for index in 0..board.zombies.max_used_count() {
        let on_board = board
            .zombies
            .get_at(index)
            .is_some_and(|z| !z.dead && z.is_on_board());
        if on_board {
            crate::level_end::die_no_loot(board, index as usize, finished);
        }
    }
    for index in 0..board.plants.max_used_count() {
        let Some(mut plant) = board.plants.get_at(index).cloned() else {
            continue;
        };
        if plant.dead {
            continue;
        }
        plant.die(board);
        if let Some(slot) = board.plants.get_at_mut(index) {
            *slot = plant;
        }
    }
    board.refresh_seed_packet_from_cursor();
    for index in 0..board.coins.max_used_count() {
        let Some(coin) = board.coins.get_at(index) else {
            continue;
        };
        if coin.dead {
            continue;
        }
        if coin.coin_type == crate::enums::CoinType::CoinUsableSeedPacket {
            if let Some(slot) = board.coins.get_at_mut(index) {
                slot.dead = true;
            }
        } else if !coin.is_being_collected {
            if let Some(slot) = board.coins.get_at_mut(index) {
                slot.is_being_collected = true;
                slot.collect_x = slot.pos_x;
                slot.collect_y = slot.pos_y;
            }
        }
    }
    for index in 0..board.grid_items.max_used_count() {
        let live = board
            .grid_items
            .get_at(index)
            .is_some_and(|item| !item.dead);
        if live {
            if let Some(slot) = board.grid_items.get_at_mut(index) {
                slot.dead = true;
            }
        }
    }
    board.challenge.survival_stage += 1;
    board.base.help_index = crate::enums::AdviceType::AdviceNone;
    board.base.level_award_spawned = false;
    board.add_particle(
        crate::enums::ParticleEffect::ParticleScreenFlash,
        (crate::constants::BOARD_WIDTH / 2) as f32,
        (crate::constants::BOARD_HEIGHT / 2) as f32,
        Board::make_render_order(crate::enums::RenderLayer::RenderLayerTop, 0, 0),
    );
    events.push(crate::level_end::LevelEndEvent::ClearAdvice);
    events
}

/// ref: Challenge::SpawnLevelAward (2002-2035)
pub fn spawn_level_award(board: &mut Board, grid_x: i32, grid_y: i32) {
    if crate::level_end::has_level_award_dropped(board) {
        return;
    }
    let x = board.grid_to_pixel_x(grid_x) + 40;
    let y = board.grid_to_pixel_y(grid_x, grid_y) + 40;
    let coin_type = if board.is_first_time_adventure_mode(board.finished_adventure) {
        crate::enums::CoinType::CoinFinalSeedPacket
    } else if board.is_adventure_mode() {
        crate::enums::CoinType::CoinAwardMoneyBag
    } else {
        crate::enums::CoinType::CoinTrophy
    };
    board.base.level_award_spawned = true;
    board.pending_sounds.push("FOLEY_SPAWN_SUN");
    board.add_coin_at(
        x,
        y,
        coin_type,
        crate::enums::CoinMotion::CoinMotionCoin,
    );
    board.add_particle(
        crate::enums::ParticleEffect::ParticleScreenFlash,
        (crate::constants::BOARD_WIDTH / 2) as f32,
        (crate::constants::BOARD_HEIGHT / 2) as f32,
        Board::make_render_order(crate::enums::RenderLayer::RenderLayerTop, 0, 0),
    );
    if board.game_mode != crate::enums::GameMode::GamemodeChallengeZombiquarium
        && !board.is_izombie_level()
    {
        for index in 0..board.zombies.max_used_count() {
            let hit = board
                .zombies
                .get_at(index)
                .is_some_and(|z| !z.dead && !z.is_dead_or_dying());
            if hit {
                board.damage_zombie(index as usize, 1800, 0);
            }
        }
    }
}

/// ref: Challenge::ScaryPotterJackExplode (3926-3940) -- the jack-in-the-box
/// blast opens every pot in the 3x3 block around its centre.
pub fn scary_potter_jack_explode(board: &mut Board, pos_x: i32, pos_y: i32) {
    let grid_x = board.pixel_to_grid_x(pos_x);
    let grid_y = board.pixel_to_grid_y(pos_x, pos_y);
    let targets: Vec<crate::data_array::DataArrayId> = board
        .grid_items
        .iter()
        .filter(|(_, item)| {
            !item.dead
                && item.grid_item_type == crate::enums::GridItemType::GriditemScaryPot
                && (item.grid_x - grid_x).abs() <= 1
                && (item.grid_y - grid_y).abs() <= 1
        })
        .map(|(id, _)| id)
        .collect();
    let mut effects = Vec::new();
    for id in targets {
        let live = board
            .grid_items
            .get_at(id.index())
            .is_some_and(|item| !item.dead);
        if live {
            effects.extend(scary_potter_open_pot(board, id));
        }
    }
    board.pending_tutorial_effects.extend(effects);
}

/// ref: Board::IsScaryPotterDaveTalking (Board.cpp:7368-7371)
pub fn is_scary_potter_dave_talking(board: &Board, dave_on_screen: bool) -> bool {
    board.is_scary_potter_level()
        && board.base.next_survival_stage_counter > 0
        && dave_on_screen
}

/// ref: Challenge::UpdateStormyNight (Challenge.cpp:1710-1760) -- the lightning
/// state machine shared by adventure 4-10 (level 40) and the Stormy Night
/// challenge. `scene` is `mApp->mGameScene`: the loss screen freezes on
/// FLASH_3, the rollout outside the playing scenes returns to NORMAL, and in
/// play the next flash window is rolled (longer while a Yeti is on the lawn).
pub fn update_stormy_night(board: &mut Board, scene: GameScenes) {
    if board.base.paused {
        if board.challenge.challenge_state_counter == 1 {
            return;
        }
        if board.challenge.challenge_state_counter == 150
            && board.challenge.challenge_state == ChallengeState::StatechallengeStormFlash1
        {
            board.challenge.challenge_state_counter = 1;
            return;
        }
    }

    // ref: 1724-1731 -- the countdown; thunder fires at the attack (300) and
    // the tail (150) of the flash states.
    board.challenge.challenge_state_counter -= 1;
    let counter = board.challenge.challenge_state_counter;
    let state = board.challenge.challenge_state;
    if (counter == 300
        && matches!(
            state,
            ChallengeState::StatechallengeStormFlash1
                | ChallengeState::StatechallengeStormFlash2
        ))
        || (counter == 150
            && matches!(
                state,
                ChallengeState::StatechallengeStormFlash1
                    | ChallengeState::StatechallengeStormFlash3
            ))
    {
        board.pending_sounds.push("FOLEY_THUNDER");
    }
    if counter > 0 {
        return;
    }

    if scene == GameScenes::SceneZombiesWon {
        // ref: 1733-1737 -- the lost screen keeps flashing
        board.challenge.challenge_state_counter =
            STORM_FLASH_TIME + rand_range_int(-50, 50, &mut board.rand);
        board.challenge.challenge_state = ChallengeState::StatechallengeStormFlash3;
        return;
    }
    if scene != GameScenes::ScenePlaying {
        // ref: 1739-1743 -- the intro (and every other scene) rolls out
        board.challenge.challenge_state = ChallengeState::StatechallengeNormal;
        board.challenge.challenge_state_counter = 0;
        return;
    }

    // ref: 1745-1758 -- a yeti stretches the dark seconds to 350-450
    let has_yeti = board
        .zombies
        .iter()
        .any(|(_, zombie)| !zombie.dead && zombie.zombie_type == ZombieType::ZombieYeti);
    if has_yeti {
        board.challenge.challenge_state_counter =
            STORM_FLASH_TIME + rand_range_int(200, 300, &mut board.rand);
    } else {
        // ref: 1754 -- `Sexy::Rand(2) ? 400 : 750` (Rand(2) is Next(2))
        let max_duration = if board.rand.next_bounded(2) != 0 {
            400
        } else {
            750
        };
        board.challenge.challenge_state_counter =
            STORM_FLASH_TIME + rand_range_int(300, max_duration, &mut board.rand);
    }
    let next = rand_range_int(
        ChallengeState::StatechallengeStormFlash1 as i32,
        ChallengeState::StatechallengeStormFlash3 as i32,
        &mut board.rand,
    );
    board.challenge.challenge_state =
        ChallengeState::try_from(next).unwrap_or(ChallengeState::StatechallengeNormal);
}

/// ref: Challenge::UpdateRain (Challenge.cpp:4825-4853) -- the three rain
/// reanimations the storm drops every 10-20 ticks.
///
/// The C++ applies every colour/scale override to `aSplashReanim`, which is
/// only ever assigned to the FIRST splash: the circle and the second splash
/// are added without capturing the pointer, so the first splash ends up with
/// the last alpha and scale while the other two stay white at scale 1.0. The
/// RNG stream is consumed in the exact C++ order: x1/y1, alpha1/scale1,
/// x2/y2, alpha2/scale2, x3/y3, alpha3/scale3, then the new rain counter.
pub fn update_rain(board: &mut Board, before_preloading: bool) {
    board.challenge.rain_counter -= 1;
    if board.challenge.rain_counter >= 0 || before_preloading {
        return;
    }

    let render_order = crate::enums::RenderLayer::RenderLayerGround as i32;
    let pos_x = rand_range_float(40.0, 740.0, &mut board.rand);
    let pos_y = rand_range_float(90.0, 240.0, &mut board.rand);
    let first_splash = board.add_effect_reanim(
        crate::reanim_defs::ReanimationType::ReanimRainSplash,
        pos_x,
        pos_y,
        render_order,
        1.0,
    );
    let _alpha1 = rand_range_int(100, 200, &mut board.rand);
    let _scale1 = rand_range_float(0.7, 1.2, &mut board.rand);

    let circle_x = rand_range_float(40.0, 740.0, &mut board.rand);
    let circle_y = rand_range_float(290.0, 410.0, &mut board.rand);
    board.add_effect_reanim(
        crate::reanim_defs::ReanimationType::ReanimRainCircle,
        circle_x,
        circle_y,
        render_order,
        1.0,
    );
    let _alpha2 = rand_range_int(50, 150, &mut board.rand);
    let _scale2 = rand_range_float(0.7, 1.1, &mut board.rand);

    let second_x = rand_range_float(40.0, 740.0, &mut board.rand);
    let second_y = rand_range_float(450.0, 580.0, &mut board.rand);
    board.add_effect_reanim(
        crate::reanim_defs::ReanimationType::ReanimRainSplash,
        second_x,
        second_y,
        render_order,
        1.0,
    );
    let alpha = rand_range_int(100, 200, &mut board.rand);
    let scale = rand_range_float(0.7, 1.2, &mut board.rand);

    // ref: 4833-4849 -- all three overrides land on the first splash
    if let Some(entry) = board
        .effect_reanims
        .iter_mut()
        .find(|entry| entry.id == first_splash)
    {
        entry.color_override = [1.0, 1.0, 1.0, alpha as f32 / 255.0];
        entry.scale_x = scale;
        entry.scale_y = scale;
    }

    board.challenge.rain_counter = rand_range_int(10, 20, &mut board.rand);
}

/// ref: Challenge::Update (1888-1906) -- the weather half of `Challenge::Update`,
/// which runs in every board scene (the intro flashes lightning too) and
/// before the playing-only gate that guards the conveyor and the puzzle modes.
pub fn update_weather(board: &mut Board, scene: GameScenes, before_preloading: bool) {
    if board.is_stormy_night_level() {
        update_stormy_night(board, scene);
    }
    // ref: 1893-1901 -- a paused board stops before the rain
    if board.base.paused {
        return;
    }
    if board.game_mode == GameMode::GamemodeChallengeRainingSeeds || board.is_stormy_night_level()
    {
        update_rain(board, before_preloading);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn board_of(rows: &[[SeedType; 8]; 5]) -> BeghouledBoardState {
        let mut state = BeghouledBoardState::new();
        for (y, row) in rows.iter().enumerate() {
            for (x, &seed) in row.iter().enumerate() {
                state.set(x as i32, y as i32, seed);
            }
        }
        state
    }

    const N: SeedType = SeedType::SeedNone;
    const A: SeedType = SeedType::SeedPeashooter;
    const B: SeedType = SeedType::SeedWallnut;
    const C: SeedType = SeedType::SeedStarfruit;

    #[test]
    fn horizontal_match_needs_a_run_of_three_starting_at_the_left() {
        let state = board_of(&[
            [A, A, A, N, N, N, N, N],
            [N, N, N, N, N, N, N, N],
            [N, N, N, N, N, N, N, N],
            [N, N, N, N, N, N, N, N],
            [N, N, N, N, N, N, N, N],
        ]);
        assert_eq!(beghouled_horizontal_match_length(0, 0, &state), 3);
        // the second and third cells of the run report 0 (left neighbour matches)
        assert_eq!(beghouled_horizontal_match_length(1, 0, &state), 0);
        assert_eq!(beghouled_horizontal_match_length(2, 0, &state), 0);
        assert!(beghouled_board_has_match(&state));
    }

    #[test]
    fn vertical_match_needs_a_run_of_three_starting_at_the_top() {
        let state = board_of(&[
            [C, N, N, N, N, N, N, N],
            [C, N, N, N, N, N, N, N],
            [C, N, N, N, N, N, N, N],
            [N, N, N, N, N, N, N, N],
            [N, N, N, N, N, N, N, N],
        ]);
        assert_eq!(beghouled_vertical_match_length(0, 0, &state), 3);
        assert_eq!(beghouled_vertical_match_length(0, 1, &state), 0);
        assert!(beghouled_board_has_match(&state));
    }

    #[test]
    fn a_run_of_two_is_not_a_match() {
        let state = board_of(&[
            [A, A, N, N, N, N, N, N],
            [B, B, N, N, N, N, N, N],
            [C, C, N, N, N, N, N, N],
            [N, N, N, N, N, N, N, N],
            [N, N, N, N, N, N, N, N],
        ]);
        assert!(!beghouled_board_has_match(&state));
    }

    #[test]
    fn a_swap_that_makes_a_match_is_valid_and_is_undone() {
        // row 0 is A A B A; swapping (2,0) with (3,0) yields A A A B
        let mut state = board_of(&[
            [A, A, B, A, N, N, N, N],
            [N, N, N, N, N, N, N, N],
            [N, N, N, N, N, N, N, N],
            [N, N, N, N, N, N, N, N],
            [N, N, N, N, N, N, N, N],
        ]);
        let eated = [[false; BEGHOULED_STATE_Y]; BEGHOULED_STATE_X];
        let before = state;
        assert!(beghouled_is_valid_move(2, 0, 3, 0, &mut state, &eated));
        assert_eq!(state, before, "the probe restores the board");
    }

    #[test]
    fn a_swap_with_no_match_is_invalid() {
        let mut state = board_of(&[
            [A, B, C, N, N, N, N, N],
            [N, N, N, N, N, N, N, N],
            [N, N, N, N, N, N, N, N],
            [N, N, N, N, N, N, N, N],
            [N, N, N, N, N, N, N, N],
        ]);
        let eated = [[false; BEGHOULED_STATE_Y]; BEGHOULED_STATE_X];
        assert!(!beghouled_is_valid_move(0, 0, 1, 0, &mut state, &eated));
    }

    #[test]
    fn a_crater_cell_cannot_take_part_in_a_move() {
        let mut state = board_of(&[
            [A, B, A, N, N, N, N, N],
            [N, N, N, N, N, N, N, N],
            [N, N, N, N, N, N, N, N],
            [N, N, N, N, N, N, N, N],
            [N, N, N, N, N, N, N, N],
        ]);
        let mut eated = [[false; BEGHOULED_STATE_Y]; BEGHOULED_STATE_X];
        eated[2][0] = true;
        assert!(!beghouled_is_valid_move(1, 0, 2, 0, &mut state, &eated));
    }

    #[test]
    fn a_swap_from_an_empty_cell_is_invalid() {
        let mut state = board_of(&[
            [N, B, A, A, N, N, N, N],
            [N, N, N, N, N, N, N, N],
            [N, N, N, N, N, N, N, N],
            [N, N, N, N, N, N, N, N],
            [N, N, N, N, N, N, N, N],
        ]);
        let eated = [[false; BEGHOULED_STATE_Y]; BEGHOULED_STATE_X];
        assert!(!beghouled_is_valid_move(0, 0, 1, 0, &mut state, &eated));
    }

    #[test]
    fn twist_valid_move_needs_a_full_2x2_and_stays_in_bounds() {
        let state = board_of(&[
            [A, B, N, N, N, N, N, N],
            [C, A, N, N, N, N, N, N],
            [N, N, N, N, N, N, N, N],
            [N, N, N, N, N, N, N, N],
            [N, N, N, N, N, N, N, N],
        ]);
        assert!(beghouled_twist_valid_move(0, 0, &state));
        // row -1 and the 7/4 corner are rejected
        assert!(!beghouled_twist_valid_move(0, -1, &state));
        assert!(!beghouled_twist_valid_move(7, 0, &state));
        assert!(!beghouled_twist_valid_move(0, 4, &state));

        // an incomplete 2x2 is rejected
        let holey = board_of(&[
            [A, B, N, N, N, N, N, N],
            [C, N, N, N, N, N, N, N],
            [N, N, N, N, N, N, N, N],
            [N, N, N, N, N, N, N, N],
            [N, N, N, N, N, N, N, N],
        ]);
        assert!(!beghouled_twist_valid_move(0, 0, &holey));
    }

    #[test]
    fn twist_rotation_is_clockwise_and_is_restored() {
        // The clockwise rotation maps new(x+1,y) <- old(x,y) and
        // new(x+1,y+1) <- old(x+1,y). With old(0,0)=old(1,0)=A and old(1,1)=B
        // the rotation makes column 1 read A A A while the original board has
        // no match (column 1 was A B A).
        let mut state = board_of(&[
            [A, A, N, N, N, N, N, N],
            [C, B, N, N, N, N, N, N],
            [N, A, N, N, N, N, N, N],
            [N, N, N, N, N, N, N, N],
            [N, N, N, N, N, N, N, N],
        ]);
        assert!(
            !beghouled_board_has_match(&state),
            "the starting board must not already hold a match"
        );
        let before = state;
        assert!(beghouled_twist_move_causes_match(0, 0, &mut state));
        assert_eq!(state, before, "the probe restores the board");
    }

    #[test]
    fn pick_seed_never_returns_a_seed_that_matches() {
        let mut rng = MTRand::with_seed(7);
        let upgrades = [false; NUM_BEGHOULED_UPGRADES];
        // a column of starfruit already: picking starfruit at (0,2) would make
        // a vertical run of three
        let mut state = board_of(&[
            [C, N, N, N, N, N, N, N],
            [C, N, N, N, N, N, N, N],
            [N, N, N, N, N, N, N, N],
            [N, N, N, N, N, N, N, N],
            [N, N, N, N, N, N, N, N],
        ]);
        for _ in 0..64 {
            let seed = beghouled_pick_seed(0, 2, &mut state, false, &upgrades, &mut rng);
            assert_ne!(seed, SeedType::SeedNone, "at least one candidate survives");
            assert_ne!(seed, C, "starfruit would complete a vertical run");
            assert_eq!(
                state.get(0, 2),
                SeedType::SeedNone,
                "the cell is left empty"
            );
        }
    }

    #[test]
    fn purchased_upgrades_replace_the_base_seed() {
        let mut rng = MTRand::with_seed(1);
        let upgrades = [true; NUM_BEGHOULED_UPGRADES];
        let mut state = BeghouledBoardState::new();
        let mut seen = std::collections::BTreeSet::new();
        for _ in 0..400 {
            let seed = beghouled_pick_seed(0, 0, &mut state, true, &upgrades, &mut rng);
            seen.insert(seed as i32);
        }
        // upgraded replacements must appear; the base seeds they replace must not
        assert!(seen.contains(&(SeedType::SeedRepeater as i32)));
        assert!(seen.contains(&(SeedType::SeedFumeshroom as i32)));
        assert!(seen.contains(&(SeedType::SeedTallnut as i32)));
        assert!(!seen.contains(&(SeedType::SeedPeashooter as i32)));
        assert!(!seen.contains(&(SeedType::SeedPuffshroom as i32)));
        assert!(!seen.contains(&(SeedType::SeedWallnut as i32)));
    }

    #[test]
    fn fill_holes_skips_crater_cells() {
        let mut rng = MTRand::with_seed(3);
        let upgrades = [false; NUM_BEGHOULED_UPGRADES];
        let mut eated = [[false; BEGHOULED_STATE_Y]; BEGHOULED_STATE_X];
        eated[0][0] = true;
        let mut state = BeghouledBoardState::new();
        beghouled_fill_holes(&mut state, true, &upgrades, &eated, &mut rng);
        assert_eq!(
            state.get(0, 0),
            SeedType::SeedNone,
            "the crater stays empty"
        );
        let mut filled = 0;
        for x in 0..BEGHOULED_MAX_GRIDSIZEX {
            for y in 0..BEGHOULED_MAX_GRIDSIZEY {
                if state.get(x, y) != SeedType::SeedNone {
                    filled += 1;
                }
            }
        }
        assert_eq!(
            filled,
            BEGHOULED_MAX_GRIDSIZEX * BEGHOULED_MAX_GRIDSIZEY - 1
        );
    }

    #[test]
    fn start_board_has_no_match() {
        let mut rng = MTRand::with_seed(11);
        let upgrades = [false; NUM_BEGHOULED_UPGRADES];
        let eated = [[false; BEGHOULED_STATE_Y]; BEGHOULED_STATE_X];
        let (board, spawns) =
            beghouled_make_start_board(&BeghouledBoardState::new(), &upgrades, &eated, &mut rng);
        assert!(!beghouled_board_has_match(&board));
        assert_eq!(
            spawns.len(),
            (BEGHOULED_MAX_GRIDSIZEX * BEGHOULED_MAX_GRIDSIZEY) as usize
        );
    }

    #[test]
    fn create_plants_drops_each_spawn_100px_further_up() {
        let empty = BeghouledBoardState::new();
        let mut full = BeghouledBoardState::new();
        for x in 0..BEGHOULED_MAX_GRIDSIZEX {
            for y in 0..BEGHOULED_MAX_GRIDSIZEY {
                full.set(x, y, A);
            }
        }
        let spawns = beghouled_create_plants(&empty, &full);
        // column 0 walks rows 4..0, so fall_y is 80-100, 80-200, ...
        let column0: Vec<i32> = spawns
            .iter()
            .filter(|s| s.col == 0)
            .map(|s| s.fall_y)
            .collect();
        assert_eq!(column0, vec![-20, -120, -220, -320, -420]);
    }

    #[test]
    fn scoring_caps_at_the_winning_score_and_drops_the_award() {
        let board = Board::new(
            crate::enums::BackgroundType::Background1Day,
            GameMode::GamemodeChallengeBeghouled,
        );
        let result = beghouled_score(
            0,
            0,
            3,
            true,
            BEGHOULED_WINNING_SCORE - 1,
            5,
            0,
            false,
            &board,
        );
        assert_eq!(result.score, BEGHOULED_WINNING_SCORE);
        assert!(result.level_award);
        assert_eq!(result.sun_coins, 0, "the winning match spawns no suns");
    }

    #[test]
    fn scoring_counts_suns_from_the_run_length() {
        let board = Board::new(
            crate::enums::BackgroundType::Background1Day,
            GameMode::GamemodeChallengeBeghouled,
        );
        // 3-plant run, first match of the move: 3-2+0 = 1 sun
        let three = beghouled_score(0, 0, 3, true, 0, 5, 0, false, &board);
        assert_eq!(three.sun_coins, 1);
        // 4-plant run: 4-2+0 = 2
        let four = beghouled_score(0, 0, 4, false, 0, 5, 0, false, &board);
        assert_eq!(four.sun_coins, 2);
        // 5-plant run gets the +2 bonus: 5-2+0+2 = 5
        let five = beghouled_score(0, 0, 5, true, 0, 5, 0, false, &board);
        assert_eq!(five.sun_coins, 5);
        // the horizontal/vertical flag only moves the spawn point
        assert_ne!(three.sun_pos_x, four.sun_pos_x);
    }

    #[test]
    fn the_first_match_fills_the_seed_bank() {
        let board = Board::new(
            crate::enums::BackgroundType::Background1Day,
            GameMode::GamemodeChallengeBeghouled,
        );
        let first = beghouled_score(0, 0, 3, true, 0, 0, 0, true, &board);
        assert!(first.seed_bank_fill);
        assert!(
            first.seed_bank_has_crater,
            "the crater packet is offered when a crater exists"
        );

        let without_crater = beghouled_score(0, 0, 3, true, 0, 0, 0, false, &board);
        assert!(!without_crater.seed_bank_has_crater);

        let later = beghouled_score(0, 0, 3, true, 1, 4, 0, false, &board);
        assert!(!later.seed_bank_fill);
    }

    #[test]
    fn almost_there_fires_five_points_before_the_win() {
        let board = Board::new(
            crate::enums::BackgroundType::Background1Day,
            GameMode::GamemodeChallengeBeghouled,
        );
        let near = beghouled_score(
            0,
            0,
            3,
            true,
            BEGHOULED_WINNING_SCORE - 6,
            4,
            0,
            false,
            &board,
        );
        assert!(near.almost_there);
        let far = beghouled_score(0, 0, 3, true, 0, 4, 0, false, &board);
        assert!(!far.almost_there);
    }

    #[test]
    fn art_challenge_tables_are_indexed_row_major() {
        // wallnut layout: row 0 has wallnuts in columns 4..=6
        assert_eq!(
            art_challenge_seed(GameMode::GamemodeChallengeArtChallengeWallnut, 4, 0),
            SeedType::SeedWallnut
        );
        assert_eq!(
            art_challenge_seed(GameMode::GamemodeChallengeArtChallengeWallnut, 0, 0),
            SeedType::SeedNone
        );
        // row 1 has wallnuts in columns 3 and 7
        assert_eq!(
            art_challenge_seed(GameMode::GamemodeChallengeArtChallengeWallnut, 3, 1),
            SeedType::SeedWallnut
        );
        assert_eq!(
            art_challenge_seed(GameMode::GamemodeChallengeArtChallengeWallnut, 4, 1),
            SeedType::SeedNone
        );
        // other modes have no target
        assert_eq!(
            art_challenge_seed(GameMode::GamemodeAdventure, 4, 0),
            SeedType::SeedNone
        );
        // row 6+ is out of the table
        assert_eq!(
            art_challenge_seed(GameMode::GamemodeChallengeArtChallengeWallnut, 0, 6),
            SeedType::SeedNone
        );
    }

    #[test]
    fn art_challenge_completes_only_when_every_target_is_planted() {
        let mode = GameMode::GamemodeChallengeSeeingStars;
        // the starfruit target has 13 planted cells; fill them all
        let planted = |x: i32, y: i32| {
            let seed = art_challenge_seed(mode, x, y);
            if seed == SeedType::SeedNone {
                None
            } else {
                Some(seed)
            }
        };
        assert!(check_for_complete_art_challenge(mode, &planted));

        // one wrong seed breaks it
        let wrong = |x: i32, y: i32| {
            if x == 3 && y == 0 {
                Some(SeedType::SeedWallnut)
            } else {
                planted(x, y)
            }
        };
        assert!(!check_for_complete_art_challenge(mode, &wrong));

        // one missing plant breaks it
        let missing = |x: i32, y: i32| {
            if x == 3 && y == 0 {
                None
            } else {
                planted(x, y)
            }
        };
        assert!(!check_for_complete_art_challenge(mode, &missing));
    }

    #[test]
    fn clear_crater_un_eats_in_column_major_order_and_stops_at_the_count() {
        let mut challenge = Challenge::default();
        challenge.beghouled_eated[0][0] = true;
        challenge.beghouled_eated[3][2] = true;
        challenge.beghouled_eated[5][4] = true;
        assert!(challenge.beghouled_can_clear_crater());

        assert_eq!(challenge.beghouled_clear_crater(2), 2);
        assert!(!challenge.beghouled_eated[0][0]);
        assert!(!challenge.beghouled_eated[3][2]);
        assert!(
            challenge.beghouled_eated[5][4],
            "the third crater is untouched"
        );
    }

    #[test]
    fn drag_start_is_ignored_once_the_award_dropped() {
        let mut challenge = Challenge::default();
        challenge.beghouled_drag_start(10, 20, false);
        assert!(challenge.beghouled_mouse_capture);
        assert_eq!(challenge.beghouled_mouse_down_x, 10);

        challenge.beghouled_drag_cancel();
        challenge.beghouled_drag_start(30, 40, true);
        assert!(!challenge.beghouled_mouse_capture);
        assert_eq!(challenge.beghouled_mouse_down_x, 10, "unchanged");
    }

    fn board_with(mode: GameMode) -> Board {
        Board::new(crate::enums::BackgroundType::Background1Day, mode)
    }

    #[test]
    fn init_level_wires_the_final_boss_conveyor() {
        let board = board_with(GameMode::GamemodeChallengeFinalBoss);
        let effects = challenge_init_level(&board, true);
        assert!(effects.contains(&ChallengeEffect::AddSeed(SeedType::SeedCabbagepult)));
        assert!(effects.contains(&ChallengeEffect::AddSeed(SeedType::SeedJalapeno)));
        assert!(effects.contains(&ChallengeEffect::AddSeed(SeedType::SeedIceshroom)));
        // cabbagepult is added twice (133-135)
        assert_eq!(
            effects
                .iter()
                .filter(|e| **e == ChallengeEffect::AddSeed(SeedType::SeedCabbagepult))
                .count(),
            2
        );
        assert!(effects.contains(&ChallengeEffect::SetConveyorBeltCounter(1000)));
    }

    #[test]
    fn init_level_level_5_tutorial_plants_three_peashooters() {
        let mut board = board_with(GameMode::GamemodeAdventure);
        board.base.level = 5;
        let first_time = challenge_init_level(&board, false);
        let plants: Vec<_> = first_time
            .iter()
            .filter(|e| matches!(e, ChallengeEffect::NewPlant { .. }))
            .collect();
        assert_eq!(plants.len(), 3);
        assert_eq!(
            plants[0],
            &ChallengeEffect::NewPlant {
                col: 5,
                row: 1,
                seed: SeedType::SeedPeashooter
            }
        );
        assert_eq!(
            plants[1],
            &ChallengeEffect::NewPlant {
                col: 7,
                row: 2,
                seed: SeedType::SeedPeashooter
            }
        );
        assert_eq!(
            plants[2],
            &ChallengeEffect::NewPlant {
                col: 6,
                row: 3,
                seed: SeedType::SeedPeashooter
            }
        );

        // a replay of the adventure (finished) gets no tutorial plants
        let replay = challenge_init_level(&board, true);
        assert!(!replay
            .iter()
            .any(|e| matches!(e, ChallengeEffect::NewPlant { .. })));
    }

    #[test]
    fn init_level_stormy_night_starts_on_the_second_flash() {
        let board = board_with(GameMode::GamemodeChallengeStormyNight);
        let effects = challenge_init_level(&board, true);
        assert!(effects.contains(&ChallengeEffect::SetState(
            ChallengeState::StatechallengeStormFlash2
        )));
        assert!(effects.contains(&ChallengeEffect::SetStateCounter(100)));
        assert!(effects.contains(&ChallengeEffect::Foley("FOLEY_RAIN")));
    }

    #[test]
    fn init_level_twist_clears_the_twist_anchor() {
        let board = board_with(GameMode::GamemodeChallengeBeghouledTwist);
        let effects = challenge_init_level(&board, true);
        assert!(effects.contains(&ChallengeEffect::SetChallengeGrid(-1, -1)));
    }

    #[test]
    fn start_level_beghouled_sets_the_1500_frame_counter() {
        let board = board_with(GameMode::GamemodeChallengeBeghouled);
        let effects = challenge_start_level(&board);
        assert!(effects.contains(&ChallengeEffect::SetZombieCountdown(200)));
        assert!(effects.contains(&ChallengeEffect::SetStateCounter(1500)));
        assert!(effects.contains(&ChallengeEffect::Subsystem("BeghouledMakeStartBoard")));
        assert!(effects.contains(&ChallengeEffect::DisplayAdvice(
            "ADVICE_BEGHOULED_DRAG_TO_MATCH_3"
        )));
    }

    #[test]
    fn start_level_twist_uses_the_twist_advice() {
        let board = board_with(GameMode::GamemodeChallengeBeghouledTwist);
        let effects = challenge_start_level(&board);
        assert!(effects.contains(&ChallengeEffect::DisplayAdvice(
            "ADVICE_BEGHOULED_TWIST_TO_MATCH_3"
        )));
    }

    #[test]
    fn start_level_wallnut_bowling_seeds_the_bank_and_shows_the_line() {
        let board = board_with(GameMode::GamemodeChallengeWallnutBowling);
        let effects = challenge_start_level(&board);
        assert!(effects.contains(&ChallengeEffect::AddSeed(SeedType::SeedWallnut)));
        assert!(effects.contains(&ChallengeEffect::SetConveyorBeltCounter(400)));
        assert!(effects.contains(&ChallengeEffect::ShowBowlingLine));
    }

    #[test]
    fn start_level_column_mode_jumps_to_wave_nine() {
        let board = board_with(GameMode::GamemodeChallengeColumn);
        let effects = challenge_start_level(&board);
        assert!(effects.contains(&ChallengeEffect::SetCurrentWave(9)));
        assert!(effects.contains(&ChallengeEffect::SetZombieCountdown(2400)));
    }

    #[test]
    fn start_level_stormy_night_begins_the_first_flash() {
        let board = board_with(GameMode::GamemodeChallengeStormyNight);
        let effects = challenge_start_level(&board);
        assert!(effects.contains(&ChallengeEffect::SetState(
            ChallengeState::StatechallengeStormFlash1
        )));
        assert!(effects.contains(&ChallengeEffect::SetStateCounter(400)));
    }

    #[test]
    fn stormy_night_countdown_plays_thunder_and_rolls_the_next_flash() {
        let mut board = board_with(GameMode::GamemodeAdventure);
        board.base.level = 40;
        assert!(board.is_stormy_night_level());
        board.challenge.challenge_state = ChallengeState::StatechallengeStormFlash1;
        board.challenge.challenge_state_counter = 301;
        update_stormy_night(&mut board, GameScenes::ScenePlaying);
        assert_eq!(board.challenge.challenge_state_counter, 300);
        assert!(board.pending_sounds.contains(&"FOLEY_THUNDER"));
        assert_eq!(
            board.challenge.challenge_state,
            ChallengeState::StatechallengeStormFlash1
        );

        // ref: 1725-1726 -- the tail thunder at 150 belongs to FLASH_1/FLASH_3
        board.challenge.challenge_state_counter = 151;
        update_stormy_night(&mut board, GameScenes::ScenePlaying);
        assert_eq!(board.challenge.challenge_state_counter, 150);
        assert_eq!(
            board
                .pending_sounds
                .iter()
                .filter(|sound| **sound == "FOLEY_THUNDER")
                .count(),
            2
        );

        // ref: 1745-1758 -- reaching zero rolls a fresh window and flash state
        board.challenge.challenge_state_counter = 1;
        update_stormy_night(&mut board, GameScenes::ScenePlaying);
        assert!(
            (450..=900).contains(&board.challenge.challenge_state_counter),
            "counter {}",
            board.challenge.challenge_state_counter
        );
        assert!(matches!(
            board.challenge.challenge_state,
            ChallengeState::StatechallengeStormFlash1
                | ChallengeState::StatechallengeStormFlash2
                | ChallengeState::StatechallengeStormFlash3
        ));
    }

    #[test]
    fn stormy_night_paused_freezes_at_the_counter_markers() {
        let mut board = board_with(GameMode::GamemodeAdventure);
        board.base.level = 40;
        board.base.paused = true;
        board.challenge.challenge_state = ChallengeState::StatechallengeStormFlash2;
        board.challenge.challenge_state_counter = 1;
        update_stormy_night(&mut board, GameScenes::ScenePlaying);
        assert_eq!(board.challenge.challenge_state_counter, 1);

        // ref: 1717-1721 -- FLASH_1 snapping at 150 to 1 is the pause hook
        board.challenge.challenge_state = ChallengeState::StatechallengeStormFlash1;
        board.challenge.challenge_state_counter = 150;
        update_stormy_night(&mut board, GameScenes::ScenePlaying);
        assert_eq!(board.challenge.challenge_state_counter, 1);

        // every other counter still ticks while paused
        board.challenge.challenge_state = ChallengeState::StatechallengeStormFlash2;
        board.challenge.challenge_state_counter = 200;
        update_stormy_night(&mut board, GameScenes::ScenePlaying);
        assert_eq!(board.challenge.challenge_state_counter, 199);
    }

    #[test]
    fn stormy_night_rolls_out_outside_play_and_keeps_flashing_on_loss() {
        let mut board = board_with(GameMode::GamemodeAdventure);
        board.base.level = 40;
        board.challenge.challenge_state = ChallengeState::StatechallengeStormFlash2;
        board.challenge.challenge_state_counter = 1;
        update_stormy_night(&mut board, GameScenes::SceneLevelIntro);
        assert_eq!(
            board.challenge.challenge_state,
            ChallengeState::StatechallengeNormal
        );
        assert_eq!(board.challenge.challenge_state_counter, 0);

        board.challenge.challenge_state_counter = 1;
        update_stormy_night(&mut board, GameScenes::SceneZombiesWon);
        assert_eq!(
            board.challenge.challenge_state,
            ChallengeState::StatechallengeStormFlash3
        );
        assert!((100..=200).contains(&board.challenge.challenge_state_counter));
    }

    #[test]
    fn stormy_night_stretches_the_dark_time_for_a_yeti() {
        let mut board = board_with(GameMode::GamemodeAdventure);
        board.base.level = 40;
        crate::gameplay::add_zombie_in_row(&mut board, ZombieType::ZombieYeti, 2, 0)
            .expect("the yeti");
        board.challenge.challenge_state_counter = 1;
        update_stormy_night(&mut board, GameScenes::ScenePlaying);
        assert!(
            (350..=450).contains(&board.challenge.challenge_state_counter),
            "counter {}",
            board.challenge.challenge_state_counter
        );
    }

    #[test]
    fn rain_spawns_three_splashes_and_only_the_first_gets_the_style() {
        let mut board = board_with(GameMode::GamemodeAdventure);
        board.base.level = 40;
        board.rand = MTRand::with_seed(2024);
        board.challenge.rain_counter = 0;
        update_rain(&mut board, false);

        let entries: Vec<_> = board.effect_reanims.clone();
        assert_eq!(entries.len(), 3);
        assert_eq!(
            entries[0].reanim_type,
            crate::reanim_defs::ReanimationType::ReanimRainSplash
        );
        assert_eq!(
            entries[1].reanim_type,
            crate::reanim_defs::ReanimationType::ReanimRainCircle
        );
        assert_eq!(
            entries[2].reanim_type,
            crate::reanim_defs::ReanimationType::ReanimRainSplash
        );
        let ground = crate::enums::RenderLayer::RenderLayerGround as i32;
        for entry in &entries {
            assert_eq!(entry.render_order, ground);
            assert_eq!(entry.anim_rate_factor, 1.0);
        }
        // ref: 4833-4849 -- all three overrides land on aSplashReanim (the first
        // splash); circle and the last splash keep the Color::White default.
        let first = &entries[0];
        assert_eq!(first.color_override[..3], [1.0, 1.0, 1.0]);
        assert!((100.0 / 255.0..=200.0 / 255.0).contains(&first.color_override[3]));
        assert!((0.7..=1.2).contains(&first.scale_x));
        assert_eq!(first.scale_x, first.scale_y);
        assert_eq!(entries[1].color_override, [1.0, 1.0, 1.0, 1.0]);
        assert_eq!(entries[1].scale_x, 1.0);
        assert_eq!(entries[2].color_override, [1.0, 1.0, 1.0, 1.0]);
        assert_eq!(entries[2].scale_x, 1.0);
        assert!((10..=20).contains(&board.challenge.rain_counter));

        // ref: 4830-4851 -- the RNG stream must be consumed in the C++ order:
        // x1/y1, a1/s1, x2/y2, a2/s2, x3/y3, a3/s3, then the new rain counter.
        let mut rng = MTRand::with_seed(2024);
        let x1 = rand_range_float(40.0, 740.0, &mut rng);
        let y1 = rand_range_float(90.0, 240.0, &mut rng);
        let a1 = rand_range_int(100, 200, &mut rng);
        let s1 = rand_range_float(0.7, 1.2, &mut rng);
        let x2 = rand_range_float(40.0, 740.0, &mut rng);
        let y2 = rand_range_float(290.0, 410.0, &mut rng);
        let a2 = rand_range_int(50, 150, &mut rng);
        let s2 = rand_range_float(0.7, 1.1, &mut rng);
        let x3 = rand_range_float(40.0, 740.0, &mut rng);
        let y3 = rand_range_float(450.0, 580.0, &mut rng);
        let a3 = rand_range_int(100, 200, &mut rng);
        let s3 = rand_range_float(0.7, 1.2, &mut rng);
        let counter = rand_range_int(10, 20, &mut rng);
        assert_eq!(board.rand.serialize(), rng.serialize());
        assert_eq!((entries[0].x, entries[0].y), (x1, y1));
        assert_eq!((entries[1].x, entries[1].y), (x2, y2));
        assert_eq!((entries[2].x, entries[2].y), (x3, y3));
        assert_eq!(first.color_override[3], a3 as f32 / 255.0);
        assert_eq!((first.scale_x, first.scale_y), (s3, s3));
        assert_eq!(board.challenge.rain_counter, counter);
        // the intermediate draws are consumed even though only the last wins
        let _ = (a1, s1, a2, s2);
    }

    #[test]
    fn rain_waits_for_the_cutscene_preload() {
        let mut board = board_with(GameMode::GamemodeAdventure);
        board.base.level = 40;
        board.challenge.rain_counter = 0;
        update_rain(&mut board, true);
        assert!(board.effect_reanims.is_empty());
        assert_eq!(board.challenge.rain_counter, -1);
        update_rain(&mut board, false);
        assert_eq!(board.effect_reanims.len(), 3);
    }

    #[test]
    fn weather_update_skips_rain_while_paused_but_still_ticks_the_storm() {
        let mut board = board_with(GameMode::GamemodeAdventure);
        board.base.level = 40;
        board.challenge.challenge_state = ChallengeState::StatechallengeStormFlash1;
        board.challenge.challenge_state_counter = 400;
        board.challenge.rain_counter = 0;
        update_weather(&mut board, GameScenes::ScenePlaying, false);
        assert_eq!(board.challenge.challenge_state_counter, 399);
        assert_eq!(board.effect_reanims.len(), 3);

        board.base.paused = true;
        board.challenge.challenge_state_counter = 200;
        board.challenge.rain_counter = 0;
        board.effect_reanims.clear();
        update_weather(&mut board, GameScenes::ScenePlaying, false);
        assert_eq!(board.challenge.challenge_state_counter, 199);
        assert!(board.effect_reanims.is_empty(), "paused stops the rain");
    }

    #[test]
    fn start_level_art_challenges_show_their_hints() {
        let wallnut =
            challenge_start_level(&board_with(GameMode::GamemodeChallengeArtChallengeWallnut));
        assert!(wallnut.contains(&ChallengeEffect::DisplayAdvice("ADVICE_FILL_IN_WALLNUTS")));

        let sun = challenge_start_level(&board_with(
            GameMode::GamemodeChallengeArtChallengeSunflower,
        ));
        assert!(sun.contains(&ChallengeEffect::DisplayAdvice("ADVICE_FILL_IN_SPACES")));

        let stars = challenge_start_level(&board_with(GameMode::GamemodeChallengeSeeingStars));
        assert!(stars.contains(&ChallengeEffect::DisplayAdvice("ADVICE_FILL_IN_STARFRUIT")));
    }

    #[test]
    fn start_level_zombiquarium_spawns_two_snorkels() {
        let board = board_with(GameMode::GamemodeChallengeZombiquarium);
        let effects = challenge_start_level(&board);
        assert_eq!(
            effects
                .iter()
                .filter(|e| **e == ChallengeEffect::Subsystem("ZombiquariumSpawnSnorkle"))
                .count(),
            2
        );
    }

    #[test]
    fn twist_square_from_mouse_offsets_by_40px() {
        let board = board_with(GameMode::GamemodeChallengeBeghouledTwist);
        // (40+80*2, 80+100*1) offset by -40 lands in cell (1, 0)
        assert_eq!(
            beghouled_twist_square_from_mouse(&board, 200, 120),
            Some((1, 0))
        );
        // the 7th column and the 4th row are outside the twist window
        assert_eq!(
            beghouled_twist_square_from_mouse(&board, 40 + 80 * 7 + 40, 120),
            None
        );
    }

    #[test]
    fn drag_update_waits_below_the_10px_threshold() {
        let board = board_with(GameMode::GamemodeChallengeBeghouled);
        let eated = [[false; BEGHOULED_STATE_Y]; BEGHOULED_STATE_X];
        let mut state = BeghouledBoardState::new();
        assert_eq!(
            beghouled_drag_update((200, 200), (205, 206), &mut state, &eated, &board),
            BeghouledDrag::Pending
        );
    }

    #[test]
    fn drag_update_rejects_with_the_opposite_bounce() {
        let board = board_with(GameMode::GamemodeChallengeBeghouled);
        let eated = [[false; BEGHOULED_STATE_Y]; BEGHOULED_STATE_X];
        let mut state = BeghouledBoardState::new();
        // dragging right from cell (0,0) with no legal swap bounces left
        let down = (
            board.grid_to_pixel_x(0) + 20,
            board.grid_to_pixel_y(0, 0) + 20,
        );
        let mouse = (down.0 + 40, down.1);
        match beghouled_drag_update(down, mouse, &mut state, &eated, &board) {
            BeghouledDrag::Reject {
                from_x,
                from_y,
                offset,
            } => {
                assert_eq!((from_x, from_y), (0, 0));
                assert_eq!(offset, (30, 0), "a right drag that fails bounces right");
            }
            other => panic!("expected a reject, got {other:?}"),
        }
    }

    #[test]
    fn drag_update_reports_a_swap_when_the_move_matches() {
        let board = board_with(GameMode::GamemodeChallengeBeghouled);
        let eated = [[false; BEGHOULED_STATE_Y]; BEGHOULED_STATE_X];
        let mut state = board_of(&[
            [A, A, B, A, N, N, N, N],
            [N, N, N, N, N, N, N, N],
            [N, N, N, N, N, N, N, N],
            [N, N, N, N, N, N, N, N],
            [N, N, N, N, N, N, N, N],
        ]);
        let down = (
            board.grid_to_pixel_x(2) + 20,
            board.grid_to_pixel_y(2, 0) + 20,
        );
        let mouse = (down.0 + 40, down.1);
        assert_eq!(
            beghouled_drag_update(down, mouse, &mut state, &eated, &board),
            BeghouledDrag::Swap {
                from: (2, 0),
                to: (3, 0)
            }
        );
    }

    // -- batch two: waves, whack, scary potter, last stand ------------------

    fn wave_facts(mode: GameMode) -> WaveFacts {
        WaveFacts {
            game_mode: mode,
            survival_stage: 0,
            is_survival_mode: false,
            survival_normal: false,
            level: 1,
            is_bungee_blitz: false,
            is_little_trouble: false,
            is_whack_a_zombie: false,
            is_shovel: false,
            is_wallnut_bowling: false,
            is_stormy_night: false,
            can_spawn_yetis: false,
            level_rand_seed: 1,
            stage_has_pool: false,
            stage_has_roof: false,
            stage_has_grave_stones: false,
            flags_completed: 0,
            survival_endless: false,
        }
    }

    #[test]
    fn default_roster_is_the_three_basics() {
        let roster = init_zombie_waves(&wave_facts(GameMode::GamemodeAdventure));
        assert_eq!(
            roster,
            vec![
                ZombieType::ZombieNormal,
                ZombieType::ZombieTrafficCone,
                ZombieType::ZombiePail
            ]
        );
    }

    #[test]
    fn bobsled_bonanza_roster_is_bobsled_and_zamboni() {
        let roster = init_zombie_waves(&wave_facts(GameMode::GamemodeChallengeBobsledBonanza));
        assert_eq!(
            roster,
            vec![ZombieType::ZombieBobsled, ZombieType::ZombieZamboni]
        );
    }

    #[test]
    fn last_stand_roster_has_ten_types() {
        let roster = init_zombie_waves(&wave_facts(GameMode::GamemodeChallengeLastStand));
        assert_eq!(roster.len(), 10);
        assert!(roster.contains(&ZombieType::ZombieDolphinRider));
        assert!(roster.contains(&ZombieType::ZombieLadder));
    }

    #[test]
    fn wallnut_bowling_two_adds_the_dancer_and_door() {
        let mut facts = wave_facts(GameMode::GamemodeChallengeWallnutBowling2);
        facts.is_wallnut_bowling = true;
        let roster = init_zombie_waves(&facts);
        assert!(roster.contains(&ZombieType::ZombieDancer));
        assert!(roster.contains(&ZombieType::ZombieDoor));
        assert_eq!(roster.len(), 7);
    }

    #[test]
    fn the_yeti_is_appended_but_not_on_whack_or_little_trouble() {
        let mut facts = wave_facts(GameMode::GamemodeAdventure);
        facts.can_spawn_yetis = true;
        let roster = init_zombie_waves(&facts);
        assert_eq!(roster.last(), Some(&ZombieType::ZombieYeti));

        facts.is_whack_a_zombie = true;
        assert!(!init_zombie_waves(&facts).contains(&ZombieType::ZombieYeti));

        facts.is_whack_a_zombie = false;
        facts.is_little_trouble = true;
        assert!(!init_zombie_waves(&facts).contains(&ZombieType::ZombieYeti));
    }

    #[test]
    fn survival_stage_zero_splits_normal_and_hard() {
        let mut facts = wave_facts(GameMode::GamemodeSurvivalNormalStage1);
        facts.is_survival_mode = true;
        facts.survival_normal = true;
        assert_eq!(
            init_zombie_waves(&facts),
            vec![ZombieType::ZombieNormal, ZombieType::ZombieTrafficCone]
        );

        facts.survival_normal = false;
        assert_eq!(init_zombie_waves(&facts).len(), 3);
    }

    #[test]
    fn survival_roster_is_deterministic_for_a_seed() {
        let facts = SurvivalWaveFacts {
            stage: 4,
            level_rand_seed: 12345,
            stage_has_pool: true,
            stage_has_roof: false,
            stage_has_grave_stones: false,
            flags_completed: 20,
            survival_endless: true,
            survival_normal: false,
        };
        let mut first = [false; 40];
        init_zombie_waves_survival(&mut first, &facts);
        let mut second = [false; 40];
        init_zombie_waves_survival(&mut second, &facts);
        assert_eq!(first, second);
        assert!(first[ZombieType::ZombieNormal as usize]);
        // 1 normal + 1 coin flip + min(stage+1,9) = 5 extra
        let count = first.iter().filter(|&&v| v).count();
        assert_eq!(count, 2 + 5);
    }

    #[test]
    fn survival_roster_never_picks_spawned_only_types() {
        let facts = SurvivalWaveFacts {
            stage: 9,
            level_rand_seed: 7,
            stage_has_pool: true,
            stage_has_roof: false,
            stage_has_grave_stones: false,
            flags_completed: 50,
            survival_endless: true,
            survival_normal: false,
        };
        let mut allowed = [false; 40];
        init_zombie_waves_survival(&mut allowed, &facts);
        for (index, &is_allowed) in allowed.iter().enumerate() {
            if !is_allowed {
                continue;
            }
            let Ok(zombie) = ZombieType::try_from(index as i32) else {
                continue;
            };
            assert!(
                !is_zombie_type_spawned_only(zombie),
                "{zombie:?} is spawned-only"
            );
            assert!(!is_zombotany(zombie), "{zombie:?} is zombotany");
            assert_ne!(zombie, ZombieType::ZombieYeti);
            assert_ne!(zombie, ZombieType::ZombieDuckyTube);
        }
    }

    #[test]
    fn grave_placement_prefers_empty_cells() {
        let mut rng = MTRand::with_seed(3);
        let graves = whack_a_zombie_place_graves(
            3,
            &|_, _| true,
            &|col, row| col == 3 && row == 0,
            &mut rng,
        );
        assert_eq!(graves.len(), 3);
        assert!(
            !graves.contains(&(3, 0)),
            "a cell that holds a plant is weighted 1 against 100000"
        );
    }

    #[test]
    fn grave_placement_stops_when_the_board_is_full() {
        let mut rng = MTRand::with_seed(3);
        let graves = whack_a_zombie_place_graves(10, &|_, _| false, &|_, _| false, &mut rng);
        assert!(graves.is_empty());
    }

    #[test]
    fn grave_placement_only_uses_columns_from_three() {
        let mut rng = MTRand::with_seed(9);
        let graves = whack_a_zombie_place_graves(20, &|_, _| true, &|_, _| false, &mut rng);
        assert!(!graves.is_empty());
        for (col, _) in &graves {
            assert!(*col >= 3, "column {col} is left of the spawn zone");
        }
    }

    #[test]
    fn whack_spawning_stops_on_the_final_wave_with_no_countdown() {
        let mut state = WhackBoardState {
            current_wave: 3,
            num_waves: 3,
            zombie_countdown: 0,
        };
        let mut counter = 10;
        let mut rng = MTRand::with_seed(1);
        let tick = whack_a_zombie_spawning(&mut state, &mut counter, &[], &|_, _| false, &mut rng);
        assert!(tick.spawns.is_empty());
        assert_eq!(counter, 10, "the guard returns before touching the counter");
    }

    #[test]
    fn whack_spawning_counts_down_and_requests_graves_at_100() {
        let mut state = WhackBoardState {
            current_wave: 1,
            num_waves: 5,
            zombie_countdown: 101,
        };
        let mut counter = 5;
        let mut rng = MTRand::with_seed(1);
        let tick = whack_a_zombie_spawning(&mut state, &mut counter, &[], &|_, _| false, &mut rng);
        assert_eq!(state.zombie_countdown, 100);
        // ref: 2542-2543 -- 5 - GetGraveStonesCount(), at least one
        assert_eq!(tick.graves_to_place, Some(5));
        // with graves already standing it only tops up the missing ones
        let mut state = WhackBoardState {
            current_wave: 1,
            num_waves: 5,
            zombie_countdown: 101,
        };
        let mut counter = 5;
        let standing = [(3, 0), (4, 1), (5, 2), (6, 0)];
        let tick =
            whack_a_zombie_spawning(&mut state, &mut counter, &standing, &|_, _| false, &mut rng);
        assert_eq!(tick.graves_to_place, Some(1));
        // five already standing still asks for one (max(1, 0))
        let mut state = WhackBoardState {
            current_wave: 1,
            num_waves: 5,
            zombie_countdown: 101,
        };
        let mut counter = 5;
        let full = [(3, 0), (4, 1), (5, 2), (6, 0), (7, 1)];
        let tick =
            whack_a_zombie_spawning(&mut state, &mut counter, &full, &|_, _| false, &mut rng);
        assert_eq!(tick.graves_to_place, Some(1));
    }

    #[test]
    fn whack_spawning_spawns_one_zombie_per_grave() {
        let mut state = WhackBoardState {
            current_wave: 1,
            num_waves: 5,
            zombie_countdown: 1000,
        };
        let mut counter = 1;
        let mut rng = MTRand::with_seed(2);
        let graves = [(3, 0), (4, 1), (5, 2)];
        let tick =
            whack_a_zombie_spawning(&mut state, &mut counter, &graves, &|_, _| false, &mut rng);
        assert!(!tick.spawns.is_empty());
        for spawn in &tick.spawns {
            assert!(graves.contains(&(spawn.grid_x, spawn.grid_y)));
            assert!(spawn.vel_x >= 0.5 && spawn.vel_x <= 3.0);
        }
    }

    #[test]
    fn scary_potter_grid_skips_the_last_row() {
        let grid = scary_potter_grid_array();
        assert_eq!(grid.len(), MAX_GRID_SIZE_X * (MAX_GRID_SIZE_Y - 1));
        assert!(!grid.iter().any(|(_, y, _)| *y == 5));
    }

    #[test]
    fn dont_place_in_col_zeroes_only_that_column() {
        let mut grid = scary_potter_grid_array();
        scary_potter_dont_place_in_col(2, &mut grid);
        for (x, _, weight) in &grid {
            if *x == 2 {
                assert_eq!(*weight, 0);
            } else {
                assert_eq!(*weight, 1);
            }
        }
    }

    #[test]
    fn placing_pots_never_reuses_a_cell() {
        let mut rng = MTRand::with_seed(4);
        let mut grid = scary_potter_grid_array();
        let pots = scary_potter_place_pot(
            ScaryPotType::Seed,
            ZombieType::ZombieInvalid,
            SeedType::SeedPeashooter,
            10,
            &mut grid,
            &mut rng,
        );
        assert_eq!(pots.len(), 10);
        let mut cells: Vec<(i32, i32)> = pots.iter().map(|p| (p.grid_x, p.grid_y)).collect();
        cells.sort();
        cells.dedup();
        assert_eq!(cells.len(), 10, "every pot lands on its own cell");
    }

    #[test]
    fn sun_pots_roll_between_one_and_three_suns() {
        let mut rng = MTRand::with_seed(8);
        let mut grid = scary_potter_grid_array();
        let pots = scary_potter_place_pot(
            ScaryPotType::Sun,
            ZombieType::ZombieInvalid,
            SeedType::SeedNone,
            20,
            &mut grid,
            &mut rng,
        );
        assert_eq!(pots.len(), 20);
        for pot in &pots {
            assert!(
                (1..=3).contains(&pot.sun_count),
                "sun count {}",
                pot.sun_count
            );
        }
    }

    #[test]
    fn scary_potter_one_populates_fifteen_pots() {
        let board = board_with(GameMode::GamemodeScaryPotter1);
        let mut rng = MTRand::with_seed(6);
        let pots = scary_potter_populate(&board, 0, &mut rng);
        // 5 + 5 + 5 seed pots + 6 + 3 + 1 zombie pots
        assert_eq!(pots.len(), 25);
        let seeds = pots
            .iter()
            .filter(|p| p.pot_type == ScaryPotType::Seed)
            .count();
        assert_eq!(seeds, 15);
        let zombies = pots
            .iter()
            .filter(|p| p.pot_type == ScaryPotType::Zombie)
            .count();
        assert_eq!(zombies, 10);
        // no pot is placed in the blocked columns 0..=3
        for pot in &pots {
            assert!(pot.grid_x > 3, "pot in blocked column {}", pot.grid_x);
        }
    }

    #[test]
    fn scary_potter_endless_scales_the_gargantuars() {
        let board = board_with(GameMode::GamemodeScaryPotterEndless);
        let count_garg = |stage: i32| {
            let mut rng = MTRand::with_seed(2);
            scary_potter_populate(&board, stage, &mut rng)
                .iter()
                .filter(|p| p.zombie_type == ZombieType::ZombieGargantuar)
                .count()
        };
        assert_eq!(count_garg(0), 1);
        assert_eq!(count_garg(10), 2);
        assert_eq!(count_garg(100), 9, "the extra count clamps at 8");
    }

    #[test]
    fn scary_potter_completion_needs_no_pots_and_no_zombies() {
        assert!(!scary_potter_is_completed(1, false));
        assert!(!scary_potter_is_completed(0, true));
        assert!(scary_potter_is_completed(0, false));
    }

    #[test]
    fn award_stage_goals_differ_by_mode() {
        assert!(!puzzle_is_award_stage(
            GameMode::GamemodeScaryPotter1,
            0,
            true
        ));
        assert!(puzzle_is_award_stage(
            GameMode::GamemodeScaryPotter1,
            3,
            false
        ));
        assert!(!puzzle_is_award_stage(
            GameMode::GamemodeScaryPotterEndless,
            9,
            false
        ));
        assert!(puzzle_is_award_stage(
            GameMode::GamemodeScaryPotterEndless,
            10,
            false
        ));
        assert!(!puzzle_is_award_stage(
            GameMode::GamemodePuzzleIZombieEndless,
            2,
            false
        ));
        assert!(puzzle_is_award_stage(
            GameMode::GamemodePuzzleIZombieEndless,
            3,
            false
        ));
    }

    #[test]
    fn phase_complete_coin_bands_are_fifteen_and_thirty() {
        // the roll is deterministic per seed, so drive it with a fixed seed
        let mut rng = MTRand::with_seed(0);
        let mut saw_present = false;
        let mut saw_chocolate = false;
        let mut saw_diamond = false;
        for _ in 0..200 {
            match puzzle_phase_complete_coin(true, true, &mut rng) {
                PuzzleCoin::AwardPresent => saw_present = true,
                PuzzleCoin::AwardChocolate => saw_chocolate = true,
                PuzzleCoin::AwardBagDiamond => saw_diamond = true,
                PuzzleCoin::AwardMoneyBag => {}
            }
        }
        assert!(saw_present && saw_chocolate && saw_diamond);
    }

    #[test]
    fn phase_complete_falls_back_to_money_bags() {
        let mut rng = MTRand::with_seed(0);
        for _ in 0..200 {
            let coin = puzzle_phase_complete_coin(false, false, &mut rng);
            assert_ne!(coin, PuzzleCoin::AwardPresent);
            assert_ne!(coin, PuzzleCoin::AwardChocolate);
        }
    }

    #[test]
    fn izombie_seed_mapping_covers_the_packet_roster() {
        assert_eq!(
            izombie_seed_type_to_zombie_type(SeedType::SeedZombieNormal),
            Some(ZombieType::ZombieNormal)
        );
        assert_eq!(
            izombie_seed_type_to_zombie_type(SeedType::SeedZombieScreenDoor),
            Some(ZombieType::ZombieDoor)
        );
        assert_eq!(
            izombie_seed_type_to_zombie_type(SeedType::SeedZomboni),
            Some(ZombieType::ZombieZamboni)
        );
        assert_eq!(
            izombie_seed_type_to_zombie_type(SeedType::SeedPeashooter),
            None
        );
    }

    #[test]
    fn last_stand_button_labels_switch_after_the_first_stage() {
        let first = last_stand_update(0, ChallengeState::StatechallengeNormal, 0, true, true);
        let button = first.show_button.expect("button shown");
        assert_eq!(button.label, "START_ONSLAUGHT");
        assert_eq!(button.rect, (300, 559, 210, 46));

        let later = last_stand_update(0, ChallengeState::StatechallengeNormal, 1, true, true);
        let button = later.show_button.expect("button shown");
        assert_eq!(button.label, "CONTINUE_ONSLAUGHT");
        assert_eq!(button.rect, (270, 559, 257, 46));

        // a pending inter-stage counter or a visible button hides it
        assert!(
            last_stand_update(5, ChallengeState::StatechallengeNormal, 0, true, true)
                .show_button
                .is_none()
        );
        assert!(
            last_stand_update(0, ChallengeState::StatechallengeNormal, 0, false, true)
                .show_button
                .is_none()
        );
    }

    #[test]
    fn last_stand_counter_only_ticks_during_the_onslaught() {
        assert!(
            last_stand_update(
                0,
                ChallengeState::StatechallengeLastStandOnslaught,
                0,
                false,
                true
            )
            .counter_incremented
        );
        assert!(
            !last_stand_update(0, ChallengeState::StatechallengeNormal, 0, false, true)
                .counter_incremented
        );
        assert!(
            !last_stand_update(
                0,
                ChallengeState::StatechallengeLastStandOnslaught,
                0,
                false,
                false
            )
            .counter_incremented
        );
    }

    #[test]
    fn last_stand_clamps_only_the_four_busy_plant_states() {
        use crate::plant::PlantState as P;
        assert_eq!(
            last_stand_completed_stage(P::ChomperDigesting, 5000),
            Some(200)
        );
        assert_eq!(
            last_stand_completed_stage(P::CobcannonArming, 100),
            Some(100)
        );
        assert_eq!(
            last_stand_completed_stage(P::MagnetshroomSucking, 900),
            Some(200)
        );
        assert_eq!(
            last_stand_completed_stage(P::MagnetshroomCharging, 900),
            Some(200)
        );
        assert_eq!(last_stand_completed_stage(P::Ready, 900), None);
    }

    #[test]
    fn custom_spawners_cover_the_expected_modes() {
        assert!(update_zombie_spawning_is_custom(&board_with(
            GameMode::GamemodeChallengeWhackAZombie
        )));
        assert!(update_zombie_spawning_is_custom(&board_with(
            GameMode::GamemodeChallengeZenGarden
        )));
        assert!(update_zombie_spawning_is_custom(&board_with(
            GameMode::GamemodeScaryPotter1
        )));
        assert!(!update_zombie_spawning_is_custom(&board_with(
            GameMode::GamemodeAdventure
        )));
        assert!(last_stand_suppresses_spawning(
            GameMode::GamemodeChallengeLastStand,
            ChallengeState::StatechallengeNormal
        ));
        assert!(!last_stand_suppresses_spawning(
            GameMode::GamemodeChallengeLastStand,
            ChallengeState::StatechallengeLastStandOnslaught
        ));
    }

    #[test]
    fn possible_moves_are_mode_specific() {
        let mut rng = MTRand::with_seed(5);
        let upgrades = [false; NUM_BEGHOULED_UPGRADES];
        let eated = [[false; BEGHOULED_STATE_Y]; BEGHOULED_STATE_X];
        let mut board = BeghouledBoardState::new();
        beghouled_fill_holes(&mut board, false, &upgrades, &eated, &mut rng);

        // the fill produces a playable board in beghouled mode most of the time;
        // the mode that is not a beghouled mode always reports no moves
        assert!(!beghouled_check_for_possible_moves(
            GameMode::GamemodeAdventure,
            &mut board,
            &eated
        ));
    }
}
