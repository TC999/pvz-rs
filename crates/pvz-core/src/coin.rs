//! Coin (sun/money/award pickup) physics and scoring.
//!
//! Clean-room translation of `src/Lawn/Coin.cpp` — the movement cores
//! `UpdateFall` (481-603), `UpdateCollected` (605-728), `UpdateFade`
//! (469-479), `Update` dispatch (730-749) and the value tables
//! (`GetCoinValue`/`GetSunValue`/`GetSunScale`, lines 1292-1305).
//! Rendering, reanimation attachment and particles stay in the view layer
//! (M5); board side effects (sun money, coin counters, advice) go through
//! the `CoinBoard` trait.

use crate::curve::animate_curve_f32;
use crate::enums::{CoinMotion, CoinType, GameMode, PvzpCurves, SeedType};
use crate::rect::Rect;

/// ref: class Coin fields used by the logic
#[derive(Debug, Clone)]
pub struct Coin {
    pub pos_x: f32,
    pub pos_y: f32,
    pub vel_x: f32,
    pub vel_y: f32,
    pub scale: f32,
    pub dead: bool,
    pub fade_count: i32,
    pub collect_x: f32,
    pub collect_y: f32,
    pub ground_y: i32,
    pub coin_age: i32,
    pub is_being_collected: bool,
    pub disappear_counter: i32,
    pub coin_type: CoinType,
    pub coin_motion: CoinMotion,
    pub collection_distance: f32,
    /// ref: mUsableSeedType -- the plant a COIN_USABLE_SEED_PACKET holds
    /// (set by the scary-pot opener).
    pub usable_seed_type: SeedType,
    pub width: i32,
    pub height: i32,
    pub needs_bouncy_arrow: bool,
    pub has_bouncy_arrow: bool,
    pub hit_ground: bool,
    pub times_dropped: i32,
    /// ref: GameObject::mRenderOrder (Coin.cpp:65)
    pub render_order: i32,
    /// ref: GameObject::mAttachmentID -- the handle the bounce arrow is attached
    /// to (Coin.cpp:562). The board fills it in when it drives the coin.
    pub attachment_id: u32,
    /// whether the pickup arrow was detached (the C++ detaches every collected
    /// tick; the port only has to do it once)
    pub arrow_detached: bool,
}

impl Default for Coin {
    fn default() -> Self {
        Self {
            // ref: CoinInitialize (Coin.cpp:50-72)
            pos_x: 0.0,
            pos_y: 0.0,
            vel_x: 0.0,
            vel_y: 0.0,
            scale: 1.0,
            dead: false,
            fade_count: 0,
            collect_x: 0.0,
            collect_y: 0.0,
            ground_y: 0,
            coin_age: 0,
            is_being_collected: false,
            disappear_counter: 0,
            coin_type: CoinType::CoinSilver,
            coin_motion: CoinMotion::CoinMotionCoin,
            collection_distance: 0.0,
            usable_seed_type: SeedType::SeedNone,
            width: 60,
            height: 60,
            needs_bouncy_arrow: false,
            has_bouncy_arrow: false,
            hit_ground: false,
            times_dropped: 0,
            // ref: Coin.cpp:65 -- the coin bank layer until it drops
            render_order: 600001,
            attachment_id: 0,
            arrow_detached: false,
        }
    }
}

