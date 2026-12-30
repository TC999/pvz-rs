//! Zombie movement, speed modifiers and eating.
//!
//! Clean-room translation of `src/Lawn/Zombie.cpp` movement cores:
//! `UpdateZombieWalking` (4104-4217), `UpdateZombiePosition` (4251-4282),
//! `ZombieNotWalking` (3954-4021), `IsWalkingBackwards` (5074-5102),
//! `IsMovingAtChilledSpeed` (6589+; the dancer leader/follower sync needs
//! the Board's zombie registry and lands with the Board batch),
//! `IsImmobilizied` (6584-6587), `StartEating`/`StopEating` (6715-6798),
//! `CHILLED_SPEED_FACTOR` (Zombie.cpp:70).

use crate::enums::{ZombieHeight, ZombiePhase, ZombieType};
use crate::zombie::Zombie;

/// ref: CHILLED_SPEED_FACTOR (Zombie.cpp:70)
pub const CHILLED_SPEED_FACTOR: f32 = 0.4;

/// How long the newspaper zombie stays in PHASE_NEWSPAPER_MADDENING.
///
/// // ref: DropShield (7568) plays `anim_gasp` once-and-hold at 8 fps and
/// UpdateZombieNewspaper (1693) waits for its first loop. The gasp layer in
/// `Zombie_paper.reanim` spans 13 non-blank frames (indices 132..=144), so
/// the C++ loop completes on the 163rd update (13 / 8 * 100 = 162.5).
pub const NEWSPAPER_GASP_TICKS: i32 = 163;

/// How long the balloon zombie stays in PHASE_BALLOON_POPPING.
///
/// // ref: LandFlyer (1648) plays `anim_pop` once-and-hold at 24 fps and
/// UpdateZombieFlyer (1672-1680) waits for its first loop. `anim_pop` in
/// `Zombie_balloon.reanim` spans 28 non-blank frames (indices 31..=58), so
/// the C++ loop completes on the 117th update (28 / 24 * 100 = 116.7).
pub const BALLOON_POP_TICKS: i32 = 117;

/// How long the digger stays in PHASE_DIGGER_STUNNED.
///
/// // ref: UpdateZombieDigger (Zombie.cpp:2799-2806) waits for the body
/// reanim's `mLoopCount > 1` after `PlayZombieReanim("anim_dizzy", LOOP, 10,
/// 12.0f)`. The `anim_dizzy` layer in `Zombie_digger.reanim` spans 21
/// non-blank frames (indices 179..=199) at 12 fps, so one loop is
/// 21 / 12 * 100 = 175 ticks and two completed loops are 350.
pub const DIGGER_STUNNED_TICKS: i32 = 350;

impl Zombie {
    /// ref: Zombie::IsOnBoard (Zombie.cpp:4284-4293) -- the intro's street
    /// props and the UI zombies are not on the board, so `UpdatePlaying`
    /// (and its walking/position update) never runs for them; only the
    /// reanimation plays.
    pub fn is_on_board(&self) -> bool {
        self.from_wave != crate::level_end::ZOMBIE_WAVE_CUTSCENE
            && self.from_wave != crate::level_end::ZOMBIE_WAVE_UI
    }

    /// ref: IsImmobilizied (6584-6587) — ice-trapped or buttered
    pub fn is_immobilized(&self) -> bool {
        self.ice_trap_counter > 0 || self.buttered_counter > 0
    }

    /// ref: IsMovingAtChilledSpeed (6589-6624). The dancer leader/follower
    /// sync needs the Board registry; the per-zombie half is exact here.
    pub fn is_moving_at_chilled_speed(&self) -> bool {
        self.chilled_counter > 0
    }

    /// ref: ZombieNotWalking (3954-4021) — eating, immobilized, or in any of
    /// the action phases
    pub fn zombie_not_walking(&self) -> bool {
        if self.is_eating || self.is_immobilized() {
            return true;
        }

        if matches!(
            self.zombie_phase,
            ZombiePhase::PhaseJackInTheBoxPopping
                | ZombiePhase::PhaseNewspaperMaddening
                | ZombiePhase::PhaseGargantuarThrowing
                | ZombiePhase::PhaseGargantuarSmashing
                | ZombiePhase::PhaseCatapultLaunching
                | ZombiePhase::PhaseCatapultReloading
                | ZombiePhase::PhaseDiggerRising
                | ZombiePhase::PhaseDiggerTunnelingPauseWithoutAxe
                | ZombiePhase::PhaseDiggerRiseWithoutAxe
                | ZombiePhase::PhaseDiggerStunned
                | ZombiePhase::PhaseDancerSnappingFingers
                | ZombiePhase::PhaseDancerSnappingFingersWithLight
                | ZombiePhase::PhaseDancerSnappingFingersHold
                | ZombiePhase::PhaseDancerRising
                | ZombiePhase::PhaseImpGettingThrown
                | ZombiePhase::PhaseImpLanding
                | ZombiePhase::PhaseLadderPlacing
                | ZombiePhase::PhaseDancerRaiseLeft1
                | ZombiePhase::PhaseDancerWalkToRaise
                | ZombiePhase::PhaseDancerRaiseLeft2
        ) {
            return true;
        }

        if matches!(
            self.zombie_height,
            ZombieHeight::HeightInToChimney
                | ZombieHeight::HeightGettingBungeeDropped
                | ZombieHeight::HeightZombiquarium
        ) {
            return true;
        }

        if self.zombie_type == ZombieType::ZombieBungee
            || self.zombie_type == ZombieType::ZombieBoss
        {
            return true;
        }

        false
    }

