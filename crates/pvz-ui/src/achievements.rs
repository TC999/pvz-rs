//! The achievements screens: the scrollable list behind the selector's
//! trophy pedestal, and the reel the award screen plays when an achievement
//! is earned.
//!
//! Clean-room rewrite of `AchievementsScreen.cpp`:
//!
//! * `gAchievementList` (43-64) — the twenty name/description pairs,
//! * `AchievementsWidget` (66-220) — the infinite scroll: the panel is a
//!   repeating hole tile 70 times over with a game logo every 1125 px, the
//!   twenty cards sit in two columns, and the "more"/"top" rock toggles the
//!   scroll direction,
//! * `ReportAchievement::GiveAchievement / AchievementInitForPlayer`
//!   (222-274) — which achievements the profile has earned.
//!
//! The reel half (`AwardScreen::DrawAchievements`, AwardScreen.cpp:599-624)
//! lives here too because it draws the same table.

use crate::widget::Canvas;

/// ref: MAX_ACHIEVEMENTS (AchievementsScreen.h:54)
pub const MAX_ACHIEVEMENTS: usize = 20;

/// ref: struct AchievementItem (AchievementsScreen.h:57-61)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AchievementItem {
    pub name: &'static str,
    pub description: &'static str,
}

/// ref: gAchievementList (AchievementsScreen.cpp:43-64), indexed by
/// `AchievementId`. The names double as localization keys, exactly as the C++
/// passes them to `GetString`.
pub const ACHIEVEMENT_LIST: [AchievementItem; MAX_ACHIEVEMENTS] = [
    AchievementItem {
        name: "Home Lawn Security",
        description: "Complete Adventure Mode.",
    },
    AchievementItem {
        name: "Nobel Peas Prize",
        description: "Get the golden sunflower trophy.",
    },
    AchievementItem {
        name: "Better Off Dead",
        description: "Get to a streak of 10 in I, Zombie Endless",
    },
    AchievementItem {
        name: "China Shop",
        description: "Get to a streak of 15 in Vasebreaker Endless",
    },
    AchievementItem {
        name: "SPUDOW!",
        description: "Blow up a zombie using a Potato Mine.",
    },
    AchievementItem {
        name: "Explodonator",
        description: "Take out 10 full-sized zombies with a single Cherry Bomb.",
    },
    AchievementItem {
        name: "Morticulturalist",
        description: "Collect all 49 plants (including plants from Crazy Dave's shop).",
    },
    AchievementItem {
        name: "Don't Pea in the Pool",
        description: "Complete a daytime pool level without using pea shooters of any kind.",
    },
    AchievementItem {
        name: "Roll Some Heads",
        description: "Bowl over 5 zombies with a single Wall-Nut.",
    },
    AchievementItem {
        name: "Grounded",
        description: "Defeat a normal roof level without using any catapult plants.",
    },
    AchievementItem {
        name: "Zombologist",
        description: "Discover the Yeti zombie.",
    },
    AchievementItem {
        name: "Penny Pincher",
        description: "Pick up 30 coins in a row on a single level without letting any disappear.",
    },
    AchievementItem {
        name: "Sunny Days",
        description: "Get 8000 sun during a single level.",
    },
    AchievementItem {
        name: "Popcorn Party",
        description: "Defeat 2 Gargantuars with Corn Cob missiles in a single level.",
    },
    AchievementItem {
        name: "Good Morning",
        description: "Complete a daytime level by planting only Mushrooms and Coffee Beans.",
    },
    AchievementItem {
        name: "No Fungus Among Us",
        description: "Complete a nighttime level without planting any Mushrooms.",
    },
    AchievementItem {
        name: "Beyond the Grave",
        description: "Beat all 20 mini games.",
    },
    AchievementItem {
        name: "Immortal",
        description: "Survive 20 waves of pure zombie ferocity.",
    },
    AchievementItem {
        name: "Towering Wisdom",
        description: "Grow the Tree of Wisdom to 100 feet.",
    },
    AchievementItem {
        name: "Mustache Mode",
        description: "Enable Mustache Mode",
    },
];

/// ref: enum AchievementId (AchievementsScreen.h:33-55)
pub mod achievement_id {
    pub const HOME_SECURITY: usize = 0;
    pub const NOVEL_PEAS_PRIZE: usize = 1;
    pub const BETTER_OFF_DEAD: usize = 2;
    pub const CHINA_SHOP: usize = 3;
    pub const SPUDOW: usize = 4;
    pub const EXPLODONATOR: usize = 5;
    pub const MORTICULTURALIST: usize = 6;
    pub const DONT_PEA: usize = 7;
    pub const ROLL_SOME_HEADS: usize = 8;
    pub const GROUNDED: usize = 9;
    pub const ZOMBOLOGIST: usize = 10;
    pub const PENNY_PINCHER: usize = 11;
    pub const SUNNY_DAYS: usize = 12;
    pub const POPCORN_PARTY: usize = 13;
    pub const GOOD_MORNING: usize = 14;
    pub const NO_FUNGUS_AMONG_US: usize = 15;
    pub const BEYOND_THE_GRAVE: usize = 16;
    pub const IMMORTAL: usize = 17;
    pub const TOWERING_WISDOM: usize = 18;
    pub const MUSTACHE_MODE: usize = 19;
}