/// Board services the coin needs (sun money, coin counters, game mode).
pub trait CoinBoard {
    fn game_mode(&self) -> GameMode;
    /// ref: mApp->GetDialog(DIALOG_STORE)
    fn store_dialog_open(&self) -> bool;
    /// ref: mApp->mCrazyDaveState != CRAZY_DAVE_OFF
    fn crazy_dave_talking(&self) -> bool;
    /// ref: mApp->IsScaryPotterLevel() -- the usable seed packet's lifetime
    /// is longer in the puzzle modes (Coin::GetDisappearTime).
    fn is_scary_potter_level(&self) -> bool {
        false
    }
    /// ref: mBoard->mChallenge->mChallengeState — Last Stand pre-onslaught
    fn last_stand_onslaught(&self) -> bool;
    /// ref: mBoard->AddSunMoney
    fn add_sun_money(&mut self, amount: i32);
    /// ref: mApp->mPlayerInfo->AddCoins + mCoinsCollected/mLevelCoinsCollected
    fn add_money(&mut self, amount: i32);
    /// ref: Coin::ScoreCoin (Coin.cpp:450-453) -- a silver or gold coin also
    /// bumps mLevelCoinsCollected (the counter behind PennyPincher); a diamond
    /// does not.
    fn add_level_coin(&mut self) {}
    /// ref: mBoard->mDiamondsCollected++
    fn add_diamond(&mut self);
    /// ref: RandRangeFloat (wall bounce) — deterministic RNG
    fn rand_range_f32(&mut self, min: f32, max: f32) -> f32;
    /// ref: Coin::UpdateCollected (Coin.cpp:1158-1224) — a picked-up
    /// level-award coin starts the end-of-level fade. The board plays the win
    /// music and sets the fade-out counter; fade_out_level is idempotent, so
    /// calling it on every collected tick only fires the fanfare once.
    fn on_level_award_collected(&mut self);
    /// Queue one `AddPvzpParticle` for the shell.
    ///
    /// // ref: `LawnApp::AddPvzpParticle` (LawnApp.cpp:2306-2315) -- a coin's
    /// bounce arrow is a particle the C++ attaches to the coin
    /// (Coin.cpp:562); the port keeps the request so `pvz-core` stays free of
    /// the effect definitions.
    fn add_particle(
        &mut self,
        effect: crate::enums::ParticleEffect,
        x: f32,
        y: f32,
        render_order: i32,
    );
    /// ref: `AttachParticle(mAttachmentID, aParticle, ...)` (Coin.cpp:562-563)
    /// -- the bounce arrow hangs off the coin's attachment. The default spawns
    /// it unattached, which is what a board without attachments does.
    fn add_attached_particle(
        &mut self,
        attachment: u32,
        effect: crate::enums::ParticleEffect,
        x: f32,
        y: f32,
        render_order: i32,
    ) {
        let _ = attachment;
        self.add_particle(effect, x, y, render_order);
    }
    /// ref: `AttachmentDetachCrossFadeParticleType` (Coin.cpp:1225-1227) --
    /// kill the arrow the coin was showing once it is picked up.
    fn detach_attached_particles(&mut self, attachment: u32, effect: crate::enums::ParticleEffect) {
        let _ = (attachment, effect);
    }
    /// ref: `CoinGetsBouncyArrow`'s tutorial arm (Coin.cpp:1484-1490) -- the
    /// first silver/gold coin of the first-time 1-5 lesson gets an arrow.
    fn is_first_coin_of_night_lesson(&self) -> bool;
}

/// ref: Coin::GetCoinValue (Coin.cpp:1302-1305)
pub fn coin_value(coin_type: CoinType) -> i32 {
    match coin_type {
        CoinType::CoinSilver => 1,
        CoinType::CoinGold => 5,
        CoinType::CoinDiamond => 100,
        _ => 0,
    }
}

/// ref: Coin::GetSunValue (Coin.cpp:1297-1300)
pub fn sun_value(coin_type: CoinType) -> i32 {
    match coin_type {
        CoinType::CoinSun => 25,
        CoinType::CoinSmallsun => 15,
        CoinType::CoinLargesun => 50,
        _ => 0,
    }
}

/// ref: Coin::GetSunScale (Coin.cpp:1292-1295)
pub fn sun_scale(coin_type: CoinType) -> f32 {
    match coin_type {
        CoinType::CoinSmallsun => 0.5,
        CoinType::CoinLargesun => 2.0,
        _ => 1.0,
    }
}

impl Coin {
    /// ref: CoinInitialize physical half (Coin.cpp:50-72)
    pub fn initialize(&mut self, x: f32, y: f32, coin_type: CoinType, motion: CoinMotion) {
        self.pos_x = x;
        self.pos_y = y;
        self.coin_type = coin_type;
        self.collection_distance = 0.0;
        self.dead = false;
        self.width = 60;
        self.height = 60;
        self.disappear_counter = 0;
        self.is_being_collected = false;
        self.fade_count = 0;
        self.coin_motion = motion;
        self.usable_seed_type = SeedType::SeedNone;
        self.coin_age = 0;
        self.scale = 1.0;
        self.needs_bouncy_arrow = false;
        self.has_bouncy_arrow = false;
        self.hit_ground = false;
        self.times_dropped = 0;
        self.arrow_detached = false;
    }

