//! The Zombatar editor: the create sheet, the saved-head list, the confirm
//! dialog and the transitions between them.
//!
//! Clean-room rewrite of `ZombatarWidget` (Widget/ZombatarWidget.cpp:974-1221)
//! plus the layout helpers it uses (`GetCategoryRect`/`GetItemRect`/
//! `GetColorRect`/`FitIconRect`, 604-642 / 243-270).
//!
//! The record model (draft, palette, part layouts, per-page item counts) lives
//! in `pvz_core::zombatar`; this module is the screen: where each cell sits,
//! which image each cell draws, and what the states paint.

use crate::widget::Canvas;
use pvz_core::zombatar::{
    color_base_for_mode as core_color_base, get_part_color_mode, get_part_layout, page_allows_none,
    zombatar_draw_parts, zombatar_get_color, ColorMode, ZombatarDraft, ZombatarPage,
    NUM_ZOMBATAR_PAGES, PART_COLOR_COUNT, PART_COLOR_NONE_1, PART_COLOR_NONE_2, SKIN_COLOR_COUNT,
};

/// ref: RECORD_SIZE — one saved head is 0x48 bytes
pub const RECORD_SIZE: usize = 0x48;

// =====================================================================
// Layout constants (ZombatarWidget.cpp:43-151)
// =====================================================================

pub const PANEL_X: i32 = 25;
pub const PANEL_Y: i32 = 25;
pub const PANEL_WIDTH: i32 = 560;
pub const INNER_X: i32 = 152;
pub const INNER_Y: i32 = 125;
pub const COLORS_X: i32 = 221;
pub const COLORS_Y: i32 = 335;
pub const PREVIEW_X: i32 = 592;
pub const PREVIEW_Y: i32 = 115;

pub const TABS_X: i32 = 58;
pub const TABS_Y0: i32 = 128;
/// ref: 69 -- the parts grid is six cells wide
pub const GRID_COLS: i32 = 6;
/// ref: 70 -- one page of the grid holds 17 cells
pub const GRID_PAGE: i32 = 17;
pub const GRID_GAP: i32 = -4;
pub const GRID_BIAS_X: i32 = 50;

pub const CELL_INSET: i32 = 9;
pub const CELL_ZOMBIE_MARGIN: i32 = 10;

pub const ALIGN_TOP: i32 = 0x02;
pub const ALIGN_BOTTOM: i32 = 0x04;
pub const ALIGN_LEFT: i32 = 0x08;
pub const ALIGN_RIGHT: i32 = 0x10;

pub const COLOR_COLS: i32 = 9;
pub const COLOR_GAP: i32 = 4;
pub const COLOR_X: i32 = 238;
pub const COLOR_Y: i32 = 367;
pub const COLOR_HINT_X: i32 = 240;
pub const COLOR_HINT_Y: i32 = 380;

pub const START_TEXT_Y: i32 = 185;
pub const START_TEXT_WIDTH: i32 = 500;
pub const START_TEXT_HEIGHT: i32 = 100;

pub const PREV_PAGE_X: i32 = 175;
pub const NEXT_PAGE_X: i32 = 497;
pub const PAGE_BTN_Y: i32 = 372;

pub const LIST_PORTRAIT_Y: i32 = 175;
pub const LIST_SPACING: i32 = 40;
pub const LIST_CENTER_INSET: i32 = 30;
pub const LIST_CLIP_X: i32 = 58;
pub const LIST_CLIP_Y: i32 = 125;
pub const LIST_CLIP_RIGHT: i32 = 63;
pub const LIST_FILL_HEIGHT: i32 = 331;
pub const LIST_BLANK_WIDTH: i32 = 179;
pub const LIST_COUNTER_X: i32 = 221;
pub const LIST_COUNTER_Y: i32 = 161;
pub const LIST_DELETE_X: i32 = 351;
pub const LIST_DELETE_Y: i32 = 161;

pub const CONFIRM_HEADER_X: i32 = 305;
pub const CONFIRM_HEADER_Y: i32 = 185;
pub const CONFIRM_TEXT_X: i32 = 60;
pub const CONFIRM_TEXT_Y: i32 = 225;
pub const CONFIRM_TEXT_WIDTH: i32 = 500;
pub const CONFIRM_TEXT_HEIGHT: i32 = 100;
pub const CONFIRM_ACCEPT_LABEL_X: i32 = 195;
pub const CONFIRM_BACK_LABEL_X: i32 = 435;
pub const CONFIRM_LABEL_Y: i32 = 335;

pub const TRANSITION_TICKS: i32 = 90;
pub const VEIL_X: i32 = 58;
pub const VEIL_Y: i32 = 125;
pub const VEIL_RIGHT_INSET: i32 = 63;
pub const VEIL_HEIGHT: i32 = 331;

pub const AVATAR_GROUND_X: i32 = 600;
pub const AVATAR_GROUND_Y: i32 = 300;
pub const AVATAR_GROUND_CLIP_TOP: i32 = 10;

/// ref: the dim tint unselected grid cells draw with
pub const CELL_DIM_ALPHA: u32 = 0x80;
/// ref: 151 -- the page-button disabled tint
pub const PAGE_BTN_DISABLED_TINT: [f32; 3] = [108.0 / 255.0, 109.0 / 255.0, 140.0 / 255.0];

// =====================================================================
// Image ids
// =====================================================================

pub const IMAGE_ZOMBATAR_MAIN_BG: &str = "IMAGE_ZOMBATAR_MAIN_BG";
pub const IMAGE_ZOMBATAR_DISPLAY_WINDOW: &str = "IMAGE_ZOMBATAR_DISPLAY_WINDOW";
pub const IMAGE_ZOMBATAR_WIDGET_BG: &str = "IMAGE_ZOMBATAR_WIDGET_BG";
pub const IMAGE_ZOMBATAR_WIDGET_INNER_BG: &str = "IMAGE_ZOMBATAR_WIDGET_INNER_BG";
pub const IMAGE_ZOMBATAR_ACCESSORY_BG: &str = "IMAGE_ZOMBATAR_ACCESSORY_BG";
pub const IMAGE_ZOMBATAR_ACCESSORY_BG_HIGHLIGHT: &str = "IMAGE_ZOMBATAR_ACCESSORY_BG_HIGHLIGHT";
pub const IMAGE_ZOMBATAR_ACCESSORY_BG_NONE: &str = "IMAGE_ZOMBATAR_ACCESSORY_BG_NONE";
pub const IMAGE_ZOMBATAR_COLORS_BG: &str = "IMAGE_ZOMBATAR_COLORS_BG";
pub const IMAGE_ZOMBATAR_COLORPICKER: &str = "IMAGE_ZOMBATAR_COLORPICKER";
pub const IMAGE_ZOMBATAR_COLORPICKER_NONE: &str = "IMAGE_ZOMBATAR_COLORPICKER_NONE";
pub const IMAGE_ZOMBATAR_ZOMBIE_BLANK: &str = "IMAGE_ZOMBATAR_ZOMBIE_BLANK";
pub const IMAGE_ZOMBATAR_ZOMBIE_BLANK_SKIN: &str = "IMAGE_ZOMBATAR_ZOMBIE_BLANK_SKIN";
pub const IMAGE_ZOMBATAR_BACKGROUND_BLANK: &str = "IMAGE_ZOMBATAR_BACKGROUND_BLANK";
pub const IMAGE_ZOMBATAR_PREV_BUTTON: &str = "IMAGE_ZOMBATAR_PREV_BUTTON";
pub const IMAGE_ZOMBATAR_NEXT_BUTTON: &str = "IMAGE_ZOMBATAR_NEXT_BUTTON";
pub const IMAGE_ALMANAC_GROUNDDAY: &str = "IMAGE_ALMANAC_GROUNDDAY";

pub const FONT_BRIANNETOD12: &str = "FONT_BRIANNETOD12";
pub const FONT_DWARVENTODCRAFT12: &str = "FONT_DWARVENTODCRAFT12";
pub const FONT_DWARVENTODCRAFT15: &str = "FONT_DWARVENTODCRAFT15";
pub const FONT_HOUSEOFTERROR28: &str = "FONT_HOUSEOFTERROR28";
pub const FONT_CONTINUUMBOLD14: &str = "FONT_CONTINUUMBOLD14";

/// ref: the five backdrop images (GetBackgroundImage, 701-712)
pub const BACKGROUNDS: [&str; 5] = [
    "IMAGE_ZOMBATAR_BACKGROUND_CRAZYDAVE",
    "IMAGE_ZOMBATAR_BACKGROUND_MENU",
    "IMAGE_ZOMBATAR_BACKGROUND_MENU_DOS",
    "IMAGE_ZOMBATAR_BACKGROUND_ROOF",
    "IMAGE_ZOMBATAR_BACKGROUND_BLANK",
];
/// ref: the nine category tab images, each with normal/highlight/over
pub const CATEGORY_IMAGES: [[&str; 3]; NUM_ZOMBATAR_PAGES] = [
    [
        "IMAGE_ZOMBATAR_SKIN_BUTTON",
        "IMAGE_ZOMBATAR_SKIN_BUTTON_HIGHLIGHT",
        "IMAGE_ZOMBATAR_SKIN_BUTTON_HIGHLIGHT",
    ],
    [
        "IMAGE_ZOMBATAR_HAIR_BUTTON",
        "IMAGE_ZOMBATAR_HAIR_BUTTON_HIGHLIGHT",
        "IMAGE_ZOMBATAR_HAIR_BUTTON_OVER",
    ],
    [
        "IMAGE_ZOMBATAR_FACIAL_HAIR_BUTTON",
        "IMAGE_ZOMBATAR_FACIAL_HAIR_BUTTON_HIGHLIGHT",
        "IMAGE_ZOMBATAR_FACIAL_HAIR_BUTTON_OVER",
    ],
    [
        "IMAGE_ZOMBATAR_TIDBITS_BUTTON",
        "IMAGE_ZOMBATAR_TIDBITS_BUTTON_HIGHLIGHT",
        "IMAGE_ZOMBATAR_TIDBITS_BUTTON_OVER",
    ],
    [
        "IMAGE_ZOMBATAR_EYEWEAR_BUTTON",
        "IMAGE_ZOMBATAR_EYEWEAR_BUTTON_HIGHLIGHT",
        "IMAGE_ZOMBATAR_EYEWEAR_BUTTON_OVER",
    ],
    [
        "IMAGE_ZOMBATAR_CLOTHES_BUTTON",
        "IMAGE_ZOMBATAR_CLOTHES_BUTTON_HIGHLIGHT",
        "IMAGE_ZOMBATAR_CLOTHES_BUTTON_OVER",
    ],
    [
        "IMAGE_ZOMBATAR_ACCESSORY_BUTTON",
        "IMAGE_ZOMBATAR_ACCESSORY_BUTTON_HIGHLIGHT",
        "IMAGE_ZOMBATAR_ACCESSORY_BUTTON_OVER",
    ],
    [
        "IMAGE_ZOMBATAR_HATS_BUTTON",
        "IMAGE_ZOMBATAR_HATS_BUTTON_HIGHLIGHT",
        "IMAGE_ZOMBATAR_HATS_BUTTON_OVER",
    ],
    [
        "IMAGE_ZOMBATAR_BACKDROPS_BUTTON",
        "IMAGE_ZOMBATAR_BACKDROPS_BUTTON_HIGHLIGHT",
        "IMAGE_ZOMBATAR_BACKDROPS_BUTTON_OVER",
    ],
];