    /// ref: IsWalkingBackwards (5074-5102)
    pub fn is_walking_backwards(&self) -> bool {
        if self.mind_controlled {
            return true;
        }
        if self.zombie_height == ZombieHeight::HeightZombiquarium {
            // the zombiquarium swim direction encodes forward/backward
            if !(1.5707964..=4.712389).contains(&self.vel_z) {
                return true;
            }
        }
        if self.zombie_type == ZombieType::ZombieDigger {
            if matches!(
                self.zombie_phase,
                ZombiePhase::PhaseDiggerRising
                    | ZombiePhase::PhaseDiggerStunned
                    | ZombiePhase::PhaseDiggerWalking
            ) {
                return true;
            }
            if matches!(
                self.zombie_phase,
                ZombiePhase::PhaseZombieDying
                    | ZombiePhase::PhaseZombieBurned
                    | ZombiePhase::PhaseZombieMowered
            ) {
                return self.has_object;
            }
            return false;
        }
        // yeti walks backwards after dropping its object
        self.zombie_type == ZombieType::ZombieYeti && !self.has_object
    }

    /// ref: Zombie::ZombieTargetLeadX (Zombie.cpp:3932-3952) -- where the
    /// zombie's horizontal center will be after `time` seconds, used by the
    /// squash to aim its leap. A chilled zombie predicts at the chilled
    /// speed, a backwards walker flips the sign, and a zombie that cannot
    /// walk (eating / immobilized / mid-action) predicts no movement.
    pub fn zombie_target_lead_x(&self, time: f32) -> f32 {
        let mut speed = self.vel_x;
        if self.chilled_counter > 0 {
            speed *= CHILLED_SPEED_FACTOR;
        }
        if self.is_walking_backwards() {
            speed = -speed;
        }
        if self.zombie_not_walking() {
            speed = 0.0;
        }
        let rect = self.rect();
        let current_center = rect.x as f32 + rect.width as f32 / 2.0;
        current_center - speed * time
    }

    /// ref: UpdateZombieWalking (4104-4217). The reanimation track-velocity
    /// path needs the view; the logic layer uses `vel_x` directly (the
    /// Board's zombie registry wires track velocity in M5). Returns the new
    /// pos_x so the caller can observe it.
    pub fn update_zombie_walking(&mut self) -> f32 {
        if self.zombie_not_walking() {
            return self.pos_x;
        }

        // ref: Animate (5013-5018) + UpdateZombieWalking (4190-4197) -- the
        // C++ advances an animation counter every tick and only moves the zombie
        // on the walk frames of its cycle (mFrame 0-2 and 6-8 of the 12-frame
        // normal-zombie cycle). The port used to move every tick, so a zombie
        // covered twice the ground per second -- that is the "too fast" the
        // player reported.
        self.anim_counter += 1;
        let cycle = 12 * self.anim_ticks_per_frame.max(1);
        if self.anim_counter >= cycle {
            self.anim_counter -= cycle;
        }
        self.frame = self.anim_counter / self.anim_ticks_per_frame.max(1);
        // ref: 4175-4197 -- the frame gate is only the fallback for a zombie
        // whose reanimation cannot report its ground speed. The action phases
        // listed there (the vault, the dolphin jump, the digger's tunnel) move
        // on every tick; the pole vaulter's whole jump distance is spread over
        // its jump animation, so gating it on the walk frames would leave it
        // short of the plant it vaults.
        let action_phase = matches!(
            self.zombie_phase,
            ZombiePhase::PhasePolevaulterInVault
                | ZombiePhase::PhaseDolphinInJump
                | ZombiePhase::PhaseDiggerTunneling
                | ZombiePhase::PhaseSnorkelIntoPool
                // ref: 4127-4147 -- the moonwalk layer exists, so the C++ takes
                // the `_ground` velocity branch and moves on every tick (the
                // frame gate is only the no-reanimation fallback).
                | ZombiePhase::PhaseDancerDancingIn
        );
        // ref: 4122-4126 -- the zamboni moves on every tick at its own speed;
        // only the ordinary walkers whose ground speed is read off the
        // reanimation are frame-gated in this port.
        let zamboni = self.zombie_type == ZombieType::ZombieZamboni;
        // ref: 4113-4121 -- a bouncing pogo takes the IsBouncingPogo() speed
        // branch before the `_ground` track, so it moves on every tick; the
        // walk-frame gate below only models the ground-track walkers.
        let bouncing_pogo = self.is_bouncing_pogo();
        if !action_phase
            && !zamboni
            && !bouncing_pogo
            && !(matches!(self.frame, 0..=2 | 6..=8))
        {
            return self.pos_x;
        }

        // ref: 4113-4138 — phases exempt from the chill factor vs. those
        // that apply it
        let speed = if matches!(
            self.zombie_phase,
            ZombiePhase::PhaseBalloonFlying
                | ZombiePhase::PhaseDolphinRiding
                | ZombiePhase::PhaseSnorkelWalkingInPool
        ) || self.zombie_type == ZombieType::ZombieCatapult
        {
            let s = self.vel_x;
            if self.is_moving_at_chilled_speed() {
                s * CHILLED_SPEED_FACTOR
            } else {
                s
            }
        } else if matches!(
            self.zombie_phase,
            ZombiePhase::PhaseDiggerTunneling
                | ZombiePhase::PhaseDolphinInJump
                | ZombiePhase::PhasePolevaulterInVault
                | ZombiePhase::PhaseSnorkelIntoPool
                // ref: 4127-4130 -- the ground-track speed is not chilled
                | ZombiePhase::PhaseDancerDancingIn
        ) || self.zombie_type == ZombieType::ZombieZamboni
            || self.is_bobsled_team_with_sled()
        {
            self.vel_x
        } else {
            let s = self.vel_x;
            if self.is_moving_at_chilled_speed() {
                s * CHILLED_SPEED_FACTOR
            } else {
                s
            }
        };

        // ref: 4127-4147 + 6683-6692 -- the moonwalk's `_ground` track moves
        // backwards (x -68.8 over 27 frames at 24 fps, so -0.51 px/tick after
        // the 0.8 scale) and the C++ adds it (`mPosX += aSpeed`), which walks
        // the dancer INTO the lawn. The port has no reanimation here, so the
        // same distance comes from the positive `vel_x` subtracted like an
        // ordinary walker.
        // ref: 4140-4147 -- backwards walkers advance instead of retreat
        if self.is_walking_backwards() {
            self.pos_x += speed;
        } else {
            self.pos_x -= speed;
        }
        self.pos_x
    }

