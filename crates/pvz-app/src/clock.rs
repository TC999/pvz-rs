//! The logic clock: how many 10 ms game ticks a frame is worth.
//!
//! The C++ does not tie the game to the frame rate. It keeps a millisecond
//! accumulator (mUpdateFTimeAcc) fed by the real clock, and runs one logic
//! update for every mFrameTime (= 10 ms) it has accumulated:
//!
//! * ref: SexyAppBase::UpdateFTimeAcc (SexyAppBase.cpp:2492-2507) --
//!   mUpdateFTimeAcc = std::min(mUpdateFTimeAcc + aDeltaTime, 200.0);
//! * ref: SexyAppBase::Process (SexyAppBase.cpp:2698-2704) --
//!   mUpdateFTimeAcc -= aFrameFTime;  (aFrameFTime == mFrameTime == 10)
//!
//! So a 151 fps display runs one tick every few frames, and a 30 fps display
//! runs three or four ticks per frame. The game always advances at 100 Hz,
//! which is what SECONDS_PER_UPDATE (0.01 s) in pvz-reanim assumes.
//!
//! The port earlier hard-coded "one tick every 6 redraws", which assumed a
//! 60 fps display: at 151 fps that ran the game at 25 Hz, a quarter of the
//! original speed. This module makes the tick count a function of elapsed
//! time instead, and is deliberately free of I/O so it can be tested against
//! a synthetic clock.
//!
//! ## The backlog and the debt
//!
//! Two separate amounts are tracked, because the C++ tracks two separate
//! members:
//!
//! * the *backlog* (mUpdateFTimeAcc) is the time banked towards the next
//!   tick. The C++ clamps it to 200 ms so a long stall cannot make the game
//!   burst through hundreds of ticks at once.
//! * the *debt* (mPendingUpdatesAcc) is the number of ticks that were due
//!   but could not be run yet. The C++ pays it back in the same frame:
//!
//!     ref: SexyAppBase::Process (SexyAppBase.cpp:2673-2690)
//!   mPendingUpdatesAcc += anUpdatesPerUpdateF;
//!   mPendingUpdatesAcc -= 1.0;
//!   while (mPendingUpdatesAcc >= 1.0) { DoUpdateFrames(); ... }
//!
//! Dropping the clamped time on the floor (which is what a plain
//! "clamp and forget" accumulator does) loses real game time: a 650 ms
//! stall would bank only 200 ms and the game would lose 450 ms. Keeping
//! the debt separate lets the clock pay it back over the following frames,
//! so the long-run tick rate stays at 100 Hz even across stalls.
//!
//! ## Resolution
//!
//! The accumulator counts **microseconds**, not milliseconds. The C++ reads
//! SDL_GetTicks(), whose resolution is a millisecond; the port reads
//! std::time::Instant, which is finer. Truncating each frame gap to whole
//! milliseconds would drop up to 1 ms per frame -- at 151 fps that is 151 ms
//! of game time lost every second, so the game would still run about 10%
//! slow. Keeping the sub-millisecond remainder is what makes the tick rate
//! come out at exactly 100 Hz.

/// The logic tick interval, in microseconds.
/// // ref: mFrameTime = 10 ms (SexyAppBase.cpp:239)
pub const TICK_INTERVAL_US: u64 = 10_000;

/// The ceiling on the accumulated backlog, in microseconds.
///
/// // ref: std::min(mUpdateFTimeAcc + aDeltaTime, 200.0) (SexyAppBase.cpp:2500)
/// The C++ clamps so that a long stall (a loading screen, a breakpoint)
/// cannot make the game try to catch up with thousands of ticks at once.
pub const MAX_BACKLOG_US: u64 = 200_000;

/// How many owed ticks a single call may pay back.
///
/// The C++ pays its whole backlog in one frame (SexyAppBase.cpp:2677-2688),
/// but its backlog only ever holds one frame's worth of delta. The port's
/// clamp can swallow a whole stall, so the repayment is spread out: a game
/// that froze for 480 ticks in a single frame would be worse than the stall
/// it is catching up from.
pub const MAX_REPAY_PER_CALL: u64 = 4;

/// The accumulator that turns elapsed time into logic ticks.
///
/// The C++ splits this across two members (mUpdateFTimeAcc for the
/// millisecond budget and mPendingUpdatesAcc for the fractional tick
/// remainder); this keeps a single microsecond counter for the budget and
/// a separate count for the debt, which is equivalent for the 10 ms tick
/// the game uses.
#[derive(Debug, Clone)]
pub struct LogicClock {
    /// The unspent time budget. // ref: mUpdateFTimeAcc
    backlog_us: u64,
    /// Ticks that were due but have not been paid back yet.
    /// // ref: mPendingUpdatesAcc (SexyAppBase.cpp:2673-2690)
    debt_ticks: u64,
    /// How many logic ticks have run since the clock was created.
    /// // ref: mUpdateCount
    pub tick_count: u64,
}