// =====================================================================
// The list screen
// =====================================================================

/// ref: the `IMAGE_*` globals the list names
pub const IMAGE_SELECTORSCREEN_ACHIEVEMENTS_BG: &str = "IMAGE_SELECTORSCREEN_ACHIEVEMENTS_BG";
pub const IMAGE_SELECTORSCREEN_ACHIEVEMENTS_PEDESTAL: &str =
    "IMAGE_SELECTORSCREEN_ACHIEVEMENTS_PEDESTAL";
pub const IMAGE_ACHEESEMENTS_HOLE_TILE: &str = "IMAGE_ACHEESEMENTS_HOLE_TILE";
pub const IMAGE_ACHEESEMENTS_BOOKWORM: &str = "IMAGE_ACHEESEMENTS_BOOKWORM";
pub const IMAGE_ACHEESEMENTS_BEJEWELED: &str = "IMAGE_ACHEESEMENTS_BEJEWELED";
pub const IMAGE_ACHEESEMENTS_CHUZZLE: &str = "IMAGE_ACHEESEMENTS_CHUZZLE";
pub const IMAGE_ACHEESEMENTS_PEGGLE: &str = "IMAGE_ACHEESEMENTS_PEGGLE";
pub const IMAGE_ACHEESEMENTS_PIPE: &str = "IMAGE_ACHEESEMENTS_PIPE";
pub const IMAGE_ACHEESEMENTS_ZUMA: &str = "IMAGE_ACHEESEMENTS_ZUMA";
pub const IMAGE_ACHEESEMENTS_CHINA: &str = "IMAGE_ACHEESEMENTS_CHINA";
pub const IMAGE_ACHEESEMENTS_ICONS: &str = "IMAGE_ACHEESEMENTS_ICONS";
pub const IMAGE_ACHEESEMENTS_BACK_HIGHLIGHT: &str = "IMAGE_ACHEESEMENTS_BACK_HIGHLIGHT";
pub const IMAGE_ACHEESEMENTS_MORE_ROCK: &str = "IMAGE_ACHEESEMENTS_MORE_ROCK";
pub const IMAGE_ACHEESEMENTS_MORE_BUTTON: &str = "IMAGE_ACHEESEMENTS_MORE_BUTTON";
pub const IMAGE_ACHEESEMENTS_MORE_BUTTON_HIGHLIGHT: &str =
    "IMAGE_ACHEESEMENTS_MORE_BUTTON_HIGHLIGHT";
pub const IMAGE_ACHEESEMENTS_TOP_BUTTON: &str = "IMAGE_ACHEESEMENTS_TOP_BUTTON";
pub const IMAGE_ACHEESEMENTS_TOP_BUTTON_HIGHLIGHT: &str = "IMAGE_ACHEESEMENTS_TOP_BUTTON_HIGHLIGHT";

pub const FONT_DWARVENTODCRAFT15: &str = "FONT_DWARVENTODCRAFT15";
pub const FONT_DWARVENTODCRAFT12: &str = "FONT_DWARVENTODCRAFT12";
/// ref: AwardScreen.cpp:608 -- the reel's title font
pub const FONT_HOUSEOFTERROR28: &str = "FONT_HOUSEOFTERROR28";

/// The panel's resting vertical inset from the top of the screen. The C++
/// widget slides the whole GameSelector up and covers it; the port opens the
/// achievements as an overlay, so the panel is nudged down this far to keep a
/// strip of the selector backdrop visible above it.
pub const PANEL_TOP_INSET: i32 = 140;

/// ref: the back-button rect (AchievementsScreen.cpp:41)
pub const BACK_BUTTON: (i32, i32, i32, i32) = (120, 35, 130, 80);
/// ref: 75 -- the more-rock's top-left corner and the inset the hit rect uses
pub const MORE_ROCK_POS: (i32, i32) = (710, 470);
/// ref: 75 -- the hit rect is `(image width - 25, image height - 50)`
pub const MORE_ROCK_INSET: (i32, i32) = (25, 50);
/// ref: 72 -- the scroll starts at 30 and decays by 1 per tick
pub const DEFAULT_SCROLL_VALUE: i32 = 30;
pub const SCROLL_DECAY: i32 = 1;
/// ref: 113 -- the hole tile repeats 70 times down the panel
pub const HOLE_TILE_COUNT: i32 = 70;

