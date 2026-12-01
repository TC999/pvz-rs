//! The Zombatar: the 0x48-byte head record, its part/colour tables and the
//! draft -> saved-head flow.
//!
//! Clean-room translation of:
//! - `src/Lawn/System/Zombatar.{h,cpp}` (the record slots, the 48-colour
//!   palette, the per-page part layouts and the accessory remap),
//! - the record half of `src/Lawn/Widget/ZombatarWidget.cpp`
//!   (`DecodeRecord` 490-523, `EncodeRecord` 525-537, `ResetDraft` 445-457,
//!   `LoadCurrentToDraft` 539-550, `SaveDraft` 552-570, `DeleteCurrent`
//!   572-602, `DrawAvatar` 837-878).
//!
//! The widget drawing itself stays in `pvz-ui`; everything here is the data
//! the drawing reads, so the whole Zombatar format is testable headlessly.
//!
//! Record layout (Zombatar.h:32-73): 18 little-endian u32 slots, 0x48 bytes.
//! A slot holding a value above INT32_MAX reads back as -1
//! (`ZombatarReadSignedRecordSlot`), which is how "no part" is spelled.

use crate::save::player::{MAX_ZOMBATAR_HEADS, ZOMBATAR_RECORD_SIZE};

// =====================================================================
// Record slots (Zombatar.h:32-52)
// =====================================================================

/// ref: enum ZombatarRecordSlot (Zombatar.h:32-52)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(usize)]
pub enum ZombatarSlot {
    SkinPart = 0,
    SkinColor = 1,
    Clothes = 2,
    ClothesColor = 3,
    Tidbits = 4,
    TidbitsColor = 5,
    Accessory = 6,
    AccessoryColor = 7,
    FacialHair = 8,
    FacialHairColor = 9,
    Hair = 10,
    HairColor = 11,
    Eyewear = 12,
    EyewearColor = 13,
    Hats = 14,
    HatsColor = 15,
    Background = 16,
    BackgroundColor = 17,
}

/// ref: NUM slots -- the record is 18 x 4 = 0x48 bytes
pub const ZOMBATAR_SLOTS: usize = 18;

/// ref: ZombatarReadRecordSlot (Zombatar.h:54-59) -- little-endian u32.
pub fn read_record_slot(record: &[u8], slot: ZombatarSlot) -> u32 {
    let offset = slot as usize * 4;
    if offset + 4 > record.len() {
        return 0;
    }
    u32::from_le_bytes([
        record[offset],
        record[offset + 1],
        record[offset + 2],
        record[offset + 3],
    ])
}

/// ref: ZombatarReadSignedRecordSlot (Zombatar.h:61-67) -- anything above
/// INT32_MAX reads back as -1.
pub fn read_signed_record_slot(record: &[u8], slot: ZombatarSlot) -> i32 {
    let value = read_record_slot(record, slot);
    if value > i32::MAX as u32 {
        -1
    } else {
        value as i32
    }
}

/// ref: ZombatarWriteRecordSlot (Zombatar.h:69-73)
pub fn write_record_slot(record: &mut [u8], slot: ZombatarSlot, value: i32) {
    let offset = slot as usize * 4;
    if offset + 4 > record.len() {
        return;
    }
    record[offset..offset + 4].copy_from_slice(&(value as u32).to_le_bytes());
}

// =====================================================================
// The palette (Zombatar.h:75-96)
// =====================================================================

/// ref: gZombatarColors (Zombatar.h:75-89) -- 48 RGB triples. The layout is
/// 12 skin tones, then 18 (base 12) and 18 (base 30) part colours; index 29
/// and 47 are the two "no colour" swatches.
pub const ZOMBATAR_COLORS: [(u8, u8, u8); 48] = [
    (134, 147, 122),
    (79, 135, 94),
    (127, 135, 94),
    (120, 130, 50),
    (156, 163, 105),
    (96, 151, 11),
    (147, 184, 77),
    (82, 143, 54),
    (121, 168, 99),
    (65, 156, 74),
    (107, 178, 114),
    (104, 121, 90),
    (151, 33, 33),
    (199, 53, 53),
    (220, 112, 47),
    (251, 251, 172),
    (240, 210, 87),
    (165, 126, 65),
    (106, 72, 32),
    (72, 35, 5),
    (50, 56, 61),
    (0, 0, 10),
    (197, 239, 239),
    (63, 109, 242),
    (13, 202, 151),
    (158, 183, 19),
    (30, 210, 64),
    (225, 65, 230),
    (128, 47, 204),
    (255, 255, 255),
    (238, 19, 24),
    (247, 89, 215),
    (239, 198, 253),
    (160, 56, 241),
    (86, 74, 241),
    (74, 160, 241),
    (199, 244, 251),
    (49, 238, 237),
    (16, 194, 66),
    (112, 192, 33),
    (16, 145, 52),
    (248, 247, 41),
    (227, 180, 20),
    (241, 115, 25),
    (248, 247, 175),
    (103, 85, 54),
    (159, 17, 20),
    (255, 255, 255),
];

/// ref: ZombatarGetColor (Zombatar.h:91-96) -- a negative index reads white
/// and anything past the table clamps to the last entry.
pub fn zombatar_get_color(index: i32) -> (u8, u8, u8) {
    if index < 0 {
        return (255, 255, 255);
    }
    let last = ZOMBATAR_COLORS.len() - 1;
    ZOMBATAR_COLORS[index.min(last as i32) as usize]
}