/// The part art id for one page + index. `None` when the page has no art at
/// that index (the skin page, or an out-of-range index).
/// // ref: `GetPartImage` (714-743)
pub fn part_image(page: ZombatarPage, index: i32) -> Option<String> {
    if index < 0 {
        return None;
    }
    let (stem, count) = match page {
        ZombatarPage::Clothes => ("IMAGE_ZOMBATAR_CLOTHES_", 12),
        ZombatarPage::Hats => ("IMAGE_ZOMBATAR_HATS_", 14),
        ZombatarPage::Hair => ("IMAGE_ZOMBATAR_HAIR_", 16),
        ZombatarPage::Eyewear => ("IMAGE_ZOMBATAR_EYEWEAR_", 16),
        ZombatarPage::Tidbits => ("IMAGE_ZOMBATAR_TIDBITS_", 14),
        ZombatarPage::Accessory => ("IMAGE_ZOMBATAR_ACCESSORY_", 15),
        ZombatarPage::FacialHair => {
            // ref: 732-738 -- the facial-hair art skips index 7
            let mut idx = index;
            if idx > 16 {
                idx -= idx / 17;
            }
            return if idx < 24 {
                Some(format!(
                    "IMAGE_ZOMBATAR_FACIALHAIR_{}",
                    facial_hair_art(idx)
                ))
            } else {
                None
            };
        }
        _ => return None,
    };
    if index < count {
        // ref: 722 -- the accessory table skips art 7
        let art = if page == ZombatarPage::Accessory && index >= 6 {
            index + 2
        } else {
            index + 1
        };
        Some(format!("{stem}{art}"))
    } else {
        None
    }
}

/// ref: the facial-hair art numbering skips 7 (the sheet has no 7)
fn facial_hair_art(index: i32) -> i32 {
    if index >= 7 {
        index + 2
    } else {
        index + 1
    }
}

/// The colour-mask art id for one page + index.
/// // ref: `GetPartMaskImage` (745-793)
pub fn part_mask_image(page: ZombatarPage, index: i32) -> Option<String> {
    if index < 0 {
        return None;
    }
    let (stem, present): (&str, &[bool]) = match page {
        ZombatarPage::Hats => ("IMAGE_ZOMBATAR_HATS_", &HAT_MASKS),
        ZombatarPage::Hair => ("IMAGE_ZOMBATAR_HAIR_", &HAIR_MASKS),
        ZombatarPage::Eyewear => ("IMAGE_ZOMBATAR_EYEWEAR_", &EYEWEAR_MASKS),
        ZombatarPage::FacialHair => {
            let mut idx = index;
            if idx > 16 {
                idx -= idx / 17;
            }
            if idx < 0 || idx as usize >= FACIAL_MASKS.len() || !FACIAL_MASKS[idx as usize] {
                return None;
            }
            return Some(format!(
                "IMAGE_ZOMBATAR_FACIALHAIR_{}_MASK",
                facial_hair_art(idx)
            ));
        }
        _ => return None,
    };
    if index as usize >= present.len() || !present[index as usize] {
        return None;
    }
    Some(format!("{stem}{}_MASK", index + 1))
}

/// ref: the hat mask table (747-752) — which hat indices have a mask
const HAT_MASKS: [bool; 14] = [
    true, false, true, false, false, true, true, true, true, false, true, false, false, false,
];
/// ref: 753-758
const HAIR_MASKS: [bool; 16] = [
    true, true, false, false, false, false, false, false, false, false, true, true, true, true,
    true, false,
];
/// ref: 759-766
const EYEWEAR_MASKS: [bool; 16] = [
    true, true, true, true, true, true, true, true, true, true, true, true, false, false, false,
    false,
];
/// ref: 767-775
const FACIAL_MASKS: [bool; 24] = [
    true, false, false, true, false, false, false, true, true, true, true, true, false, true, true,
    true, false, true, false, false, true, true, true, true,
];
/// ref: `ZombatarGridAlign` (216-226) — which cell edge the art hugs.
pub fn grid_align(page: ZombatarPage, index: i32) -> i32 {
    match page {
        ZombatarPage::Clothes => {
            if index == 5 {
                0
            } else {
                ALIGN_RIGHT | ALIGN_BOTTOM
            }
        }
        ZombatarPage::FacialHair => {
            if matches!(index, 14 | 21 | 23) {
                ALIGN_BOTTOM
            } else {
                0
            }
        }
        ZombatarPage::Hair => {
            if matches!(index, 11 | 15) {
                ALIGN_TOP
            } else {
                0
            }
        }
        ZombatarPage::Hats => {
            if (6..=8).contains(&index) {
                ALIGN_TOP
            } else {
                0
            }
        }
        _ => 0,
    }
}

/// The image sizes the layout math needs. Every field is a fallback in the C++
/// (`IMAGE_X ? IMAGE_X->mWidth : fallback`), so an empty metrics value lays the
/// screen out at the compiled defaults.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ZombatarMetrics {
    pub panel_bg: (i32, i32),
    pub inner_bg: (i32, i32),
    pub accessory_bg: (i32, i32),
    pub category_tab: (i32, i32),
    pub colorpicker: (i32, i32),
    pub colors_bg: (i32, i32),
    pub background_blank: (i32, i32),
    pub zombie_blank: (i32, i32),
    pub almanac_ground: (i32, i32),
    pub part_size: (i32, i32),
}

impl Default for ZombatarMetrics {
    /// ref: the fallback sizes the C++ spells out inline (58-63, 607-608,
    /// 622-623, 635-636, 1010-1011, 1158-1159)
    fn default() -> Self {
        Self {
            panel_bg: (PANEL_WIDTH, 560),
            inner_bg: (380, 380),
            accessory_bg: (67, 67),
            category_tab: (104, 39),
            colorpicker: (21, 20),
            colors_bg: (261, 96),
            background_blank: (LIST_BLANK_WIDTH, 179),
            zombie_blank: (140, 140),
            almanac_ground: (200, 100),
            part_size: (70, 70),
        }
    }
}

// =====================================================================
// Rects
// =====================================================================

/// ref: `GetCategoryRect` (604-611) — the tab strip down the left edge.
pub fn category_rect(index: i32, metrics: &ZombatarMetrics) -> (i32, i32, i32, i32) {
    let tab_h = metrics.category_tab.1;
    let tab_w = metrics.category_tab.0;
    let step = (tab_h - 3).max(8);
    (TABS_X, TABS_Y0 + index * step, tab_w, tab_h)
}

/// ref: `GetItemRect` (620-631) — the parts grid, six cells wide.
pub fn item_rect(index: i32, metrics: &ZombatarMetrics) -> (i32, i32, i32, i32) {
    let cell_w = metrics.accessory_bg.0;
    let cell_h = metrics.accessory_bg.1;
    let step_x = cell_w + GRID_GAP;
    let step_y = cell_h + 3 + GRID_GAP;
    let origin_x = PANEL_X + (PANEL_WIDTH - GRID_COLS * step_x) / 2 + GRID_BIAS_X;
    let origin_y = PANEL_Y + 2 * GRID_GAP + 120;
    let col = index % GRID_COLS;
    let row = index / GRID_COLS;
    (
        origin_x + col * step_x,
        origin_y + row * step_y,
        cell_w,
        cell_h,
    )
}

/// ref: `GetItemHitRect` (613-618) — the clickable inset of a grid cell.
pub fn item_hit_rect(index: i32, metrics: &ZombatarMetrics) -> (i32, i32, i32, i32) {
    let (x, y, w, h) = item_rect(index, metrics);
    (
        x + CELL_INSET,
        y + CELL_INSET,
        w - 2 * CELL_INSET,
        h - 2 * CELL_INSET,
    )
}

/// ref: `GetColorRect` (633-642) — the swatch grid, nine across.
pub fn color_rect(index: i32, metrics: &ZombatarMetrics) -> (i32, i32, i32, i32) {
    let swatch_w = metrics.colorpicker.0;
    let swatch_h = metrics.colorpicker.1;
    let step_x = swatch_w + COLOR_GAP;
    let step_y = swatch_h + COLOR_GAP;
    let col = index % COLOR_COLS;
    let row = index / COLOR_COLS;
    (
        COLOR_X + col * step_x,
        COLOR_Y + row * step_y,
        swatch_w,
        swatch_h,
    )
}

/// ref: `FitIconRect` (243-270) — scale the art into the cell, then align it.
pub fn fit_icon_rect(
    image: (i32, i32),
    cell: (i32, i32, i32, i32),
    align: i32,
) -> (i32, i32, i32, i32) {
    let (cell_x, cell_y, cell_w, cell_h) = cell;
    let avail_w = cell_w - 2 * CELL_INSET;
    let avail_h = cell_h - 2 * CELL_INSET;
    let (mut w, mut h) = image;
    let overflow_w = w as f32 > avail_w as f32;
    let overflow_h = h as f32 > avail_h as f32;
    if overflow_w && (!overflow_h || w >= h) {
        h = (h as f32 * (avail_w as f32 / w as f32)) as i32;
        w = avail_w;
    } else if overflow_h {
        w = (w as f32 * (avail_h as f32 / h as f32)) as i32;
        h = avail_h;
    }
    let mut x = cell_x + (cell_w - w) / 2;
    let mut y = cell_y + (cell_h - h) / 2;
    if align & ALIGN_TOP != 0 {
        y = cell_y + CELL_INSET;
    } else if align & ALIGN_BOTTOM != 0 {
        y = cell_y + cell_h - CELL_INSET - h;
    }
    if align & ALIGN_LEFT != 0 {
        x = cell_x + CELL_INSET;
    } else if align & ALIGN_RIGHT != 0 {
        x = cell_x + cell_w - CELL_INSET - w;
    }
    (x, y, w, h)
}

