//! Crazy Dave: the state machine, the speech bubble and the reanimation
//! animation each line picks.
//!
//! Clean-room rewrite of the Dave half of `LawnApp` (LawnApp.cpp:2360-2940):
//!
//! * `CrazyDaveEnter` / `CrazyDaveLeave` / `CrazyDaveDie` (2452-2510),
//! * `CrazyDaveTalkIndex` / `GetCrazyDaveText` (2365-2379),
//! * `CrazyDaveTalkMessage` (2536-2777) — the control-word table that picks the
//!   animation and the foley,
//! * `CrazyDaveStopTalking` (2779-2807),
//! * `UpdateCrazyDave` (2809-2883) — the loop transitions, the mouth override
//!   and the blink cycle,
//! * `DrawCrazyDave` (2885-2938) — the bubble, its wrapped text and Dave.
//!
//! The reanimation itself is a plain `ReanimationType::ReanimCrazyDave`; the
//! port owns the animation name + loop type + rate it should be playing, and
//! the app layer feeds that to the reanimator.

use crate::widget::Canvas;
use pvz_core::enums::CrazyDaveState;

/// ref: IMAGE_STORE_SPEECHBUBBLE2 (2893) — the board bubble
pub const IMAGE_STORE_SPEECHBUBBLE2: &str = "IMAGE_STORE_SPEECHBUBBLE2";
/// ref: IMAGE_STORE_SPEECHBUBBLE (2898) — the store bubble
pub const IMAGE_STORE_SPEECHBUBBLE: &str = "IMAGE_STORE_SPEECHBUBBLE";
/// ref: 2840-2852 — the four mouth overrides on `Dave_mouths`
pub const IMAGE_REANIM_CRAZYDAVE_MOUTH1: &str = "IMAGE_REANIM_CRAZYDAVE_MOUTH1";
pub const IMAGE_REANIM_CRAZYDAVE_MOUTH4: &str = "IMAGE_REANIM_CRAZYDAVE_MOUTH4";
pub const IMAGE_REANIM_CRAZYDAVE_MOUTH5: &str = "IMAGE_REANIM_CRAZYDAVE_MOUTH5";
pub const IMAGE_REANIM_CRAZYDAVE_MOUTH6: &str = "IMAGE_REANIM_CRAZYDAVE_MOUTH6";

pub const FONT_BRIANNETOD16: &str = "FONT_BRIANNETOD16";
pub const FONT_PICO129: &str = "FONT_PICO129";

/// ref: the bubble position on the board (2894-2895)
pub const BUBBLE_X: i32 = 285;
pub const BUBBLE_Y: i32 = 20;
/// ref: the store bubble moves up-left (2899-2900)
pub const STORE_BUBBLE_OFFSET: (i32, i32) = (-180, -78);
/// ref: the upsell bubble moves down-right (2904-2905)
pub const UPSELL_BUBBLE_OFFSET: (i32, i32) = (130, 70);
/// ref: 2910 — the wrapped text box inside the bubble
pub const BUBBLE_TEXT_RECT: (i32, i32, i32, i32) = (25, 6, 233, 144);
/// ref: 2933 — the "click to continue" caption
pub const CLICK_TO_CONTINUE_OFFSET: (i32, i32) = (139, 140);

/// ref: the blink cycle bounds (2862)
pub const BLINK_MIN: i32 = 400;
pub const BLINK_MAX: i32 = 800;
/// ref: the first blink delay when Dave enters (2466)
pub const ENTER_BLINK_MIN: i32 = 400;
pub const ENTER_BLINK_MAX: i32 = 800;

/// ref: the control words `CrazyDaveTalkMessage` scans for
pub const CONTROL_HANDING: &str = "{HANDING}";
pub const CONTROL_NO_SOUND: &str = "{NO_SOUND}";
pub const CONTROL_SHORT_SOUND: &str = "{SHORT_SOUND}";
pub const CONTROL_SCREAM: &str = "{SCREAM}";
pub const CONTROL_SCREAM2: &str = "{SCREAM2}";
pub const CONTROL_SHAKE: &str = "{SHAKE}";
pub const CONTROL_SHOW_WALLNUT: &str = "{SHOW_WALLNUT}";
pub const CONTROL_SHOW_HAMMER: &str = "{SHOW_HAMMER}";
pub const CONTROL_SHOW_FERTILIZER: &str = "{SHOW_FERTILIZER}";
pub const CONTROL_SHOW_TREE_FOOD: &str = "{SHOW_TREE_FOOD}";
pub const CONTROL_SHOW_MONEYBAG: &str = "{SHOW_MONEYBAG}";
pub const CONTROL_MOUTH_BIG_SMILE: &str = "{MOUTH_BIG_SMILE}";
pub const CONTROL_MOUTH_SMALL_SMILE: &str = "{MOUTH_SMALL_SMILE}";
pub const CONTROL_MOUTH_BIG_OH: &str = "{MOUTH_BIG_OH}";
pub const CONTROL_MOUTH_SMALL_OH: &str = "{MOUTH_SMALL_OH}";
pub const CONTROL_NO_CLICK: &str = "{NO_CLICK}";
/// ref: 2911-2913 — the shake word is stripped before the text is drawn
pub const CONTROL_SHAKE_STRIP: &str = "{SHAKE}";
/// ref: 2925 — the no-click word is stripped too
pub const CONTROL_NO_CLICK_STRIP: &str = "{NO_CLICK}";

// =====================================================================
// The animation table
// =====================================================================

/// One animation the Dave reanimation can play.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DaveAnim {
    pub name: &'static str,
    pub loop_type: DaveLoop,
    pub blend_frames: i32,
    pub rate: f32,
}

/// The loop types Dave uses. (The reanimator's own enum has more; these are
/// the two the Dave code names.)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DaveLoop {
    Loop,
    PlayOnceAndHold,
}