    /// ref: Zombie::RiseFromGrave (Zombie.cpp:8184-8264) -- the logic half:
    /// position the zombie over its grave, drop it below the lawn and start
    /// PHASE_RISING_FROM_GRAVE. The particle/foley half is the board's
    /// (see `gameplay::rise_zombie_from_grave`).
    ///
    /// In the pool the rise starts deeper (-150) and is shorter (50 ticks);
    /// elsewhere the zombie starts at CLIP_HEIGHT_OFF (-200) for 150 ticks.
    pub fn rise_from_grave(&mut self, grid_x: i32, pos_y: f32, row: i32, in_pool: bool) {
        // ref: 8188-8192 -- GridToPixelX(theCol, mRow) - 25, the row's y
        self.pos_x = (grid_x * 80 + crate::constants::LAWN_XMIN) as f32 - 25.0;
        self.pos_y = pos_y;
        self.set_row(row);
        self.altitude = -200.0; // ref: CLIP_HEIGHT_OFF
        self.zombie_phase = ZombiePhase::PhaseRisingFromGrave;
        self.phase_counter = 150;
        if in_pool {
            // ref: 8199-8202
            self.altitude = -150.0;
            self.in_pool = true;
            self.phase_counter = 50;
            self.zombie_height = ZombieHeight::HeightZombieNormal;
        }
    }

    /// ref: Zombie::UpdateZombieRiseFromGrave (Zombie.cpp:3042-3070) -- the
    /// rise climbs out of the ground while the phase counter runs down; at 0
    /// the zombie is back to PHASE_ZOMBIE_NORMAL (and, on the roof, raised
    /// onto the high ground).
    pub fn update_zombie_rise_from_grave(&mut self) {
        if self.in_pool {
            // ref: 3044-3047 -- PvzpAnimateCurve(50, 0, mPhaseCounter, -150, -40, CURVE_LINEAR) * mScaleZombie
            self.altitude = crate::curve::animate_curve_f32(
                50,
                0,
                self.phase_counter,
                -150.0,
                -40.0,
                crate::enums::PvzpCurves::CurveLinear,
            ) * self.scale_zombie;
        } else {
            // ref: 3048-3051 -- PvzpAnimateCurve(50, 0, mPhaseCounter, -200, 0, CURVE_LINEAR)
            self.altitude = crate::curve::animate_curve_f32(
                50,
                0,
                self.phase_counter,
                -200.0,
                0.0,
                crate::enums::PvzpCurves::CurveLinear,
            );
        }

        if self.phase_counter == 0 {
            // ref: 3053-3069
            self.zombie_phase = ZombiePhase::PhaseZombieNormal;
            if self.on_high_ground {
                self.altitude = crate::constants::HIGH_GROUND_HEIGHT as f32;
            }
        }
    }

    /// ref: Zombie::SetRow (Zombie.cpp:8176-8182)
    pub fn set_row(&mut self, row: i32) {
        self.row = row;
        self.render_order = crate::board::Board::zombie_render_order(row, 4);
    }

    /// ref: Zombie::IsOnHighGround (Zombie.cpp:6962-6965) -- the square under
    /// the zombie's front edge (`mX + 75`) on its row.
    pub fn is_on_high_ground(&self, board: &dyn ZombieBoard) -> bool {
        self.is_on_board()
            && board.is_high_ground_at_pixel(self.pos_x as i32 + 75, self.pos_y as i32, self.row)
    }

    /// ref: Zombie::GetPosYBasedOnRow (Zombie.cpp:7999-8024) -- the row's
    /// baseline plus the high-ground bookkeeping.
    ///
    /// The C++ returns `Board::GetPosYBasedOnRow(mPosX + 40, row) - 30` (and
    /// another -30/-16 for balloon/pogo). The port keeps the board row line in
    /// `Zombie::pos_y`; the type/row offsets are applied by the view's
    /// `zombie_row_y_offset`, so the logic helper returns the line itself.
    pub fn get_pos_y_based_on_row(&mut self, board: &dyn ZombieBoard, row: i32) -> f32 {
        if !self.is_on_board() {
            return 0.0;
        }
        if self.is_on_high_ground(board) {
            if self.altitude < crate::constants::HIGH_GROUND_HEIGHT as f32 {
                self.zombie_height = ZombieHeight::HeightUpToHighGround;
            }
            self.on_high_ground = true;
        }
        board.pos_y_based_on_row(self.pos_x + 40.0, row)
    }