/// ref: `GetSubPageItemCount` (649-654)
pub fn sub_page_item_count(page: ZombatarPage, sub_page: i32) -> i32 {
    let total = page.item_count();
    let remaining = total - sub_page * GRID_PAGE;
    remaining.clamp(0, GRID_PAGE)
}

/// ref: `GetCategoryImage` (671-699) — which tab image a state draws.
pub fn category_image(page: ZombatarPage, selected: bool, over: bool) -> &'static str {
    let images = CATEGORY_IMAGES[(page as usize).min(NUM_ZOMBATAR_PAGES - 1)];
    if selected {
        images[1]
    } else if over {
        images[2]
    } else {
        images[0]
    }
}

/// ref: `GetBackgroundImage` (701-712)
pub fn background_image(index: i32) -> &'static str {
    BACKGROUNDS[index.clamp(0, 4) as usize]
}

/// ref: `ZombatarColorBaseForMode` (238-242)
pub fn color_base_for_mode(mode: ColorMode) -> i32 {
    core_color_base(mode)
}
// =====================================================================
// What a press asked for
// =====================================================================

/// What one press on the editor asked the caller to do.
///
/// The screen cannot write the profile or close the overlay by itself (it holds
/// no session), so the two actions that need either are reported up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ZombatarClick {
    /// nothing under the cursor
    None,
    /// a button changed the sheet's own state
    State,
    /// a tab or a page button changed the visible page
    Page(ZombatarPage),
    /// a grid cell or a swatch edited the draft
    Draft,
    /// the confirm sheet accepted: the caller writes the record
    Accept,
    /// ref: `ShowMaxHeadsMessage` -- the head list is full
    MaxHeads,
    /// ref: 1414-1425 -- the list's "Delete?" label
    Delete,
    /// ref: `BackToSelector` -- leave the editor
    Close,
}
// =====================================================================
// The widget state
// =====================================================================

/// ref: enum ZombatarWidgetState (ZombatarWidget.h:40-44)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ZombatarState {
    List,
    Create,
    Confirm,
    /// slide-in from CREATE to CONFIRM
    ToConfirm,
    /// slide-out from CONFIRM back to CREATE
    FromConfirm,
}

/// The editor's buttons. // ref: `ZombatarWidget.h` ZOMBATAR_BTN_* (id 3000..=3008)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ZombatarButton {
    Back,
    ConfirmBack,
    View,
    Finished,
    New,
    PrevPortrait,
    NextPortrait,
    PrevPage,
    NextPage,
}

impl ZombatarButton {
    pub const ALL: [ZombatarButton; 9] = [
        ZombatarButton::Back,
        ZombatarButton::ConfirmBack,
        ZombatarButton::View,
        ZombatarButton::Finished,
        ZombatarButton::New,
        ZombatarButton::PrevPortrait,
        ZombatarButton::NextPortrait,
        ZombatarButton::PrevPage,
        ZombatarButton::NextPage,
    ];

    /// ref: `ZOMBATAR_BTN_BACK` = 3000, counting up
    pub fn id(self) -> i32 {
        3000 + self as i32
    }
}

/// ref: the `Resize` calls in the ctor (ZombatarWidget.cpp:297-330) and the
/// confirm sheet's accept button (1276).
pub const BACK_RECT: (i32, i32, i32, i32) = (278, 528, 98, 26);
pub const VIEW_RECT: (i32, i32, i32, i32) = (65, 472, 115, 26);
pub const FINISHED_RECT: (i32, i32, i32, i32) = (445, 472, 103, 26);
pub const ACCEPT_RECT: (i32, i32, i32, i32) = (155, 345, 103, 26);
pub const CONFIRM_BACK_RECT: (i32, i32, i32, i32) = (385, 345, 98, 26);
pub const NEW_RECT: (i32, i32, i32, i32) = (195, 395, 234, 39);
pub const PREV_PORTRAIT_RECT: (i32, i32, i32, i32) = (120, 398, 33, 38);
pub const NEXT_PORTRAIT_RECT: (i32, i32, i32, i32) = (467, 398, 33, 38);
pub const PREV_PAGE_RECT: (i32, i32, i32, i32) = (175, 372, 33, 38);
pub const NEXT_PAGE_RECT: (i32, i32, i32, i32) = (497, 372, 33, 38);
/// ref: `ZOMBATAR_LIST_DELETE_RECT_*` -- the "Delete?" label's hit rect
pub const LIST_DELETE_RECT: (i32, i32, i32, i32) = (351, 161, 60, 20);

/// The buttons on screen right now, in the C++' visibility order.
///
/// // ref: `UpdateButtonState` (1247-1279) -- each button is shown only in the
/// states it makes sense in, and the finished button doubles as the accept
/// button of the confirm sheet (moved by `Resize`, not swapped).
pub fn visible_buttons(
    state: ZombatarState,
    head_count: i32,
    current: i32,
    max_sub_pages: i32,
) -> Vec<ZombatarButton> {
    let create = state == ZombatarState::Create;
    let list = state == ZombatarState::List;
    let confirm = state == ZombatarState::Confirm;
    let transition = matches!(state, ZombatarState::ToConfirm | ZombatarState::FromConfirm);
    let mut out = Vec::new();
    if create || list || confirm || transition {
        out.push(ZombatarButton::Back);
    }
    if confirm {
        out.push(ZombatarButton::ConfirmBack);
    }
    if create && head_count > 0 {
        out.push(ZombatarButton::View);
    }
    if create || confirm || transition {
        out.push(ZombatarButton::Finished);
    }
    if list {
        out.push(ZombatarButton::New);
        if head_count > 1 && current > 0 {
            out.push(ZombatarButton::PrevPortrait);
        }
        if head_count > 1 && current + 1 < head_count {
            out.push(ZombatarButton::NextPortrait);
        }
    }
    // ref: 1258 + 1267-1268 -- the page arrows only exist on a paged tab
    if create && max_sub_pages > 0 {
        out.push(ZombatarButton::PrevPage);
        out.push(ZombatarButton::NextPage);
    }
    out
}

/// The hit rect of one button, already placed for the state.
/// // ref: 1276-1278 -- the finished button moves onto the confirm sheet
pub fn button_rect(button: ZombatarButton, state: ZombatarState) -> (i32, i32, i32, i32) {
    match button {
        ZombatarButton::Back => BACK_RECT,
        ZombatarButton::ConfirmBack => CONFIRM_BACK_RECT,
        ZombatarButton::View => VIEW_RECT,
        ZombatarButton::Finished => {
            if state == ZombatarState::Confirm {
                ACCEPT_RECT
            } else {
                FINISHED_RECT
            }
        }
        ZombatarButton::New => NEW_RECT,
        ZombatarButton::PrevPortrait => PREV_PORTRAIT_RECT,
        ZombatarButton::NextPortrait => NEXT_PORTRAIT_RECT,
        ZombatarButton::PrevPage => PREV_PAGE_RECT,
        ZombatarButton::NextPage => NEXT_PAGE_RECT,
    }
}

fn rect_has(rect: (i32, i32, i32, i32), x: i32, y: i32) -> bool {
    x >= rect.0 && y >= rect.1 && x < rect.0 + rect.2 && y < rect.1 + rect.3
}

/// Which button the point lands on, if any.
/// // ref: the widget manager's front-to-back walk (WidgetContainer.cpp:153-164)
pub fn hit_test_button(
    state: ZombatarState,
    head_count: i32,
    current: i32,
    max_sub_pages: i32,
    x: i32,
    y: i32,
) -> Option<ZombatarButton> {
    // the finished/accept button is the one that moves, so test it before the
    // back row it can overlap on the create sheet
    for button in visible_buttons(state, head_count, current, max_sub_pages) {
        if rect_has(button_rect(button, state), x, y) {
            return Some(button);
        }
    }
    None
}

/// The editor's own state. // ref: the `ZombatarWidget` fields
#[derive(Debug, Clone)]
pub struct ZombatarScreen {
    pub state: ZombatarState,
    pub page: ZombatarPage,
    pub sub_page: i32,
    pub max_sub_pages: i32,
    pub current_index: i32,
    pub draft: ZombatarDraft,
    pub hover_grid_cell: i32,
    pub hover_color_cell: i32,
    pub hover_tab: i32,
    pub delete_hover: bool,
    pub transition_timer: i32,
    pub metrics: ZombatarMetrics,
}

impl Default for ZombatarScreen {
    fn default() -> Self {
        Self {
            // ref: 278-279 -- opens on the create sheet, on the skin tab
            state: ZombatarState::Create,
            page: ZombatarPage::Skin,
            sub_page: 0,
            max_sub_pages: 0,
            current_index: 0,
            draft: ZombatarDraft::reset(),
            hover_grid_cell: -1,
            hover_color_cell: -1,
            hover_tab: -1,
            delete_hover: false,
            transition_timer: 0,
            metrics: ZombatarMetrics::default(),
        }
    }
}

impl ZombatarScreen {
    /// ref: `ChangePage` (1238-1246) — the sub-page count follows the page's
    /// item total.
    pub fn change_page(&mut self, page: ZombatarPage) {
        self.page = page;
        self.sub_page = 0;
        let total = page.item_count();
        self.max_sub_pages = if total > GRID_PAGE {
            (total - 1) / GRID_PAGE
        } else {
            0
        };
    }

    /// ref: `ChangeState` (1223-1237) — the transition states freeze the hover
    /// cells and arm the timer; everything else clears them.
    pub fn change_state(&mut self, state: ZombatarState) {
        self.state = state;
        if matches!(state, ZombatarState::ToConfirm | ZombatarState::FromConfirm) {
            self.transition_timer = TRANSITION_TICKS;
        } else {
            self.hover_grid_cell = -1;
            self.hover_color_cell = -1;
            self.hover_tab = -1;
        }
    }

    /// ref: `Update` (371-410) — the transition timer runs down, then the state
    /// settles.
    pub fn update(&mut self) -> Option<ZombatarState> {
        if !matches!(
            self.state,
            ZombatarState::ToConfirm | ZombatarState::FromConfirm
        ) {
            return None;
        }
        self.transition_timer = (self.transition_timer - 1).max(0);
        if self.transition_timer > 0 {
            return None;
        }
        Some(match self.state {
            ZombatarState::ToConfirm => ZombatarState::Confirm,
            _ => ZombatarState::Create,
        })
    }