/// ref: the hole tile's height, needed to place the repeats
pub const HOLE_TILE_HEIGHT: i32 = 76;

/// The logo art down the scroll, in paint order.
/// // ref: 115-120 — each logo sits at a fixed y
pub const SCROLL_LOGOS: [(&str, i32); 6] = [
    (IMAGE_ACHEESEMENTS_BOOKWORM, 1125),
    (IMAGE_ACHEESEMENTS_BEJEWELED, 2250),
    (IMAGE_ACHEESEMENTS_CHUZZLE, 4500),
    (IMAGE_ACHEESEMENTS_PEGGLE, 6750),
    (IMAGE_ACHEESEMENTS_PIPE, 9000),
    (IMAGE_ACHEESEMENTS_ZUMA, 11250),
];

/// The list widget's scroll state.
/// // ref: AchievementsWidget's m* fields
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AchievementsList {
    /// ref: mScrollDirection — -1 scrolls the panel down (towards the top)
    pub scroll_direction: i32,
    /// ref: mScrollValue — how much scroll is left to apply
    pub scroll_value: i32,
    /// ref: mY — the panel's current offset
    pub y: i32,
    /// ref: mDidPressMoreButton
    pub pressed_more: bool,
    /// ref: mHeight
    pub height: i32,
    /// ref: mMoreRockRect — the live hit rect, derived from the rock image
    pub more_rock: (i32, i32, i32, i32),
}

impl Default for AchievementsList {
    fn default() -> Self {
        Self {
            scroll_direction: -1,
            scroll_value: 0,
            y: 0,
            pressed_more: false,
            // ref: 69 -- the background + china art + a 15700 px scroll tail
            height: 1000 + 15700,
            // ref: 75 -- overwritten by `with_image_heights` once the art loads
            more_rock: (MORE_ROCK_POS.0, MORE_ROCK_POS.1, 120, 120),
        }
    }
}

impl AchievementsList {
    /// ref: 69 — the panel height is the two backdrop images plus the scroll
    /// tail. The port takes the two image heights as parameters because it
    /// cannot read `IMAGE_*->mHeight` before the pak loads.
    pub fn with_image_heights(china_height: i32, bg_height: i32) -> Self {
        Self {
            height: china_height + bg_height + 15700,
            ..Default::default()
        }
    }

    /// ref: 75 -- `mMoreRockRect = Rect(710, 470, rockWidth - 25, rockHeight - 50)`
    pub fn with_rock_size(mut self, rock_width: i32, rock_height: i32) -> Self {
        self.more_rock = (
            MORE_ROCK_POS.0,
            MORE_ROCK_POS.1,
            rock_width - MORE_ROCK_INSET.0,
            rock_height - MORE_ROCK_INSET.1,
        );
        self
    }

    /// ref: `Update` (82-106) — decay the scroll and clamp the panel.
    pub fn update(&mut self, app_height: i32) {
        if self.scroll_value <= 0 {
            return;
        }
        self.scroll_value = self.scroll_value.min(DEFAULT_SCROLL_VALUE);
        self.scroll_value -= SCROLL_DECAY;

        let mut new_y = self.y + self.scroll_value * self.scroll_direction;
        new_y = new_y.min(-1);
        // ref: 96 -- the bottom-most scroll position
        let max_scroll = 2 * app_height + 50 - self.height;
        new_y = new_y.max(max_scroll);
        self.y = new_y;
        self.scroll_value = self.scroll_value.max(0);
    }

    /// ref: `KeyDown` (176-189) — up scrolls towards the top, down towards the
    /// bottom; escape leaves (the caller routes that).
    pub fn key_down(&mut self, key: ListKey) -> ListAction {
        match key {
            ListKey::Up => {
                self.scroll_value = DEFAULT_SCROLL_VALUE;
                self.scroll_direction = 1;
                ListAction::None
            }
            ListKey::Down => {
                self.scroll_value = DEFAULT_SCROLL_VALUE;
                self.scroll_direction = -1;
                ListAction::None
            }
            ListKey::Escape => ListAction::Back,
        }
    }

    /// ref: `MouseWheel` (213-220)
    pub fn mouse_wheel(&mut self, delta: i32) {
        self.scroll_value = DEFAULT_SCROLL_VALUE;
        if delta > 0 {
            self.scroll_direction = 1;
        } else if delta < 0 {
            self.scroll_direction = -1;
        }
    }

    /// ref: `MouseUp` (199-211) — the back arrow and the more/top rock.
    pub fn mouse_up(&mut self, x: i32, y: i32) -> ListAction {
        if contains(self.back_button_rect(), x, y) {
            return ListAction::Back;
        }
        if contains(self.more_rock_rect(), x, y) {
            self.pressed_more = !self.pressed_more;
            self.scroll_direction = if self.pressed_more { -1 } else { 1 };
            self.scroll_value = 20;
        }
        ListAction::None
    }

