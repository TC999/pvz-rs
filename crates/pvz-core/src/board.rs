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

use crate::constants::{BOARD_HEIGHT, BOARD_WIDTH, HIGH_GROUND_HEIGHT, LAWN_XMIN, LAWN_YMIN};
use crate::enums::{BackgroundType, GameMode, GridSquareType, PlantRowType, RenderLayer};
use crate::rect::Rect;
use crate::save::board_base::BoardBase;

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
    /// entity arrays (ids are the save-visible handles)
    pub zombie_ids: Vec<u32>,
}

impl Board {
    /// ref: Board::BoardInitialize — the array capacity contract lives in the
    /// C++ constructor; capacities follow the C++ DataArrayInitialize calls.
    pub fn new(background: BackgroundType, game_mode: GameMode) -> Self {
        let mut base = BoardBase::new();
        base.background = background;
        Self {
            stage: StageFlags::from_background(background),
            game_mode,
            base,
            zombie_ids: Vec::new(),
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

    /// ref: Board::MakeRenderOrder (Board.cpp:448-451)
    /// row * RENDER_LAYER_ROW_OFFSET + layer + offset
    pub fn make_render_order(render_layer: RenderLayer, row: i32, layer_offset: i32) -> i32 {
        // ref: theRenderRow * RENDER_LAYER_ROW_OFFSET + theRenderLayer + theLayerOffset
        row * RenderLayer::RenderLayerRowOffset as i32 + render_layer as i32 + layer_offset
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

    /// Board rect (used by fullscreen tracks / effects).
    pub fn board_rect(&self) -> Rect {
        Rect::new(0, 0, BOARD_WIDTH, BOARD_HEIGHT)
    }

    /// ref: mPlantRow[row] read
    pub fn plant_row(&self, row: i32) -> PlantRowType {
        self.base.plant_row[row as usize]
    }

    /// ref: SetPlantRow — used at board init per background
    pub fn set_plant_row(&mut self, row: i32, row_type: PlantRowType) {
        self.base.plant_row[row as usize] = row_type;
    }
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
        assert_eq!(b.grid_to_pixel_y(0, 0), 0 * 85 + 100 + LAWN_YMIN - 10);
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
}