/// ref: 2461 — the enter animation
pub const ANIM_ENTER: DaveAnim = DaveAnim {
    name: "anim_enter",
    loop_type: DaveLoop::PlayOnceAndHold,
    blend_frames: 0,
    rate: 24.0,
};
/// ref: 2501 — the leave animation
pub const ANIM_LEAVE: DaveAnim = DaveAnim {
    name: "anim_leave",
    loop_type: DaveLoop::PlayOnceAndHold,
    blend_frames: 20,
    rate: 24.0,
};
/// ref: 2459 — the base pose the idle uses
pub const BASE_POSE_HANDING: &str = "anim_idle_handing";
/// ref: 2819 / 2800 — the resting idle
pub const ANIM_IDLE: DaveAnim = DaveAnim {
    name: "anim_idle",
    loop_type: DaveLoop::Loop,
    blend_frames: 20,
    rate: 12.0,
};
/// ref: 2795 / 2827 — the resting idle while holding something
pub const ANIM_IDLE_HANDING: DaveAnim = DaveAnim {
    name: "anim_idle_handing",
    loop_type: DaveLoop::Loop,
    blend_frames: 20,
    rate: 12.0,
};
/// ref: 2584 — the handing talk loop
pub const ANIM_TALK_HANDING: DaveAnim = DaveAnim {
    name: "anim_talk_handing",
    loop_type: DaveLoop::Loop,
    blend_frames: 50,
    rate: 12.0,
};
/// ref: 2606 — the shake line
pub const ANIM_CRAZY: DaveAnim = DaveAnim {
    name: "anim_crazy",
    loop_type: DaveLoop::PlayOnceAndHold,
    blend_frames: 50,
    rate: 12.0,
};
/// ref: 2742 — a short line
pub const ANIM_SMALLTALK: DaveAnim = DaveAnim {
    name: "anim_smalltalk",
    loop_type: DaveLoop::PlayOnceAndHold,
    blend_frames: 50,
    rate: 12.0,
};
/// ref: 2753 — a medium line
pub const ANIM_MEDIUMTALK: DaveAnim = DaveAnim {
    name: "anim_mediumtalk",
    loop_type: DaveLoop::PlayOnceAndHold,
    blend_frames: 50,
    rate: 12.0,
};
/// ref: 2764 — a long line
pub const ANIM_BLAHBLAH: DaveAnim = DaveAnim {
    name: "anim_blahblah",
    loop_type: DaveLoop::PlayOnceAndHold,
    blend_frames: 50,
    rate: 12.0,
};
/// ref: 2864 — the blink overlay
pub const ANIM_BLINK: &str = "anim_blink";
/// ref: 2867 — the eye track the blink hides
pub const TRACK_DAVE_EYE: &str = "Dave_eye";
/// ref: 2867 — the head track the blink attaches to
pub const TRACK_DAVE_HEAD: &str = "Dave_head";
/// ref: 2840 — the mouth track the overrides swap
pub const TRACK_DAVE_MOUTHS: &str = "Dave_mouths";
/// ref: 2522 — the hand track the held item attaches to
pub const TRACK_DAVE_HANDINGHAND: &str = "Dave_handinghand";
// =====================================================================
// The state machine
// =====================================================================

/// What a talk line asks the caller to play.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DaveFoley {
    None,
    Short,
    Long,
    ExtraLong,
    Crazy,
    Scream,
    Scream2,
}

/// A held item Dave shows while talking.
/// // ref: the `{SHOW_*}` branches (2637-2737)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DaveHeldItem {
    Wallnut,
    Hammer,
    Fertilizer,
    TreeFood,
    MoneyBag,
}

impl DaveHeldItem {
    /// ref: the reanimation type each held item spawns
    pub fn reanim(&self) -> pvz_core::reanim_defs::ReanimationType {
        use pvz_core::reanim_defs::ReanimationType::*;
        match self {
            DaveHeldItem::Wallnut => ReanimWallnut,
            DaveHeldItem::Hammer => ReanimHammer,
            DaveHeldItem::Fertilizer => ReanimZengardenFertilizer,
            DaveHeldItem::TreeFood => ReanimTreeofwisdomTreefood,
            DaveHeldItem::MoneyBag => ReanimZengardenFertilizer,
        }
    }

    /// ref: the animation the held item plays
    pub fn anim(&self) -> &'static str {
        match self {
            DaveHeldItem::Wallnut => "anim_idle",
            DaveHeldItem::Hammer => "anim_whack_zombie",
            DaveHeldItem::Fertilizer | DaveHeldItem::MoneyBag => "bag",
            DaveHeldItem::TreeFood => "bag",
        }
    }

    /// ref: the attach offset `AttachReanim` uses
    pub fn attach_offset(&self) -> (f32, f32) {
        match self {
            DaveHeldItem::Wallnut => (100.0, 393.0),
            DaveHeldItem::Hammer => (62.0, 445.0),
            DaveHeldItem::Fertilizer => (102.0, 412.0),
            DaveHeldItem::TreeFood => (102.0, 412.0),
            DaveHeldItem::MoneyBag => (90.0, 405.0),
        }
    }

    /// ref: the attach scale (2647-2648 / 2669-2670)
    pub fn attach_scale(&self) -> f32 {
        match self {
            DaveHeldItem::Wallnut => 1.2,
            DaveHeldItem::Hammer => 1.5,
            _ => 1.0,
        }
    }
}

/// What one talk line resolves to.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DaveLine {
    pub anim: DaveAnim,
    pub state: CrazyDaveState,
    pub foley: DaveFoley,
    /// the item Dave holds while saying it, if any
    pub held: Option<DaveHeldItem>,
    /// ref: `{HANDING}` — keep the hand pose up
    pub handing: bool,
}

/// ref: 2560-2576 — count the bytes outside `{...}` control words.
///
/// The C++ counts *bytes*, not characters, because that tracks CJK speaking
/// duration better; the port keeps that behaviour deliberately.
pub fn words_count(message: &str) -> i32 {
    let mut count = 0;
    let mut in_control = false;
    for byte in message.bytes() {
        if byte == b'{' {
            in_control = true;
        } else if byte == b'}' {
            in_control = false;
        } else if !in_control {
            count += 1;
        }
    }
    count
}