    /// ref: Zombie::CheckForHighGround (Zombie.cpp:6967-6982)
    pub fn check_for_high_ground(&mut self, board: &dyn ZombieBoard) {
        if self.zombie_height != ZombieHeight::HeightZombieNormal
            || self.zombie_type == ZombieType::ZombieBungee
        {
            return;
        }
        let is_high = self.is_on_high_ground(board);
        if !self.on_high_ground && is_high {
            self.zombie_height = ZombieHeight::HeightUpToHighGround;
            self.on_high_ground = true;
        } else if self.on_high_ground && !is_high {
            self.zombie_height = ZombieHeight::HeightDownOffHighGround;
        }
    }

    /// ref: Zombie::UpdateZombieHighGround (Zombie.cpp:3296-3320)
    pub fn update_zombie_high_ground(&mut self) {
        if self.zombie_type == ZombieType::ZombiePogo {
            return;
        }
        if self.zombie_height == ZombieHeight::HeightUpToHighGround {
            self.altitude += 1.0;
            if self.altitude >= crate::constants::HIGH_GROUND_HEIGHT as f32 {
                self.altitude = crate::constants::HIGH_GROUND_HEIGHT as f32;
                self.zombie_height = ZombieHeight::HeightZombieNormal;
            }
        } else if self.zombie_height == ZombieHeight::HeightDownOffHighGround {
            self.altitude -= 1.0;
            if self.altitude <= 0.0 {
                self.altitude = 0.0;
                self.zombie_height = ZombieHeight::HeightZombieNormal;
                self.on_high_ground = false;
            }
        }
    }

    /// ref: Zombie::UpdateZamboni (Zombie.cpp:4023-4052) -- the zamboni's own
    /// per-tick action: its speed curve and the ice trail it leaves behind.
    ///
    /// Before x = 400 it accelerates into a cruise by the linear curve
    /// 0.25 -> 0.05 (700 -> 300, clamped); once its tyres are popped it
    /// instead bleeds its speed off 0.0005 per tick. Every tick it pushes the
    /// ice front forward to its nose (+118) and refreshes the row's 3000-tick
    /// melt timer; on Bobsled Bonanza the ice never melts (INT_MAX).
    pub fn update_zamboni(&mut self, board: &mut dyn ZombieBoard) {
        if self.pos_x > 400.0 && !self.flat_tires {
            // ref: 4027 -- PvzpAnimateCurveFloat(700, 300, mPosX, 0.25, 0.05,
            // CURVE_LINEAR). The C++ signature takes the age as an int, so the
            // float mPosX is truncated here too.
            self.vel_x = crate::curve::animate_curve_f32(
                700,
                300,
                self.pos_x as i32,
                0.25,
                0.05,
                crate::enums::PvzpCurves::CurveLinear,
            );
        } else if self.flat_tires && self.vel_x > 0.0005 {
            // ref: 4029-4032 -- a flat-tyred zamboni coasts to a stop
            self.vel_x -= 0.0005;
        }

        // ref: 4034-4051 -- the ice front sits 118 px ahead of the body and is
        // clamped to the board (500 on the roof, 25 elsewhere).
        let mut an_ice_x = self.pos_x as i32 + 118;
        if board.stage_has_roof() {
            an_ice_x = an_ice_x.max(500);
        } else {
            an_ice_x = an_ice_x.max(25);
        }
        board.zamboni_ice_trail(self.row, an_ice_x);
    }

    /// ref: UpdateZombiePosition (4251-4282) — vertical settle toward the row
    /// baseline and the blow-away drift. Returns Some(false) when the zombie
    /// blew off the board (DieWithLoot).
    pub fn update_zombie_position(&mut self, pos_y_based_on_row: f32) -> Option<bool> {
        self.update_zombie_position_inner(Some(pos_y_based_on_row), None)
    }

    /// ref: UpdateZombiePosition (4251-4282) with the board in hand, so the
    /// `GetPosYBasedOnRow` high-ground side effects run at the same point.
    pub fn update_zombie_position_on_board(&mut self, board: &mut dyn ZombieBoard) -> Option<bool> {
        self.update_zombie_position_inner(None, Some(board))
    }