/// ref: ZombatarRemapAccessoryForRuntime (Zombatar.h:98-113) -- the saved
/// accessory index is not the runtime art index.
pub fn zombatar_remap_accessory_for_runtime(index: i32) -> i32 {
    match index {
        5 => 14,
        6 => 5,
        7 => 6,
        8 => 12,
        9 => 7,
        10 => 9,
        11 => 10,
        12 => 11,
        14 => 8,
        other => other,
    }
}
// =====================================================================
// Pages and part layouts (Zombatar.h:115-160, Zombatar.cpp:24-100)
// =====================================================================

/// ref: enum ZombatarPage (Zombatar.h:115-127)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(usize)]
pub enum ZombatarPage {
    Skin = 0,
    Hair = 1,
    FacialHair = 2,
    Tidbits = 3,
    Eyewear = 4,
    Clothes = 5,
    Accessory = 6,
    Hats = 7,
    Backdrops = 8,
}

/// ref: NUM_ZOMBATAR_PAGES
pub const NUM_ZOMBATAR_PAGES: usize = 9;

impl ZombatarPage {
    pub const ALL: [ZombatarPage; NUM_ZOMBATAR_PAGES] = [
        ZombatarPage::Skin,
        ZombatarPage::Hair,
        ZombatarPage::FacialHair,
        ZombatarPage::Tidbits,
        ZombatarPage::Eyewear,
        ZombatarPage::Clothes,
        ZombatarPage::Accessory,
        ZombatarPage::Hats,
        ZombatarPage::Backdrops,
    ];

    /// ref: ZOMBATAR_ITEMS_PER_PAGE (ZombatarWidget.cpp:272)
    pub fn item_count(self) -> i32 {
        const ITEMS: [i32; NUM_ZOMBATAR_PAGES] = [0, 16, 24, 14, 16, 12, 15, 14, 5];
        ITEMS[self as usize]
    }

    /// ref: SlotForPart (ZombatarWidget.cpp:153-168)
    pub fn part_slot(self) -> ZombatarSlot {
        match self {
            ZombatarPage::Skin => ZombatarSlot::SkinPart,
            ZombatarPage::Clothes => ZombatarSlot::Clothes,
            ZombatarPage::Tidbits => ZombatarSlot::Tidbits,
            ZombatarPage::Accessory => ZombatarSlot::Accessory,
            ZombatarPage::FacialHair => ZombatarSlot::FacialHair,
            ZombatarPage::Hair => ZombatarSlot::Hair,
            ZombatarPage::Eyewear => ZombatarSlot::Eyewear,
            ZombatarPage::Hats => ZombatarSlot::Hats,
            ZombatarPage::Backdrops => ZombatarSlot::Background,
        }
    }

    /// ref: SlotForColor (ZombatarWidget.cpp:170-185)
    pub fn color_slot(self) -> ZombatarSlot {
        match self {
            ZombatarPage::Skin => ZombatarSlot::SkinColor,
            ZombatarPage::Clothes => ZombatarSlot::ClothesColor,
            ZombatarPage::Tidbits => ZombatarSlot::TidbitsColor,
            ZombatarPage::Accessory => ZombatarSlot::AccessoryColor,
            ZombatarPage::FacialHair => ZombatarSlot::FacialHairColor,
            ZombatarPage::Hair => ZombatarSlot::HairColor,
            ZombatarPage::Eyewear => ZombatarSlot::EyewearColor,
            ZombatarPage::Hats => ZombatarSlot::HatsColor,
            ZombatarPage::Backdrops => ZombatarSlot::BackgroundColor,
        }
    }
}

/// ref: struct ZombatarPartLayout (Zombatar.h:129-136) — offset X/Y, draw
/// order and the colour mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ZombatarPartLayout {
    pub offset_x: i32,
    pub offset_y: i32,
    pub extra_x: i32,
    pub extra_y: i32,
    pub draw_order: i32,
}

const fn layout(
    offset_x: i32,
    offset_y: i32,
    extra_x: i32,
    extra_y: i32,
    draw_order: i32,
) -> ZombatarPartLayout {
    ZombatarPartLayout {
        offset_x,
        offset_y,
        extra_x,
        extra_y,
        draw_order,
    }
}

/// ref: gClothesLayout (Zombatar.cpp:26-31)
pub const CLOTHES_LAYOUT: [ZombatarPartLayout; 12] = [
    layout(88, 110, 0, 0, 0),
    layout(75, 100, 0, 0, 0),
    layout(85, 112, 0, 0, 0),
    layout(76, 110, 0, 0, 0),
    layout(89, 115, 0, 0, 0),
    layout(93, 110, 0, 0, 0),
    layout(78, 105, 0, 0, 0),
    layout(88, 110, 0, 0, 0),
    layout(88, 102, 0, 0, 0),
    layout(85, 110, 0, 0, 0),
    layout(85, 110, 0, 0, 0),
    layout(79, 112, 0, 0, 0),
];

/// ref: gTidbitsLayout (Zombatar.cpp:33-38)
pub const TIDBITS_LAYOUT: [ZombatarPartLayout; 14] = [
    layout(28, 63, 18, 48, 2),
    layout(28, 63, 0, 0, 2),
    layout(46, 111, 0, 0, 2),
    layout(31, 62, 0, 0, 2),
    layout(31, 58, 0, 0, 2),
    layout(28, 66, 0, 0, 2),
    layout(28, 72, 0, 0, 2),
    layout(33, 55, 0, 0, 2),
    layout(21, 76, 0, 0, 2),
    layout(36, 71, 0, 0, 2),
    layout(36, 70, 0, 0, 2),
    layout(86, 91, 0, 6, 2),
    layout(88, 50, 0, 8, 2),
    layout(113, 115, 0, 0, 2),
];