/// Resolve one talk line to its animation, state, foley and held item.
/// // ref: `CrazyDaveTalkMessage` (2536-2777)
pub fn resolve_line(message: &str) -> DaveLine {
    let handing = message.contains(CONTROL_HANDING);
    let no_sound = message.contains(CONTROL_NO_SOUND);
    let foley_for = |d: DaveFoley| if no_sound { DaveFoley::None } else { d };

    // ref: 2582-2603 -- handing wins over everything else
    if handing {
        return DaveLine {
            anim: ANIM_TALK_HANDING,
            state: CrazyDaveState::CrazyDaveHandingTalking,
            foley: foley_for(if message.contains(CONTROL_SHORT_SOUND) {
                DaveFoley::Short
            } else if message.contains(CONTROL_SCREAM) {
                DaveFoley::Scream
            } else {
                DaveFoley::Long
            }),
            held: None,
            handing,
        };
    }

    // ref: 2604-2614 -- the shake line
    if message.contains(CONTROL_SHAKE) {
        return DaveLine {
            anim: ANIM_CRAZY,
            state: CrazyDaveState::CrazyDaveTalking,
            foley: foley_for(DaveFoley::Crazy),
            held: None,
            handing,
        };
    }
    // ref: 2615-2625
    if message.contains(CONTROL_SCREAM) {
        return DaveLine {
            anim: ANIM_SMALLTALK,
            state: CrazyDaveState::CrazyDaveTalking,
            foley: foley_for(DaveFoley::Scream),
            held: None,
            handing,
        };
    }
    // ref: 2626-2636
    if message.contains(CONTROL_SCREAM2) {
        return DaveLine {
            anim: ANIM_MEDIUMTALK,
            state: CrazyDaveState::CrazyDaveTalking,
            foley: foley_for(DaveFoley::Scream2),
            held: None,
            handing,
        };
    }

    // ref: 2637-2737 -- the held-item lines all use the handing talk loop
    let held = if message.contains(CONTROL_SHOW_WALLNUT) {
        Some(DaveHeldItem::Wallnut)
    } else if message.contains(CONTROL_SHOW_HAMMER) {
        Some(DaveHeldItem::Hammer)
    } else if message.contains(CONTROL_SHOW_FERTILIZER) {
        Some(DaveHeldItem::Fertilizer)
    } else if message.contains(CONTROL_SHOW_TREE_FOOD) {
        Some(DaveHeldItem::TreeFood)
    } else if message.contains(CONTROL_SHOW_MONEYBAG) {
        Some(DaveHeldItem::MoneyBag)
    } else {
        None
    };
    if let Some(held) = held {
        let foley = match held {
            DaveHeldItem::Wallnut => DaveFoley::Scream2,
            DaveHeldItem::Hammer | DaveHeldItem::Fertilizer | DaveHeldItem::TreeFood => {
                DaveFoley::Long
            }
            DaveHeldItem::MoneyBag => DaveFoley::Long,
        };
        return DaveLine {
            anim: ANIM_TALK_HANDING,
            state: CrazyDaveState::CrazyDaveHandingTalking,
            foley: foley_for(foley),
            held: Some(held),
            handing: true,
        };
    }

    // ref: 2738-2773 -- the plain line, chosen by length
    let words = words_count(message);
    let (anim, foley) = if words < 23 {
        (ANIM_SMALLTALK, DaveFoley::Short)
    } else if words < 52 {
        (ANIM_MEDIUMTALK, DaveFoley::Long)
    } else {
        (ANIM_BLAHBLAH, DaveFoley::ExtraLong)
    };
    DaveLine {
        anim,
        state: CrazyDaveState::CrazyDaveTalking,
        foley: foley_for(foley),
        held: None,
        handing,
    }
}
// =====================================================================
// The controller
// =====================================================================

/// Crazy Dave's live state.
/// // ref: the `mCrazyDave*` fields on `LawnApp`
#[derive(Debug, Clone, PartialEq)]
pub struct CrazyDave {
    pub state: CrazyDaveState,
    /// ref: mCrazyDaveMessageIndex
    pub message_index: i32,
    /// ref: mCrazyDaveMessageText
    pub message_text: String,
    /// ref: mCrazyDaveBlinkCounter
    pub blink_counter: i32,
    /// ref: the blink instance is alive
    pub blink_alive: bool,
    /// the animation the reanimation should be playing
    pub anim: DaveAnim,
    /// ref: the `Dave_mouths` image override, if any
    pub mouth_override: Option<&'static str>,
    /// ref: the held item attached to `Dave_handinghand`
    pub held: Option<DaveHeldItem>,
    /// ref: mColorOverride (2468-2471) — Dave draws grey in a storm
    pub color_override: Option<[f32; 4]>,
    /// the pending foley for the caller to play
    pub pending_foley: DaveFoley,
}

impl Default for CrazyDave {
    fn default() -> Self {
        Self {
            state: CrazyDaveState::CrazyDaveOff,
            message_index: -1,
            message_text: String::new(),
            blink_counter: 0,
            blink_alive: false,
            anim: ANIM_IDLE,
            mouth_override: None,
            held: None,
            color_override: None,
            pending_foley: DaveFoley::None,
        }
    }
}

impl CrazyDave {
    /// ref: `CrazyDaveEnter` (2452-2472)
    pub fn enter(&mut self, stormy_night: bool, rand: &mut dyn FnMut(i32, i32) -> i32) {
        self.state = CrazyDaveState::CrazyDaveEntering;
        self.anim = ANIM_ENTER;
        self.message_index = -1;
        self.message_text.clear();
        self.blink_counter = rand(ENTER_BLINK_MIN, ENTER_BLINK_MAX);
        self.mouth_override = None;
        self.held = None;
        // ref: 2468-2471 -- the storm level greys Dave out
        self.color_override = if stormy_night {
            Some([64.0 / 255.0, 64.0 / 255.0, 64.0 / 255.0, 1.0])
        } else {
            None
        };
    }