    fn update_zombie_position_inner(
        &mut self,
        fixed_y: Option<f32>,
        mut board: Option<&mut dyn ZombieBoard>,
    ) -> Option<bool> {
        // ref: 4253-4255 — bungee/boss/grave-riser/zombiquarium skip position
        if self.zombie_type == ZombieType::ZombieBungee
            || self.zombie_type == ZombieType::ZombieBoss
            || self.zombie_phase == ZombiePhase::PhaseRisingFromGrave
            || self.zombie_height == ZombieHeight::HeightZombiquarium
        {
            return Some(true);
        }

        self.update_zombie_walking();

        // ref: 4258 -- CheckForZombieStep runs right after the walk, before
        // the blow-away drift and the vertical settle.
        if let Some(board) = board.as_deref_mut() {
            board.check_for_zombie_step(self);
        }

        // ref: 4260-4268 — blover blow-away drift
        if self.blowing_away {
            self.pos_x += 10.0;
            if self.pos_x as i32 > 850 {
                return Some(false); // DieWithLoot
            }
        }

        // ref: 4270-4281 — settle vertically toward the row baseline
        if self.zombie_height == ZombieHeight::HeightZombieNormal {
            let desired_y = match (board.as_deref(), fixed_y) {
                (Some(board), _) => self.get_pos_y_based_on_row(board, self.row),
                (None, Some(y)) => y,
                (None, None) => self.pos_y,
            };
            if self.pos_y < desired_y {
                self.pos_y += (desired_y - self.pos_y).min(1.0);
            } else if self.pos_y > desired_y {
                self.pos_y -= (self.pos_y - desired_y).min(1.0);
            }
        }
        Some(true)
    }

    /// ref: StartEating (6715-6745) — the flag flip is the logic core; the
    /// reanimation/door-arms swap is a view effect.
    pub fn start_eating(&mut self) {
        if self.is_eating {
            return;
        }
        self.is_eating = true;
    }

    /// ref: StopEating (6793-6798)
    pub fn stop_eating(&mut self) {
        if !self.is_eating {
            return;
        }
        self.is_eating = false;
    }

    /// ref: Zombie::DragUnder (Zombie.cpp:3072-3077) -- the tangle kelp's
    /// victim: stop eating and sink further under the water.
    pub fn drag_under(&mut self) {
        self.zombie_height = ZombieHeight::HeightDraggedUnder;
        self.stop_eating();
    }

    /// The zombie's per-tick logic -- the dispatcher the board calls.
    ///
    /// ref: Zombie::Update (Zombie.cpp:4304-4390). The C++ branches on the
    /// phase first, then on the scene:
    ///
    /// * PHASE_ZOMBIE_BURNED -> UpdateBurn (the burning animation runs
    ///   until the body health is gone),
    /// * PHASE_ZOMBIE_MOWERED -> UpdateMowered,
    /// * PHASE_ZOMBIE_DYING -> UpdateDeath plus UpdateZombieWalking
    ///   (the corpse keeps sliding),
    /// * otherwise -> UpdatePlaying (the live zombie).
    ///
    /// The live branch is the one that matters for the port so far: it counts
    /// down the chill / butter / ice-trap timers and, when the zombie is not
    /// immobilized, runs the actions and the position update.
    ///
    /// UpdateZombiePool / UpdateZombieHighGround / UpdateZombieFalling live
    /// behind `update_zombie_actions`; the pogo's UpdateZombiePogo runs after
    /// UpdatePlaying, as in the C++ (4359-4366), through
    /// `update_zombie_pogo_action`.
    pub fn update(&mut self, board: &mut dyn ZombieBoard, zombie_index: usize) {
        match self.zombie_phase {
            // ref: 4325-4328 -- the burning zombie runs the burn animation
            ZombiePhase::PhaseZombieBurned => {
                // ref: UpdateBurn (4295-4302) -- the phase counter runs down;
                // at zero the board's update loop runs DieWithLoot (the zombie
                // cannot reach the board's die pipeline from its own update).
                self.phase_counter -= 1;
            }
            // ref: 4329-4332 -- the mowed zombie
            ZombiePhase::PhaseZombieMowered => {
                // UpdateMowered -- the mower carries it off the board
            }
            // ref: 4333-4337 -- the dying zombie still slides to a stop
            ZombiePhase::PhaseZombieDying => {
                // ref: UpdateDeath (9251-9269) -- a flat-tyred zamboni burns
                // its 280-tick wheelie down here; the explosion itself is the
                // board's half (it needs the particle queue and the loot).
                if self.zombie_type == ZombieType::ZombieZamboni && self.phase_counter > 0 {
                    self.phase_counter -= 1;
                }
                self.update_zombie_walking();
            }
            _ => {
                // ref: 4340-4343 -- the phase counter ticks down in Update
                // itself, before the IsOnBoard() gate, so off-board zombies
                // (the cutscene / seed-chooser street previews) also advance
                // their phases. In particular a street-preview pogo needs its
                // counter to run or its altitude stays frozen in mid-air.
                if self.phase_counter > 0 && !self.is_immobilized() {
                    self.phase_counter -= 1;
                }
                // ref: 4354-4357 -- only an on-board zombie runs UpdatePlaying;
                // the cut scene's street props (ZOMBIE_WAVE_CUTSCENE/UI) are
                // off-board, so they play their reanim but never walk
                if self.is_on_board() {
                    self.update_playing(board, zombie_index);
                }
                // ref: 4359-4366 -- UpdateZombieBungee / UpdateZombiePogo run
                // outside UpdatePlaying, after it and before Animate, for
                // every live zombie (the pogo path checks IsOnBoard itself for
                // the plant target and the sample).
                if self.zombie_type == ZombieType::ZombiePogo {
                    board.update_zombie_pogo_action(self);
                }
            }
        }

        // ref: Zombie::Update (Zombie.cpp:4371-4387) -- these counters tick
        // down on every update, whatever the phase:
        //   - mJustGotShotCounter decrements unconditionally (it may go
        //     negative; only `> 0` draws the white flash). Missing this made
        //     a shot zombie stay white forever instead of flashing once.
        //   - the shield flash/recoil counters stop at zero.
        //   - the death fade counts down and reaps the zombie at zero. The
        //     *start* of the fade (setting `zombie_fade` to 100) is view-driven:
        //     the app seeds it when the `anim_death` reanimation loops.
        self.just_got_shot_counter -= 1;
        if self.shield_just_got_shot_counter > 0 {
            self.shield_just_got_shot_counter -= 1;
        }
        if self.shield_recoil_counter > 0 {
            self.shield_recoil_counter -= 1;
        }
        self.update_death_fade();
    }