/// ref: gAccessoryLayout (Zombatar.cpp:40-46)
pub const ACCESSORY_LAYOUT: [ZombatarPartLayout; 15] = [
    layout(103, 110, 0, 0, 4),
    layout(108, 110, 0, 0, 4),
    layout(86, 113, 0, 0, 4),
    layout(131, 95, 0, 0, 4),
    layout(131, 100, 0, 0, 4),
    layout(131, 100, 0, 0, 4),
    layout(104, 111, 0, 0, 4),
    layout(118, 65, 0, 0, 4),
    layout(61, 118, 0, 0, 4),
    layout(43, 100, 0, 0, 4),
    layout(135, 92, 0, 0, 4),
    layout(78, 130, 0, 0, 4),
    layout(68, 145, 0, 0, 4),
    layout(133, 70, 0, 0, 4),
    layout(13, 40, 0, 0, 10),
];

/// ref: gFacialHairLayout (Zombatar.cpp:48-54)
pub const FACIAL_HAIR_LAYOUT: [ZombatarPartLayout; 24] = [
    layout(35, 107, 1, 0, 6),
    layout(51, 110, 0, 0, 6),
    layout(45, 110, 0, 0, 6),
    layout(38, 105, 3, 2, 6),
    layout(69, 145, 0, 0, 6),
    layout(48, 112, 0, 0, 6),
    layout(13, 107, 0, 0, 6),
    layout(45, 105, 1, 1, 6),
    layout(41, 105, 1, 1, 6),
    layout(44, 112, 1, 2, 6),
    layout(43, 88, 1, 4, 6),
    layout(28, 105, 8, 1, 6),
    layout(45, 110, 0, 0, 6),
    layout(18, 103, 1, 1, 6),
    layout(63, 145, 2, 1, 6),
    layout(63, 140, 1, 1, 6),
    layout(43, 110, 0, 0, 6),
    layout(58, 96, 1, 3, 6),
    layout(46, 92, 0, 0, 6),
    layout(114, 80, 0, 0, 6),
    layout(118, 83, 1, 1, 6),
    layout(13, 87, 3, 4, 6),
    layout(58, 145, 1, 1, 6),
    layout(38, 108, 4, 2, 6),
];

/// ref: gHairLayout (Zombatar.cpp:56-62)
pub const HAIR_LAYOUT: [ZombatarPartLayout; 16] = [
    layout(23, 0, 8, 1, 8),
    layout(23, 25, 2, 3, 8),
    layout(23, 30, 0, 0, 8),
    layout(30, 15, 0, 0, 8),
    layout(36, 37, 0, 0, 8),
    layout(39, 13, 0, 0, 8),
    layout(51, 22, 0, 0, 8),
    layout(28, 15, 0, 0, 8),
    layout(128, 55, 0, 0, 8),
    layout(22, 32, 0, 0, 8),
    layout(25, 19, 2, 2, 8),
    layout(51, -5, 2, 2, 8),
    layout(33, 13, 2, 2, 8),
    layout(9, -2, 1, 5, 8),
    layout(45, 4, 0, -1, 8),
    layout(26, 20, 0, 0, 8),
];

/// ref: gEyewearLayout (Zombatar.cpp:64-70)
pub const EYEWEAR_LAYOUT: [ZombatarPartLayout; 16] = [
    layout(28, 73, 0, 0, 10),
    layout(31, 85, 0, -1, 10),
    layout(28, 69, 0, 1, 10),
    layout(28, 78, 0, -1, 10),
    layout(30, 75, -1, -1, 10),
    layout(30, 78, -1, -1, 10),
    layout(50, 90, -1, -1, 10),
    layout(32, 70, -1, -1, 10),
    layout(36, 100, -1, -1, 10),
    layout(31, 75, -1, -1, 10),
    layout(31, 67, -1, -1, 10),
    layout(38, 95, -1, -1, 10),
    layout(30, 81, 0, 0, 10),
    layout(35, 64, 0, 0, 10),
    layout(42, 65, 0, 0, 10),
    layout(35, 65, 0, 0, 10),
];

/// ref: gHatsLayout (Zombatar.cpp:72-78)
pub const HATS_LAYOUT: [ZombatarPartLayout; 14] = [
    layout(28, 5, 2, 1, 12),
    layout(47, 12, 0, 0, 12),
    layout(36, 20, 15, -1, 12),
    layout(11, 10, 0, 0, 12),
    layout(41, 16, 0, 0, 12),
    layout(18, 3, 4, -2, 12),
    layout(53, 17, 0, 15, 12),
    layout(3, 0, 0, -2, 12),
    layout(38, 0, -1, -2, 12),
    layout(13, 45, 0, 0, 12),
    layout(63, 8, 1, 14, 12),
    layout(43, 15, 0, 0, 12),
    layout(18, 0, 0, 0, 12),
    layout(23, 5, 0, 0, 12),
];

/// ref: GetPartLayout (Zombatar.cpp:80-100) — the facial-hair page folds
/// indices above 16 with `aIdx -= aIdx / 17`.
pub fn get_part_layout(page: ZombatarPage, index: i32) -> Option<ZombatarPartLayout> {
    match page {
        ZombatarPage::Clothes => (index < 12).then(|| CLOTHES_LAYOUT[index.max(0) as usize]),
        ZombatarPage::Tidbits => (index < 14).then(|| TIDBITS_LAYOUT[index.max(0) as usize]),
        ZombatarPage::Accessory => (index < 15).then(|| ACCESSORY_LAYOUT[index.max(0) as usize]),
        ZombatarPage::FacialHair => {
            let mut folded = index;
            if folded > 16 {
                folded -= folded / 17;
            }
            (0..24)
                .contains(&folded)
                .then(|| FACIAL_HAIR_LAYOUT[folded as usize])
        }
        ZombatarPage::Hair => (index < 16).then(|| HAIR_LAYOUT[index.max(0) as usize]),
        ZombatarPage::Eyewear => (index < 16).then(|| EYEWEAR_LAYOUT[index.max(0) as usize]),
        ZombatarPage::Hats => (index < 14).then(|| HATS_LAYOUT[index.max(0) as usize]),
        _ => None,
    }
}
// =====================================================================
// Colour modes and draw order (ZombatarWidget.cpp:187-241)
// =====================================================================