    /// The current grid page's item count.
    pub fn visible_items(&self) -> i32 {
        sub_page_item_count(self.page, self.sub_page)
    }

    /// ref: `GetMaxSubPages` (1247-1259) -- recomputed whenever the page or the
    /// item table changes.
    pub fn max_sub_pages(&self) -> i32 {
        let total = self.page.item_count();
        if total > GRID_PAGE {
            (total - 1) / GRID_PAGE
        } else {
            0
        }
    }

    /// The saved-head list, for the buttons that walk it.
    pub fn head_count(&self, data: Option<&Vec<u8>>) -> i32 {
        let Some(data) = data else {
            return 0;
        };
        pvz_core::zombatar::ZombatarHeads { data: data.clone() }.head_count() as i32
    }

    /// ref: `HandleGridClick` (1333-1360) -- a grid cell selects its part; a
    /// page with no colour mode pins the colour to NONE.
    pub fn grid_click(&mut self, x: i32, y: i32) -> bool {
        if self.state != ZombatarState::Create {
            return false;
        }
        let metrics = self.metrics;
        let count = self.visible_items();
        for i in 0..count {
            if rect_has(item_hit_rect(i, &metrics), x, y) {
                let index = self.part_index_for_cell(i);
                self.draft.part[self.page as usize] = index;
                if get_part_color_mode(self.page, index) == ColorMode::None {
                    self.draft.color[self.page as usize] = pvz_core::zombatar::PART_COLOR_NONE_1;
                }
                return true;
            }
        }
        // ref: 1316 + the "none" cell one past the last item
        if self.allows_none() && rect_has(item_hit_rect(count, &metrics), x, y) {
            self.draft.part[self.page as usize] = pvz_core::zombatar::PART_COLOR_NONE_1;
            return true;
        }
        false
    }

    /// ref: `HandleColorClick` (1362-1391) -- a swatch recolours the selection.
    /// The skin page edits the skin slot; every other page edits its own slot,
    /// but only while the selected part actually takes a colour.
    pub fn color_click(&mut self, x: i32, y: i32) -> bool {
        if self.state != ZombatarState::Create || !self.allows_colors() {
            return false;
        }
        let metrics = self.metrics;
        let count = if self.page == ZombatarPage::Skin {
            pvz_core::zombatar::SKIN_COLOR_COUNT
        } else {
            pvz_core::zombatar::PART_COLOR_COUNT
        };
        for i in 0..count {
            if rect_has(color_rect(i, &metrics), x, y) {
                self.draft.color[self.page as usize] = i;
                return true;
            }
        }
        false
    }

    /// ref: `MouseUp` (1393-1427) + `ButtonDepress` (1433-1519) -- one press
    /// answered, in the order the widget manager dispatches it (the buttons
    /// first, then the sheet's own areas).
    pub fn click(&mut self, head_count: i32, x: i32, y: i32) -> ZombatarClick {
        let max_sub_pages = self.max_sub_pages();
        if let Some(button) = hit_test_button(
            self.state,
            head_count,
            self.current_index,
            max_sub_pages,
            x,
            y,
        ) {
            return self.press_button(button, head_count);
        }
        // ref: 1400-1410 -- the tab strip, the parts grid and the swatches
        if self.state == ZombatarState::Create {
            for i in 0..NUM_ZOMBATAR_PAGES as i32 {
                if rect_has(category_rect(i, &self.metrics), x, y) {
                    self.change_page(ZombatarPage::ALL[i as usize]);
                    return ZombatarClick::Page(self.page);
                }
            }
            if self.grid_click(x, y) || self.color_click(x, y) {
                return ZombatarClick::Draft;
            }
        } else if self.state == ZombatarState::List
            && head_count > 0
            && rect_has(LIST_DELETE_RECT, x, y)
        {
            // ref: 1414-1425 -- the delete box is the caller's (it needs the
            // profile), so hand the request up
            return ZombatarClick::Delete;
        }
        ZombatarClick::None
    }

    /// ref: `ButtonDepress` (1433-1519)
    fn press_button(&mut self, button: ZombatarButton, head_count: i32) -> ZombatarClick {
        match button {
            // ref: 1440-1442 -- BackToSelector
            ZombatarButton::Back => ZombatarClick::Close,
            // ref: 1444-1447
            ZombatarButton::ConfirmBack => {
                if self.state == ZombatarState::Confirm {
                    self.change_state(ZombatarState::FromConfirm);
                }
                ZombatarClick::State
            }
            // ref: 1449-1452
            ZombatarButton::View => {
                self.draft = pvz_core::zombatar::ZombatarDraft::reset();
                self.change_state(ZombatarState::List);
                ZombatarClick::State
            }
            // ref: 1454-1467
            ZombatarButton::Finished => {
                if self.state == ZombatarState::Create {
                    self.change_state(ZombatarState::ToConfirm);
                    ZombatarClick::State
                } else if self.state == ZombatarState::Confirm {
                    // the caller writes the record; it closes the sheet itself
                    ZombatarClick::Accept
                } else {
                    ZombatarClick::None
                }
            }
            // ref: 1469-1481
            ZombatarButton::New => {
                if head_count < pvz_core::save::player::MAX_ZOMBATAR_HEADS as i32 {
                    self.draft = pvz_core::zombatar::ZombatarDraft::reset();
                    self.change_page(ZombatarPage::Skin);
                    self.change_state(ZombatarState::Create);
                    ZombatarClick::State
                } else {
                    ZombatarClick::MaxHeads
                }
            }
            // ref: 1483-1499
            ZombatarButton::PrevPortrait | ZombatarButton::NextPortrait => {
                let delta = if button == ZombatarButton::PrevPortrait {
                    -1
                } else {
                    1
                };
                let next = self.current_index + delta;
                if (0..head_count).contains(&next) {
                    self.current_index = next;
                    ZombatarClick::State
                } else {
                    ZombatarClick::None
                }
            }
            // ref: 1501-1517
            ZombatarButton::PrevPage | ZombatarButton::NextPage => {
                let delta = if button == ZombatarButton::PrevPage {
                    -1
                } else {
                    1
                };
                let next = self.sub_page + delta;
                if (0..=self.max_sub_pages()).contains(&next) {
                    self.sub_page = next;
                    self.hover_grid_cell = -1;
                    ZombatarClick::State
                } else {
                    ZombatarClick::None
                }
            }
        }
    }

    /// ref: `KeyDown` (1521-1539) -- escape backs out one level at a time.
    pub fn escape(&mut self) -> ZombatarClick {
        match self.state {
            // ref: 1528-1531 -- reverse the slide from where it is
            ZombatarState::ToConfirm => {
                self.change_state(ZombatarState::FromConfirm);
                self.transition_timer = TRANSITION_TICKS - self.transition_timer;
                ZombatarClick::State
            }
            ZombatarState::Confirm => {
                self.change_state(ZombatarState::FromConfirm);
                ZombatarClick::State
            }
            _ => ZombatarClick::Close,
        }
    }

    /// ref: `PageAllowsNone` (656-659)
    pub fn allows_none(&self) -> bool {
        page_allows_none(self.page)
    }

    /// ref: `PageAllowsColors` (661-669)
    pub fn allows_colors(&self) -> bool {
        pvz_core::zombatar::page_allows_colors(self.page, self.draft.part[self.page as usize])
    }

    /// The part index one grid cell edits. // ref: 1064-1066
    pub fn part_index_for_cell(&self, cell: i32) -> i32 {
        let mut index = self.sub_page * GRID_PAGE + cell;
        if index > 16 {
            index += index / 17;
        }
        index
    }

    /// The colour mode of the current page's selection.
    pub fn current_color_mode(&self) -> ColorMode {
        if self.page == ZombatarPage::Skin {
            return ColorMode::Skin;
        }
        let part = self.draft.part[self.page as usize];
        if part < 0 {
            return ColorMode::None;
        }
        get_part_color_mode(self.page, part)
    }
}

/// The transition veil alpha. // ref: 1193-1198
pub fn veil_alpha(state: ZombatarState, timer: i32) -> i32 {
    pvz_core::curve::animate_curve(
        TRANSITION_TICKS,
        0,
        timer,
        if state == ZombatarState::ToConfirm {
            0
        } else {
            255
        },
        if state == ZombatarState::ToConfirm {
            255
        } else {
            0
        },
        pvz_core::enums::PvzpCurves::CurveLinear,
    )
}
// =====================================================================
// Drawing
// =====================================================================

/// Draw the whole screen.
/// // ref: `ZombatarWidget::Draw` (974-994)
pub fn draw_zombatar(
    canvas: &mut dyn Canvas,
    screen: &ZombatarScreen,
    heads: &[u8],
    strings: &dyn Fn(&str, &str) -> String,
) {
    canvas.draw_image(IMAGE_ZOMBATAR_MAIN_BG, 0, 0);
    draw_avatar_box(canvas, screen, heads);
    // ref: 981-982 -- the editor also draws the draft in the portrait window
    if screen.state != ZombatarState::List {
        draw_avatar(canvas, &screen.draft, PREVIEW_X, PREVIEW_Y);
    }
    match screen.state {
        ZombatarState::List => draw_list(canvas, screen, heads, strings),
        ZombatarState::Confirm => draw_confirm(canvas, strings),
        ZombatarState::Create => draw_create(canvas, screen, strings),
        ZombatarState::ToConfirm | ZombatarState::FromConfirm => {
            draw_transition(canvas, screen, strings)
        }
    }
    canvas.draw_image(IMAGE_ZOMBATAR_DISPLAY_WINDOW, 5, 0);
}

/// ref: `DrawAvatarBox` (932-972) — the ground plus the preview zombie.
///
/// The C++ spawns a live `Zombie` and calls `ApplyZombatarHead`; the port draws
/// the flat avatar (the same composition `DrawAvatar` uses for the portraits)
/// at the same anchor, because the live preview needs the board entity stack.
fn draw_avatar_box(canvas: &mut dyn Canvas, screen: &ZombatarScreen, heads: &[u8]) {
    canvas.draw_image(IMAGE_ALMANAC_GROUNDDAY, AVATAR_GROUND_X, AVATAR_GROUND_Y);
    // ref: 937-950 -- the list shows the saved head, the editor the draft
    let draft = if screen.state == ZombatarState::List {
        let count = (heads.len() / RECORD_SIZE) as i32;
        if count <= 0 {
            return;
        }
        let index = screen.current_index.clamp(0, count - 1) as usize;
        let start = index * RECORD_SIZE;
        ZombatarDraft::decode(&heads[start..start + RECORD_SIZE])
    } else {
        screen.draft
    };
    draw_avatar(canvas, &draft, AVATAR_GROUND_X + 40, AVATAR_GROUND_Y + 50);
}