    /// ref: Coin::IsSun (Coin.cpp:423)
    pub fn is_sun(&self) -> bool {
        matches!(
            self.coin_type,
            CoinType::CoinSun | CoinType::CoinSmallsun | CoinType::CoinLargesun
        )
    }

    /// ref: Coin::IsMoney (Coin.cpp:418)
    pub fn is_money(&self) -> bool {
        matches!(
            self.coin_type,
            CoinType::CoinSilver | CoinType::CoinGold | CoinType::CoinDiamond
        )
    }

    /// ref: Coin::IsLevelAward (Coin.cpp:1459-1477) — the fifteen award types.
    ///
    /// `COIN_FINAL_SEED_PACKET` is the common one (every ordinary adventure
    /// level hands it out); the milestone levels swap in the shovel, the
    /// almanac, the car keys, the taco and the watering can.
    pub fn is_level_award(&self) -> bool {
        matches!(
            self.coin_type,
            CoinType::CoinFinalSeedPacket
                | CoinType::CoinTrophy
                | CoinType::CoinAwardSilverSunflower
                | CoinType::CoinAwardGoldSunflower
                | CoinType::CoinShovel
                | CoinType::CoinCarkeys
                | CoinType::CoinAlmanac
                | CoinType::CoinVase
                | CoinType::CoinWateringCan
                | CoinType::CoinTaco
                | CoinType::CoinNote
                | CoinType::CoinAwardMoneyBag
                | CoinType::CoinAwardBagDiamond
                | CoinType::CoinAwardPresent
                | CoinType::CoinAwardChocolate
        )
    }

    /// ref: `CoinGetsBouncyArrow` (Coin.cpp:1479-1493) -- the level awards
    /// always show the arrow, and the first-time 1-5 lesson shows it on the
    /// lesson's first silver/gold coin.
    ///
    /// ref: CoinInitialize (Coin.cpp:402-405) -- set once when the coin spawns.
    pub fn coin_gets_bouncy_arrow(&self, first_coin_of_lesson: bool) -> bool {
        use crate::enums::CoinType;
        if self.is_level_award() {
            return true;
        }
        matches!(self.coin_type, CoinType::CoinSilver | CoinType::CoinGold) && first_coin_of_lesson
    }

    /// ref: `UpdateFall`'s landing arrow (Coin.cpp:520-565) -- the arrow's
    /// anchor and which effect the coin uses.
    fn bouncy_arrow(&self) -> (f32, f32, crate::enums::ParticleEffect) {
        use crate::enums::CoinType;
        use crate::enums::ParticleEffect as E;
        let mut ox = self.width as f32 / 2.0;
        let mut oy = self.height as f32 / 2.0 - 60.0;
        // ref: 524-546 -- the flavour-specific nudge
        match self.coin_type {
            CoinType::CoinTrophy => ox += 2.0,
            CoinType::CoinAwardMoneyBag | CoinType::CoinAwardBagDiamond => {
                ox += 2.0;
                oy -= 2.0;
            }
            CoinType::CoinAwardPresent => oy -= 20.0,
            CoinType::CoinAwardSilverSunflower | CoinType::CoinAwardGoldSunflower => {
                ox -= 6.0;
                oy -= 40.0;
            }
            _ if self.is_money() => {
                ox += 12.0;
                oy += 21.0;
            }
            _ => {}
        }
        // ref: 548-560 -- the final seed packet keeps its own effect
        let effect = if self.coin_type == CoinType::CoinFinalSeedPacket {
            E::ParticleSeedPacket
        } else if self.is_money() {
            E::ParticleCoinPickupArrow
        } else {
            E::ParticleAwardPickupArrow
        };
        (self.pos_x + ox, self.pos_y + oy, effect)
    }

    /// ref: Coin::StartFade (Coin.cpp:464-467)
    pub fn start_fade(&mut self) {
        self.fade_count = 15;
    }

    /// ref: Coin::UpdateFade (Coin.cpp:469-479)
    pub fn update_fade(&mut self) {
        // (endless IZombie/ScaryPotter and COIN_NOTE also fade; the non-award
        // branch below covers the common case)
        if !self.is_level_award() {
            self.fade_count -= 1;
            if self.fade_count == 0 {
                self.dead = true;
            }
        }
    }