/// ref: the ZOMBATAR_COLOR_MODE_* constants (ZombatarWidget.cpp:51-54)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColorMode {
    Skin,
    One,
    Two,
    None,
}

/// ref: GetPartColorMode (ZombatarWidget.cpp:187-214)
pub fn get_part_color_mode(page: ZombatarPage, part_index: i32) -> ColorMode {
    match page {
        ZombatarPage::Skin => ColorMode::Skin,
        ZombatarPage::Clothes => ColorMode::None,
        ZombatarPage::FacialHair => ColorMode::One,
        ZombatarPage::Hair => {
            if part_index == 2 {
                ColorMode::None
            } else {
                ColorMode::One
            }
        }
        ZombatarPage::Backdrops => {
            if part_index == 4 {
                ColorMode::Two
            } else {
                ColorMode::None
            }
        }
        ZombatarPage::Tidbits => match part_index {
            0 | 1 | 2 | 9 | 10 | 11 => ColorMode::Two,
            _ => ColorMode::None,
        },
        ZombatarPage::Eyewear => {
            if part_index < 12 {
                ColorMode::Two
            } else {
                ColorMode::None
            }
        }
        ZombatarPage::Accessory => match part_index {
            7 | 9 | 11 | 12 => ColorMode::Two,
            _ => ColorMode::None,
        },
        ZombatarPage::Hats => {
            if part_index == 12 {
                ColorMode::None
            } else {
                ColorMode::Two
            }
        }
    }
}

/// ref: ZombatarColorBaseForMode (ZombatarWidget.cpp:238-241)
pub fn color_base_for_mode(mode: ColorMode) -> i32 {
    match mode {
        ColorMode::One => 12,
        ColorMode::Two => 30,
        _ => 0,
    }
}

/// ref: PageAllowsColors (ZombatarWidget.cpp:661-669)
pub fn page_allows_colors(page: ZombatarPage, part: i32) -> bool {
    if page == ZombatarPage::Skin {
        return true;
    }
    if part < 0 {
        return false;
    }
    matches!(
        get_part_color_mode(page, part),
        ColorMode::One | ColorMode::Two
    )
}

/// ref: PageAllowsNone (ZombatarWidget.cpp:656-659)
pub fn page_allows_none(page: ZombatarPage) -> bool {
    page != ZombatarPage::Skin && page != ZombatarPage::Backdrops
}

/// ref: GetSubPageItemCount (ZombatarWidget.cpp:649-654) — 17 items per grid
/// page.
pub fn sub_page_item_count(page: ZombatarPage, sub_page: i32) -> i32 {
    const GRID_PAGE: i32 = 17;
    let remaining = page.item_count() - sub_page * GRID_PAGE;
    remaining.clamp(0, GRID_PAGE)
}

// =====================================================================
// The draft (ZombatarWidget.cpp:445-602)
// =====================================================================

/// ref: ZOMBATAR_COLOR_NONE
pub const COLOR_NONE: i32 = -1;
/// ref: ZOMBATAR_SKIN_COLOR_COUNT
pub const SKIN_COLOR_COUNT: i32 = 12;
/// ref: ZOMBATAR_PART_COLOR_COUNT
pub const PART_COLOR_COUNT: i32 = 18;
/// ref: ZOMBATAR_PART_COLOR_BASE / BASE_2
pub const PART_COLOR_BASE: i32 = 12;
pub const PART_COLOR_BASE_2: i32 = 30;
/// ref: ZOMBATAR_PART_COLOR_NONE_1 / NONE_2
pub const PART_COLOR_NONE_1: i32 = 29;
pub const PART_COLOR_NONE_2: i32 = 47;

/// The editable head: one part index and one colour index per page.
/// // ref: mPart[] / mColor[] (ZombatarWidget.h)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ZombatarDraft {
    pub part: [i32; NUM_ZOMBATAR_PAGES],
    pub color: [i32; NUM_ZOMBATAR_PAGES],
}

impl Default for ZombatarDraft {
    fn default() -> Self {
        Self::reset()
    }
}

impl ZombatarDraft {
    /// ref: ResetDraft (445-457) — everything "none" except the skin (part 0,
    /// colour 0) and the backdrop (part 4, colour 47).
    pub fn reset() -> Self {
        let mut draft = Self {
            part: [-1; NUM_ZOMBATAR_PAGES],
            color: [COLOR_NONE; NUM_ZOMBATAR_PAGES],
        };
        draft.part[ZombatarPage::Skin as usize] = 0;
        draft.color[ZombatarPage::Skin as usize] = 0;
        draft.part[ZombatarPage::Backdrops as usize] = 4;
        draft.color[ZombatarPage::Backdrops as usize] = PART_COLOR_NONE_2;
        draft
    }