impl Default for LogicClock {
    fn default() -> Self {
        Self::new()
    }
}

impl LogicClock {
    pub fn new() -> Self {
        Self {
            backlog_us: 0,
            debt_ticks: 0,
            tick_count: 0,
        }
    }

    /// The unspent time budget, in microseconds. // ref: mUpdateFTimeAcc
    pub fn backlog_us(&self) -> u64 {
        self.backlog_us
    }

    /// Ticks still owed to the game. // ref: mPendingUpdatesAcc
    pub fn debt_ticks(&self) -> u64 {
        self.debt_ticks
    }

    /// Feed the clock the time that passed since the last call and report
    /// how many logic ticks it is worth.
    ///
    /// elapsed_us is the real time since the previous call. The *backlog* is
    /// clamped to MAX_BACKLOG_US exactly like the C++, but the time the
    /// clamp drops is not lost: it becomes debt, which the next calls pay
    /// back. That is what keeps the long-run tick rate at 100 Hz across a
    /// stall instead of silently losing game time.
    pub fn advance(&mut self, elapsed_us: u64) -> u32 {
        // ref: 2500 -- the clamp happens before the ticks are handed out
        let total = self.backlog_us.saturating_add(elapsed_us);
        if total > MAX_BACKLOG_US {
            // The part that does not fit the backlog is owed to the game.
            // The backlog keeps the first MAX_BACKLOG_US of the total; the
            // remainder is the time the clamp swallowed.
            let dropped = total - MAX_BACKLOG_US;
            self.debt_ticks += dropped / TICK_INTERVAL_US;
            self.backlog_us = MAX_BACKLOG_US;
        } else {
            self.backlog_us = total;
        }

        // The debt is paid back before new time is spent on fresh ticks, so
        // a stall is caught up rather than lost. The repayment is capped per
        // call: the C++ pays its backlog in the same frame, but it never has a
        // backlog to pay because its own clamp only ever sees one frame's
        // delta. Here the clamp can swallow a whole stall, so the repayment
        // is spread over the following frames -- paying it all at once would
        // freeze the game for hundreds of ticks in one frame, which is worse
        // than the stall was.
        let mut ticks = 0u64;
        let mut repaid = 0u64;
        while self.debt_ticks > 0 && repaid < MAX_REPAY_PER_CALL {
            self.debt_ticks -= 1;
            ticks += 1;
            repaid += 1;
        }
        while self.backlog_us >= TICK_INTERVAL_US {
            self.backlog_us -= TICK_INTERVAL_US;
            ticks += 1;
        }
        self.tick_count += ticks;
        ticks as u32
    }