    /// ref: Coin::Die
    pub fn die(&mut self) {
        self.dead = true;
    }

    /// ref: Coin::UpdateFall (Coin.cpp:481-603). The bouncy-arrow particle
    /// attach is a view effect: `arrow_fired` mirrors mHasBouncyArrow.
    pub fn update_fall(&mut self, board: &mut dyn CoinBoard) {
        if self.coin_motion == CoinMotion::CoinMotionFromPresent {
            self.pos_x += self.vel_x;
            self.pos_y += self.vel_y;
            self.vel_x *= 0.95;
            self.vel_y *= 0.95;
            if self.coin_age >= 80 {
                self.dead = true; // Collect() immediate-score path
            }
        } else if self.pos_y + self.vel_y < self.ground_y as f32 {
            self.pos_y += self.vel_y;
            // gravity per motion type
            match self.coin_motion {
                CoinMotion::CoinMotionFromPlant => self.vel_y += 0.09,
                CoinMotion::CoinMotionCoin | CoinMotion::CoinMotionFromBoss => self.vel_y += 0.15,
                _ => {}
            }

            self.pos_x += self.vel_x;
            // wall bounce // ref: lines 507-516
            if self.pos_x > (crate::constants::BOARD_WIDTH - self.width) as f32
                && self.coin_motion != CoinMotion::CoinMotionFromBoss
            {
                self.pos_x = (crate::constants::BOARD_WIDTH - self.width) as f32;
                self.vel_x = -0.4 - board.rand_range_f32(0.0, 0.4);
            } else if self.pos_x < 0.0 {
                self.pos_x = 0.0;
                self.vel_x = 0.4 + board.rand_range_f32(0.0, 0.4);
            }
        } else {
            // landing // ref: lines 518-588
            // ref: 520-565 -- an award (or the tutorial coin) shows a bouncing
            // arrow particle where the coin landed
            if self.needs_bouncy_arrow && !self.has_bouncy_arrow {
                let (x, y, effect) = self.bouncy_arrow();
                // ref: 562-563 -- AttachParticle ties the arrow to the coin, so
                // collecting the coin can kill it
                board.add_attached_particle(self.attachment_id, effect, x, y, 0);
                // ref: Coin.cpp:564 -- only the spawned arrow sets this flag;
                // it is also what stretches GetDisappearTime to 1500.
                self.has_bouncy_arrow = true;
            }
            self.hit_ground = true;
            self.pos_y = self.ground_y as f32;
            // ref: mPosX = FloatRoundToInt(mPosX)
            self.pos_x = float_round_to_int(self.pos_x) as f32;

            // Last Stand pre-onslaught coins never fade
            let last_stand_hold = board.game_mode() == GameMode::GamemodeChallengeLastStand
                && !board.last_stand_onslaught();
            if !last_stand_hold && !self.is_level_award() {
                self.disappear_counter += 1;
                if self.disappear_counter >= self.get_disappear_time(board) {
                    self.start_fade();
                }
            }
        }

        // FROM_PLANT sun grows in // ref: lines 591-602
        if self.coin_motion == CoinMotion::CoinMotionFromPlant {
            let final_scale = sun_scale(self.coin_type);
            if self.scale < final_scale {
                self.scale += 0.02;
            } else {
                self.scale = final_scale;
            }
        }
    }

    /// ref: Coin::GetDisappearTime (Coin.cpp:1495-1515).
    pub fn get_disappear_time(&self, board: &dyn CoinBoard) -> i32 {
        let mut time = 750;
        if matches!(
            self.coin_type,
            CoinType::CoinDiamond | CoinType::CoinPresentPlant | CoinType::CoinChocolate
        ) || self.has_bouncy_arrow
        {
            time = 1500;
        }
        if board.is_scary_potter_level()
            && self.coin_type == CoinType::CoinUsableSeedPacket
        {
            time = 1500;
        }
        if board.game_mode() == GameMode::GamemodeChallengeZenGarden {
            time = 6000;
        }
        time
    }

