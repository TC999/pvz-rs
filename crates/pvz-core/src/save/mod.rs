//! Save-game serialization: the `.v4` mid-level save container, the
//! `user<N>.dat` progress record, the `users.dat` profile list, and the
//! byte-level `DataSync` layer they all go through.
//!
//! Path helpers mirror `GetAppDataPath(...)` call sites but stay free of any
//! filesystem access — `pvz-core` must run headless (AGENTS.md §3).

pub mod board_base;
pub mod convert;
pub mod board_save;
pub mod datasync;
pub mod entity;
pub mod player;
pub mod profile;
pub mod registry;
pub mod tails;
pub mod v4;

use crate::enums::GameMode;

/// ref: GetSavedGameName (LawnCommon.cpp:165-168)
pub fn saved_game_name(game_mode: GameMode, profile_id: i32) -> String {
    format!("userdata/game{profile_id}_{}.v4", game_mode as i32)
}

/// ref: GetLegacySavedGameName (LawnCommon.cpp:170-173) — the pre-v4 layout,
/// still deleted alongside the new one by `PlayerInfo::DeleteUserFiles`.
pub fn legacy_saved_game_name(game_mode: GameMode, profile_id: i32) -> String {
    format!("userdata/game{profile_id}_{}.dat", game_mode as i32)
}

/// ref: GetCurrentDaysSince2000 (LawnCommon.cpp:175-181)
///
/// `tm_year` is "years since 1900" and `tm_yday` is 0-based, exactly as
/// `localtime` fills them. Every division is C integer division (truncating
/// toward zero), which Rust's `/` on `i32` reproduces.
///
/// The stored value is a day counter, never a `time_t`, so `user*.dat` and
/// `users.dat` do not overflow in 2038 — that is the compatibility contract
/// AGENTS.md §5.3 refers to.
pub fn days_since_2000(tm_year: i32, tm_yday: i32) -> i32 {
    let dy = tm_year - 100;
    dy * 365 + (dy - 1) / 400 - (dy - 1) / 100 + (dy - 1) / 4 + tm_yday + 1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saved_game_paths_match_the_cpp_format() {
        assert_eq!(
            saved_game_name(GameMode::GamemodeAdventure, 3),
            "userdata/game3_0.v4"
        );
        assert_eq!(
            legacy_saved_game_name(GameMode::GamemodeChallengeWarAndPeas, 3),
            "userdata/game3_16.dat"
        );
    }

    #[test]
    fn days_since_2000_matches_the_reference_arithmetic() {
        // 2000-01-01: tm_year = 100, tm_yday = 0
        assert_eq!(days_since_2000(100, 0), 1);
        // 2000-12-31: tm_yday = 365 (leap year)
        assert_eq!(days_since_2000(100, 365), 366);
        // 2001-01-01: dy = 1 → 365 + 0 - 0 + 0 + 0 + 1
        assert_eq!(days_since_2000(101, 0), 366);
        // 2004-01-01 (leap year start): dy = 4 → 1460 + 0 - 0 + 0 + 0 + 1
        assert_eq!(days_since_2000(104, 0), 1461);
        // 2005-01-01: dy = 5 → 1825 + 0 - 0 + 1 + 0 + 1
        assert_eq!(days_since_2000(105, 0), 1827);
    }

    #[test]
    fn days_since_2000_keeps_counting_past_2038() {
        // 2038-01-19: tm_year = 138 (years since 1900), tm_yday = 18.
        // dy = 38 → 13870 + 0 - 0 + 9 + 18 + 1 = 13898.
        // The counter is a plain i32 day number, so it never wraps at the
        // 32-bit time_t boundary — that is what "fix the 2038 problem while
        // keeping compatibility" (README) means for the user files.
        assert_eq!(days_since_2000(138, 18), 13898);
    }

    #[test]
    fn days_since_2000_under_counts_leap_days_by_one() {
        // Quirk preserved from the C++: the (dy-1)/4 term counts leap days in
        // 2000..(1999+dy) but never adds the leap day of 2000 itself, so from
        // 2001 on the counter trails the real calendar by one day. Verified
        // against a calendar: 2001-01-01 really is day 367 after 2000-01-01.
        // Do NOT "fix" this — the value is written into every user file.
        assert_eq!(days_since_2000(100, 0), 1); // 2000-01-01, the one exact day
        assert_eq!(days_since_2000(101, 0), 366); // calendar says 367
        assert_eq!(days_since_2000(101, 0) - days_since_2000(100, 0), 365);
    }
}
