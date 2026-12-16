//! Seed packet and seed bank: the chooser's landing zone and the planted
//! packets the level plays with.
//!
//! Clean-room translation of the logic half of `src/Lawn/SeedPacket.{h,cpp}`:
//! `SeedPacket::SetPacketType` (1107-1145), `SeedBank::SeedBank` (919-927),
//! `SeedBank::UpdateWidth` (1165-1170), `Board::GetSeedBankExtraWidth`
//! (8716-8720) and `Board::GetSeedPacketPositionX` (8705-8714). The draw and
//! refresh-tick halves belong to the renderer/board update batches.

use crate::constants::{SEEDBANK_MAX, SEED_BANK_OFFSET_X_END};
use crate::enums::SeedType;
use crate::plant_table::{is_upgrade, plant_refresh_time};

/// One slot in the bank. Fields follow the C++ member set the chooser and
/// the save tail touch. // ref: class SeedPacket (SeedPacket.h:32-62)
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SeedPacket {
    /// absolute screen X of the packet (the C++ keeps `mX` on GameObject)
    pub x: i32,
    pub y: i32,
    /// ref: mOffsetX — conveyor-belt slide-in offset
    pub offset_x: i32,
    /// ref: mPacketType
    pub packet_type: SeedType,
    /// ref: mImitaterType
    pub imitater_type: SeedType,
    /// ref: mRefreshCounter
    pub refresh_counter: i32,
    /// ref: mRefreshTime
    pub refresh_time: i32,
    /// ref: mRefreshing
    pub refreshing: bool,
    /// ref: mActive — usable right now (false while refreshing)
    pub active: bool,
    /// ref: mTimesUsed
    pub times_used: i32,
    /// ref: mSlotMachineCountDown -- >0 while the slot-machine card is flipping
    pub slot_machine_countdown: i32,
    /// ref: mSlotMachiningNextSeed -- the seed rolling in below the current one
    pub slot_machining_next_seed: SeedType,
    /// ref: mSlotMachiningPosition -- 0..1 vertical roll progress
    pub slot_machining_position: f32,
}

impl Default for SeedPacket {
    fn default() -> Self {
        Self {
            x: 0,
            y: 0,
            offset_x: 0,
            packet_type: SeedType::SeedNone,
            imitater_type: SeedType::SeedNone,
            refresh_counter: 0,
            refresh_time: 0,
            refreshing: false,
            active: false,
            times_used: 0,
            slot_machine_countdown: 0,
            slot_machining_next_seed: SeedType::SeedNone,
            slot_machining_position: 0.0,
        }
    }
}

/// Outcome flags of `SetPacketType` a caller may want for UI feedback.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PacketRefresh {
    pub refreshing: bool,
    pub refresh_time: i32,
    pub active: bool,
}

impl SeedPacket {
    /// ref: SeedPacket::SetPacketType (SeedPacket.cpp:1107-1145)
    ///
    /// `survival_post_stage` mirrors `IsSurvivalMode() && mSurvivalStage > 0`
    /// and `no_start_refresh` mirrors the challenge set whose packets begin
    /// fully charged (Beghouled, Zombiquarium, Last Stand, I-Zombie,
    /// Scary Potter, Whack a Zombie).
    pub fn set_packet_type(
        &mut self,
        seed_type: SeedType,
        imitater_type: SeedType,
        survival_post_stage: bool,
        no_start_refresh: bool,
    ) -> PacketRefresh {
        self.packet_type = seed_type;
        self.imitater_type = imitater_type;
        self.refresh_counter = 0;
        self.refresh_time = 0;
        self.refreshing = false;
        self.active = true;

        // ref: the imitater pays its mimic's refresh rules
        let use_seed_type =
            if seed_type == SeedType::SeedImitater && imitater_type != SeedType::SeedNone {
                imitater_type
            } else {
                seed_type
            };

        let refresh = if no_start_refresh || survival_post_stage {
            PacketRefresh {
                refreshing: false,
                refresh_time: 0,
                active: true,
            }
        } else if (is_upgrade(use_seed_type) && !survival_post_stage)
            || plant_refresh_time(seed_type, imitater_type) == Some(5000)
        {
            // ref: long recharge — upgrades and 50s plants start on cooldown
            PacketRefresh {
                refreshing: true,
                refresh_time: 3500,
                active: false,
            }
        } else if is_upgrade(use_seed_type) {
            // unreachable in practice: the branch above catches upgrades first;
            // kept for parity with the C++ 8000 survival arm
            PacketRefresh {
                refreshing: true,
                refresh_time: 8000,
                active: false,
            }
        } else if plant_refresh_time(seed_type, imitater_type) == Some(3000) {
            PacketRefresh {
                refreshing: true,
                refresh_time: 2000,
                active: false,
            }
        } else {
            PacketRefresh {
                refreshing: false,
                refresh_time: 0,
                active: true,
            }
        };

        self.refresh_time = refresh.refresh_time;
        self.refreshing = refresh.refreshing;
        self.active = refresh.active;
        refresh
    }
}