    /// ref: Coin::DroppedUsableSeed (Coin.cpp:1371-1381) -- the plant cursor
    /// was dropped: the packet goes back to the lawn.
    pub fn dropped_usable_seed(&mut self) {
        self.is_being_collected = false;
        if self.times_dropped == 0 {
            self.disappear_counter = self.disappear_counter.min(1200);
        }
        self.times_dropped += 1;
    }

    /// ref: Coin::UpdateCollected (Coin.cpp:605-728)
    /// Returns Some(scored) when the coin hit its scoring distance.
    pub fn update_collected(&mut self, board: &mut dyn CoinBoard) -> Option<bool> {
        let (mut dest_x, mut dest_y): (f32, f32);
        if self.is_sun() {
            dest_x = 15.0;
            dest_y = 0.0;
        } else if self.is_money() {
            dest_x = 39.0;
            dest_y = 558.0;
            if board.store_dialog_open() {
                dest_x = 662.0;
                dest_y = 546.0;
            } else if board.game_mode() == GameMode::GamemodeChallengeZenGarden
                || board.crazy_dave_talking()
            {
                dest_x = 442.0;
            }
        } else if self.coin_type == CoinType::CoinAwardPresent
            || self.coin_type == CoinType::CoinPresentPlant
        {
            self.disappear_counter += 1;
            if self.disappear_counter >= 200 {
                self.start_fade();
            }
            return None;
        } else if !self.is_level_award() {
            if self.coin_type == CoinType::CoinUsableSeedPacket {
                self.disappear_counter += 1;
            }
            return None;
        } else {
            dest_x = 400.0 - self.width as f32 / 2.0;
            dest_y = 200.0 - self.height as f32 / 2.0;
            self.disappear_counter += 1;
        }

        if self.is_level_award() {
            // ref: 1158-1224 -- a picked-up award coin starts the level fade.
            board.on_level_award_collected();
            // ref: 1225-1227 -- the pickup arrow, the seed-packet swirl and the
            // coin arrow all detach the moment the award is collected. The C++
            // calls this every collected tick; the port does it once.
            if !self.arrow_detached {
                board.detach_attached_particles(
                    self.attachment_id,
                    crate::enums::ParticleEffect::ParticleSeedPacket,
                );
                board.detach_attached_particles(
                    self.attachment_id,
                    crate::enums::ParticleEffect::ParticleAwardPickupArrow,
                );
                board.detach_attached_particles(
                    self.attachment_id,
                    crate::enums::ParticleEffect::ParticleCoinPickupArrow,
                );
                self.arrow_detached = true;
            }
            // zoom/flight animation // ref: lines 659-665
            self.scale = animate_curve_f32(
                0,
                400,
                self.disappear_counter,
                1.01,
                2.0,
                PvzpCurves::CurveEaseInOut,
            );
            self.pos_x = animate_curve_f32(
                0,
                350,
                self.disappear_counter,
                self.collect_x,
                dest_x,
                PvzpCurves::CurveEaseOut,
            );
            self.pos_y = animate_curve_f32(
                0,
                350,
                self.disappear_counter,
                self.collect_y,
                dest_y,
                PvzpCurves::CurveEaseOut,
            );
            return None;
        }

        // homing flight to the counter // ref: lines 667-684
        let delta_x = (self.pos_x - dest_x).abs();
        let delta_y = (self.pos_y - dest_y).abs();
        if self.pos_x > dest_x {
            self.pos_x -= delta_x / 21.0;
        } else if self.pos_x < dest_x {
            self.pos_x += delta_x / 21.0;
        }
        if self.pos_y > dest_y {
            self.pos_y -= delta_y / 21.0;
        } else if self.pos_y < dest_y {
            self.pos_y += delta_y / 21.0;
        }
        self.collection_distance = (delta_y * delta_y + delta_x * delta_x).sqrt();

        // scoring distance // ref: lines 712-727
        let scoring_distance = if self.is_money() { 12.0 } else { 8.0 };
        let scored = self.collection_distance < scoring_distance;
        self.scale = (self.collection_distance * 0.05).clamp(0.5, 1.0);
        self.scale *= sun_scale(self.coin_type);
        Some(scored)
    }

    /// ref: Coin::Update dispatch (Coin.cpp:730-749)
    pub fn update(&mut self, board: &mut dyn CoinBoard, scene_active: bool) -> Option<bool> {
        self.coin_age += 1;
        if !scene_active {
            return None;
        }
        if self.fade_count != 0 {
            self.update_fade();
            None
        } else if !self.is_being_collected {
            self.update_fall(board);
            None
        } else {
            self.update_collected(board)
        }
    }