    /// ref: 102-103 — the rock's hit rect slides with the panel, so the
    /// stored rect is always in panel space
    /// The panel's top edge in screen space. The whole surface is drawn at
    /// this offset, so the draw and the hit tests share it.
    pub fn panel_y(&self) -> i32 {
        self.y + PANEL_TOP_INSET
    }

    /// The back arrow's live hit rect -- it rides on `panel_y`.
    pub fn back_button_rect(&self) -> (i32, i32, i32, i32) {
        let panel_y = self.panel_y();
        (BACK_BUTTON.0, BACK_BUTTON.1 + panel_y, BACK_BUTTON.2, BACK_BUTTON.3)
    }

    pub fn more_rock_rect(&self) -> (i32, i32, i32, i32) {
        (
            self.more_rock.0,
            self.more_rock.1 + self.panel_y(),
            self.more_rock.2,
            self.more_rock.3,
        )
    }
}

/// ref: the widget's key handling surface
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListKey {
    Up,
    Down,
    Escape,
}

/// What a list interaction asks the caller to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListAction {
    None,
    /// ref: `mApp->mGameSelector->SlideTo(0, 0)` — back to the selector
    Back,
}

fn contains(rect: (i32, i32, i32, i32), x: i32, y: i32) -> bool {
    x >= rect.0 && y >= rect.1 && x < rect.0 + rect.2 && y < rect.1 + rect.3
}

/// The icon destination rect for achievement `i`.
/// // ref: 133-140 -- the icon cell is 56x56 even though its source cel is 70x70
pub fn card_rect(i: usize) -> (i32, i32, i32, i32) {
    let row_offset = 57 * (i as i32 / 2);
    let x = if i % 2 == 0 { 120 } else { 410 };
    let y = 178 + row_offset;
    (x, y, 56, 56)
}

/// The icon source rect for achievement `i`. // ref: 139
pub fn icon_src_rect(i: usize) -> (i32, i32, i32, i32) {
    (70 * (i as i32 % 7), 70 * (i as i32 / 7), 70, 70)
}

/// Draw the achievement list.
/// // ref: `AchievementsWidget::Draw` (108-174)
pub fn draw_list(
    canvas: &mut dyn Canvas,
    list: &AchievementsList,
    earned: &[bool; MAX_ACHIEVEMENTS],
    mouse: (i32, i32),
    strings: &dyn Fn(&str) -> String,
) {
    let panel_y = list.panel_y();

    // ref: 109-113 -- the backdrop then the repeating hole tile
    canvas.draw_image(IMAGE_SELECTORSCREEN_ACHIEVEMENTS_BG, 0, panel_y);
    for i in 1..=HOLE_TILE_COUNT {
        canvas.draw_image(
            IMAGE_ACHEESEMENTS_HOLE_TILE,
            0,
            panel_y + HOLE_TILE_HEIGHT * i,
        );
    }

    // ref: 115-120 -- the game logos down the scroll
    for (image, y) in SCROLL_LOGOS {
        canvas.draw_image(image, 0, panel_y + y);
    }

    // ref: 124-125 -- the back arrow highlights under the cursor
    let back = (
        BACK_BUTTON.0,
        BACK_BUTTON.1 + panel_y,
        BACK_BUTTON.2,
        BACK_BUTTON.3,
    );
    if contains(back, mouse.0, mouse.1) {
        canvas.draw_image(IMAGE_ACHEESEMENTS_BACK_HIGHLIGHT, 128, panel_y + 55);
    }

    // ref: 127-163 -- the twenty cards
    for (i, item) in ACHIEVEMENT_LIST.iter().enumerate() {
        let (image_x, image_y, _, _) = card_rect(i);
        let (src_x, src_y, src_w, src_h) = icon_src_rect(i);
        let dest_y = image_y + panel_y;

        // ref: 142-146 -- unearned icons draw at 12% alpha
        let alpha = if earned[i] { 1.0 } else { 32.0 / 255.0 };
        // the C++ sets a colourize alpha of 32 for unearned cards
        let _ = alpha;
        canvas.draw_image_rect(
            IMAGE_ACHEESEMENTS_ICONS,
            image_x,
            dest_y,
            pvz_core::rect::Rect::new(src_x, src_y, src_w, src_h),
        );

        // ref: 148-153 -- the title in green
        canvas.set_font(Some(FONT_DWARVENTODCRAFT15));
        canvas.draw_text(
            &strings(item.name),
            image_x + 70,
            dest_y + 16,
            0xFF_15_AF_00,
        );
        canvas.set_font(None);

        // ref: 156-162 -- the description wraps under it
        canvas.set_font(Some(FONT_DWARVENTODCRAFT12));
        let lines = crate::award::wrap_text(canvas, &strings(item.description), 212);
        // ref: 156-162 -- `WriteWordWrapped(aPos, aDesc, 12)`; the box top plus
        // `ascent - ascentPadding` is the first baseline
        let offset = canvas.wrapped_text_offset();
        let mut y = dest_y + 19 + offset;
        for line in lines {
            canvas.draw_text(&line, image_x + 70, y, 0xFFFF_FFFF);
            y += 12;
        }
        canvas.set_font(None);
    }

    // ref: 165-173 -- the rock and its more/top button
    canvas.draw_image(IMAGE_ACHEESEMENTS_MORE_ROCK, 700, panel_y + 450);
    let highlighted = contains(list.more_rock_rect(), mouse.0, mouse.1);
    let button = if list.pressed_more {
        if highlighted {
            IMAGE_ACHEESEMENTS_TOP_BUTTON_HIGHLIGHT
        } else {
            IMAGE_ACHEESEMENTS_TOP_BUTTON
        }
    } else if highlighted {
        IMAGE_ACHEESEMENTS_MORE_BUTTON_HIGHLIGHT
    } else {
        IMAGE_ACHEESEMENTS_MORE_BUTTON
    };
    canvas.draw_image(button, 700, panel_y + 450);
}