/// ref: IMAGE_SEEDBANK's height (the bank's art is 87 px tall; the intro
/// slides the whole strip down from one bank height above the screen).
pub const SEED_BANK_HEIGHT: i32 = 87;

/// The bank widget strip. // ref: class SeedBank (SeedPacket.h:64-90)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SeedBank {
    /// ref: mX / mY — animated in by the cutscene
    pub x: i32,
    pub y: i32,
    /// ref: mWidth — background width + extra width for large banks
    pub width: i32,
    /// ref: mHeight — `IMAGE_SEEDBANK` is 446x87
    pub height: i32,
    /// ref: mNumPackets
    pub num_packets: i32,
    /// ref: mCutSceneDarken
    pub cut_scene_darken: i32,
    /// ref: mConveyorBeltCounter
    pub conveyor_belt_counter: i32,
}

impl Default for SeedBank {
    fn default() -> Self {
        // ref: SeedBank::SeedBank (919-927) — width 446/height 87 are the
        // IMAGE_SEEDBANK dimensions
        Self {
            x: 0,
            y: 0,
            width: 446,
            height: 87,
            num_packets: 0,
            cut_scene_darken: 255,
            conveyor_belt_counter: 0,
        }
    }
}

impl SeedBank {
    /// ref: Board::GetSeedBankExtraWidth (Board.cpp:8716-8720)
    pub fn extra_width(num_packets: i32) -> i32 {
        match num_packets {
            n if n <= 6 => 0,
            7 => 60,
            8 => 76,
            9 => 112,
            _ => 153,
        }
    }

    /// ref: SeedBank::UpdateWidth (SeedPacket.cpp:1165-1170)
    pub fn update_width(&mut self, num_packets: i32) {
        self.num_packets = num_packets;
        self.width = 446 + Self::extra_width(num_packets);
    }

    /// The full width including the sliding-out extra strip.
    pub fn total_width(&self) -> i32 {
        self.width
    }

    /// Packet slot i's absolute X. `num_packets` decides the spacing table.
    /// // ref: Board::GetSeedPacketPositionX (Board.cpp:8705-8714)
    ///
    /// `slot_machine`/`conveyor` mirror the level variants; for the normal
    /// chooser path pass `num_packets` from the bank.
    pub fn packet_position_x(
        index: i32,
        num_packets: i32,
        slot_machine: bool,
        conveyor: bool,
    ) -> i32 {
        if slot_machine {
            return index * 59 + 247;
        }
        if conveyor {
            return index * 50 + 91;
        }
        if num_packets <= 7 {
            index * 59 + 85
        } else if num_packets == 8 {
            index * 54 + 81
        } else if num_packets == 9 {
            index * 52 + 80
        } else {
            index * 51 + 79
        }
    }

    /// Where the bank rests once fully slid in.
    /// // ref: CutScene.cpp:1017 `Move(SEED_BANK_OFFSET_X_END, 0)`
    pub fn rest_position() -> (i32, i32) {
        (SEED_BANK_OFFSET_X_END, 0)
    }