    /// The clickable box.
    ///
    /// ref: `Coin::CoinInitialize` (132-186) -- a level award takes its
    /// `mWidth`/`mHeight` from the prop's cel and draws it *centred* on the
    /// position, so the C++ hit box is the prop's own art. The logic layer
    /// cannot measure image sizes, so the port uses one box centred on the
    /// position that covers every award prop (the packet is ~50x70, the
    /// trophies a bit larger). Without this the reward packet -- the object the
    /// player must click to finish the level -- had the generic 60x60 box that
    /// starts at its centre, so clicking the visible art's upper half missed.
    pub fn hit_rect(&self) -> Rect {
        if self.is_level_award() {
            return Rect::new(self.pos_x as i32 - 45, self.pos_y as i32 - 45, 130, 130);
        }
        self.rect()
    }

    /// Collision rect for mouse hit test.
    pub fn rect(&self) -> Rect {
        Rect::new(
            self.pos_x as i32,
            self.pos_y as i32,
            self.width,
            self.height,
        )
    }

    /// ref: Coin::ScoreCoin (Coin.cpp:433-462) — kill the coin and bank its
    /// value (sun to the board meter, money/diamonds to the player profile).
    pub fn score_coin(&mut self, board: &mut dyn CoinBoard) {
        self.die();
        if self.is_sun() {
            board.add_sun_money(sun_value(self.coin_type));
        } else if self.is_money() {
            board.add_money(coin_value(self.coin_type));
            if matches!(self.coin_type, CoinType::CoinSilver | CoinType::CoinGold) {
                board.add_level_coin();
            }
        }
        if self.coin_type == CoinType::CoinDiamond {
            board.add_diamond();
        }
    }
}