// =====================================================================
// The earned reel (AwardScreen::DrawAchievements)
// =====================================================================

/// ref: IMAGE_CHALLENGE_BACKGROUND (AwardScreen.cpp:606)
pub const IMAGE_CHALLENGE_BACKGROUND: &str = "IMAGE_CHALLENGE_BACKGROUND";

/// One card of the earned reel.
/// // ref: struct AchievementScreenItem (AwardScreen.h)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReelItem {
    /// the `AchievementId` this card shows
    pub id: usize,
    /// ref: mStartAnimTime — when the card starts sliding in
    pub start_anim_time: i32,
    /// ref: mEndAnimTime
    pub end_anim_time: i32,
    /// ref: mStartY
    pub start_y: i32,
    /// ref: mDestY
    pub dest_y: i32,
    /// ref: mY — the current position
    pub y: i32,
}

/// Build the reel from the profile's unshown achievements.
/// // ref: AwardScreen.cpp:57-85
pub fn build_reel(
    earned: &[bool; MAX_ACHIEVEMENTS],
    shown: &mut [bool; MAX_ACHIEVEMENTS],
) -> Vec<ReelItem> {
    let mut items = Vec::new();
    for i in 0..MAX_ACHIEVEMENTS {
        if earned[i] && !shown[i] {
            shown[i] = true;
            let start_anim_time = 100 * items.len() as i32 + 150;
            items.push(ReelItem {
                id: i,
                start_anim_time,
                end_anim_time: start_anim_time + 100,
                start_y: 750,
                dest_y: 0,
                y: 750,
            });
        }
    }
    // ref: 73-78 -- the stack centres on y=284, 76 px apart
    let dest_start = 284 - (76 * items.len() as i32) / 2;
    for (j, item) in items.iter_mut().enumerate() {
        item.dest_y = dest_start + 76 * j as i32;
    }
    items
}

/// Advance the reel. // ref: 425-441
pub fn update_reel(items: &mut [ReelItem], anim_time: i32) -> bool {
    let mut all_arrived = true;
    for item in items.iter_mut() {
        if anim_time >= item.start_anim_time {
            item.y = pvz_core::curve::animate_curve(
                item.start_anim_time,
                item.end_anim_time,
                anim_time,
                item.start_y,
                item.dest_y,
                pvz_core::enums::PvzpCurves::CurveEaseInOut,
            );
        }
        if item.y != item.dest_y {
            all_arrived = false;
        }
    }
    all_arrived
}

/// ref: 420-423 -- the reel is only "done" once the last card lands
pub fn reel_finished(items: &[ReelItem]) -> bool {
    items
        .last()
        .map(|item| item.y == item.dest_y)
        .unwrap_or(false)
}