    /// ref: Zombie::UpdatePlaying (Zombie.cpp:4576-4700) -- the live zombie's
    /// per-tick work.
    pub fn update_playing(&mut self, board: &mut dyn ZombieBoard, zombie_index: usize) {
        // ref: UpdatePlaying (4580-4608) -- the groan timer is the first thing
        // the live branch does (the board owns the RNG and the sound queue)
        board.tick_zombie_groan(self);
        // ref: 4610-4618 -- the ice trap releases when its counter runs out
        if self.ice_trap_counter > 0 {
            self.ice_trap_counter -= 1;
            if self.ice_trap_counter == 0 {
                // ref: 4613-4617 -- RemoveIceTrap + the shatter puff
                self.remove_ice_trap();
                board.ice_trap_released(self);
            }
        }
        // ref: 4619-4626 -- the chill expires (and the anim speed returns to
        // normal; the speed factor itself lives in `update_zombie_walking`)
        if self.chilled_counter > 0 {
            self.chilled_counter -= 1;
        }
        // ref: 4627-4634 -- the butter expires
        if self.buttered_counter > 0 {
            self.buttered_counter -= 1;
        }

        // ref: 4636-4640 -- a zombie rising from a grave has its own path
        if self.zombie_phase == ZombiePhase::PhaseRisingFromGrave {
            // C++ UpdateZombieRiseFromGrave tests IsOnHighGround() live; keep
            // the cached field in step with the board for the draw path too.
            self.on_high_ground = self.is_on_high_ground(&*board);
            self.update_zombie_rise_from_grave();
            return;
        }

        // ref: 4642-4650 -- the actions and the position move only run when
        // the zombie is not frozen in place
        if !self.is_immobilized() {
            // ref: 4644 -- UpdateActions (4428-4478): the per-height and
            // per-type branches. The pole vaulter's vault is the one ported so
            // far; it runs before the position update, exactly like the C++.
            board.update_zombie_actions(zombie_index, self);
            // ref: 4645-4649 -- UpdateZombiePosition (with its GetPosY side
            // effects), then CheckForHighGround.
            // ref: 4260-4268 -- a blover-blown zombie that drifts past
            // x=850 dies with loot (which also runs TrySpawnLevelAward). The
            // position update reports that as Some(false); ignoring the
            // return left the zombie stuck off-screen and the level unended.
            if self.update_zombie_position_on_board(&mut *board) == Some(false) {
                self.dead = true;
                board.die_with_loot(zombie_index);
                return;
            }
            // ref: 4647 -- CheckForPool runs between the position update and
            // CheckForHighGround
            board.check_for_pool(self);
            self.check_for_high_ground(&*board);
        }
    }

    /// ref: Zombie::UpdateZombiePool (3262-3294) -- the pool height
    /// transitions: sinking into the pool to -40 * scale, rising out of it to
    /// zero, and the tangle kelp dragging the body further under.
    ///
    /// Returns true when the pool entry finished and the C++ calls
    /// `StartWalkAnim(0)` (which picks the walk speed).
    pub fn update_zombie_pool(&mut self) -> bool {
        match self.zombie_height {
            ZombieHeight::HeightOutOfPool => {
                self.altitude += 1.0;
                if self.zombie_type == ZombieType::ZombieSnorkel {
                    self.altitude += 1.0;
                }
                if self.altitude >= 0.0 {
                    self.altitude = 0.0;
                    self.zombie_height = ZombieHeight::HeightZombieNormal;
                    self.in_pool = false;
                }
                false
            }
            ZombieHeight::HeightInToPool => {
                self.altitude -= 1.0;
                let depth = -40.0 * self.scale_zombie;
                if self.altitude <= depth {
                    self.altitude = depth;
                    self.zombie_height = ZombieHeight::HeightZombieNormal;
                    return true;
                }
                false
            }
            ZombieHeight::HeightDraggedUnder => {
                self.altitude -= 1.0;
                false
            }
            _ => false,
        }
    }

    /// ref: Zombie::UpdateZombieFalling (3322-3340) -- fall one pixel a tick
    /// until the ground (or the high-ground step) is reached.
    pub fn update_zombie_falling(&mut self, on_high_ground: bool) {
        self.altitude -= 1.0;
        if self.zombie_phase == ZombiePhase::PhasePolevaulterPreVault {
            self.altitude -= 1.0;
        }
        let ground = if on_high_ground {
            crate::constants::HIGH_GROUND_HEIGHT as f32
        } else {
            0.0
        };
        if self.altitude <= ground {
            self.altitude = ground;
            self.zombie_height = ZombieHeight::HeightZombieNormal;
        }
    }

    /// ref: Zombie.cpp:4380-4386 -- the death fade countdown. The app seeds
    /// `zombie_fade` when the dying zombie's death animation completes one
    /// loop; here it counts down to zero and reaps the zombie.
    pub fn update_death_fade(&mut self) {
        if self.zombie_fade > 0 {
            self.zombie_fade -= 1;
            if self.zombie_fade == 0 {
                // ref: DieNoLoot (7419-7442) -- the body is gone; mark the
                // zombie dead so the board skips it and the draw reaps it.
                self.dead = true;
            }
        }
    }
}