    /// ref: `CrazyDaveDie` (2474-2489)
    pub fn die(&mut self) {
        self.state = CrazyDaveState::CrazyDaveOff;
        self.blink_alive = false;
        self.message_index = -1;
        self.message_text.clear();
        self.mouth_override = None;
        self.held = None;
        self.pending_foley = DaveFoley::None;
    }

    /// ref: `CrazyDaveLeave` (2491-2510)
    pub fn leave(&mut self) {
        if matches!(
            self.state,
            CrazyDaveState::CrazyDaveHandingTalking | CrazyDaveState::CrazyDaveHandingIdling
        ) {
            self.done_handing();
        }
        self.anim = ANIM_LEAVE;
        self.mouth_override = None;
        self.state = CrazyDaveState::CrazyDaveLeaving;
        self.message_index = -1;
        self.message_text.clear();
        self.pending_foley = DaveFoley::None;
    }

    /// ref: `CrazyDaveDoneHanding` (2519-2526) — drop whatever Dave holds.
    pub fn done_handing(&mut self) {
        self.held = None;
    }

    /// ref: `CrazyDaveTalkIndex` (2512-2517) — start a numbered line.
    pub fn talk_index(&mut self, index: i32, message: &str) {
        self.message_index = index;
        self.talk_message(message);
    }

    /// ref: `CrazyDaveTalkMessage` (2536-2777)
    pub fn talk_message(&mut self, message: &str) {
        let line = resolve_line(message);

        // ref: 2545-2548 -- dropping the hand pose when the new line is not a
        // handing line
        if matches!(
            self.state,
            CrazyDaveState::CrazyDaveHandingTalking | CrazyDaveState::CrazyDaveHandingIdling
        ) && !line.handing
        {
            self.done_handing();
        }

        // ref: 2578 -- the mouth override resets on every line
        self.mouth_override = None;

        // ref: 2580 -- a re-talk of a talking line without sound keeps the
        // animation it already had
        let no_sound = message.contains(CONTROL_NO_SOUND);
        if self.state != CrazyDaveState::CrazyDaveTalking || !no_sound {
            self.anim = line.anim;
            self.state = line.state;
            self.held = line.held;
            self.pending_foley = line.foley;
        }

        self.message_text = message.to_string();
    }

    /// ref: `CrazyDaveStopTalking` (2779-2807)
    pub fn stop_talking(&mut self, upsell_mode: bool) {
        let done_handing = !upsell_mode;
        if done_handing && self.state == CrazyDaveState::CrazyDaveHandingTalking {
            self.done_handing();
        }
        self.mouth_override = None;
        if self.state == CrazyDaveState::CrazyDaveHandingTalking && !done_handing {
            self.anim = ANIM_IDLE_HANDING;
            self.state = CrazyDaveState::CrazyDaveHandingIdling;
        } else if matches!(
            self.state,
            CrazyDaveState::CrazyDaveTalking | CrazyDaveState::CrazyDaveHandingTalking
        ) {
            self.anim = if self.state == CrazyDaveState::CrazyDaveHandingTalking {
                ANIM_IDLE_HANDING
            } else {
                ANIM_IDLE
            };
            self.state = if self.state == CrazyDaveState::CrazyDaveHandingTalking {
                CrazyDaveState::CrazyDaveHandingIdling
            } else {
                CrazyDaveState::CrazyDaveIdling
            };
        }
        self.message_index = -1;
        self.message_text.clear();
        self.pending_foley = DaveFoley::None;
    }

    /// ref: `UpdateCrazyDave` (2809-2883)
    ///
    /// `loop_count` is the reanimation's `mLoopCount`; `rand` supplies the
    /// blink interval.
    pub fn update(&mut self, loop_count: i32, rand: &mut dyn FnMut(i32, i32) -> i32) {
        if self.state == CrazyDaveState::CrazyDaveOff {
            return;
        }

        // ref: 2815-2834 -- the entry/talk/leave loops settle on idle
        if matches!(
            self.state,
            CrazyDaveState::CrazyDaveEntering | CrazyDaveState::CrazyDaveTalking
        ) && loop_count > 0
        {
            self.anim = ANIM_IDLE;
            self.state = CrazyDaveState::CrazyDaveIdling;
        } else if self.state == CrazyDaveState::CrazyDaveHandingTalking && loop_count > 0 {
            self.anim = ANIM_IDLE_HANDING;
            self.state = CrazyDaveState::CrazyDaveHandingIdling;
        } else if self.state == CrazyDaveState::CrazyDaveLeaving && loop_count > 0 {
            self.die();
            return;
        }

        // ref: 2836-2854 -- the mouth override the current line asks for
        if matches!(
            self.state,
            CrazyDaveState::CrazyDaveIdling | CrazyDaveState::CrazyDaveHandingIdling
        ) {
            self.mouth_override = mouth_override_for(&self.message_text);
        }

        // ref: 2856-2872 -- the blink cycle
        if matches!(
            self.state,
            CrazyDaveState::CrazyDaveIdling
                | CrazyDaveState::CrazyDaveTalking
                | CrazyDaveState::CrazyDaveHandingTalking
                | CrazyDaveState::CrazyDaveHandingIdling
        ) {
            self.blink_counter -= 1;
            if self.blink_counter <= 0 {
                self.blink_counter = rand(BLINK_MIN, BLINK_MAX);
                self.blink_alive = true;
            }
        }
    }

    /// ref: 2874-2880 — the blink finished; the eyes come back.
    pub fn blink_finished(&mut self) {
        if self.blink_alive {
            self.blink_alive = false;
        }
    }

    /// Whether Dave is on screen at all.
    pub fn is_on_screen(&self) -> bool {
        self.state != CrazyDaveState::CrazyDaveOff
    }
}