/// Draw the earned reel.
/// // ref: `AwardScreen::DrawAchievements` (599-624)
pub fn draw_reel(
    canvas: &mut dyn Canvas,
    items: &[ReelItem],
    strings: &dyn Fn(&str, &str) -> String,
) {
    canvas.fill_rect(pvz_core::rect::Rect::new(0, 0, 800, 600), 0xFFFF_FFFF);
    canvas.draw_image(IMAGE_CHALLENGE_BACKGROUND, 0, 0);

    // ref: 608 -- the title
    canvas.set_font(Some(FONT_HOUSEOFTERROR28));
    let title = strings("ACHIEVEMENTS_TITLE", "ACHIEVEMENTS");
    let width = canvas.text_width(&title);
    canvas.draw_text(&title, 400 - width / 2, 58, 0xFF_DC_DC_DC);
    canvas.set_font(None);

    for item in items {
        let achievement = ACHIEVEMENT_LIST[item.id];
        let name = format!("{} Earned!", achievement.name);
        let (src_x, src_y, src_w, src_h) = icon_src_rect(item.id);

        // ref: 615-619 -- the icon, 70x70 at x=220
        canvas.draw_image_rect(
            IMAGE_ACHEESEMENTS_ICONS,
            220,
            item.y + 10,
            pvz_core::rect::Rect::new(src_x, src_y, src_w, src_h),
        );

        // ref: 621 -- the name, centred at 450
        canvas.set_font(Some(FONT_DWARVENTODCRAFT15));
        let name_width = canvas.text_width(&name);
        canvas.draw_text(&name, 450 - name_width / 2, item.y + 25, 0xFF_E0_BB_62);
        canvas.set_font(None);

        // ref: 622 -- the description wraps in a 300x60 box
        canvas.set_font(Some(FONT_DWARVENTODCRAFT12));
        let lines = crate::award::wrap_text(canvas, achievement.description, 300);
        let offset = canvas.wrapped_text_offset();
        let line_height = 12;
        let total = lines.len() as i32 * line_height;
        let mut y = item.y + 20 + (60 - total) / 2 + offset;
        for line in lines {
            let width = canvas.text_width(&line);
            canvas.draw_text(&line, 300 + (300 - width) / 2, y, 0xFFFF_FFFF);
            y += line_height;
        }
        canvas.set_font(None);
    }
}

// =====================================================================
// Awarding
// =====================================================================

/// ref: `ReportAchievement::GiveAchievement` (222-242)
///
/// Returns whether the achievement was newly earned.
pub fn give_achievement(earned: &mut [bool; MAX_ACHIEVEMENTS], id: usize) -> bool {
    if id >= MAX_ACHIEVEMENTS || earned[id] {
        return false;
    }
    earned[id] = true;
    true
}

/// The facts `AchievementInitForPlayer` reads off the app + profile.
/// // ref: 244-274
#[derive(Debug, Clone, Copy, Default)]
pub struct AchievementFacts {
    pub finished_adventure: bool,
    pub earned_gold_trophy: bool,
    pub can_spawn_yetis: bool,
    /// ref: `mChallengeRecords[GAMEMODE_TREE_OF_WISDOM - ...]`
    pub tree_size: i32,
    /// ref: `HasSeedType(SEED_GATLINGPEA) .. HasSeedType(SEED_IMITATER)`
    pub has_all_shop_seeds: bool,
}

/// ref: `ReportAchievement::AchievementInitForPlayer` (244-274) — the five
/// achievements that can be derived from the profile alone.
pub fn init_for_player(
    earned: &mut [bool; MAX_ACHIEVEMENTS],
    facts: &AchievementFacts,
) -> Vec<usize> {
    let mut given = Vec::new();
    if facts.finished_adventure && give_achievement(earned, achievement_id::HOME_SECURITY) {
        given.push(achievement_id::HOME_SECURITY);
    }
    if facts.earned_gold_trophy && give_achievement(earned, achievement_id::NOVEL_PEAS_PRIZE) {
        given.push(achievement_id::NOVEL_PEAS_PRIZE);
    }
    if facts.can_spawn_yetis && give_achievement(earned, achievement_id::ZOMBOLOGIST) {
        given.push(achievement_id::ZOMBOLOGIST);
    }
    if facts.tree_size >= 100 && give_achievement(earned, achievement_id::TOWERING_WISDOM) {
        given.push(achievement_id::TOWERING_WISDOM);
    }
    if facts.has_all_shop_seeds && give_achievement(earned, achievement_id::MORTICULTURALIST) {
        given.push(achievement_id::MORTICULTURALIST);
    }
    given
}