/// Board services the zombie needs.
///
/// The zombie only asks the board for geometry (the row's baseline) and the
/// deterministic RNG; everything else is per-zombie state.
pub trait ZombieBoard {
    /// ref: Board::GetPosYBasedOnRow (Board.cpp:8863-8877)
    fn pos_y_based_on_row(&self, pos_x: f32, row: i32) -> f32;
    /// ref: Board::mGridSquareType[PixelToGridXKeepOnBoard(px + 75, py)][row]
    /// == GRIDSQUARE_HIGH_GROUND (Zombie.cpp:6962-6965).
    fn is_high_ground_at_pixel(&self, _pixel_x: i32, _pixel_y: i32, _row: i32) -> bool {
        false
    }
    /// ref: UpdateActions (Zombie.cpp:4428-4478) -- the per-type action branch,
    /// which the C++ runs before the position update. The pole vaulter's jump
    /// is the only one ported so far; a board without plants (the tests) keeps
    /// the default no-op.
    fn update_zombie_actions(&mut self, _zombie_index: usize, _zombie: &mut Zombie) {}
    /// ref: Zombie::UpdatePlaying (4580-4608) -- the groan timer: the board
    /// owns the random count check, the little-trouble pitch roll and the
    /// sound queue; a stub board keeps the default no-op.
    fn tick_zombie_groan(&mut self, _zombie: &mut Zombie) {}
    /// ref: Zombie::CheckForPool (6920-6960) -- the board half needs the pool
    /// square test, the ice-trap counter, the splash particles and the walk
    /// speed reroll; a board without a pool (the tests) does nothing.
    fn check_for_pool(&mut self, _zombie: &mut Zombie) {}
    /// ref: Zombie::UpdatePlaying (Zombie.cpp:4613-4617) -- the ice block
    /// shatters when the trap timer runs out; the C++ spawns
    /// PARTICLE_ICE_TRAP_RELEASE attached at (+75, +106). A board without
    /// particles (the tests) keeps the default no-op.
    fn ice_trap_released(&mut self, _zombie: &Zombie) {}
    /// ref: Board::StageHasRoof -- whether this board has the roof pitch.
    fn stage_has_roof(&self) -> bool {
        false
    }
    /// ref: Zombie::UpdateZamboni (Zombie.cpp:4034-4051) -- push the row's ice
    /// front forward and refresh its melt timer. The board holds the ice rows.
    fn zamboni_ice_trail(&mut self, _row: i32, _an_ice_x: i32) {}
    /// ref: Zombie::CheckForZombieStep (Zombie.cpp:4243-4249) -- the zamboni /
    /// catapult drive-over check. The board owns the plants it runs over.
    fn check_for_zombie_step(&mut self, _zombie: &mut Zombie) {}
    /// ref: Zombie::UpdateZombiePosition (Zombie.cpp:4260-4268) -- a zombie
    /// blown off the right edge runs DieWithLoot (DieNoLoot + DropLoot), which
    /// also resolves the level award. The core `Board` overrides this; a stub
    /// board keeps the default no-op.
    fn die_with_loot(&mut self, _zombie_index: usize) {}
    /// ref: Zombie::UpdateZombiePogo (Zombie.cpp:1430-1520) -- the pogo's
    /// bounce, called from `Zombie::Update` after UpdatePlaying (4359-4366).
    /// The core `Board` runs the gameplay implementation; a stub board
    /// without plants or sounds keeps the default no-op.
    fn update_zombie_pogo_action(&mut self, _zombie: &mut Zombie) {}
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::enums::{HelmType, ShieldType};

    fn walker() -> Zombie {
        Zombie {
            zombie_type: ZombieType::ZombieNormal,
            zombie_phase: ZombiePhase::PhaseZombieNormal,
            zombie_height: ZombieHeight::HeightZombieNormal,
            pos_x: 400.0,
            pos_y: 80.0,
            vel_x: 4.7,
            vel_z: 0.0,
            row: 0,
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
            body_health: 200,
            body_max_health: 200,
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
            render_order: 0,
            width: 40,
            height: 80,
            zombie_rect: crate::rect::Rect::new(36, 0, 42, 115),
            zombie_attack_rect: crate::rect::Rect::new(50, 0, 20, 115),
            from_wave: 0,
            zombie_age: 0,
            anim_ticks_per_frame: 12,
            anim_counter: 0,
            frame: 0,
            dropped_loot: false,
            zombie_fade: -1,
            phase_counter: 0,
            flat_tires: false,
            zamboni_wheelie2: false,
            groan_counter: 0,
            variant: false,
            summon_counter: 0,
            follower_zombie_id: [0; 4],
        }
    }

    #[test]
    fn walking_zombie_advances_leftward() {
        let mut z = walker();
        let x0 = z.pos_x;
        z.update_zombie_walking();
        assert!((z.pos_x - (x0 - 4.7)).abs() < 1e-4, "normal walk is -vel_x");
    }

    #[test]
    fn chilled_zombie_walks_at_40_percent() {
        let mut z = walker();
        z.chilled_counter = 500;
        let x0 = z.pos_x;
        z.update_zombie_walking();
        let expected = x0 - 4.7 * CHILLED_SPEED_FACTOR;
        assert!((z.pos_x - expected).abs() < 1e-4);
    }