/// ref: `DrawAvatar` (837-878) — the backdrop, the blank zombie, then the parts
/// in draw order.
pub fn draw_avatar(canvas: &mut dyn Canvas, draft: &ZombatarDraft, x: i32, y: i32) {
    let backdrop = draft.part[ZombatarPage::Backdrops as usize];
    let backdrop_image = background_image(backdrop);
    let backdrop_color = draft.color[ZombatarPage::Backdrops as usize];
    if get_part_color_mode(ZombatarPage::Backdrops, backdrop) == ColorMode::Two {
        draw_image_colorized(canvas, backdrop_image, x, y, backdrop_color);
    } else {
        canvas.draw_image(backdrop_image, x, y);
    }

    // ref: 856-857 -- the blank zombie wears the skin colour
    draw_image_colorized(
        canvas,
        IMAGE_ZOMBATAR_ZOMBIE_BLANK_SKIN,
        x,
        y,
        draft.color[ZombatarPage::Skin as usize],
    );
    canvas.draw_image(IMAGE_ZOMBATAR_ZOMBIE_BLANK, x, y);

    // ref: 859-877 -- the parts, sorted by their layout draw order
    for part in zombatar_draw_parts(draft) {
        draw_part_image(canvas, part.page, part.index, x, y, part.color);
    }
}

/// ref: `DrawPartImage` (807-835) — the mask is coloured, the art draws on top.
pub fn draw_part_image(
    canvas: &mut dyn Canvas,
    page: ZombatarPage,
    index: i32,
    x: i32,
    y: i32,
    color: i32,
) {
    let Some(image) = part_image(page, index) else {
        return;
    };
    let layout = get_part_layout(page, index);
    let pos_x = x + layout.map(|l| l.offset_x).unwrap_or(0);
    let pos_y = y + layout.map(|l| l.offset_y).unwrap_or(0);

    if get_part_color_mode(page, index) == ColorMode::None {
        canvas.draw_image(&image, pos_x, pos_y);
        return;
    }

    if let Some(mask) = part_mask_image(page, index) {
        // ref: 826-829 -- the mask sits at the layout's colour offset
        let off_x = layout.map(|l| l.extra_x).unwrap_or(0);
        let off_y = layout.map(|l| l.extra_y).unwrap_or(0);
        draw_image_colorized(canvas, &mask, pos_x + off_x, pos_y + off_y, color);
        canvas.draw_image(&image, pos_x, pos_y);
    } else {
        draw_image_colorized(canvas, &image, pos_x, pos_y, color);
    }
}

/// ref: `DrawImageColorized` (795-805)
fn draw_image_colorized(canvas: &mut dyn Canvas, image: &str, x: i32, y: i32, color: i32) {
    let (r, g, b) = zombatar_get_color(color);
    canvas.draw_image_tinted(
        image,
        x,
        y,
        [r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0],
        1.0,
    );
}
/// ref: `DrawCreate` (1039-1176) — the tabs, the parts grid, the "none" cell,
/// the colour swatches and the page counter.
fn draw_create(
    canvas: &mut dyn Canvas,
    screen: &ZombatarScreen,
    strings: &dyn Fn(&str, &str) -> String,
) {
    canvas.draw_image(IMAGE_ZOMBATAR_WIDGET_BG, PANEL_X, PANEL_Y);
    canvas.draw_image(IMAGE_ZOMBATAR_WIDGET_INNER_BG, INNER_X, INNER_Y);

    // ref: 1044-1048 -- the nine category tabs
    for page in ZombatarPage::ALL {
        let (x, y, _, _) = category_rect(page as i32, &screen.metrics);
        let image = category_image(page, page == screen.page, page as i32 == screen.hover_tab);
        canvas.draw_image(image, x, y);
    }

    // ref: 1050-1057 -- the skin page shows the "pick a face" blurb
    if screen.page == ZombatarPage::Skin {
        let text = strings("[ZOMBATAR_START_TEXT]", "[ZOMBATAR_START_TEXT]");
        let rect = (
            PANEL_X + screen.metrics.panel_bg.0 / 2 - 200,
            START_TEXT_Y,
            START_TEXT_WIDTH,
            START_TEXT_HEIGHT,
        );
        draw_wrapped(canvas, &text, rect, FONT_DWARVENTODCRAFT15, 0xAF_FE_E3_00);
    }

    // ref: 1059-1125 -- the grid cells
    let item_count = screen.visible_items();
    for cell in 0..item_count {
        let rect = item_rect(cell, &screen.metrics);
        let part_index = screen.part_index_for_cell(cell);
        let selected = screen.draft.part[screen.page as usize] == part_index;
        let hover = cell == screen.hover_grid_cell;
        let dim = !selected && !hover;

        canvas.draw_image(
            if selected {
                IMAGE_ZOMBATAR_ACCESSORY_BG_HIGHLIGHT
            } else {
                IMAGE_ZOMBATAR_ACCESSORY_BG
            },
            rect.0,
            rect.1,
        );

        // ref: 1078-1101 -- the clothes page previews the art over a blank zombie
        if screen.page == ZombatarPage::Clothes {
            let (r, g, b) = zombatar_get_color(screen.draft.color[ZombatarPage::Skin as usize]);
            let alpha = if dim {
                CELL_DIM_ALPHA as f32 / 255.0
            } else {
                1.0
            };
            canvas.draw_image_tinted(
                IMAGE_ZOMBATAR_ZOMBIE_BLANK_SKIN,
                rect.0 - CELL_ZOMBIE_MARGIN,
                rect.1 - CELL_ZOMBIE_MARGIN,
                [r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0],
                alpha,
            );
            canvas.draw_image(
                IMAGE_ZOMBATAR_ZOMBIE_BLANK,
                rect.0 - CELL_ZOMBIE_MARGIN,
                rect.1 - CELL_ZOMBIE_MARGIN,
            );
        }

        // ref: 1103-1118 -- the part art, fitted and aligned in the cell
        let image = if screen.page == ZombatarPage::Backdrops {
            background_image(part_index).to_string()
        } else {
            match part_image(screen.page, part_index) {
                Some(image) => image,
                None => continue,
            }
        };
        let align = grid_align(screen.page, part_index);
        let icon = fit_icon_rect(screen.metrics.part_size, rect, align);
        if let Some(mask) = part_mask_image(screen.page, part_index) {
            let layout = get_part_layout(screen.page, part_index);
            let scale_x = icon.2 as f32 / screen.metrics.part_size.0 as f32;
            let scale_y = icon.3 as f32 / screen.metrics.part_size.1 as f32;
            let mask_x = icon.0
                + layout
                    .map(|l| (l.extra_x as f32 * scale_x) as i32)
                    .unwrap_or(0);
            let mask_y = icon.1
                + layout
                    .map(|l| (l.extra_y as f32 * scale_y) as i32)
                    .unwrap_or(0);
            canvas.draw_image(&mask, mask_x, mask_y);
        }
        canvas.draw_image(&image, icon.0, icon.1);
    }

    // ref: 1127-1145 -- the "none" cell at the end of the grid
    if screen.allows_none() {
        let rect = item_rect(item_count, &screen.metrics);
        let selected = screen.draft.part[screen.page as usize] < 0;
        let hover = screen.hover_grid_cell == item_count;
        canvas.draw_image(
            if selected {
                IMAGE_ZOMBATAR_ACCESSORY_BG_HIGHLIGHT
            } else {
                IMAGE_ZOMBATAR_ACCESSORY_BG
            },
            rect.0,
            rect.1,
        );
        canvas.draw_image(IMAGE_ZOMBATAR_ACCESSORY_BG_NONE, rect.0, rect.1);
        let _ = hover;
    }

    // ref: 1147-1167 -- the colour swatches, or the reason there are none
    canvas.draw_image(IMAGE_ZOMBATAR_COLORS_BG, COLORS_X, COLORS_Y);
    if screen.page == ZombatarPage::Skin {
        draw_color_swatches(
            canvas,
            screen,
            0,
            SKIN_COLOR_COUNT,
            screen.draft.color[ZombatarPage::Skin as usize],
        );
    } else {
        let mode = screen.current_color_mode();
        if mode == ColorMode::None {
            let key = if screen.draft.part[screen.page as usize] < 0 {
                "[ZOMBATAR_COLOR_ITEM_NOT_CHOSEN]"
            } else {
                "[ZOMBATAR_COLOR_NOT_APPLICABLE]"
            };
            let text = strings(key, key);
            let rect = (
                COLOR_HINT_X,
                COLOR_HINT_Y,
                screen.metrics.colors_bg.0 - 40,
                screen.metrics.colors_bg.1,
            );
            draw_wrapped(canvas, &text, rect, FONT_BRIANNETOD12, 0xFFFF_FFFF);
        } else {
            draw_color_swatches(
                canvas,
                screen,
                color_base_for_mode(mode),
                PART_COLOR_COUNT,
                screen.draft.color[screen.page as usize],
            );
        }
    }

    // ref: 1169-1175 -- "Page n / m"
    if screen.max_sub_pages > 0 {
        let text = strings(
            "ZOMBATAR_PAGE",
            &format!(
                "Page {} / {}",
                screen.sub_page + 1,
                screen.max_sub_pages + 1
            ),
        );
        canvas.set_font(Some(FONT_BRIANNETOD12));
        canvas.draw_text(&text, 321, 441, 0xFFFF_FFFF);
        canvas.set_font(None);
    }
}