    /// Drop the accumulated backlog without running any tick.
    ///
    /// // ref: if (mRelaxUpdateBacklogCount > 0) mUpdateFTimeAcc = 0;
    /// (SexyAppBase.cpp:2706) -- the C++ throws the backlog away while the
    /// player is idle, so the game does not fast-forward through a pause.
    pub fn relax(&mut self) {
        self.backlog_us = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One second of frames at the given rate.
    ///
    /// The frame boundaries are the exact rational ones: frame i ends at
    /// i * 1_000_000 / fps microseconds. Each frame therefore gets the exact
    /// share of the second it really spans (with the sub-microsecond
    /// remainder carried over), which is what a real clock reports -- not a
    /// truncated per-frame gap.
    fn ticks_in_one_second(frames_per_second: u64) -> u32 {
        let mut clock = LogicClock::new();
        let mut ticks = 0;
        let mut previous = 0u64;
        for frame in 1..=frames_per_second {
            let boundary = frame * 1_000_000 / frames_per_second;
            ticks += clock.advance(boundary - previous);
            previous = boundary;
        }
        ticks
    }

    #[test]
    fn a_ten_millisecond_gap_is_one_tick() {
        let mut clock = LogicClock::new();
        assert_eq!(clock.advance(10_000), 1);
        assert_eq!(clock.tick_count, 1);
        assert_eq!(clock.backlog_us(), 0);
    }

    #[test]
    fn a_short_gap_waits_for_the_rest() {
        let mut clock = LogicClock::new();
        assert_eq!(clock.advance(6_000), 0, "6 ms is not a whole tick yet");
        assert_eq!(clock.backlog_us(), 6_000);
        assert_eq!(
            clock.advance(4_000),
            1,
            "the leftover 4 ms completes the tick"
        );
        assert_eq!(clock.backlog_us(), 0);
    }

    #[test]
    fn the_game_runs_at_a_hundred_hertz_whatever_the_frame_rate() {
        // the frame rates the port has to survive: a fast display and a
        // slow one. All of them must produce 100 ticks per second.
        for frames_per_second in [30u64, 60, 151, 240] {
            assert_eq!(
                ticks_in_one_second(frames_per_second),
                100,
                "at {frames_per_second} fps the game must still tick 100 times a second"
            );
        }
    }

    #[test]
    fn a_millisecond_resolution_clock_would_lose_time() {
        // the bug this module avoids: truncating each frame gap to whole
        // milliseconds drops up to 1 ms per frame, so at 151 fps the game
        // would run about 10% slow.
        let mut truncated = LogicClock::new();
        let mut ticks = 0;
        for _ in 0..151 {
            ticks += truncated.advance(6_600 / 1000); // 6.6 ms -> 6 ms
        }
        assert!(
            ticks < 100,
            "a millisecond-resolution clock loses ticks: {ticks} in a second"
        );
    }

    #[test]
    fn a_stall_is_clamped_but_the_time_is_owed() {
        let mut clock = LogicClock::new();
        // Five seconds of stall: the backlog is clamped to 200 ms, so only
        // 20 ticks come out of the backlog right away. The other 480 are
        // recorded as debt rather than dropped -- the whole 5 s is still owed.
        let ticks = clock.advance(5_000_000);
        assert_eq!(
            ticks,
            20 + MAX_REPAY_PER_CALL as u32,
            "the backlog clamp bounds the immediate burst"
        );
        assert_eq!(
            clock.debt_ticks(),
            480 - MAX_REPAY_PER_CALL,
            "the dropped time is owed back, not lost"
        );
    }

    #[test]
    fn the_debt_is_paid_back_over_the_following_frames() {
        let mut clock = LogicClock::new();
        clock.advance(5_000_000);
        // the next frame pays a few debt ticks and spends its own time
        let ticks = clock.advance(6_000);
        assert_eq!(
            ticks, MAX_REPAY_PER_CALL as u32,
            "the debt is repaid gradually"
        );
        assert_eq!(clock.debt_ticks(), 480 - 2 * MAX_REPAY_PER_CALL);
        // after the debt is gone the clock is back to normal
        for _ in 0..200 {
            clock.advance(1);
        }
        assert_eq!(clock.debt_ticks(), 0);
    }

    #[test]
    fn a_stall_does_not_lose_game_time_over_the_long_run() {
        // the whole point: a stall must not cost the game any time. Five
        // seconds of stall is 500 ticks, and the clock must eventually
        // hand out all 500 of them.
        let mut clock = LogicClock::new();
        let mut ticks = clock.advance(5_000_000);
        // let the debt drain over the next frames
        for _ in 0..600 {
            ticks += clock.advance(1_000);
        }
        assert!(
            ticks >= 500,
            "a 5 s stall must be made up, not lost: {ticks} ticks"
        );
    }

    #[test]
    fn the_clamp_keeps_the_remainder() {
        let mut clock = LogicClock::new();
        // 210 ms: the backlog is clamped to 200 ms, so 20 ticks come out of
        // the backlog and the 10 ms the clamp swallowed is paid back as debt
        assert_eq!(clock.advance(210_000), 21, "20 from the backlog + 1 owed");
        assert_eq!(clock.debt_ticks(), 0, "the owed tick was paid back");
        // 190 ms fits entirely
        let mut clock = LogicClock::new();
        assert_eq!(clock.advance(190_000), 19);
        assert_eq!(clock.backlog_us(), 0);
        assert_eq!(clock.debt_ticks(), 0);
    }

    #[test]
    fn relaxing_drops_the_backlog() {
        let mut clock = LogicClock::new();
        clock.advance(25_000);
        assert_eq!(clock.backlog_us(), 5_000);
        clock.relax();
        assert_eq!(clock.backlog_us(), 0);
    }

    #[test]
    fn the_tick_counter_only_moves_with_the_ticks() {
        let mut clock = LogicClock::new();
        clock.advance(9_000);
        assert_eq!(clock.tick_count, 0);
        clock.advance(1_000);
        assert_eq!(clock.tick_count, 1);
        clock.advance(35_000);
        assert_eq!(clock.tick_count, 4);
    }
}
