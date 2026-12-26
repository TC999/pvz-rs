//! Night-fog logic: the per-cell opacity grid and the fog's horizontal drift.
//!
//! Clean-room translation of `src/Lawn/Board.cpp`:
//! * `ClearFogAroundPlant` (7224-7274) -- the diamond a plantern/torchwood clears,
//! * `UpdateFog` (7276-7318) -- the per-cell fade-in and the two plant clears,
//! * the fog-offset animation inside `UpdateGame` (5634-5649),
//! * `CutScene::AnimateBoard`'s fog roll-in countdown (CutScene.cpp:1267-1279).

use crate::board::{Board, MAX_GRID_SIZE_X, MAX_GRID_SIZE_Y};
use crate::curve::animate_curve_f32;
use crate::enums::{PvzpCurves, SeedType};

/// ref: FOG_BLOW_RETURN_TIME (Board.cpp:67) -- the blow-back countdown a
/// survival stage starts with so the fog rolls back in.
pub const FOG_BLOW_RETURN_TIME: i32 = 2000;

impl Board {
    /// ref: Board::ClearFogAroundPlant (Board.cpp:7224-7274) -- lower the fog
    /// alpha around one plant. A plantern reaches four cells (a diamond that
    /// also drops the distX+distY==5 corners), a torchwood one.
    pub fn clear_fog_around_plant(&mut self, plant_col: i32, row: i32, size: i32) {
        // int aFogFadeOutSpeed = 6;
        // if (mFogBlownCountDown > 0 && mFogBlownCountDown < 2000) -> 2;
        // else if (mFogBlownCountDown > 0) -> 40;
        let fade_out_speed = if self.base.fog_blown_countdown > 0
            && self.base.fog_blown_countdown < 2000
        {
            2
        } else if self.base.fog_blown_countdown > 0 {
            40
        } else {
            6
        };

        let left = self.left_fog_column();
        // ref: 7238 -- int aFogOffsetX = (mFogOffset + 50) / 100;
        // The C++ divides the float before truncating to int (towards zero).
        let fog_offset_x = ((self.base.fog_offset + 50.0) / 100.0) as i32;
        // ref: 7239-7247 -- the bounding box is clamped to the fog's left edge
        // and the grid bounds.
        let start_x = (plant_col - size - fog_offset_x).max(left);
        let end_x = (plant_col + size - fog_offset_x).min(MAX_GRID_SIZE_X as i32 - 1);
        let start_y = (row - size).max(0);
        let end_y = (row + size).min(MAX_GRID_SIZE_Y as i32);

        for x in start_x..=end_x {
            for y in start_y..=end_y {
                let dist_x = (x + fog_offset_x - plant_col).abs();
                let dist_y = (y - row).abs();
                if size == 4 {
                    // ref: 7255-7265
                    if dist_x > 3 || dist_y > 2 || dist_x + dist_y == 5 {
                        continue;
                    }
                } else if dist_x + dist_y > size {
                    continue;
                }
                let cell = &mut self.base.grid_cel_fog[x as usize][y as usize];
                // ref: 7271 -- std::max(cell - fadeOutSpeed, 0)
                *cell = (*cell - fade_out_speed).max(0);
            }
        }
    }

    /// ref: Board::UpdateFog (Board.cpp:7276-7318) -- raise every covered cell
    /// towards its cap, then let the planterns and torchwoods clear their area.
    pub fn update_fog(&mut self) {
        if !self.stage_has_fog() {
            return;
        }

        // ref: 7281-7290
        let fade_in_speed = if self.base.fog_blown_countdown > 0
            && self.base.fog_blown_countdown < 2000
        {
            1
        } else if self.base.fog_blown_countdown > 0 {
            20
        } else {
            3
        };

        let left = self.left_fog_column();
        // ref: 7292-7300 -- only x >= the left fog column is filled; the
        // leftmost column caps at 200, every other column at 255. Row 6 is the
        // extra fog row below the lawn.
        for x in left..MAX_GRID_SIZE_X as i32 {
            for y in 0..=MAX_GRID_SIZE_Y as i32 {
                let max = if x == left { 200 } else { 255 };
                let cell = &mut self.base.grid_cel_fog[x as usize][y as usize];
                *cell = (*cell + fade_in_speed).min(max);
            }
        }

        // ref: 7302-7317 -- gather the clear anchors first so the mutable
        // borrow of the grid can coexist with the plant array walk.
        let mut clearers: Vec<(i32, i32, i32)> = Vec::new();
        for (_, plant) in self.plants.iter() {
            if plant.dead || plant.not_on_ground() {
                continue;
            }
            if plant.seed_type == SeedType::SeedPlantern {
                clearers.push((plant.plant_col, plant.row, 4));
            } else if plant.seed_type == SeedType::SeedTorchwood {
                clearers.push((plant.plant_col, plant.row, 1));
            }
        }
        for (plant_col, row, size) in clearers {
            self.clear_fog_around_plant(plant_col, row, size);
        }
    }

    /// ref: Board::UpdateGame (Board.cpp:5634-5649) -- the fog's horizontal
    /// drift while its blow-back countdown runs.
    ///
    /// `in_level_intro` is `mApp->mGameScene == SCENES::SCENE_LEVEL_INTRO`: the
    /// level intro uses the short (200 -> 0) curve, every other scene the
    /// (2000 -> 0) curve (or the linear grow when the blower set >= 2000).
    pub fn update_fog_offset(&mut self, in_level_intro: bool) {
        if !self.stage_has_fog() || self.base.fog_blown_countdown <= 0 {
            return;
        }
        let max_fog_offset = 1065.0 - self.left_fog_column() as f32 * 80.0;
        if in_level_intro {
            // ref: 5639 -- PvzpAnimateCurveFloat(200, 0, countDown, max, 0, EASE_OUT)
            self.base.fog_offset = animate_curve_f32(
                200,
                0,
                self.base.fog_blown_countdown,
                max_fog_offset,
                0.0,
                PvzpCurves::CurveEaseOut,
            );
        } else if self.base.fog_blown_countdown < 2000 {
            // ref: 5643 -- PvzpAnimateCurveFloat(2000, 0, countDown, max, 0, EASE_OUT)
            self.base.fog_offset = animate_curve_f32(
                2000,
                0,
                self.base.fog_blown_countdown,
                max_fog_offset,
                0.0,
                PvzpCurves::CurveEaseOut,
            );
        } else if self.base.fog_offset < max_fog_offset {
            // ref: 5647 -- PvzpAnimateCurveFloat(-5, max, mFogOffset * 1.1f, 0, max, LINEAR).
            // The C++ int time parameter truncates the scaled offset towards zero.
            let scaled_offset = (self.base.fog_offset * 1.1) as i32;
            self.base.fog_offset = animate_curve_f32(
                -5,
                max_fog_offset as i32,
                scaled_offset,
                0.0,
                max_fog_offset,
                PvzpCurves::CurveLinear,
            );
        }
    }

    /// ref: CutScene::AnimateBoard (CutScene.cpp:1267-1279) -- once the intro
    /// reaches the fog roll-in point, the counter is clamped to 200 and ticks
    /// down, so the fog rolls in as the level opens.
    pub fn roll_in_fog_for_intro(&mut self) {
        if self.base.fog_blown_countdown <= 0 {
            return;
        }
        if self.base.fog_blown_countdown > 200 {
            self.base.fog_blown_countdown = 200;
        }
        self.base.fog_blown_countdown -= 1;
    }
}