// FloatRoundToInt port (PvzpCommon.h:178) — C-style half away from zero
#[allow(dead_code)]
fn float_round_to_int(v: f32) -> i32 {
    if v > 0.0 {
        (v + 0.5) as i32
    } else {
        (v - 0.5) as i32
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    struct TestBoard {
        mode: GameMode,
        sun: i32,
        money: i32,
        diamonds: i32,
        award_collected: i32,
        particles: Vec<(crate::enums::ParticleEffect, f32, f32, i32)>,
        first_coin_of_lesson: bool,
    }

    impl TestBoard {
        fn new() -> Self {
            Self {
                mode: GameMode::GamemodeAdventure,
                sun: 0,
                money: 0,
                diamonds: 0,
                award_collected: 0,
                particles: Vec::new(),
                first_coin_of_lesson: false,
            }
        }
    }

    impl CoinBoard for TestBoard {
        fn game_mode(&self) -> GameMode {
            self.mode
        }
        fn store_dialog_open(&self) -> bool {
            false
        }
        fn crazy_dave_talking(&self) -> bool {
            false
        }
        fn last_stand_onslaught(&self) -> bool {
            false
        }
        fn add_sun_money(&mut self, amount: i32) {
            self.sun += amount;
        }
        fn add_money(&mut self, amount: i32) {
            self.money += amount;
        }
        fn add_diamond(&mut self) {
            self.diamonds += 1;
        }
        fn on_level_award_collected(&mut self) {
            self.award_collected += 1;
        }
        fn rand_range_f32(&mut self, _min: f32, _max: f32) -> f32 {
            0.2
        }
        fn add_particle(
            &mut self,
            effect: crate::enums::ParticleEffect,
            x: f32,
            y: f32,
            render_order: i32,
        ) {
            self.particles.push((effect, x, y, render_order));
        }
        fn is_first_coin_of_night_lesson(&self) -> bool {
            self.first_coin_of_lesson
        }
    }

    fn sun_coin() -> Coin {
        let mut c = Coin::default();
        c.initialize(
            100.0,
            100.0,
            CoinType::CoinSun,
            CoinMotion::CoinMotionFromPlant,
        );
        c.ground_y = 500;
        c
    }

    #[test]
    fn value_tables_match_cpp() {
        // ref: GetCoinValue / GetSunValue / GetSunScale
        assert_eq!(coin_value(CoinType::CoinSilver), 1);
        assert_eq!(coin_value(CoinType::CoinGold), 5);
        assert_eq!(coin_value(CoinType::CoinDiamond), 100);
        assert_eq!(sun_value(CoinType::CoinSun), 25);
        assert_eq!(sun_value(CoinType::CoinSmallsun), 15);
        assert_eq!(sun_value(CoinType::CoinLargesun), 50);
        assert!((sun_scale(CoinType::CoinSmallsun) - 0.5).abs() < 1e-6);
        assert!((sun_scale(CoinType::CoinLargesun) - 2.0).abs() < 1e-6);
        assert!((sun_scale(CoinType::CoinSun) - 1.0).abs() < 1e-6);
    }

    #[test]
    fn falling_sun_accelerates_and_lands() {
        let mut board = TestBoard::new();
        let mut c = sun_coin();
        c.vel_y = 1.0;
        // falls until ground_y
        for _ in 0..200 {
            c.update(&mut board, true);
            if c.hit_ground {
                break;
            }
        }
        assert!(c.hit_ground);
        assert!((c.pos_y - 500.0).abs() < 1e-4);
        // FROM_PLANT gravity 0.09 accumulated
        assert!(c.vel_y > 1.0);
        // sun grows from spawn scale to its final scale
        assert!((c.scale - sun_scale(CoinType::CoinSun)).abs() < 1e-4);
    }

    #[test]
    fn wall_bounces_keep_coin_on_board() {
        let mut board = TestBoard::new();
        let mut c = sun_coin();
        c.vel_x = 8.0;
        c.vel_y = 0.1; // slow fall so we get several bounce ticks
        for _ in 0..50 {
            c.update(&mut board, true);
            assert!(
                (0.0..=(crate::constants::BOARD_WIDTH - c.width) as f32).contains(&c.pos_x),
                "pos_x {} out of board",
                c.pos_x
            );
        }
    }

    #[test]
    fn ground_coin_fades_after_disappear_time() {
        let mut board = TestBoard::new();
        let mut c = sun_coin();
        c.vel_y = 5.0;
        c.update(&mut board, true); // lands
                                    // 750 ticks → fade starts; one more tick chain kills it
        let mut faded = false;
        for _ in 0..900 {
            c.update(&mut board, true);
            if c.fade_count != 0 {
                faded = true;
                break;
            }
        }
        assert!(faded);
        // fade counts 15 ticks then dies
        for _ in 0..15 {
            c.update(&mut board, true);
        }
        assert!(c.dead);
    }

    #[test]
    fn last_stand_pre_onslaught_holds_coins() {
        let mut board = TestBoard::new();
        board.mode = GameMode::GamemodeChallengeLastStand;
        let mut c = sun_coin();
        c.vel_y = 5.0;
        c.update(&mut board, true); // lands
        for _ in 0..1500 {
            c.update(&mut board, true);
            if c.dead {
                break;
            }
        }
        assert!(!c.dead, "coins never fade before the Last Stand onslaught");
    }

    #[test]
    fn collected_sun_homes_to_counter_and_scores() {
        let mut board = TestBoard::new();
        let mut c = sun_coin();
        c.vel_y = 5.0;
        c.update(&mut board, true); // land
        c.is_being_collected = true;
        c.collect_x = 0.0;
        c.collect_y = 0.0;
        c.pos_x = 30.0;
        c.pos_y = 30.0;
        let mut scored = false;
        for _ in 0..400 {
            if let Some(s) = c.update(&mut board, true) {
                if s {
                    // caller invokes ScoreCoin on the hit
                    c.score_coin(&mut board);
                    scored = true;
                    break;
                }
            }
            if c.dead {
                break;
            }
        }
        assert!(scored);
        assert_eq!(board.sun, 25);
    }

    #[test]
    fn collected_money_scores_bank() {
        let mut board = TestBoard::new();
        let mut c = Coin::default();
        c.initialize(100.0, 100.0, CoinType::CoinGold, CoinMotion::CoinMotionCoin);
        c.ground_y = 500;
        c.vel_y = 5.0;
        c.update(&mut board, true); // land
        c.is_being_collected = true;
        let mut scored = false;
        for _ in 0..600 {
            if let Some(s) = c.update(&mut board, true) {
                if s {
                    c.score_coin(&mut board);
                    scored = true;
                    break;
                }
            }
        }
        assert!(scored);
        assert_eq!(board.money, 5);
    }

    #[test]
    fn from_present_motion_collects_at_age_80() {
        let mut board = TestBoard::new();
        let mut c = Coin::default();
        c.initialize(
            100.0,
            100.0,
            CoinType::CoinSilver,
            CoinMotion::CoinMotionFromPresent,
        );
        c.vel_x = 3.0;
        c.vel_y = 2.0;
        let mut died = false;
        for _ in 0..90 {
            c.update(&mut board, true);
            if c.dead {
                died = true;
                break;
            }
        }
        assert!(died, "FROM_PRESENT coins auto-collect at age 80");
        // damping applied
    }

    #[test]
    fn level_award_collect_fires_the_fade() {
        // ref: Coin.cpp:1158-1224 -- picking up a level-award coin starts the
        // end-of-level fade on the very first collected tick.
        let mut board = TestBoard::new();
        let mut c = Coin::default();
        c.initialize(
            100.0,
            100.0,
            CoinType::CoinFinalSeedPacket,
            CoinMotion::CoinMotionCoin,
        );
        c.is_being_collected = true;
        c.collect_x = 100.0;
        c.collect_y = 100.0;
        c.update(&mut board, true);
        assert_eq!(board.award_collected, 1, "the award coin fires the fade");
    }

    #[test]
    fn a_landing_award_coin_queues_its_bounce_arrow() {
        use crate::enums::ParticleEffect;
        // ref: Coin.cpp:520-565 -- an award shows its arrow where it lands, and
        // the final seed packet keeps its own effect
        let mut board = TestBoard::new();
        let mut coin = Coin::default();
        coin.initialize(
            100.0,
            100.0,
            CoinType::CoinFinalSeedPacket,
            CoinMotion::CoinMotionFromSky,
        );
        coin.ground_y = 200;
        coin.pos_y = 190.0;
        coin.vel_y = 0.67;
        coin.needs_bouncy_arrow = true;
        for _ in 0..200 {
            coin.update_fall(&mut board);
            if coin.hit_ground {
                break;
            }
        }
        assert!(coin.hit_ground);
        assert_eq!(board.particles.len(), 1, "one arrow");
        assert_eq!(board.particles[0].0, ParticleEffect::ParticleSeedPacket);
        // ref: 522-523 -- the anchor is the coin's centre, 60 px up. The C++
        // spawns the arrow *before* it snaps mPosX to an integer (573-574), so
        // the position may sit up to a pixel off the rounded coin.
        let expected_x = 100.0 + coin.width as f32 / 2.0;
        let expected_y = coin.ground_y as f32 + coin.height as f32 / 2.0 - 60.0;
        assert!(
            (board.particles[0].1 - expected_x).abs() <= 1.0,
            "x {} vs {expected_x}",
            board.particles[0].1
        );
        assert!(
            (board.particles[0].2 - expected_y).abs() <= 1.0,
            "y {} vs {expected_y}",
            board.particles[0].2
        );
        // and it only fires once
        coin.update_fall(&mut board);
        assert_eq!(board.particles.len(), 1, "the arrow is a one-shot");
    }

    #[test]
    fn only_awards_and_the_lesson_coin_get_the_bouncy_arrow() {
        // ref: CoinGetsBouncyArrow (Coin.cpp:1479-1493)
        let award = |kind: CoinType| {
            let mut c = Coin::default();
            c.initialize(0.0, 0.0, kind, CoinMotion::CoinMotionFromSky);
            c
        };
        assert!(award(CoinType::CoinFinalSeedPacket).coin_gets_bouncy_arrow(false));
        assert!(award(CoinType::CoinTrophy).coin_gets_bouncy_arrow(false));
        // an ordinary sun or money coin does not, unless it is the lesson's first
        assert!(!award(CoinType::CoinSun).coin_gets_bouncy_arrow(false));
        assert!(!award(CoinType::CoinSilver).coin_gets_bouncy_arrow(false));
        assert!(award(CoinType::CoinSilver).coin_gets_bouncy_arrow(true));
        assert!(award(CoinType::CoinGold).coin_gets_bouncy_arrow(true));
    }
}