/// ref: 2838-2853 — which mouth image the line asks for.
pub fn mouth_override_for(message: &str) -> Option<&'static str> {
    if message.contains(CONTROL_MOUTH_BIG_SMILE) {
        Some(IMAGE_REANIM_CRAZYDAVE_MOUTH1)
    } else if message.contains(CONTROL_MOUTH_SMALL_SMILE) {
        Some(IMAGE_REANIM_CRAZYDAVE_MOUTH5)
    } else if message.contains(CONTROL_MOUTH_BIG_OH) {
        Some(IMAGE_REANIM_CRAZYDAVE_MOUTH4)
    } else if message.contains(CONTROL_MOUTH_SMALL_OH) {
        Some(IMAGE_REANIM_CRAZYDAVE_MOUTH6)
    } else {
        None
    }
}
// =====================================================================
// Drawing
// =====================================================================

/// Where the bubble and its text sit this frame.
/// // ref: 2891-2907
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BubbleLayout {
    pub image: &'static str,
    pub x: i32,
    pub y: i32,
    pub text_rect: (i32, i32, i32, i32),
}

/// Which context Dave is talking in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DaveContext {
    Board,
    Store,
    Upsell,
}

impl DaveContext {
    /// ref: 2893-2906 — the bubble art and its offset per context
    pub fn bubble(self) -> BubbleLayout {
        let (image, dx, dy) = match self {
            DaveContext::Board => (IMAGE_STORE_SPEECHBUBBLE2, 0, 0),
            DaveContext::Store => (
                IMAGE_STORE_SPEECHBUBBLE,
                STORE_BUBBLE_OFFSET.0,
                STORE_BUBBLE_OFFSET.1,
            ),
            DaveContext::Upsell => (
                IMAGE_STORE_SPEECHBUBBLE2,
                UPSELL_BUBBLE_OFFSET.0,
                UPSELL_BUBBLE_OFFSET.1,
            ),
        };
        let x = BUBBLE_X + dx;
        let y = BUBBLE_Y + dy;
        BubbleLayout {
            image,
            x,
            y,
            text_rect: (
                x + BUBBLE_TEXT_RECT.0,
                y + BUBBLE_TEXT_RECT.1,
                BUBBLE_TEXT_RECT.2,
                BUBBLE_TEXT_RECT.3,
            ),
        }
    }

    /// ref: 2918-2927 — the upsell bubble never shows "click to continue"
    pub fn allows_click_to_continue(self) -> bool {
        self != DaveContext::Upsell
    }
}

/// The text the bubble shows, with the drawing control words stripped.
/// // ref: 2909-2927
pub fn bubble_text(message: &str) -> (String, bool) {
    let mut text = message.to_string();
    let mut click_to_continue = true;
    if text.contains(CONTROL_SHAKE) {
        text = text.replace(CONTROL_SHAKE, "");
    }
    if text.contains(CONTROL_NO_CLICK) {
        text = text.replace(CONTROL_NO_CLICK, "");
        click_to_continue = false;
    }
    (text, click_to_continue)
}

/// Draw Dave and his bubble.
/// // ref: `DrawCrazyDave` (2885-2938)
///
/// `rand` supplies the shake jitter; `draw_reanim` paints Dave himself (the
/// app layer owns the reanimation).
pub fn draw_crazy_dave(
    canvas: &mut dyn Canvas,
    dave: &CrazyDave,
    context: DaveContext,
    rand: &mut dyn FnMut(i32) -> i32,
    strings: &dyn Fn(&str, &str) -> String,
) {
    draw_crazy_dave_at(canvas, dave, context, (0, 0), rand, strings);
}

/// Draw Dave and his bubble shifted by `offset`. The store applies the
/// C++'s `gCrazyDave.mTransX -= 42; mTransY += 68` transform to the whole
/// DrawCrazyDave call.
pub fn draw_crazy_dave_at(
    canvas: &mut dyn Canvas,
    dave: &CrazyDave,
    context: DaveContext,
    offset: (i32, i32),
    rand: &mut dyn FnMut(i32) -> i32,
    strings: &dyn Fn(&str, &str) -> String,
) {
    if !dave.is_on_screen() {
        return;
    }

    // ref: 2891 -- the bubble only exists while a line is up
    if !dave.message_text.is_empty() {
        let mut layout = context.bubble();
        layout.x += offset.0;
        layout.y += offset.1;
        layout.text_rect.0 += offset.0;
        layout.text_rect.1 += offset.1;
        canvas.draw_image(layout.image, layout.x, layout.y);

        let (text, mut click_to_continue) = bubble_text(&dave.message_text);
        let mut rect = layout.text_rect;
        if dave.message_text.contains(CONTROL_SHAKE) {
            // ref: 2914-2915 -- the shake jitters the text box by a pixel
            rect.0 += rand(2);
            rect.1 += rand(2);
        }
        if !context.allows_click_to_continue() {
            click_to_continue = false;
        }

        draw_wrapped_centered(canvas, &text, rect, FONT_BRIANNETOD16, 0xFF_00_00_00);

        if click_to_continue {
            // ref: 2933 -- the caption under the bubble
            let caption = strings("CLICK_TO_CONTINUE", "click to continue");
            canvas.set_font(Some(FONT_PICO129));
            let width = canvas.text_width(&caption);
            canvas.draw_text(
                &caption,
                layout.x + CLICK_TO_CONTINUE_OFFSET.0 - width / 2,
                layout.y + CLICK_TO_CONTINUE_OFFSET.1,
                0xFF_00_00_00,
            );
            canvas.set_font(None);
        }
    }
}