    /// Rect for hit testing against clicks. `x`/`y` are the live position.
    pub fn rect(&self) -> crate::rect::Rect {
        crate::rect::Rect::new(self.x, self.y, self.width, self.height)
    }

    // =================================================================
    // The conveyor-belt bank (SeedPacket.cpp:1018-1163)
    //
    // A conveyor level does not recharge its packets: the belt carries a
    // queue of seeds, Challenge::UpdateConveyorBelt pushes a new one on the
    // right whenever the timer expires, and each packet slides left until it
    // lands on its slot. The packets themselves live on the board (the C++
    // keeps them inside the widget), so every helper takes the slice.
    // =================================================================

    /// ref: SeedBank::GetNumSeedsOnConveyorBelt (1082-1092) -- the queue is
    /// packed from slot 0, so the first empty packet is the count.
    pub fn num_seeds_on_conveyor(&self, packets: &[SeedPacket]) -> i32 {
        for index in 0..self.num_packets.max(0) as usize {
            let Some(packet) = packets.get(index) else {
                return index as i32;
            };
            if packet.packet_type == SeedType::SeedNone {
                return index as i32;
            }
        }
        self.num_packets.max(0)
    }

    /// ref: SeedBank::CountOfTypeOnConveyorBelt (1094-1105)
    pub fn count_of_type_on_conveyor(&self, packets: &[SeedPacket], seed: SeedType) -> i32 {
        let mut count = 0;
        for index in 0..self.num_packets.max(0) as usize {
            let Some(packet) = packets.get(index) else {
                break;
            };
            if packet.packet_type == SeedType::SeedNone {
                break;
            }
            if packet.packet_type == seed {
                count += 1;
            }
        }
        count
    }

    /// ref: SeedBank::AddSeed (1018-1048) -- append one seed to the queue and
    /// let it slide in from the right edge. `place_on_left` lands it
    /// immediately (the C++ uses it for the level's first packet).
    pub fn add_seed(
        &mut self,
        packets: &mut [SeedPacket],
        seed_type: SeedType,
        place_on_left: bool,
    ) {
        if seed_type == SeedType::SeedNone {
            return;
        }
        let num_seeds = self.num_seeds_on_conveyor(packets);
        if num_seeds >= self.num_packets {
            return;
        }
        let index = num_seeds as usize;
        if index >= packets.len() {
            return;
        }
        // ref: 1035-1047 -- the slide-in offset starts off the right edge and
        // never lands closer than 40 px behind the packet in front of it
        let mut offset_x = 515 - (crate::constants::SEED_PACKET_WIDTH + 1) * num_seeds;
        if place_on_left {
            offset_x = 0;
        }
        if num_seeds > 0 {
            let previous_offset = packets[index - 1].offset_x;
            if offset_x < previous_offset {
                offset_x = previous_offset + 40;
            }
        }
        let packet = &mut packets[index];
        packet.packet_type = seed_type;
        packet.refresh_counter = 0;
        packet.refresh_time = 0;
        packet.refreshing = false;
        packet.active = true;
        packet.offset_x = offset_x;
    }

    /// ref: SeedBank::RemoveSeed (1050-1080) -- a planted seed leaves the
    /// queue and everything behind it slides one slot down (with an extra
    /// offset so the strip visibly closes up).
    pub fn remove_seed(&mut self, packets: &mut [SeedPacket], index: i32) {
        if index < 0 || index >= self.num_packets {
            return;
        }
        for slot in index..self.num_packets {
            let i = slot as usize;
            // ref: 1058-1061 -- the queue is packed, so the first empty slot
            // ends the walk
            if packets.get(i).map(|p| p.packet_type) == Some(SeedType::SeedNone) {
                break;
            }
            if slot == self.num_packets - 1 {
                let packet = &mut packets[i];
                packet.packet_type = SeedType::SeedNone;
                packet.offset_x = 0;
            } else {
                // ref: 1069-1073 -- the next seed takes this slot and keeps its
                // slide-in offset, plus one packet width so the strip closes up
                let next = packets[i + 1];
                let packet = &mut packets[i];
                packet.packet_type = next.packet_type;
                packet.offset_x = next.offset_x + crate::constants::SEED_PACKET_WIDTH + 1;
            }
            let packet = &mut packets[i];
            packet.refresh_counter = 0;
            packet.refresh_time = 0;
            packet.refreshing = false;
            packet.active = true;
        }
    }