    #[test]
    fn eating_zombie_does_not_move() {
        let mut z = walker();
        z.start_eating();
        assert!(z.zombie_not_walking());
        let x0 = z.pos_x;
        z.update_zombie_walking();
        assert_eq!(z.pos_x, x0);
        z.stop_eating();
        assert!(!z.zombie_not_walking());
    }

    #[test]
    fn buttered_zombie_immobilized() {
        let mut z = walker();
        z.buttered_counter = 300;
        assert!(z.is_immobilized());
        assert!(z.zombie_not_walking());
        let x0 = z.pos_x;
        z.update_zombie_walking();
        assert_eq!(z.pos_x, x0);
    }

    #[test]
    fn mind_controlled_walks_rightward() {
        let mut z = walker();
        z.mind_controlled = true;
        let x0 = z.pos_x;
        z.update_zombie_walking();
        assert!((z.pos_x - (x0 + 4.7)).abs() < 1e-4, "mind control walks +x");
    }

    #[test]
    fn digger_underground_walks_rightward() {
        let mut z = walker();
        z.zombie_type = ZombieType::ZombieDigger;
        z.zombie_phase = ZombiePhase::PhaseDiggerWalking;
        let x0 = z.pos_x;
        z.update_zombie_walking();
        assert!(z.pos_x > x0, "diggers walk toward the right (backwards)");
    }

    #[test]
    fn yeti_without_object_walks_backwards() {
        let mut z = walker();
        z.zombie_type = ZombieType::ZombieYeti;
        z.has_object = true;
        assert!(!z.is_walking_backwards());
        z.has_object = false;
        assert!(z.is_walking_backwards());
    }

    #[test]
    fn tunneling_zombie_keeps_full_speed_chilled() {
        // digger tunneling is exempt from the chill factor; TUNNELING is not
        // in IsWalkingBackwards, so it still walks leftward
        let mut z = walker();
        z.zombie_type = ZombieType::ZombieDigger;
        z.zombie_phase = ZombiePhase::PhaseDiggerTunneling;
        z.chilled_counter = 500;
        let x0 = z.pos_x;
        z.update_zombie_walking();
        assert!(
            (z.pos_x - (x0 - 4.7)).abs() < 1e-4,
            "full vel_x (no chill), leftward"
        );
    }

    #[test]
    fn bungee_never_walks() {
        let mut z = walker();
        z.zombie_type = ZombieType::ZombieBungee;
        assert!(z.zombie_not_walking());
        let x0 = z.pos_x;
        z.update_zombie_walking();
        assert_eq!(z.pos_x, x0);
    }

    #[test]
    fn position_settles_toward_row_baseline() {
        let mut z = walker();
        z.pos_y = 100.0;
        z.update_zombie_position(80.0);
        assert!((z.pos_y - 99.0).abs() < 1e-4, "settles 1 px per tick");
        z.update_zombie_position(80.0);
        assert!((z.pos_y - 98.0).abs() < 1e-4);
    }

    #[test]
    fn blowing_away_drifts_right_and_dies_at_edge() {
        let mut z = walker();
        z.blowing_away = true;
        z.pos_x = 860.0;
        let alive = z.update_zombie_position(80.0);
        assert_eq!(alive, Some(false), "blown past 850 → DieWithLoot");
        // walking first (-4.7), then the +10 drift
        assert!((z.pos_x - 865.3).abs() < 1e-3);
    }

    #[test]
    fn bungee_skips_position_update() {
        let mut z = walker();
        z.zombie_type = ZombieType::ZombieBungee;
        z.pos_y = 500.0;
        let alive = z.update_zombie_position(80.0);
        assert_eq!(alive, Some(true));
        assert!((z.pos_y - 500.0).abs() < 1e-4, "bungee ignores settle");
    }
    #[test]
    fn death_fade_counts_down_and_reaps() {
        let mut z = walker();
        z.zombie_phase = ZombiePhase::PhaseZombieDying;
        // not fading yet: update keeps it alive
        z.update_death_fade();
        assert!(!z.dead);
        // seed the fade (the view does this when the death anim loops)
        z.zombie_fade = 3;
        z.update_death_fade();
        assert!(!z.dead && z.zombie_fade == 2);
        z.update_death_fade();
        assert!(!z.dead && z.zombie_fade == 1);
        z.update_death_fade();
        assert!(z.dead && z.zombie_fade == 0, "reaped at zero");
    }

    struct ReleaseBoard {
        released: i32,
    }

    impl ZombieBoard for ReleaseBoard {
        fn pos_y_based_on_row(&self, _pos_x: f32, _row: i32) -> f32 {
            80.0
        }

        fn ice_trap_released(&mut self, _zombie: &Zombie) {
            self.released += 1;
        }
    }

    #[test]
    fn ice_trap_release_notifies_the_board() {
        let mut z = walker();
        z.ice_trap_counter = 1;
        z.chilled_counter = 1;
        let mut board = ReleaseBoard { released: 0 };
        z.update_playing(&mut board, 0);
        assert_eq!(z.ice_trap_counter, 0);
        assert_eq!(z.chilled_counter, 0, "the chill ticks down alongside");
        assert_eq!(
            board.released, 1,
            "the shatter puff fires when the trap expires"
        );
    }
}