/// ref: `DrawColorSwatches` (887-906)
fn draw_color_swatches(
    canvas: &mut dyn Canvas,
    screen: &ZombatarScreen,
    palette_base: i32,
    count: i32,
    saved_color: i32,
) {
    for i in 0..count {
        let palette = palette_base + i;
        // ref: 893-897 -- 25% normally, 50% under the cursor, full when selected
        let alpha = if palette == saved_color {
            1.0
        } else if i == screen.hover_color_cell {
            0.5
        } else {
            0x40 as f32 / 255.0
        };
        let (r, g, b) = zombatar_get_color(palette);
        let image = if palette == PART_COLOR_NONE_1 || palette == PART_COLOR_NONE_2 {
            IMAGE_ZOMBATAR_COLORPICKER_NONE
        } else {
            IMAGE_ZOMBATAR_COLORPICKER
        };
        let rect = color_rect(i, &screen.metrics);
        canvas.draw_image_tinted(
            image,
            rect.0,
            rect.1,
            [r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0],
            alpha,
        );
    }
}
/// ref: `DrawTransition` (1178-1200) — the create sheet under a black veil.
fn draw_transition(
    canvas: &mut dyn Canvas,
    screen: &ZombatarScreen,
    strings: &dyn Fn(&str, &str) -> String,
) {
    draw_create(canvas, screen, strings);

    // ref: 1182-1191 -- the page buttons, dimmed while the sheet is locked
    if screen.max_sub_pages > 0 {
        canvas.draw_image_tinted(
            IMAGE_ZOMBATAR_PREV_BUTTON,
            PREV_PAGE_X,
            PAGE_BTN_Y,
            PAGE_BTN_DISABLED_TINT,
            1.0,
        );
        canvas.draw_image_tinted(
            IMAGE_ZOMBATAR_NEXT_BUTTON,
            NEXT_PAGE_X,
            PAGE_BTN_Y,
            PAGE_BTN_DISABLED_TINT,
            1.0,
        );
    }

    let alpha = veil_alpha(screen.state, screen.transition_timer);
    if alpha > 0 {
        canvas.fill_rect(
            pvz_core::rect::Rect::new(
                VEIL_X,
                VEIL_Y,
                screen.metrics.panel_bg.0 - VEIL_RIGHT_INSET,
                VEIL_HEIGHT,
            ),
            (alpha as u32) << 24,
        );
    }
}

/// ref: `DrawConfirm` (1202-1221)
fn draw_confirm(canvas: &mut dyn Canvas, strings: &dyn Fn(&str, &str) -> String) {
    canvas.draw_image(IMAGE_ZOMBATAR_WIDGET_BG, PANEL_X, PANEL_Y);

    // ref: 1206-1209 -- the header, centred on 305
    canvas.set_font(Some(FONT_HOUSEOFTERROR28));
    let header = strings(
        "[ZOMBATAR_FINISHED_WARNING_HEADER]",
        "[ZOMBATAR_FINISHED_WARNING_HEADER]",
    );
    let width = canvas.text_width(&header);
    canvas.draw_text(
        &header,
        CONFIRM_HEADER_X - width / 2,
        CONFIRM_HEADER_Y,
        0xFF_FE_E3_00,
    );
    canvas.set_font(None);

    // ref: 1211-1213 -- the warning body
    let text = strings(
        "[ZOMBATAR_FINISHED_WARNING_TEXT]",
        "[ZOMBATAR_FINISHED_WARNING_TEXT]",
    );
    draw_wrapped(
        canvas,
        &text,
        (
            CONFIRM_TEXT_X,
            CONFIRM_TEXT_Y,
            CONFIRM_TEXT_WIDTH,
            CONFIRM_TEXT_HEIGHT,
        ),
        FONT_CONTINUUMBOLD14,
        0xFFFF_FFFF,
    );

    // ref: 1215-1220 -- the two button labels
    canvas.set_font(Some(FONT_BRIANNETOD12));
    let accept = strings(
        "[ZOMBATAR_FINISHED_BUTTON_TEXT]",
        "[ZOMBATAR_FINISHED_BUTTON_TEXT]",
    );
    let accept_width = canvas.text_width(&accept);
    canvas.draw_text(
        &accept,
        CONFIRM_ACCEPT_LABEL_X - accept_width / 2,
        CONFIRM_LABEL_Y,
        0xFFFF_FFFF,
    );
    let back = strings("[ZOMBATAR_BACK_BUTTON_TEXT]", "[ZOMBATAR_BACK_BUTTON_TEXT]");
    let back_width = canvas.text_width(&back);
    canvas.draw_text(
        &back,
        CONFIRM_BACK_LABEL_X - back_width / 2,
        CONFIRM_LABEL_Y,
        0xFFFF_FFFF,
    );
    canvas.set_font(None);
}

/// ref: `DrawList` (1001-1037) — the three-portrait strip and the counter.
fn draw_list(
    canvas: &mut dyn Canvas,
    screen: &ZombatarScreen,
    heads: &[u8],
    strings: &dyn Fn(&str, &str) -> String,
) {
    canvas.draw_image(IMAGE_ZOMBATAR_WIDGET_BG, PANEL_X, PANEL_Y);

    let count = (heads.len() / RECORD_SIZE) as i32;
    if count <= 0 {
        return;
    }
    let current = screen.current_index.clamp(0, count - 1);

    let panel_w = screen.metrics.panel_bg.0;
    let blank_w = screen.metrics.background_blank.0;
    let portrait_x = PANEL_X + (panel_w - LIST_CENTER_INSET) / 2 + LIST_SPACING / 2 - blank_w / 2;

    // ref: 1016-1017 -- the black band behind the strip
    canvas.fill_rect(
        pvz_core::rect::Rect::new(
            LIST_CLIP_X,
            LIST_CLIP_Y,
            panel_w - LIST_CLIP_RIGHT,
            LIST_FILL_HEIGHT,
        ),
        0xFF_00_00_00,
    );

    // ref: 1018-1023 -- the previous / current / next portraits
    for offset in -1..=1 {
        let index = current + offset;
        if index < 0 || index >= count {
            continue;
        }
        let start = index as usize * RECORD_SIZE;
        let record = &heads[start..start + RECORD_SIZE];
        let draft = ZombatarDraft::decode(record);
        draw_avatar(
            canvas,
            &draft,
            portrait_x + offset * (LIST_SPACING + blank_w),
            LIST_PORTRAIT_Y,
        );
    }

    // ref: 1027 -- the large portrait
    let start = current as usize * RECORD_SIZE;
    let record = &heads[start..start + RECORD_SIZE];
    let draft = ZombatarDraft::decode(record);
    draw_avatar(canvas, &draft, PREVIEW_X, PREVIEW_Y);

    // ref: 1029-1031 -- "n / count"
    canvas.set_font(Some(FONT_BRIANNETOD12));
    canvas.draw_text(
        &format!("{} / {}", current + 1, count),
        LIST_COUNTER_X,
        LIST_COUNTER_Y,
        0xFFFF_FFFF,
    );
    canvas.set_font(None);

    // ref: 1033-1036 -- the delete label, green under the cursor
    canvas.set_font(Some(FONT_DWARVENTODCRAFT12));
    let color = if screen.delete_hover {
        0xFF_16_FD_05
    } else {
        0xFFFF_FFFF
    };
    canvas.draw_text(
        &strings("Delete?", "Delete?"),
        LIST_DELETE_X,
        LIST_DELETE_Y,
        color,
    );
    canvas.set_font(None);
}

/// ref: `PvzpDrawStringWrapped` — break the text to the box and draw it from the
/// top-left corner.
fn draw_wrapped(
    canvas: &mut dyn Canvas,
    text: &str,
    rect: (i32, i32, i32, i32),
    font: &str,
    color: u32,
) {
    canvas.set_font(Some(font));
    let lines = crate::award::wrap_text(canvas, text, rect.2);
    let mut y = rect.1;
    for line in lines {
        canvas.draw_text(&line, rect.0, y, color);
        y += 12;
    }
    canvas.set_font(None);
}
/// The images a zombatar screen needs decoded.
pub fn scene_images() -> Vec<&'static str> {
    let mut ids: Vec<&'static str> = vec![
        IMAGE_ZOMBATAR_MAIN_BG,
        IMAGE_ZOMBATAR_DISPLAY_WINDOW,
        IMAGE_ZOMBATAR_WIDGET_BG,
        IMAGE_ZOMBATAR_WIDGET_INNER_BG,
        IMAGE_ZOMBATAR_ACCESSORY_BG,
        IMAGE_ZOMBATAR_ACCESSORY_BG_HIGHLIGHT,
        IMAGE_ZOMBATAR_ACCESSORY_BG_NONE,
        IMAGE_ZOMBATAR_COLORS_BG,
        IMAGE_ZOMBATAR_COLORPICKER,
        IMAGE_ZOMBATAR_COLORPICKER_NONE,
        IMAGE_ZOMBATAR_ZOMBIE_BLANK,
        IMAGE_ZOMBATAR_ZOMBIE_BLANK_SKIN,
        IMAGE_ZOMBATAR_BACKGROUND_BLANK,
        IMAGE_ZOMBATAR_PREV_BUTTON,
        IMAGE_ZOMBATAR_NEXT_BUTTON,
        IMAGE_ALMANAC_GROUNDDAY,
    ];
    ids.extend(BACKGROUNDS);
    for tab in CATEGORY_IMAGES {
        ids.extend(tab);
    }
    ids
}