/// ref: `PvzpDrawStringWrapped` with `DS_ALIGN_CENTER_VERTICAL_MIDDLE`
fn draw_wrapped_centered(
    canvas: &mut dyn Canvas,
    text: &str,
    rect: (i32, i32, i32, i32),
    font: &str,
    color: u32,
) {
    canvas.set_font(Some(font));
    let lines = crate::award::wrap_text(canvas, text, rect.2);
    // ref: Graphics.cpp:1206 -- the box top plus `ascent - ascentPadding` is
    // the first baseline; `GetLineSpacing` is the gap to the next one
    let offset = canvas.wrapped_text_offset();
    let line_height = canvas.font_line_height();
    let total = lines.len() as i32 * line_height;
    let mut y = rect.1 + (rect.3 - total) / 2 + offset;
    for line in &lines {
        let width = canvas.text_width(line);
        canvas.draw_text(line, rect.0 + (rect.2 - width) / 2, y, color);
        y += line_height;
    }
    canvas.set_font(None);
}

/// ref: `GetCrazyDaveText` (2371-2379) — the localization key + the three
/// substitutions the C++ applies.
pub fn crazy_dave_text(
    index: i32,
    player_name: &str,
    money: &str,
    upgrade_cost: &str,
    strings: &dyn Fn(&str, &str) -> String,
) -> String {
    let key = format!("[CRAZY_DAVE_{index}]");
    let text = strings(&key, &key);
    text.replace("{PLAYER_NAME}", player_name)
        .replace("{MONEY}", money)
        .replace("{UPGRADE_COST}", upgrade_cost)
}