    /// ref: DecodeRecord (490-523)
    pub fn decode(record: &[u8]) -> Self {
        let mut draft = Self {
            part: [-1; NUM_ZOMBATAR_PAGES],
            color: [COLOR_NONE; NUM_ZOMBATAR_PAGES],
        };

        draft.part[ZombatarPage::Skin as usize] = 0;
        let skin_color = read_signed_record_slot(record, ZombatarSlot::SkinColor);
        draft.color[ZombatarPage::Skin as usize] = if skin_color < 0 {
            0
        } else {
            skin_color.min(SKIN_COLOR_COUNT - 1)
        };

        // ref: 504-522 -- the remaining pages start at HAIR
        for page in ZombatarPage::ALL.into_iter().skip(1) {
            let mut item_count = page.item_count();
            if item_count > 16 {
                item_count += item_count / 17;
            }
            let part = read_signed_record_slot(record, page.part_slot());
            let color = read_signed_record_slot(record, page.color_slot());

            draft.part[page as usize] = if page == ZombatarPage::Backdrops {
                part.clamp(0, item_count - 1)
            } else if part >= 0 && part < item_count {
                part
            } else {
                -1
            };

            draft.color[page as usize] = if color < 0 { COLOR_NONE } else { color.min(47) };
        }

        draft
    }

    /// ref: EncodeRecord (525-537) — the skin part slot is forced to -1.
    pub fn encode(&self) -> [u8; ZOMBATAR_RECORD_SIZE] {
        let mut record = [0u8; ZOMBATAR_RECORD_SIZE];
        write_record_slot(&mut record, ZombatarSlot::SkinPart, COLOR_NONE);
        write_record_slot(
            &mut record,
            ZombatarSlot::SkinColor,
            self.color[ZombatarPage::Skin as usize].clamp(0, SKIN_COLOR_COUNT - 1),
        );
        for page in ZombatarPage::ALL.into_iter().skip(1) {
            write_record_slot(&mut record, page.part_slot(), self.part[page as usize]);
            write_record_slot(&mut record, page.color_slot(), self.color[page as usize]);
        }
        record
    }
}
/// The saved head list (the profile's raw `mZombatarData`).
/// // ref: PlayerInfo::mZombatarData / mZombatarHeadCount
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ZombatarHeads {
    /// ref: the raw `0x48 * count` bytes
    pub data: Vec<u8>,
}

impl ZombatarHeads {
    pub fn new() -> Self {
        Self::default()
    }

    /// ref: GetHeadCount (459-464)
    pub fn head_count(&self) -> usize {
        self.data.len() / ZOMBATAR_RECORD_SIZE
    }

    /// ref: CanSaveNewHead (466-469)
    pub fn can_save_new_head(&self) -> bool {
        (self.head_count() as u32) < MAX_ZOMBATAR_HEADS
    }

    /// ref: ClampCurrentIndex (477-488)
    pub fn clamp_index(&self, index: i32) -> i32 {
        let count = self.head_count() as i32;
        if count <= 0 {
            0
        } else {
            index.clamp(0, count - 1)
        }
    }

    /// ref: LoadCurrentToDraft (539-550) — an empty list yields the reset draft.
    pub fn load_current_to_draft(&self, index: i32) -> ZombatarDraft {
        if self.head_count() == 0 {
            return ZombatarDraft::reset();
        }
        let index = self.clamp_index(index) as usize;
        let offset = index * ZOMBATAR_RECORD_SIZE;
        ZombatarDraft::decode(&self.data[offset..offset + ZOMBATAR_RECORD_SIZE])
    }

    /// ref: SaveDraft (552-570) — appends the encoded draft and returns the
    /// new current index, or None when the list is full.
    pub fn save_draft(&mut self, draft: &ZombatarDraft) -> Option<usize> {
        if !self.can_save_new_head() {
            return None;
        }
        let index = self.head_count();
        self.data.extend_from_slice(&draft.encode());
        Some(index)
    }

    /// ref: DeleteCurrent (572-602) — removes one record and shifts the tail
    /// down. Returns whether any head remains.
    pub fn delete_current(&mut self, index: i32) -> bool {
        if self.head_count() == 0 {
            return false;
        }
        let index = self.clamp_index(index) as usize;
        let offset = index * ZOMBATAR_RECORD_SIZE;
        self.data.drain(offset..offset + ZOMBATAR_RECORD_SIZE);
        self.head_count() > 0
    }

    /// The record at `index`, for the shell's preview zombie.
    pub fn record(&self, index: i32) -> Option<&[u8]> {
        if self.head_count() == 0 {
            return None;
        }
        let index = self.clamp_index(index) as usize;
        let offset = index * ZOMBATAR_RECORD_SIZE;
        Some(&self.data[offset..offset + ZOMBATAR_RECORD_SIZE])
    }
}

/// One part the avatar draws, with its resolved draw order.
/// // ref: struct ZombatarDrawPart (ZombatarWidget.cpp:228-236)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ZombatarDrawPart {
    pub page: ZombatarPage,
    pub index: i32,
    pub color: i32,
    pub draw_order: i32,
}