/// The part art ids for one page, so the app can preload a tab's cells.
pub fn page_part_images(page: ZombatarPage) -> Vec<String> {
    let mut ids = Vec::new();
    let total = page.item_count();
    for index in 0..total {
        // ref: 1064-1066 -- the display index skips every 17th entry
        let mut display = index;
        if display > 16 {
            display += display / 17;
        }
        if let Some(image) = part_image(page, display) {
            ids.push(image);
        }
        if let Some(mask) = part_mask_image(page, display) {
            ids.push(mask);
        }
    }
    ids
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Recorder {
        pub images: Vec<(String, i32, i32)>,
        pub fills: Vec<(i32, i32, i32, i32, u32)>,
        pub texts: Vec<(String, i32, i32)>,
        pub tinted: Vec<(String, i32, i32, f32)>,
    }

    impl Canvas for Recorder {
        fn fill_rect(&mut self, r: pvz_core::rect::Rect, c: u32) {
            self.fills.push((r.x, r.y, r.width, r.height, c));
        }
        fn draw_text(&mut self, t: &str, x: i32, y: i32, _c: u32) {
            self.texts.push((t.to_string(), x, y));
        }
        fn text_width(&self, t: &str) -> i32 {
            t.chars().count() as i32 * 6
        }
        fn draw_image(&mut self, img: &str, x: i32, y: i32) {
            self.images.push((img.to_string(), x, y));
        }
        fn draw_image_tinted(&mut self, img: &str, x: i32, y: i32, _t: [f32; 3], a: f32) {
            self.tinted.push((img.to_string(), x, y, a));
            self.images.push((img.to_string(), x, y));
        }
        fn set_font(&mut self, _f: Option<&str>) {}
    }

    fn pass(key: &str, default: &str) -> String {
        if default.is_empty() {
            key.to_string()
        } else {
            default.to_string()
        }
    }

    #[test]
    fn the_tab_strip_steps_by_tab_height_minus_three() {
        // ref: 604-611
        let m = ZombatarMetrics::default();
        let first = category_rect(0, &m);
        let second = category_rect(1, &m);
        assert_eq!(first, (TABS_X, TABS_Y0, 104, 39));
        assert_eq!(second.1 - first.1, 36);
        // nine tabs fit above the grid
        let last = category_rect(8, &m);
        assert_eq!(last.1, TABS_Y0 + 8 * 36);
    }

    #[test]
    fn the_grid_is_six_cells_wide_and_wraps() {
        // ref: 620-631
        let m = ZombatarMetrics::default();
        let a = item_rect(0, &m);
        let b = item_rect(1, &m);
        let c = item_rect(6, &m);
        assert_eq!(a.2, 67);
        assert_eq!(a.3, 67);
        // the step is the cell plus the (negative) gap
        assert_eq!(b.0 - a.0, 67 + GRID_GAP);
        // the seventh cell wraps to the next row
        assert_eq!(c.0, a.0);
        assert_eq!(c.1 - a.1, 67 + 3 + GRID_GAP);
    }

    #[test]
    fn the_colour_grid_is_nine_swatches_wide() {
        // ref: 633-642
        let m = ZombatarMetrics::default();
        let a = color_rect(0, &m);
        assert_eq!(a, (COLOR_X, COLOR_Y, 21, 20));
        assert_eq!(color_rect(1, &m).0 - a.0, 21 + COLOR_GAP);
        assert_eq!(color_rect(9, &m).0, a.0);
        assert_eq!(color_rect(9, &m).1 - a.1, 20 + COLOR_GAP);
    }

    #[test]
    fn fitting_an_icon_keeps_it_inside_the_cell_inset() {
        // ref: 243-270
        let cell = (100, 100, 67, 67);
        // a square image smaller than the available box stays centred
        let fit = fit_icon_rect((40, 40), cell, 0);
        assert_eq!(fit.2, 40);
        assert_eq!(fit.3, 40);
        assert_eq!(fit.0, 100 + (67 - 40) / 2);
        // a wide image shrinks to the available width
        let fit = fit_icon_rect((200, 20), cell, 0);
        assert_eq!(fit.2, 67 - 2 * CELL_INSET);
        // top alignment pins it to the cell's inset
        let fit = fit_icon_rect((40, 40), cell, ALIGN_TOP);
        assert_eq!(fit.1, 100 + CELL_INSET);
        // right alignment pins the far edge
        let fit = fit_icon_rect((40, 40), cell, ALIGN_RIGHT);
        assert_eq!(fit.0, 100 + 67 - CELL_INSET - 40);
    }

    #[test]
    fn every_page_splits_into_seventeen_cell_pages() {
        // ref: 649-654
        assert_eq!(sub_page_item_count(ZombatarPage::Hair, 0), 16);
        assert_eq!(sub_page_item_count(ZombatarPage::FacialHair, 0), 17);
        assert_eq!(sub_page_item_count(ZombatarPage::FacialHair, 1), 7);
        assert_eq!(sub_page_item_count(ZombatarPage::FacialHair, 2), 0);
        assert_eq!(sub_page_item_count(ZombatarPage::Skin, 0), 0);
    }

    #[test]
    fn the_tab_image_follows_the_selection_and_hover() {
        // ref: 671-699
        assert_eq!(
            category_image(ZombatarPage::Skin, true, false),
            CATEGORY_IMAGES[0][1]
        );
        assert_eq!(
            category_image(ZombatarPage::Hair, false, true),
            CATEGORY_IMAGES[1][2]
        );
        assert_eq!(
            category_image(ZombatarPage::Hats, false, false),
            CATEGORY_IMAGES[7][0]
        );
    }

    #[test]
    fn the_part_art_tables_skip_their_gaps() {
        // ref: 714-743
        assert_eq!(
            part_image(ZombatarPage::Hair, 0).as_deref(),
            Some("IMAGE_ZOMBATAR_HAIR_1")
        );
        assert_eq!(
            part_image(ZombatarPage::Hair, 15).as_deref(),
            Some("IMAGE_ZOMBATAR_HAIR_16")
        );
        assert_eq!(part_image(ZombatarPage::Hair, 16), None);
        // the accessory table skips art 7: index 6 is art 8
        assert_eq!(
            part_image(ZombatarPage::Accessory, 6).as_deref(),
            Some("IMAGE_ZOMBATAR_ACCESSORY_8")
        );
        assert_eq!(
            part_image(ZombatarPage::Accessory, 14).as_deref(),
            Some("IMAGE_ZOMBATAR_ACCESSORY_16")
        );
        // the skin page has no art
        assert_eq!(part_image(ZombatarPage::Skin, 0), None);
    }

    #[test]
    fn the_facial_hair_page_maps_display_indexes_to_art() {
        // ref: 732-738 -- indexes above 16 are shifted by index/17
        assert_eq!(
            part_image(ZombatarPage::FacialHair, 0).as_deref(),
            Some("IMAGE_ZOMBATAR_FACIALHAIR_1")
        );
        // index 17 -> 17 - 1 = 16 -> art 18
        assert_eq!(
            part_image(ZombatarPage::FacialHair, 17).as_deref(),
            Some("IMAGE_ZOMBATAR_FACIALHAIR_18")
        );
    }

    #[test]
    fn the_mask_tables_only_cover_the_art_that_has_one() {
        // ref: 745-793
        assert_eq!(
            part_mask_image(ZombatarPage::Hats, 0).as_deref(),
            Some("IMAGE_ZOMBATAR_HATS_1_MASK")
        );
        assert_eq!(part_mask_image(ZombatarPage::Hats, 1), None);
        assert_eq!(
            part_mask_image(ZombatarPage::Hair, 0).as_deref(),
            Some("IMAGE_ZOMBATAR_HAIR_1_MASK")
        );
        assert_eq!(part_mask_image(ZombatarPage::Hair, 2), None);
        assert_eq!(part_mask_image(ZombatarPage::Eyewear, 12), None);
        // the clothes and tidbits pages have no masks at all
        assert_eq!(part_mask_image(ZombatarPage::Clothes, 0), None);
    }

    #[test]
    fn grid_alignment_matches_the_cpp_special_cases() {
        // ref: 216-226
        assert_eq!(
            grid_align(ZombatarPage::Clothes, 0),
            ALIGN_RIGHT | ALIGN_BOTTOM
        );
        assert_eq!(grid_align(ZombatarPage::Clothes, 5), 0);
        assert_eq!(grid_align(ZombatarPage::Hair, 11), ALIGN_TOP);
        assert_eq!(grid_align(ZombatarPage::Hats, 7), ALIGN_TOP);
        assert_eq!(grid_align(ZombatarPage::Hats, 9), 0);
        assert_eq!(grid_align(ZombatarPage::FacialHair, 21), ALIGN_BOTTOM);
    }

    #[test]
    fn every_editor_button_has_a_reachable_hit_rect() {
        // ref: UpdateButtonState (1247-1279) -- each button is only live in
        // the states it belongs to, and its centre must find it back
        for (state, heads, current) in [
            (ZombatarState::Create, 0, 0),
            (ZombatarState::List, 3, 1),
            (ZombatarState::Confirm, 3, 1),
        ] {
            let max_pages = if state == ZombatarState::Create { 1 } else { 0 };
            for button in visible_buttons(state, heads, current, max_pages) {
                let (x, y, w, h) = button_rect(button, state);
                let hit = hit_test_button(state, heads, current, max_pages, x + w / 2, y + h / 2);
                assert_eq!(hit, Some(button), "{button:?} in {state:?}");
            }
        }
    }

    #[test]
    fn the_confirm_sheet_moves_the_finished_button() {
        // ref: 1276-1278 -- the same widget is re-Resized onto the sheet
        assert_eq!(
            button_rect(ZombatarButton::Finished, ZombatarState::Create),
            FINISHED_RECT
        );
        assert_eq!(
            button_rect(ZombatarButton::Finished, ZombatarState::Confirm),
            ACCEPT_RECT
        );
        // and the create sheet's accept spot is not a button while confirming
        let (x, y, w, h) = FINISHED_RECT;
        assert_ne!(
            hit_test_button(ZombatarState::Confirm, 1, 0, 0, x + w / 2, y + h / 2),
            Some(ZombatarButton::Finished)
        );
    }

    #[test]
    fn buttons_that_do_not_apply_are_not_live() {
        // ref: 1260-1268
        let list = visible_buttons(ZombatarState::List, 1, 0, 0);
        assert!(list.contains(&ZombatarButton::New));
        assert!(
            !list.contains(&ZombatarButton::Finished),
            "the list has no accept"
        );
        // a single head cannot page through portraits
        assert!(!list.contains(&ZombatarButton::NextPortrait));
        // the view button only exists on the create sheet with a saved head
        assert!(!visible_buttons(ZombatarState::Create, 0, 0, 0).contains(&ZombatarButton::View));
        assert!(visible_buttons(ZombatarState::Create, 1, 0, 0).contains(&ZombatarButton::View));
    }

    #[test]
    fn a_tab_click_switches_the_page() {
        // ref: 1400-1407
        let mut screen = ZombatarScreen::default();
        let metrics = screen.metrics;
        let (x, y, w, h) = category_rect(ZombatarPage::Hats as i32, &metrics);
        let action = screen.click(0, x + w / 2, y + h / 2);
        assert_eq!(action, ZombatarClick::Page(ZombatarPage::Hats));
        assert_eq!(screen.page, ZombatarPage::Hats);
    }

    #[test]
    fn a_grid_click_selects_a_part_and_a_swatch_recolours_it() {
        // ref: HandleGridClick (1333-1360) + HandleColorClick (1362-1391)
        let mut screen = ZombatarScreen::default();
        screen.change_page(ZombatarPage::Hair);
        let metrics = screen.metrics;
        let (x, y, w, h) = item_hit_rect(0, &metrics);
        assert_eq!(screen.click(0, x + w / 2, y + h / 2), ZombatarClick::Draft);
        assert_eq!(screen.draft.part[ZombatarPage::Hair as usize], 0);

        let (cx, cy, cw, ch) = color_rect(3, &metrics);
        assert_eq!(
            screen.click(0, cx + cw / 2, cy + ch / 2),
            ZombatarClick::Draft
        );
        assert_eq!(screen.draft.color[ZombatarPage::Hair as usize], 3);
    }

    #[test]
    fn the_finished_button_walks_create_through_the_confirm_sheet() {
        // ref: 1454-1467 -- create -> TO_CONFIRM, then the accept is reported up
        let mut screen = ZombatarScreen::default();
        let (x, y, w, h) = FINISHED_RECT;
        assert_eq!(screen.click(0, x + w / 2, y + h / 2), ZombatarClick::State);
        assert_eq!(screen.state, ZombatarState::ToConfirm);
        screen.change_state(ZombatarState::Confirm);
        let (ax, ay, aw, ah) = ACCEPT_RECT;
        assert_eq!(
            screen.click(0, ax + aw / 2, ay + ah / 2),
            ZombatarClick::Accept
        );
    }

    #[test]
    fn back_leaves_and_escape_walks_back_one_level() {
        // ref: 1440-1442 + KeyDown (1521-1539)
        let mut screen = ZombatarScreen::default();
        let (x, y, w, h) = BACK_RECT;
        assert_eq!(screen.click(0, x + w / 2, y + h / 2), ZombatarClick::Close);

        let mut screen = ZombatarScreen::default();
        screen.change_state(ZombatarState::Confirm);
        assert_eq!(screen.escape(), ZombatarClick::State);
        assert_eq!(screen.state, ZombatarState::FromConfirm);
        screen.change_state(ZombatarState::Create);
        assert_eq!(screen.escape(), ZombatarClick::Close);
    }

    #[test]
    fn the_page_buttons_stop_at_the_ends() {
        // ref: 1501-1517 -- the sub-page counter clamps instead of wrapping
        let mut screen = ZombatarScreen::default();
        screen.change_page(ZombatarPage::FacialHair);
        let (x, y, w, h) = PREV_PAGE_RECT;
        assert_eq!(
            screen.click(0, x + w / 2, y + h / 2),
            ZombatarClick::None,
            "already on the first sub-page"
        );
        let (nx, ny, nw, nh) = NEXT_PAGE_RECT;
        assert_eq!(
            screen.click(0, nx + nw / 2, ny + nh / 2),
            ZombatarClick::State
        );
        assert_eq!(screen.sub_page, 1);
        assert_eq!(
            screen.click(0, nx + nw / 2, ny + nh / 2),
            ZombatarClick::None,
            "the last sub-page"
        );
    }

    #[test]
    fn a_full_head_list_refuses_a_new_sheet() {
        // ref: 1469-1480 -- CanSaveNewHead gates the NEW button
        let mut screen = ZombatarScreen::default();
        screen.change_state(ZombatarState::List);
        let (x, y, w, h) = NEW_RECT;
        assert_eq!(
            screen.click(
                pvz_core::save::player::MAX_ZOMBATAR_HEADS as i32,
                x + w / 2,
                y + h / 2
            ),
            ZombatarClick::MaxHeads
        );
        assert_eq!(screen.click(0, x + w / 2, y + h / 2), ZombatarClick::State);
        assert_eq!(screen.state, ZombatarState::Create);
    }

    #[test]
    fn the_list_delete_label_asks_the_shell() {
        // ref: 1414-1425 -- the confirm box belongs to the caller
        let mut screen = ZombatarScreen::default();
        screen.change_state(ZombatarState::List);
        let (x, y, w, h) = LIST_DELETE_RECT;
        assert_eq!(screen.click(2, x + w / 2, y + h / 2), ZombatarClick::Delete);
        // with no saved head the label does nothing
        assert_eq!(screen.click(0, x + w / 2, y + h / 2), ZombatarClick::None);
    }

    #[test]
    fn the_screen_opens_on_the_skin_tab() {
        // ref: 278-279
        let screen = ZombatarScreen::default();
        assert_eq!(screen.state, ZombatarState::Create);
        assert_eq!(screen.page, ZombatarPage::Skin);
        assert_eq!(screen.visible_items(), 0);
        assert!(!screen.allows_none());
    }

    #[test]
    fn changing_the_page_resets_the_sub_page_and_recounts() {
        // ref: 1238-1246
        let mut screen = ZombatarScreen::default();
        screen.change_page(ZombatarPage::FacialHair);
        assert_eq!(screen.sub_page, 0);
        // 24 items over 17 per page = 2 sub-pages (0 and 1)
        assert_eq!(screen.max_sub_pages, 1);
        screen.change_page(ZombatarPage::Hair);
        assert_eq!(screen.max_sub_pages, 0);
    }

    #[test]
    fn the_transition_states_freeze_the_hovers() {
        // ref: 1223-1237
        let mut screen = ZombatarScreen::default();
        screen.hover_grid_cell = 3;
        screen.hover_color_cell = 2;
        screen.change_state(ZombatarState::ToConfirm);
        assert_eq!(screen.transition_timer, TRANSITION_TICKS);
        assert_eq!(screen.hover_grid_cell, 3, "hovers stay frozen")
    }

    #[test]
    fn the_transition_settles_after_the_timer() {
        // ref: 371-410
        let mut screen = ZombatarScreen::default();
        screen.change_state(ZombatarState::ToConfirm);
        for _ in 0..TRANSITION_TICKS - 1 {
            assert_eq!(screen.update(), None);
        }
        assert_eq!(screen.update(), Some(ZombatarState::Confirm));
    }

    #[test]
    fn the_veil_fades_in_and_out_with_the_direction() {
        // ref: 1193-1198
        assert_eq!(veil_alpha(ZombatarState::ToConfirm, TRANSITION_TICKS), 0);
        assert_eq!(veil_alpha(ZombatarState::ToConfirm, 0), 255);
        assert_eq!(
            veil_alpha(ZombatarState::FromConfirm, TRANSITION_TICKS),
            255
        );
        assert_eq!(veil_alpha(ZombatarState::FromConfirm, 0), 0);
    }

    #[test]
    fn the_create_sheet_paints_its_tabs_grid_and_swatches() {
        let mut screen = ZombatarScreen::default();
        screen.change_page(ZombatarPage::Hair);
        let mut canvas = Recorder::default();
        draw_zombatar(&mut canvas, &screen, &[], &pass);
        let images: Vec<&str> = canvas.images.iter().map(|(i, _, _)| i.as_str()).collect();
        assert!(images.contains(&IMAGE_ZOMBATAR_MAIN_BG));
        assert!(images.contains(&IMAGE_ZOMBATAR_WIDGET_BG));
        assert!(images.contains(&IMAGE_ZOMBATAR_WIDGET_INNER_BG));
        assert!(images.contains(&IMAGE_ZOMBATAR_COLORS_BG));
        // all nine tabs draw, the active one with its highlight
        for page in ZombatarPage::ALL {
            let selected = page == screen.page;
            let image = category_image(page, selected, false);
            assert!(images.contains(&image), "{page:?} tab");
        }
        // the hair page has no part selected, so the "not chosen" hint draws
        // instead of the part-colour swatches
        assert!(!canvas
            .tinted
            .iter()
            .any(|(i, _, _, _)| i == IMAGE_ZOMBATAR_COLORPICKER));
        assert!(canvas
            .texts
            .iter()
            .any(|(t, _, _)| t == "[ZOMBATAR_COLOR_ITEM_NOT_CHOSEN]"));
    }

    #[test]
    fn the_confirm_state_paints_the_warning() {
        // ref: 1202-1221
        let mut screen = ZombatarScreen::default();
        screen.change_state(ZombatarState::Confirm);
        let mut canvas = Recorder::default();
        draw_zombatar(&mut canvas, &screen, &[], &pass);
        assert!(canvas
            .texts
            .iter()
            .any(|(t, _, _)| t == "[ZOMBATAR_FINISHED_WARNING_HEADER]"));
        assert!(canvas
            .texts
            .iter()
            .any(|(t, _, _)| t == "[ZOMBATAR_FINISHED_BUTTON_TEXT]"));
    }

    #[test]
    fn the_list_state_paints_the_counter_and_delete_label() {
        // ref: 1001-1037
        let mut screen = ZombatarScreen::default();
        screen.change_state(ZombatarState::List);
        screen.current_index = 1;
        let mut heads = vec![0u8; RECORD_SIZE * 3];
        // give the middle record a real backdrop so the avatar draws
        heads[RECORD_SIZE + 8 * 4..RECORD_SIZE + 8 * 4 + 4].copy_from_slice(&4i32.to_le_bytes());
        let mut canvas = Recorder::default();
        draw_zombatar(&mut canvas, &screen, &heads, &pass);
        assert!(canvas.texts.iter().any(|(t, _, _)| t == "2 / 3"));
        assert!(canvas.texts.iter().any(|(t, _, _)| t == "Delete?"));
        // the black band behind the strip
        assert!(canvas
            .fills
            .iter()
            .any(|(x, y, _, _, c)| *x == LIST_CLIP_X && *y == LIST_CLIP_Y && *c == 0xFF_00_00_00));
    }

    #[test]
    fn an_empty_head_list_draws_no_counter() {
        let mut screen = ZombatarScreen::default();
        screen.change_state(ZombatarState::List);
        let mut canvas = Recorder::default();
        draw_zombatar(&mut canvas, &screen, &[], &pass);
        assert!(!canvas.texts.iter().any(|(t, _, _)| t.contains(" / ")));
    }

    #[test]
    fn the_avatar_draws_the_backdrop_and_the_blank_zombie() {
        // ref: 837-857
        let draft = ZombatarDraft::reset();
        let mut canvas = Recorder::default();
        draw_avatar(&mut canvas, &draft, 100, 200);
        let images: Vec<&str> = canvas.images.iter().map(|(i, _, _)| i.as_str()).collect();
        assert!(images.contains(&IMAGE_ZOMBATAR_ZOMBIE_BLANK));
        assert!(images.contains(&IMAGE_ZOMBATAR_ZOMBIE_BLANK_SKIN));
        // the reset draft's backdrop is index 4 (the blank one)
        assert!(images.contains(&BACKGROUNDS[4]));
    }

    #[test]
    fn the_part_index_skips_every_seventeenth_cell() {
        // ref: 1064-1066
        let mut screen = ZombatarScreen::default();
        screen.sub_page = 1;
        // page 1 starts at 17, so cell 0 -> 17, which shifts to 18
        assert_eq!(screen.part_index_for_cell(0), 18);
        assert_eq!(screen.part_index_for_cell(1), 19);
    }

    #[test]
    fn the_colour_mode_follows_the_selected_part() {
        // ref: 187-214
        let mut screen = ZombatarScreen::default();
        assert_eq!(screen.current_color_mode(), ColorMode::Skin);
        screen.change_page(ZombatarPage::Hair);
        screen.draft.part[ZombatarPage::Hair as usize] = -1;
        assert_eq!(screen.current_color_mode(), ColorMode::None);
        screen.draft.part[ZombatarPage::Hair as usize] = 0;
        assert_eq!(screen.current_color_mode(), ColorMode::One);
        assert!(screen.allows_colors());
    }
}