/// The images the Dave draw path needs.
pub fn scene_images() -> Vec<&'static str> {
    vec![
        IMAGE_STORE_SPEECHBUBBLE,
        IMAGE_STORE_SPEECHBUBBLE2,
        IMAGE_REANIM_CRAZYDAVE_MOUTH1,
        IMAGE_REANIM_CRAZYDAVE_MOUTH4,
        IMAGE_REANIM_CRAZYDAVE_MOUTH5,
        IMAGE_REANIM_CRAZYDAVE_MOUTH6,
    ]
}
#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Recorder {
        pub images: Vec<(String, i32, i32)>,
        pub texts: Vec<(String, i32, i32)>,
    }

    impl Canvas for Recorder {
        fn fill_rect(&mut self, _r: pvz_core::rect::Rect, _c: u32) {}
        fn draw_text(&mut self, t: &str, x: i32, y: i32, _c: u32) {
            self.texts.push((t.to_string(), x, y));
        }
        fn text_width(&self, t: &str) -> i32 {
            t.chars().count() as i32 * 6
        }
        fn draw_image(&mut self, img: &str, x: i32, y: i32) {
            self.images.push((img.to_string(), x, y));
        }
        fn set_font(&mut self, _f: Option<&str>) {}
    }

    fn fixed_rand(min: i32, _max: i32) -> i32 {
        min
    }

    fn pass(key: &str, default: &str) -> String {
        if default.is_empty() {
            key.to_string()
        } else {
            default.to_string()
        }
    }

    #[test]
    fn the_word_count_skips_control_words() {
        // ref: 2560-2576
        assert_eq!(words_count("hello"), 5);
        assert_eq!(words_count("{SHAKE}hello"), 5);
        assert_eq!(words_count("a{HANDING}b"), 2);
        assert_eq!(words_count(""), 0);
        assert_eq!(words_count("{A}{B}"), 0);
    }

    #[test]
    fn a_short_line_uses_smalltalk_and_the_short_foley() {
        // ref: 2740-2750
        let line = resolve_line("hi there");
        assert_eq!(line.anim, ANIM_SMALLTALK);
        assert_eq!(line.state, CrazyDaveState::CrazyDaveTalking);
        assert_eq!(line.foley, DaveFoley::Short);
        assert!(line.held.is_none());
    }

    #[test]
    fn the_line_length_buckets_switch_the_animation() {
        // ref: 2740-2772 -- <23 short, <52 medium, else long
        let medium = "x".repeat(30);
        assert_eq!(resolve_line(&medium).anim, ANIM_MEDIUMTALK);
        assert_eq!(resolve_line(&medium).foley, DaveFoley::Long);

        let long = "x".repeat(60);
        assert_eq!(resolve_line(&long).anim, ANIM_BLAHBLAH);
        assert_eq!(resolve_line(&long).foley, DaveFoley::ExtraLong);

        // 23 is the boundary: it moves to medium
        let boundary = "x".repeat(23);
        assert_eq!(resolve_line(&boundary).anim, ANIM_MEDIUMTALK);
    }

    #[test]
    fn the_shake_line_uses_the_crazy_animation() {
        // ref: 2604-2614
        let line = resolve_line("{SHAKE}boo");
        assert_eq!(line.anim, ANIM_CRAZY);
        assert_eq!(line.foley, DaveFoley::Crazy);
    }

    #[test]
    fn the_scream_words_pick_their_own_lines() {
        // ref: 2615-2636
        let scream = resolve_line("{SCREAM}ahh");
        assert_eq!(scream.anim, ANIM_SMALLTALK);
        assert_eq!(scream.foley, DaveFoley::Scream);

        let scream2 = resolve_line("{SCREAM2}ahh");
        assert_eq!(scream2.anim, ANIM_MEDIUMTALK);
        assert_eq!(scream2.foley, DaveFoley::Scream2);
    }

    #[test]
    fn a_handing_line_holds_the_pose() {
        // ref: 2582-2603
        let line = resolve_line("{HANDING}here you go");
        assert_eq!(line.anim, ANIM_TALK_HANDING);
        assert_eq!(line.state, CrazyDaveState::CrazyDaveHandingTalking);
        assert!(line.handing);
        assert_eq!(line.foley, DaveFoley::Long);
    }

    #[test]
    fn the_held_item_lines_attach_their_props() {
        // ref: 2637-2737
        let cases = [
            ("{SHOW_WALLNUT}", DaveHeldItem::Wallnut),
            ("{SHOW_HAMMER}", DaveHeldItem::Hammer),
            ("{SHOW_FERTILIZER}", DaveHeldItem::Fertilizer),
            ("{SHOW_TREE_FOOD}", DaveHeldItem::TreeFood),
            ("{SHOW_MONEYBAG}", DaveHeldItem::MoneyBag),
        ];
        for (message, item) in cases {
            let line = resolve_line(message);
            assert_eq!(line.held, Some(item), "{message}");
            assert_eq!(line.anim, ANIM_TALK_HANDING, "{message}");
            assert_eq!(line.state, CrazyDaveState::CrazyDaveHandingTalking);
        }
    }

    #[test]
    fn the_held_items_carry_their_attach_frames() {
        // ref: 2646 / 2668 / 2690 / 2709 / 2729
        assert_eq!(DaveHeldItem::Wallnut.attach_offset(), (100.0, 393.0));
        assert_eq!(DaveHeldItem::Hammer.attach_offset(), (62.0, 445.0));
        assert_eq!(DaveHeldItem::Fertilizer.attach_offset(), (102.0, 412.0));
        assert_eq!(DaveHeldItem::MoneyBag.attach_offset(), (90.0, 405.0));
        assert_eq!(DaveHeldItem::Wallnut.attach_scale(), 1.2);
        assert_eq!(DaveHeldItem::Hammer.attach_scale(), 1.5);
        assert_eq!(DaveHeldItem::Fertilizer.attach_scale(), 1.0);
    }

    #[test]
    fn a_no_sound_line_plays_no_foley() {
        // ref: 2550-2558
        let line = resolve_line("{NO_SOUND}quiet");
        assert_eq!(line.foley, DaveFoley::None);
    }

    #[test]
    fn entering_moves_dave_to_the_enter_animation() {
        // ref: 2452-2472
        let mut dave = CrazyDave::default();
        let mut rand = |min, max| fixed_rand(min, max);
        dave.enter(false, &mut rand);
        assert_eq!(dave.state, CrazyDaveState::CrazyDaveEntering);
        assert_eq!(dave.anim, ANIM_ENTER);
        assert_eq!(dave.blink_counter, ENTER_BLINK_MIN);
        assert!(dave.is_on_screen());
    }

    #[test]
    fn a_stormy_enter_greys_dave_out() {
        // ref: 2468-2471
        let mut dave = CrazyDave::default();
        let mut rand = |min, max| fixed_rand(min, max);
        dave.enter(true, &mut rand);
        assert!(dave.color_override.is_some());
        dave.enter(false, &mut rand);
        assert!(dave.color_override.is_none());
    }

    #[test]
    fn the_enter_loop_settles_into_the_idle() {
        // ref: 2815-2822
        let mut dave = CrazyDave::default();
        let mut rand = |min, max| fixed_rand(min, max);
        dave.enter(false, &mut rand);
        dave.update(0, &mut rand);
        assert_eq!(
            dave.state,
            CrazyDaveState::CrazyDaveEntering,
            "still entering"
        );
        dave.update(1, &mut rand);
        assert_eq!(dave.state, CrazyDaveState::CrazyDaveIdling);
        assert_eq!(dave.anim, ANIM_IDLE);
    }

    #[test]
    fn the_leave_loop_kills_dave_off() {
        // ref: 2831-2834
        let mut dave = CrazyDave::default();
        let mut rand = |min, max| fixed_rand(min, max);
        dave.enter(false, &mut rand);
        dave.update(1, &mut rand);
        dave.leave();
        assert_eq!(dave.state, CrazyDaveState::CrazyDaveLeaving);
        dave.update(0, &mut rand);
        assert_eq!(dave.state, CrazyDaveState::CrazyDaveLeaving);
        dave.update(1, &mut rand);
        assert_eq!(dave.state, CrazyDaveState::CrazyDaveOff);
    }

    #[test]
    fn talking_settles_back_to_idling() {
        // ref: 2815-2822
        let mut dave = CrazyDave::default();
        let mut rand = |min, max| fixed_rand(min, max);
        dave.enter(false, &mut rand);
        dave.update(1, &mut rand);
        dave.talk_message("hello");
        assert_eq!(dave.state, CrazyDaveState::CrazyDaveTalking);
        dave.update(1, &mut rand);
        assert_eq!(dave.state, CrazyDaveState::CrazyDaveIdling);
        assert_eq!(dave.anim, ANIM_IDLE);
    }

    #[test]
    fn stop_talking_clears_the_line() {
        // ref: 2779-2807
        let mut dave = CrazyDave::default();
        let mut rand = |min, max| fixed_rand(min, max);
        dave.enter(false, &mut rand);
        dave.update(1, &mut rand);
        dave.talk_index(42, "hello there");
        assert_eq!(dave.message_index, 42);
        dave.stop_talking(false);
        assert_eq!(dave.state, CrazyDaveState::CrazyDaveIdling);
        assert_eq!(dave.message_index, -1);
        assert!(dave.message_text.is_empty());
    }

    #[test]
    fn the_upsell_stop_keeps_the_hand_pose() {
        // ref: 2781-2797
        let mut dave = CrazyDave::default();
        let mut rand = |min, max| fixed_rand(min, max);
        dave.enter(false, &mut rand);
        dave.update(1, &mut rand);
        dave.talk_message("{HANDING}take this");
        dave.stop_talking(true);
        assert_eq!(dave.state, CrazyDaveState::CrazyDaveHandingIdling);
        assert_eq!(dave.anim, ANIM_IDLE_HANDING);
    }

    #[test]
    fn the_mouth_override_follows_the_line() {
        // ref: 2836-2854
        assert_eq!(
            mouth_override_for("{MOUTH_BIG_SMILE}"),
            Some(IMAGE_REANIM_CRAZYDAVE_MOUTH1)
        );
        assert_eq!(
            mouth_override_for("{MOUTH_SMALL_SMILE}"),
            Some(IMAGE_REANIM_CRAZYDAVE_MOUTH5)
        );
        assert_eq!(
            mouth_override_for("{MOUTH_BIG_OH}"),
            Some(IMAGE_REANIM_CRAZYDAVE_MOUTH4)
        );
        assert_eq!(
            mouth_override_for("{MOUTH_SMALL_OH}"),
            Some(IMAGE_REANIM_CRAZYDAVE_MOUTH6)
        );
        assert_eq!(mouth_override_for("plain"), None);
    }

    #[test]
    fn the_blink_counter_fires_and_resets() {
        // ref: 2856-2872
        let mut dave = CrazyDave::default();
        let mut rand = |min, max| fixed_rand(min, max);
        dave.enter(false, &mut rand);
        dave.update(1, &mut rand);
        // force the counter to one tick
        dave.blink_counter = 1;
        dave.update(0, &mut rand);
        assert!(dave.blink_alive);
        assert_eq!(dave.blink_counter, BLINK_MIN);
        dave.blink_finished();
        assert!(!dave.blink_alive);
    }

    #[test]
    fn the_bubble_moves_with_its_context() {
        // ref: 2893-2906
        let board = DaveContext::Board.bubble();
        assert_eq!(board.image, IMAGE_STORE_SPEECHBUBBLE2);
        assert_eq!((board.x, board.y), (BUBBLE_X, BUBBLE_Y));

        let store = DaveContext::Store.bubble();
        assert_eq!(store.image, IMAGE_STORE_SPEECHBUBBLE);
        assert_eq!(
            (store.x, store.y),
            (
                BUBBLE_X + STORE_BUBBLE_OFFSET.0,
                BUBBLE_Y + STORE_BUBBLE_OFFSET.1
            )
        );

        let upsell = DaveContext::Upsell.bubble();
        assert_eq!(
            (upsell.x, upsell.y),
            (
                BUBBLE_X + UPSELL_BUBBLE_OFFSET.0,
                BUBBLE_Y + UPSELL_BUBBLE_OFFSET.1
            )
        );
    }

    #[test]
    fn the_text_box_insets_into_the_bubble() {
        // ref: 2910
        let layout = DaveContext::Board.bubble();
        assert_eq!(layout.text_rect.0, layout.x + BUBBLE_TEXT_RECT.0);
        assert_eq!(layout.text_rect.1, layout.y + BUBBLE_TEXT_RECT.1);
        assert_eq!(layout.text_rect.2, 233);
        assert_eq!(layout.text_rect.3, 144);
    }

    #[test]
    fn the_control_words_are_stripped_from_the_bubble_text() {
        // ref: 2909-2927
        let (text, click) = bubble_text("{SHAKE}watch out");
        assert_eq!(text, "watch out");
        assert!(click);

        let (text, click) = bubble_text("{NO_CLICK}read this");
        assert_eq!(text, "read this");
        assert!(!click);

        let (text, click) = bubble_text("plain");
        assert_eq!(text, "plain");
        assert!(click);
    }

    #[test]
    fn the_upsell_bubble_never_offers_click_to_continue() {
        // ref: 2918-2922
        assert!(!DaveContext::Upsell.allows_click_to_continue());
        assert!(DaveContext::Board.allows_click_to_continue());
        assert!(DaveContext::Store.allows_click_to_continue());
    }

    #[test]
    fn the_draw_paints_the_bubble_and_the_caption() {
        // ref: 2885-2938
        let mut dave = CrazyDave::default();
        let mut rand = |min, max| fixed_rand(min, max);
        dave.enter(false, &mut rand);
        dave.update(1, &mut rand);
        dave.talk_message("hello there");

        let mut canvas = Recorder::default();
        let mut jitter = |_n: i32| 0;
        draw_crazy_dave(&mut canvas, &dave, DaveContext::Board, &mut jitter, &pass);
        assert!(canvas
            .images
            .iter()
            .any(|(i, x, y)| i == IMAGE_STORE_SPEECHBUBBLE2 && *x == BUBBLE_X && *y == BUBBLE_Y));
        assert!(canvas
            .texts
            .iter()
            .any(|(t, _, _)| t == "click to continue"));
        // the line wraps inside the 233 px box, so the words are separate runs
        assert!(canvas.texts.iter().any(|(t, _, _)| t == "hello there"));
    }

    #[test]
    fn an_off_screen_dave_draws_nothing() {
        let dave = CrazyDave::default();
        let mut canvas = Recorder::default();
        let mut jitter = |_n: i32| 0;
        draw_crazy_dave(&mut canvas, &dave, DaveContext::Board, &mut jitter, &pass);
        assert!(canvas.images.is_empty());
        assert!(canvas.texts.is_empty());
    }

    #[test]
    fn the_message_text_substitutes_its_three_placeholders() {
        // ref: 2371-2379
        let strings = |key: &str, _default: &str| {
            if key == "[CRAZY_DAVE_7]" {
                "Hi {PLAYER_NAME}, you have {MONEY} coins. Upgrade: {UPGRADE_COST}".to_string()
            } else {
                key.to_string()
            }
        };
        let text = crazy_dave_text(7, "Bob", "$100", "$5", &strings);
        assert_eq!(text, "Hi Bob, you have $100 coins. Upgrade: $5");
    }

    #[test]
    fn every_held_item_maps_to_its_reanimation() {
        use pvz_core::reanim_defs::ReanimationType::*;
        assert_eq!(DaveHeldItem::Wallnut.reanim(), ReanimWallnut);
        assert_eq!(DaveHeldItem::Hammer.reanim(), ReanimHammer);
        assert_eq!(DaveHeldItem::Fertilizer.reanim(), ReanimZengardenFertilizer);
        assert_eq!(DaveHeldItem::TreeFood.reanim(), ReanimTreeofwisdomTreefood);
    }

    #[test]
    fn the_handing_track_names_match_the_cpp() {
        // ref: 2522 / 2840 / 2864 / 2867
        assert_eq!(TRACK_DAVE_HANDINGHAND, "Dave_handinghand");
        assert_eq!(TRACK_DAVE_MOUTHS, "Dave_mouths");
        assert_eq!(ANIM_BLINK, "anim_blink");
        assert_eq!(TRACK_DAVE_EYE, "Dave_eye");
        assert_eq!(TRACK_DAVE_HEAD, "Dave_head");
        assert_eq!(BASE_POSE_HANDING, "anim_idle_handing");
    }
}