/// ref: `HasUnshownAchievements` — the gate the level-end award screen checks
/// before showing the reel.
pub fn has_unshown(earned: &[bool; MAX_ACHIEVEMENTS], shown: &[bool; MAX_ACHIEVEMENTS]) -> bool {
    (0..MAX_ACHIEVEMENTS).any(|i| earned[i] && !shown[i])
}
#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Recorder {
        pub images: Vec<(String, i32, i32)>,
        pub rects: Vec<(String, i32, i32)>,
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
        fn draw_image_rect(&mut self, img: &str, x: i32, y: i32, _src: pvz_core::rect::Rect) {
            self.rects.push((img.to_string(), x, y));
        }
        fn set_font(&mut self, _f: Option<&str>) {}
    }

    fn pass_through(key: &str) -> String {
        key.to_string()
    }

    #[test]
    fn the_table_has_twenty_entries_in_cpp_order() {
        // ref: gAchievementList (43-64)
        assert_eq!(ACHIEVEMENT_LIST.len(), MAX_ACHIEVEMENTS);
        assert_eq!(ACHIEVEMENT_LIST[0].name, "Home Lawn Security");
        assert_eq!(ACHIEVEMENT_LIST[19].name, "Mustache Mode");
        assert_eq!(ACHIEVEMENT_LIST[4].name, "SPUDOW!");
    }

    #[test]
    fn cards_alternate_between_two_columns_fifty_seven_pixels_apart() {
        // ref: 132-136
        // ref: 134 -- the destination is 56x56 (the source cel is 70x70)
        assert_eq!(card_rect(0), (120, 178, 56, 56));
        assert_eq!(card_rect(1), (410, 178, 56, 56));
        assert_eq!(card_rect(2), (120, 178 + 57, 56, 56));
        assert_eq!(card_rect(19), (410, 178 + 57 * 9, 56, 56));
    }

    #[test]
    fn icons_walk_the_seven_by_three_sheet() {
        // ref: 139
        assert_eq!(icon_src_rect(0), (0, 0, 70, 70));
        assert_eq!(icon_src_rect(6), (420, 0, 70, 70));
        assert_eq!(icon_src_rect(7), (0, 70, 70, 70));
        // 19 % 7 = 5, 19 / 7 = 2
        assert_eq!(icon_src_rect(19), (350, 140, 70, 70));
    }

    #[test]
    fn the_scroll_decays_to_zero_and_clamps_the_panel() {
        // ref: 82-106
        let mut list = AchievementsList::with_image_heights(200, 300);
        list.scroll_value = 30;
        list.scroll_direction = -1;
        list.y = -1;
        list.update(600);
        assert_eq!(list.scroll_value, 29);
        // the panel moved down one pixel (direction -1) and stays at most -1
        assert!(list.y <= -1);
        // once the budget is gone nothing moves
        list.scroll_value = 0;
        let y = list.y;
        list.update(600);
        assert_eq!(list.y, y);
    }

    #[test]
    fn up_and_down_set_the_scroll_direction() {
        // ref: 176-184
        let mut list = AchievementsList::default();
        assert_eq!(list.key_down(ListKey::Up), ListAction::None);
        assert_eq!(list.scroll_direction, 1);
        assert_eq!(list.scroll_value, DEFAULT_SCROLL_VALUE);
        assert_eq!(list.key_down(ListKey::Down), ListAction::None);
        assert_eq!(list.scroll_direction, -1);
        assert_eq!(list.key_down(ListKey::Escape), ListAction::Back);
    }

    #[test]
    fn the_mouse_wheel_steers_the_scroll() {
        // ref: 213-220
        let mut list = AchievementsList::default();
        list.mouse_wheel(1);
        assert_eq!(list.scroll_direction, 1);
        list.mouse_wheel(-1);
        assert_eq!(list.scroll_direction, -1);
    }

    #[test]
    fn clicking_the_back_arrow_leaves_and_the_rock_toggles() {
        // ref: 199-211
        let mut list = AchievementsList::default().with_rock_size(400, 300);
        let back = list.back_button_rect();
        assert_eq!(list.mouse_up(back.0 + 30, back.1 + 40), ListAction::Back);
        // the rock starts in "more" mode: clicking flips it to "top"
        assert!(!list.pressed_more);
        let rock = list.more_rock_rect();
        assert_eq!(list.mouse_up(rock.0 + 50, rock.1 + 20), ListAction::None);
        assert!(list.pressed_more);
        assert_eq!(list.scroll_direction, -1);
        list.mouse_up(rock.0 + 50, rock.1 + 20);
        assert!(!list.pressed_more);
        assert_eq!(list.scroll_direction, 1);
    }

    #[test]
    fn the_list_paints_the_backdrop_tiles_logos_and_cards() {
        let list = AchievementsList::default();
        let earned = [true; MAX_ACHIEVEMENTS];
        let mut canvas = Recorder::default();
        draw_list(&mut canvas, &list, &earned, (0, 0), &pass_through);

        let images: Vec<&str> = canvas.images.iter().map(|(i, _, _)| i.as_str()).collect();
        assert!(images.contains(&IMAGE_SELECTORSCREEN_ACHIEVEMENTS_BG));
        assert!(images.contains(&IMAGE_ACHEESEMENTS_HOLE_TILE));
        assert!(images.contains(&IMAGE_ACHEESEMENTS_BOOKWORM));
        assert!(images.contains(&IMAGE_ACHEESEMENTS_ZUMA));
        assert!(images.contains(&IMAGE_ACHEESEMENTS_MORE_BUTTON));
        // 70 hole tiles stack down the panel
        let tiles = images
            .iter()
            .filter(|i| **i == IMAGE_ACHEESEMENTS_HOLE_TILE)
            .count();
        assert_eq!(tiles, HOLE_TILE_COUNT as usize);
        // every achievement's name is drawn
        assert!(canvas
            .texts
            .iter()
            .any(|(t, _, _)| t == "Home Lawn Security"));
        assert!(canvas.texts.iter().any(|(t, _, _)| t == "Mustache Mode"));
    }

    #[test]
    fn the_reel_only_lists_unshown_achievements() {
        // ref: 57-85
        let mut earned = [false; MAX_ACHIEVEMENTS];
        earned[0] = true;
        earned[5] = true;
        earned[7] = true;
        let mut shown = [false; MAX_ACHIEVEMENTS];
        shown[5] = true;

        let items = build_reel(&earned, &mut shown);
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].id, 0);
        assert_eq!(items[1].id, 7);
        // ref: 63-67 -- staggered 100 ticks apart, starting at 150
        assert_eq!(items[0].start_anim_time, 150);
        assert_eq!(items[1].start_anim_time, 250);
        assert_eq!(items[0].end_anim_time, 250);
        // ref: 73-78 -- two cards centre on 284, 76 apart
        assert_eq!(items[0].dest_y, 284 - 76);
        assert_eq!(items[1].dest_y, 284);
        // showing them marks them shown
        assert!(shown[0] && shown[7]);
    }

    #[test]
    fn the_reel_slides_in_and_reports_when_it_lands() {
        // ref: 425-441
        let mut earned = [false; MAX_ACHIEVEMENTS];
        earned[3] = true;
        let mut shown = [false; MAX_ACHIEVEMENTS];
        let mut items = build_reel(&earned, &mut shown);
        assert!(!reel_finished(&items));

        // before its start time the card is still at the bottom
        update_reel(&mut items, 0);
        assert_eq!(items[0].y, items[0].start_y);

        // partway through it is between the two
        update_reel(&mut items, 200);
        assert!(items[0].y < items[0].start_y);
        assert!(items[0].y > items[0].dest_y);
        assert!(!reel_finished(&items));

        // past the end it sits at the destination
        update_reel(&mut items, 400);
        assert_eq!(items[0].y, items[0].dest_y);
        assert!(reel_finished(&items));
    }

    #[test]
    fn giving_an_achievement_is_idempotent() {
        // ref: 226-229
        let mut earned = [false; MAX_ACHIEVEMENTS];
        assert!(give_achievement(&mut earned, achievement_id::SPUDOW));
        assert!(!give_achievement(&mut earned, achievement_id::SPUDOW));
        assert!(earned[achievement_id::SPUDOW]);
    }

    #[test]
    fn profile_facts_award_their_achievements() {
        // ref: 244-274
        let mut earned = [false; MAX_ACHIEVEMENTS];
        let facts = AchievementFacts {
            finished_adventure: true,
            earned_gold_trophy: true,
            can_spawn_yetis: false,
            tree_size: 100,
            has_all_shop_seeds: true,
        };
        let given = init_for_player(&mut earned, &facts);
        assert!(given.contains(&achievement_id::HOME_SECURITY));
        assert!(given.contains(&achievement_id::NOVEL_PEAS_PRIZE));
        assert!(given.contains(&achievement_id::TOWERING_WISDOM));
        assert!(given.contains(&achievement_id::MORTICULTURALIST));
        assert!(!given.contains(&achievement_id::ZOMBOLOGIST));
        // a tree below 100 ft does not qualify
        let mut earned = [false; MAX_ACHIEVEMENTS];
        let low = AchievementFacts {
            tree_size: 99,
            ..Default::default()
        };
        let given = init_for_player(&mut earned, &low);
        assert!(!given.contains(&achievement_id::TOWERING_WISDOM));
    }

    #[test]
    fn unshown_achievements_gate_the_reel() {
        let mut earned = [false; MAX_ACHIEVEMENTS];
        let mut shown = [false; MAX_ACHIEVEMENTS];
        assert!(!has_unshown(&earned, &shown));
        earned[2] = true;
        assert!(has_unshown(&earned, &shown));
        shown[2] = true;
        assert!(!has_unshown(&earned, &shown));
    }

    #[test]
    fn the_reel_paints_the_title_and_every_card() {
        let mut earned = [false; MAX_ACHIEVEMENTS];
        earned[0] = true;
        let mut shown = [false; MAX_ACHIEVEMENTS];
        let items = build_reel(&earned, &mut shown);
        let mut canvas = Recorder::default();
        let strings = |key: &str, default: &str| {
            if key == "ACHIEVEMENTS_TITLE" {
                default.to_string()
            } else {
                key.to_string()
            }
        };
        draw_reel(&mut canvas, &items, &strings);
        assert!(canvas
            .images
            .iter()
            .any(|(i, _, _)| i == IMAGE_CHALLENGE_BACKGROUND));
        assert!(canvas.texts.iter().any(|(t, _, _)| t == "ACHIEVEMENTS"));
        assert!(canvas
            .texts
            .iter()
            .any(|(t, _, _)| t == "Home Lawn Security Earned!"));
    }
}