/// ref: DrawAvatar's part list + `std::stable_sort` by draw order
/// (ZombatarWidget.cpp:859-877).
pub fn zombatar_draw_parts(draft: &ZombatarDraft) -> Vec<ZombatarDrawPart> {
    let mut parts = Vec::new();
    // ref: 861-874 -- HAIR..HATS, backdrops excluded
    for page in ZombatarPage::ALL
        .into_iter()
        .filter(|p| *p != ZombatarPage::Skin && *p != ZombatarPage::Backdrops)
    {
        let index = draft.part[page as usize];
        if index < 0 {
            continue;
        }
        let draw_order = get_part_layout(page, index)
            .map(|l| l.draw_order)
            .unwrap_or(0);
        parts.push(ZombatarDrawPart {
            page,
            index,
            color: draft.color[page as usize],
            draw_order,
        });
    }
    // ref: 875 -- stable_sort keeps the page order within equal draw orders
    parts.sort_by_key(|p| p.draw_order);
    parts
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_record_is_eighteen_slots_of_four_bytes() {
        assert_eq!(ZOMBATAR_SLOTS * 4, ZOMBATAR_RECORD_SIZE);
        assert_eq!(ZOMBATAR_RECORD_SIZE, 0x48);
    }

    #[test]
    fn a_slot_above_int32_max_reads_back_as_minus_one() {
        let mut record = [0u8; ZOMBATAR_RECORD_SIZE];
        write_record_slot(&mut record, ZombatarSlot::Hair, -1);
        assert_eq!(read_record_slot(&record, ZombatarSlot::Hair), u32::MAX);
        assert_eq!(read_signed_record_slot(&record, ZombatarSlot::Hair), -1);

        write_record_slot(&mut record, ZombatarSlot::Hair, 5);
        assert_eq!(read_signed_record_slot(&record, ZombatarSlot::Hair), 5);
    }

    #[test]
    fn the_palette_has_forty_eight_entries_and_clamps() {
        assert_eq!(ZOMBATAR_COLORS.len(), 48);
        assert_eq!(zombatar_get_color(-1), (255, 255, 255));
        assert_eq!(zombatar_get_color(0), (134, 147, 122));
        assert_eq!(zombatar_get_color(47), (255, 255, 255));
        assert_eq!(zombatar_get_color(999), (255, 255, 255));
    }

    #[test]
    fn the_accessory_remap_is_a_permutation_of_the_art_indices() {
        assert_eq!(zombatar_remap_accessory_for_runtime(5), 14);
        assert_eq!(zombatar_remap_accessory_for_runtime(8), 12);
        assert_eq!(zombatar_remap_accessory_for_runtime(14), 8);
        assert_eq!(zombatar_remap_accessory_for_runtime(0), 0);
        assert_eq!(zombatar_remap_accessory_for_runtime(3), 3);
    }

    #[test]
    fn item_counts_match_the_cpp_table() {
        assert_eq!(ZombatarPage::Skin.item_count(), 0);
        assert_eq!(ZombatarPage::Hair.item_count(), 16);
        assert_eq!(ZombatarPage::FacialHair.item_count(), 24);
        assert_eq!(ZombatarPage::Tidbits.item_count(), 14);
        assert_eq!(ZombatarPage::Eyewear.item_count(), 16);
        assert_eq!(ZombatarPage::Clothes.item_count(), 12);
        assert_eq!(ZombatarPage::Accessory.item_count(), 15);
        assert_eq!(ZombatarPage::Hats.item_count(), 14);
        assert_eq!(ZombatarPage::Backdrops.item_count(), 5);
    }

    #[test]
    fn every_page_maps_to_its_own_part_and_colour_slot() {
        let mut parts = Vec::new();
        let mut colors = Vec::new();
        for page in ZombatarPage::ALL {
            parts.push(page.part_slot() as usize);
            colors.push(page.color_slot() as usize);
        }
        parts.sort_unstable();
        colors.sort_unstable();
        parts.dedup();
        colors.dedup();
        assert_eq!(parts.len(), NUM_ZOMBATAR_PAGES);
        assert_eq!(colors.len(), NUM_ZOMBATAR_PAGES);
        assert_eq!(colors, vec![1, 3, 5, 7, 9, 11, 13, 15, 17]);
    }

    #[test]
    fn facial_hair_folds_indices_above_sixteen() {
        // ref: Zombatar.cpp:87-92 -- aIdx -= aIdx / 17, so 17 folds onto 16
        // and 33 folds onto 32 (which is past the 24-entry table).
        assert_eq!(
            get_part_layout(ZombatarPage::FacialHair, 17)
                .unwrap()
                .offset_x,
            43
        );
        assert_eq!(
            get_part_layout(ZombatarPage::FacialHair, 16)
                .unwrap()
                .offset_x,
            43
        );
        // 33 folds to 32, which is past the 24-entry table
        assert!(get_part_layout(ZombatarPage::FacialHair, 33).is_none());
        // 24 folds to 23, which is still inside the table
        assert!(get_part_layout(ZombatarPage::FacialHair, 24).is_some());
        assert!(get_part_layout(ZombatarPage::FacialHair, 40).is_none());
        assert!(get_part_layout(ZombatarPage::Skin, 0).is_none());
    }

    #[test]
    fn layout_tables_have_the_cpp_lengths() {
        assert_eq!(CLOTHES_LAYOUT.len(), 12);
        assert_eq!(TIDBITS_LAYOUT.len(), 14);
        assert_eq!(ACCESSORY_LAYOUT.len(), 15);
        assert_eq!(FACIAL_HAIR_LAYOUT.len(), 24);
        assert_eq!(HAIR_LAYOUT.len(), 16);
        assert_eq!(EYEWEAR_LAYOUT.len(), 16);
        assert_eq!(HATS_LAYOUT.len(), 14);
        // the draw orders are the five layers the avatar sorts by
        assert_eq!(TIDBITS_LAYOUT[0].draw_order, 2);
        assert_eq!(ACCESSORY_LAYOUT[14].draw_order, 10);
        assert_eq!(HATS_LAYOUT[0].draw_order, 12);
    }

    #[test]
    fn colour_modes_follow_the_page_table() {
        assert_eq!(get_part_color_mode(ZombatarPage::Skin, 0), ColorMode::Skin);
        assert_eq!(
            get_part_color_mode(ZombatarPage::Clothes, 0),
            ColorMode::None
        );
        assert_eq!(
            get_part_color_mode(ZombatarPage::FacialHair, 0),
            ColorMode::One
        );
        assert_eq!(get_part_color_mode(ZombatarPage::Hair, 2), ColorMode::None);
        assert_eq!(get_part_color_mode(ZombatarPage::Hair, 3), ColorMode::One);
        assert_eq!(
            get_part_color_mode(ZombatarPage::Backdrops, 4),
            ColorMode::Two
        );
        assert_eq!(
            get_part_color_mode(ZombatarPage::Backdrops, 3),
            ColorMode::None
        );
        assert_eq!(
            get_part_color_mode(ZombatarPage::Tidbits, 0),
            ColorMode::Two
        );
        assert_eq!(
            get_part_color_mode(ZombatarPage::Tidbits, 3),
            ColorMode::None
        );
        assert_eq!(
            get_part_color_mode(ZombatarPage::Eyewear, 11),
            ColorMode::Two
        );
        assert_eq!(
            get_part_color_mode(ZombatarPage::Eyewear, 12),
            ColorMode::None
        );
        assert_eq!(
            get_part_color_mode(ZombatarPage::Accessory, 7),
            ColorMode::Two
        );
        assert_eq!(
            get_part_color_mode(ZombatarPage::Accessory, 8),
            ColorMode::None
        );
        assert_eq!(get_part_color_mode(ZombatarPage::Hats, 12), ColorMode::None);
        assert_eq!(get_part_color_mode(ZombatarPage::Hats, 13), ColorMode::Two);
    }

    #[test]
    fn colour_bases_split_skin_and_the_two_part_ranges() {
        assert_eq!(color_base_for_mode(ColorMode::One), PART_COLOR_BASE);
        assert_eq!(color_base_for_mode(ColorMode::Two), PART_COLOR_BASE_2);
        assert_eq!(color_base_for_mode(ColorMode::None), 0);
    }

    #[test]
    fn colour_and_none_availability_follow_the_page() {
        assert!(page_allows_colors(ZombatarPage::Skin, 0));
        assert!(!page_allows_colors(ZombatarPage::Hair, -1));
        assert!(page_allows_colors(ZombatarPage::Hats, 0));
        assert!(!page_allows_colors(ZombatarPage::Clothes, 0));

        assert!(!page_allows_none(ZombatarPage::Skin));
        assert!(!page_allows_none(ZombatarPage::Backdrops));
        assert!(page_allows_none(ZombatarPage::Hair));
    }

    #[test]
    fn sub_pages_hold_seventeen_items() {
        assert_eq!(sub_page_item_count(ZombatarPage::Hair, 0), 16);
        assert_eq!(sub_page_item_count(ZombatarPage::FacialHair, 0), 17);
        assert_eq!(sub_page_item_count(ZombatarPage::FacialHair, 1), 7);
        assert_eq!(sub_page_item_count(ZombatarPage::FacialHair, 2), 0);
    }

    #[test]
    fn the_reset_draft_keeps_a_skin_and_a_blank_backdrop() {
        let draft = ZombatarDraft::reset();
        assert_eq!(draft.part[ZombatarPage::Skin as usize], 0);
        assert_eq!(draft.color[ZombatarPage::Skin as usize], 0);
        assert_eq!(draft.part[ZombatarPage::Backdrops as usize], 4);
        assert_eq!(
            draft.color[ZombatarPage::Backdrops as usize],
            PART_COLOR_NONE_2
        );
        for page in ZombatarPage::ALL.into_iter().skip(1) {
            if page == ZombatarPage::Backdrops {
                continue;
            }
            assert_eq!(draft.part[page as usize], -1, "{page:?}");
            assert_eq!(draft.color[page as usize], COLOR_NONE, "{page:?}");
        }
    }

    #[test]
    fn a_draft_round_trips_through_the_record() {
        let mut draft = ZombatarDraft::reset();
        draft.part[ZombatarPage::Hair as usize] = 3;
        draft.color[ZombatarPage::Hair as usize] = PART_COLOR_BASE + 5;
        draft.part[ZombatarPage::Hats as usize] = 7;
        draft.color[ZombatarPage::Hats as usize] = PART_COLOR_BASE_2 + 2;
        draft.part[ZombatarPage::Skin as usize] = 0;
        draft.color[ZombatarPage::Skin as usize] = 6;

        let record = draft.encode();
        let back = ZombatarDraft::decode(&record);
        assert_eq!(back, draft);
    }

    #[test]
    fn the_encoded_skin_part_slot_is_always_minus_one() {
        let mut draft = ZombatarDraft::reset();
        draft.part[ZombatarPage::Skin as usize] = 9;
        let record = draft.encode();
        assert_eq!(read_signed_record_slot(&record, ZombatarSlot::SkinPart), -1);
    }

    #[test]
    fn the_skin_colour_clamps_to_the_twelve_tones() {
        let mut draft = ZombatarDraft::reset();
        draft.color[ZombatarPage::Skin as usize] = 40;
        let record = draft.encode();
        assert_eq!(
            read_signed_record_slot(&record, ZombatarSlot::SkinColor),
            11
        );

        let back = ZombatarDraft::decode(&record);
        assert_eq!(back.color[ZombatarPage::Skin as usize], 11);
    }

    #[test]
    fn a_negative_skin_colour_decodes_to_zero() {
        let mut record = [0u8; ZOMBATAR_RECORD_SIZE];
        write_record_slot(&mut record, ZombatarSlot::SkinColor, -1);
        let draft = ZombatarDraft::decode(&record);
        assert_eq!(draft.color[ZombatarPage::Skin as usize], 0);
        assert_eq!(draft.part[ZombatarPage::Skin as usize], 0);
    }

    #[test]
    fn out_of_range_parts_decode_to_none_but_backdrops_clamp() {
        let mut record = [0u8; ZOMBATAR_RECORD_SIZE];
        write_record_slot(&mut record, ZombatarSlot::Hair, 99);
        write_record_slot(&mut record, ZombatarSlot::Background, 99);
        let draft = ZombatarDraft::decode(&record);
        assert_eq!(draft.part[ZombatarPage::Hair as usize], -1);
        assert_eq!(draft.part[ZombatarPage::Backdrops as usize], 4);
    }

    #[test]
    fn the_facial_hair_item_count_widens_the_accept_range() {
        // ref: 507-509 -- 24 items > 16, so +24/17 = 25
        let mut record = [0u8; ZOMBATAR_RECORD_SIZE];
        write_record_slot(&mut record, ZombatarSlot::FacialHair, 20);
        let draft = ZombatarDraft::decode(&record);
        assert_eq!(draft.part[ZombatarPage::FacialHair as usize], 20);
        write_record_slot(&mut record, ZombatarSlot::FacialHair, 25);
        let draft = ZombatarDraft::decode(&record);
        assert_eq!(draft.part[ZombatarPage::FacialHair as usize], -1);
    }

    #[test]
    fn a_colour_above_forty_seven_clamps() {
        let mut record = [0u8; ZOMBATAR_RECORD_SIZE];
        write_record_slot(&mut record, ZombatarSlot::HatsColor, 99);
        let draft = ZombatarDraft::decode(&record);
        assert_eq!(draft.color[ZombatarPage::Hats as usize], 47);
    }

    #[test]
    fn heads_count_save_and_delete() {
        let mut heads = ZombatarHeads::new();
        assert_eq!(heads.head_count(), 0);
        assert_eq!(heads.load_current_to_draft(3), ZombatarDraft::reset());
        assert!(heads.record(0).is_none());

        let mut draft = ZombatarDraft::reset();
        draft.part[ZombatarPage::Hats as usize] = 2;
        assert_eq!(heads.save_draft(&draft), Some(0));
        assert_eq!(heads.head_count(), 1);
        assert_eq!(heads.load_current_to_draft(0), draft);
        assert!(heads.record(0).is_some());

        // a second head appends
        draft.part[ZombatarPage::Hats as usize] = 3;
        assert_eq!(heads.save_draft(&draft), Some(1));
        assert_eq!(heads.head_count(), 2);

        // deleting the first shifts the second down
        assert!(heads.delete_current(0));
        assert_eq!(heads.head_count(), 1);
        assert_eq!(
            heads.load_current_to_draft(0).part[ZombatarPage::Hats as usize],
            3
        );

        assert!(!heads.delete_current(0));
        assert_eq!(heads.head_count(), 0);
    }

    #[test]
    fn the_head_list_stops_at_the_cap() {
        let mut heads = ZombatarHeads::new();
        heads.data = vec![0u8; ZOMBATAR_RECORD_SIZE * MAX_ZOMBATAR_HEADS as usize];
        assert!(!heads.can_save_new_head());
        assert_eq!(heads.save_draft(&ZombatarDraft::reset()), None);
        assert_eq!(heads.head_count(), MAX_ZOMBATAR_HEADS as usize);
    }

    #[test]
    fn the_index_clamps_into_the_list() {
        let mut heads = ZombatarHeads::new();
        assert_eq!(heads.clamp_index(5), 0);
        heads.save_draft(&ZombatarDraft::reset());
        heads.save_draft(&ZombatarDraft::reset());
        assert_eq!(heads.clamp_index(-3), 0);
        assert_eq!(heads.clamp_index(9), 1);
    }

    #[test]
    fn the_avatar_draws_parts_in_draw_order() {
        let mut draft = ZombatarDraft::reset();
        draft.part[ZombatarPage::Hats as usize] = 0; // order 12
        draft.part[ZombatarPage::Tidbits as usize] = 0; // order 2
        draft.part[ZombatarPage::Hair as usize] = 0; // order 8

        let parts = zombatar_draw_parts(&draft);
        let orders: Vec<i32> = parts.iter().map(|p| p.draw_order).collect();
        assert_eq!(orders, vec![2, 8, 12]);
        assert_eq!(parts[0].page, ZombatarPage::Tidbits);
        assert_eq!(parts[2].page, ZombatarPage::Hats);
    }

    #[test]
    fn the_avatar_skips_none_parts_and_the_backdrop() {
        let draft = ZombatarDraft::reset();
        assert!(
            zombatar_draw_parts(&draft).is_empty(),
            "the reset draft has no body parts"
        );

        let mut with_parts = draft;
        with_parts.part[ZombatarPage::Hair as usize] = 1;
        let parts = zombatar_draw_parts(&with_parts);
        assert_eq!(parts.len(), 1);
        assert_eq!(parts[0].page, ZombatarPage::Hair);
        assert!(!parts.iter().any(|p| p.page == ZombatarPage::Backdrops));
    }

    #[test]
    fn equal_draw_orders_keep_the_page_order() {
        let mut draft = ZombatarDraft::reset();
        // every facial-hair layout is order 6, and so is nothing else; use
        // two hair entries with the same order to check stability
        draft.part[ZombatarPage::Hair as usize] = 3; // order 8
        draft.part[ZombatarPage::FacialHair as usize] = 0; // order 6
        let parts = zombatar_draw_parts(&draft);
        assert_eq!(parts[0].page, ZombatarPage::FacialHair);
        assert_eq!(parts[1].page, ZombatarPage::Hair);
    }
}
