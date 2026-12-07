//! Game constants. // ref: src/GameConstants.h (full transcription)

/// ref: PI (GameConstants.h) -- the literal is exactly `std::f64::consts::PI`,
/// so the constant is aliased rather than respelled (clippy::approx_constant).
pub const PI: f64 = std::f64::consts::PI;

// Constants
pub const BOARD_WIDTH: i32 = 800;
pub const BOARD_HEIGHT: i32 = 600;
pub const WIDE_BOARD_WIDTH: i32 = 800;
pub const BOARD_OFFSET: i32 = 220;
pub const BOARD_EDGE: i32 = -100;
pub const BOARD_IMAGE_WIDTH_OFFSET: i32 = 1180;
pub const BOARD_ICE_START: i32 = 800;
pub const LAWN_XMIN: i32 = 40;
pub const LAWN_YMIN: i32 = 80;
pub const HIGH_GROUND_HEIGHT: i32 = 30;

/// ref: FLAG_RAISE_TIME (Board.cpp:68)
pub const FLAG_RAISE_TIME: i32 = 100;

pub const SEEDBANK_MAX: i32 = 10;
pub const SEED_BANK_OFFSET_X: i32 = 0;
pub const SEED_BANK_OFFSET_X_END: i32 = 10;
pub const SEED_CHOOSER_OFFSET_Y: i32 = 516;
pub const SEED_PACKET_WIDTH: i32 = 50;
pub const SEED_PACKET_HEIGHT: i32 = 70;

// About levels
pub const ADVENTURE_AREAS: i32 = 5;
pub const LEVELS_PER_AREA: i32 = 10;
pub const NUM_LEVELS: i32 = ADVENTURE_AREAS * LEVELS_PER_AREA;
pub const FINAL_LEVEL: i32 = NUM_LEVELS;
pub const LAST_STAND_FLAGS: i32 = 5;
pub const SURVIVAL_NORMAL_FLAGS: i32 = 5;
pub const SURVIVAL_HARD_FLAGS: i32 = 10;