    /// ref: SeedBank::UpdateConveyorBelt (1147-1163) -- the belt art advances
    /// one cel every `CONVEYOR_SPEED` ticks and the waiting packets slide one
    /// pixel closer to their slot on the same beat.
    pub fn update_conveyor_belt(&mut self, packets: &mut [SeedPacket]) {
        self.conveyor_belt_counter += 1;
        if self.conveyor_belt_counter % CONVEYOR_SPEED != 0 {
            return;
        }
        for index in 0..self.num_packets.max(0) as usize {
            let Some(packet) = packets.get_mut(index) else {
                break;
            };
            if packet.offset_x > 0 {
                packet.offset_x = (packet.offset_x - 1).max(0);
            }
        }
    }
}

/// ref: CONVEYOR_SPEED (SeedPacket.cpp:36) -- the belt steps one pixel every
/// four ticks, which is also its art's cel rate.
pub const CONVEYOR_SPEED: i32 = 4;

/// The hard capacity the C++ arrays hold. // ref: SEEDBANK_MAX
pub const SEED_BANK_CAPACITY: usize = SEEDBANK_MAX as usize;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packet_positions_match_cpp_table() {
        // ref: Board::GetSeedPacketPositionX (8705-8714)
        assert_eq!(SeedBank::packet_position_x(0, 6, false, false), 85);
        assert_eq!(SeedBank::packet_position_x(5, 6, false, false), 85 + 5 * 59);
        assert_eq!(SeedBank::packet_position_x(7, 8, false, false), 81 + 7 * 54);
        assert_eq!(SeedBank::packet_position_x(8, 9, false, false), 80 + 8 * 52);
        assert_eq!(
            SeedBank::packet_position_x(9, 10, false, false),
            79 + 9 * 51
        );
        // slot machine / conveyor variants
        assert_eq!(SeedBank::packet_position_x(2, 3, true, false), 247 + 2 * 59);
        assert_eq!(SeedBank::packet_position_x(3, 10, false, true), 91 + 3 * 50);
    }

    #[test]
    fn extra_width_matches_cpp() {
        // ref: GetSeedBankExtraWidth (8716-8720)
        for n in 0..=6 {
            assert_eq!(SeedBank::extra_width(n), 0);
        }
        assert_eq!(SeedBank::extra_width(7), 60);
        assert_eq!(SeedBank::extra_width(8), 76);
        assert_eq!(SeedBank::extra_width(9), 112);
        assert_eq!(SeedBank::extra_width(10), 153);
    }

    #[test]
    fn set_packet_type_starts_cherrybomb_cooldown() {
        // cherry bomb refreshes in 50s (5000) → SetPacketType gives 3500
        let mut p = SeedPacket::default();
        let r = p.set_packet_type(SeedType::SeedCherrybomb, SeedType::SeedNone, false, false);
        assert_eq!(
            r,
            PacketRefresh {
                refreshing: true,
                refresh_time: 3500,
                active: false
            }
        );
        assert!(p.refreshing && !p.active);
    }

    #[test]
    fn set_packet_type_peashooter_is_active() {
        let mut p = SeedPacket::default();
        let r = p.set_packet_type(SeedType::SeedPeashooter, SeedType::SeedNone, false, false);
        assert_eq!(
            r,
            PacketRefresh {
                refreshing: false,
                refresh_time: 0,
                active: true
            }
        );
        assert!(p.active);
    }

    #[test]
    fn last_stand_packets_skip_the_start_cooldown() {
        // ref: SetPacketType early-return set (1122-1125)
        let mut p = SeedPacket::default();
        let r = p.set_packet_type(SeedType::SeedCherrybomb, SeedType::SeedNone, false, true);
        assert!(r.active && !r.refreshing);
    }
}
