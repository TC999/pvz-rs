//! The Suburban Almanac: index page, plant pages and zombie pages.
//!
//! Clean-room translation of src/Lawn/Widget/AlmanacDialog.{h,cpp} (694
//! lines) plus the zombie definition table it reads (gZombieDefs, now
//! pvz-core::zombie_defs). The C++ dialog hosts live Plant/Zombie entities
//! for the showcase animations; the reanimation/draw half is the renderer's
//! job, so this layer keeps:
//!
//! - the page state machine (index / plants / zombies) and its buttons,
//! - the grid layouts and hit tests (GetSeedPosition / GetZombiePosition),
//! - the reveal rules: ZombieIsShown / ZombieHasSilhouette /
//!   ZombieHasDescription with the gZombieDefeated defeat tracking,
//! - the card text layout facts (name / description / cost / recharge).
//!
//! Every method cites its C++ line range.

pub use pvz_core::enums::AlmanacPage;
use pvz_core::enums::{SeedType, ZombieType};
use pvz_core::plant_table::{is_nocturnal, plant_def};
use pvz_core::zombie_defs::{is_zombie_type_spawned_only, zombie_def, ZOMBIE_DEFS};

/// ref: NUM_ALMANAC_SEEDS (AlmanacDialog.h:29)
pub const NUM_ALMANAC_SEEDS: i32 = 49;
/// ref: NUM_ALMANAC_ZOMBIES (AlmanacDialog.h:30)
pub const NUM_ALMANAC_ZOMBIES: i32 = 26;

/// ref: ALMANAC_PLANT_POSITION_X/Y (AlmanacDialog.h:32-39) -- the showcase
/// entity positions, kept for the renderer.
pub const ALMANAC_PLANT_POSITION: (f32, f32) = (578.0, 140.0);
pub const ALMANAC_ZOMBIE_POSITION: (f32, f32) = (559.0, 175.0);
pub const ALMANAC_INDEXPLANT_POSITION: (i32, i32) = (167, 255);
pub const ALMANAC_INDEXZOMBIE_POSITION: (f32, f32) = (535.0, 215.0);

/// ref: the ALMANAC_BUTTON_* ids (AlmanacDialog.h:51-55)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlmanacButton {
    Close,
    Plant,
    Zombie,
    Index,
}

/// The button art ids. // ref: the Sexy::IMAGE_* globals AlmanacDialog uses
pub const IMAGE_ALMANAC_CLOSEBUTTON: &str = "IMAGE_ALMANAC_CLOSEBUTTON";
pub const IMAGE_ALMANAC_CLOSEBUTTONHIGHLIGHT: &str = "IMAGE_ALMANAC_CLOSEBUTTONHIGHLIGHT";
pub const IMAGE_ALMANAC_INDEXBUTTON: &str = "IMAGE_ALMANAC_INDEXBUTTON";
pub const IMAGE_ALMANAC_INDEXBUTTONHIGHLIGHT: &str = "IMAGE_ALMANAC_INDEXBUTTONHIGHLIGHT";

/// ref: Color aColor = Color(42, 42, 90) (60)
pub const ALMANAC_BUTTON_LABEL_COLOR: u32 = 0xFF_2A_2A_5A;

/// One almanac button's interactive state. // ref: the GameButton members
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AlmanacButtonState {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    /// ref: mBtnNoDraw
    pub no_draw: bool,
    pub is_over: bool,
    /// ref: mIsDown
    pub is_down: bool,
    pub label: &'static str,
    /// ref: mFont
    pub font: &'static str,
    /// ref: mButtonImage / mOverImage / mDownImage / mDisabledImage
    pub normal_image: Option<&'static str>,
    pub over_image: Option<&'static str>,
    pub down_image: Option<&'static str>,
    pub disabled_image: Option<&'static str>,
    /// ref: mOverOverlayImage -- painted additively while the pointer is over
    pub over_overlay_image: Option<&'static str>,
    /// ref: mColors.mLabel / mColors.mLabelHilite
    pub label_color: u32,
    pub label_hilite_color: u32,
    /// ref: mTextOffsetX / mTextOffsetY
    pub text_offset: (i32, i32),
    /// ref: mDrawStoneButton
    pub draw_stone_button: bool,
}

impl AlmanacButtonState {
    fn new(x: i32, y: i32, width: i32, height: i32, label: &'static str) -> Self {
        Self {
            x,
            y,
            width,
            height,
            no_draw: false,
            is_over: false,
            is_down: false,
            label,
            font: "",
            normal_image: None,
            over_image: None,
            down_image: None,
            disabled_image: None,
            over_overlay_image: None,
            label_color: 0xFF_FF_FF_FF,
            label_hilite_color: 0xFF_FF_FF_FF,
            text_offset: (0, 0),
            draw_stone_button: false,
        }
    }

    /// ref: 54-66 -- the close plate in the bottom-right corner
    fn close() -> Self {
        Self {
            normal_image: Some(IMAGE_ALMANAC_CLOSEBUTTON),
            over_image: Some(IMAGE_ALMANAC_CLOSEBUTTONHIGHLIGHT),
            font: crate::almanac_draw::FONT_BRIANNETOD12,
            label_color: ALMANAC_BUTTON_LABEL_COLOR,
            label_hilite_color: ALMANAC_BUTTON_LABEL_COLOR,
            text_offset: (-8, 1),
            ..Self::new(676, 567, 89, 26, "CLOSE_BUTTON")
        }
    }

    /// ref: 68-79 -- the index plate in the bottom-left corner
    fn index() -> Self {
        Self {
            normal_image: Some(IMAGE_ALMANAC_INDEXBUTTON),
            over_image: Some(IMAGE_ALMANAC_INDEXBUTTONHIGHLIGHT),
            font: crate::almanac_draw::FONT_BRIANNETOD12,
            label_color: ALMANAC_BUTTON_LABEL_COLOR,
            label_hilite_color: ALMANAC_BUTTON_LABEL_COLOR,
            text_offset: (8, 1),
            ..Self::new(32, 567, 164, 26, "ALMANAC_INDEX")
        }
    }

    /// ref: 81-93 -- the "view plants" plate (the seed-chooser button art)
    fn plant() -> Self {
        Self {
            normal_image: Some(crate::seed_chooser::IMAGE_SEEDCHOOSER_BUTTON),
            over_image: None,
            down_image: None,
            disabled_image: Some(crate::seed_chooser::IMAGE_SEEDCHOOSER_BUTTON_DISABLED),
            over_overlay_image: Some(crate::seed_chooser::IMAGE_SEEDCHOOSER_BUTTON_GLOW),
            font: crate::almanac_draw::FONT_DWARVENTODCRAFT18YELLOW,
            label_color: 0xFF_FF_FF_FF,
            label_hilite_color: 0xFF_FF_FF_FF,
            text_offset: (0, -1),
            ..Self::new(130, 345, 156, 42, "VIEW_PLANTS")
        }
    }

    /// ref: 95-99 -- the stone "view zombies" plate
    fn zombie() -> Self {
        Self {
            draw_stone_button: true,
            ..Self::new(487, 345, 210, 48, "VIEW_ZOMBIES")
        }
    }

    pub fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.x && x < self.x + self.width && y >= self.y && y < self.y + self.height
    }

    /// ref: GameButton::IsMouseOver (229-247)
    pub fn is_mouse_over(&self) -> bool {
        self.is_over && !self.no_draw
    }

    /// ref: GameButton::IsButtonDown (133-136)
    pub fn is_button_down(&self) -> bool {
        self.is_down && self.is_over && !self.no_draw
    }

    /// The image the button paints right now. // ref: GameButton::Draw (169-206)
    pub fn paint(&self) -> Option<&'static str> {
        if self.no_draw {
            return None;
        }
        if self.is_button_down() {
            return self
                .down_image
                .or(self.over_image)
                .or(self.normal_image)
                .or(self.disabled_image);
        }
        if self.is_over {
            self.over_image.or(self.normal_image)
        } else {
            self.normal_image
        }
    }
}

/// What mouse_down did.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AlmanacMouseDown {
    #[default]
    Ignored,
    /// a page button or the close button
    SoundTap,
    /// the zombie view button (stone button sound)
    SoundGraveButton,
    /// a plant thumbnail was clicked
    PlantSelected(SeedType),
    /// a zombie window was clicked
    ZombieSelected(ZombieType),
}

/// What mouse_up wants the shell to know.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AlmanacMouseUp {
    #[default]
    None,
    /// ref: 643 -- KillAlmanacDialog()
    Close,
}

/// Per-zombie defeat tracking. The C++ keeps a file-scope gZombieDefeated
/// array reset by AlmanacInitForPlayer (GameSelector.cpp:539) and set from
/// Zombie::DropLoot (Zombie.cpp:7282). It never reaches the save file.
#[derive(Debug, Clone)]
pub struct AlmanacState {
    /// ref: gZombieDefeated[NUM_ZOMBIE_TYPES]
    pub zombie_defeated: [bool; 33],
}

impl Default for AlmanacState {
    fn default() -> Self {
        Self {
            zombie_defeated: [false; 33],
        }
    }
}

impl AlmanacState {
    /// ref: AlmanacInitForPlayer (684-688)
    pub fn init_for_player(&mut self) {
        self.zombie_defeated = [false; 33];
    }

    /// ref: AlmanacPlayerDefeatedZombie (690-693)
    pub fn player_defeated_zombie(&mut self, zombie_type: ZombieType) {
        if zombie_type != ZombieType::ZombieInvalid {
            self.zombie_defeated[zombie_type as usize] = true;
        }
    }
}

/// Reads the almanac needs from LawnApp/Board/PlayerInfo.
/// // ref: the mApp-> reads in AlmanacDialog.cpp
pub trait AlmanacContext {
    /// ref: LawnApp::HasSeedType (LawnApp.cpp:2266-2304)
    fn has_seed_type(&self, seed: SeedType) -> bool;
    /// ref: mPlayerInfo->GetLevel() (0 = no profile)
    fn player_level(&self) -> i32;
    /// ref: mPlayerInfo->mFinishedAdventure
    fn finished_adventure_count(&self) -> u32;
    /// ref: LawnApp::HasFinishedAdventure()
    fn has_finished_adventure(&self) -> bool;
    /// ref: mApp->IsTrialStageLocked()
    fn is_trial_stage_locked(&self) -> bool;
    /// ref: LawnApp::CanSpawnYetis (LawnApp.cpp:2414-2418)
    fn can_spawn_yetis(&self) -> bool;
    /// ref: the state.zombie_defeated lookup (581/606)
    fn zombie_defeated(&self, zombie: ZombieType) -> bool;
}

// =====================================================================
// Reveal rules
// =====================================================================

/// ref: ZombieHasSilhouette (551-559) -- only the Yeti, and only before it
/// can spawn; the silhouette shows once the debut level is passed.
pub fn zombie_has_silhouette(ctx: &dyn AlmanacContext, zombie: ZombieType) -> bool {
    if zombie != ZombieType::ZombieYeti || ctx.can_spawn_yetis() {
        return false;
    }
    ctx.has_finished_adventure()
        || ctx.player_level()
            > zombie_def(ZombieType::ZombieYeti)
                .map(|d| d.starting_level)
                .unwrap_or(99)
}

/// ref: ZombieIsShown (561-585)
pub fn zombie_is_shown(ctx: &dyn AlmanacContext, zombie: ZombieType) -> bool {
    // trial mode only shows zombies up to the Snorkel Zombie
    if ctx.is_trial_stage_locked() && zombie > ZombieType::ZombieSnorkel {
        return false;
    }
    // the Yeti: shown once it can spawn, earlier as a silhouette
    if zombie == ZombieType::ZombieYeti {
        return ctx.can_spawn_yetis() || zombie_has_silhouette(ctx, zombie);
    }
    // zombies encountered in adventure mode
    if zombie <= ZombieType::ZombieBoss {
        // once adventure is finished, every zombie is shown
        if ctx.has_finished_adventure() {
            return true;
        }
        let level = ctx.player_level();
        let Some(def) = zombie_def(zombie) else {
            return false;
        };
        // must have reached the debut level; spawn-only zombies also require
        // passing it or defeating the zombie once
        return def.starting_level <= level
            && (def.starting_level != level
                || !is_zombie_type_spawned_only(zombie)
                || ctx.zombie_defeated(zombie));
    }
    false
}

/// ref: ZombieHasDescription (587-607)
pub fn zombie_has_description(ctx: &dyn AlmanacContext, zombie: ZombieType) -> bool {
    let level = ctx.player_level();
    let start = zombie_def(zombie).map(|d| d.starting_level).unwrap_or(99);

    if zombie == ZombieType::ZombieYeti {
        // no description until the Yeti can spawn
        if !ctx.can_spawn_yetis() {
            return false;
        }
        // from the third playthrough on, the description always shows
        if ctx.finished_adventure_count() >= 2 {
            return true;
        }
    } else if ctx.has_finished_adventure() {
        return true;
    }
    // otherwise require reaching the debut level, plus passing it or
    // defeating the zombie
    start <= level && (start != level || ctx.zombie_defeated(zombie))
}

// =====================================================================
// Grid layouts and hit tests
// =====================================================================

/// ref: GetSeedPosition (522-531) -- the 8-column plant grid; the Imitater
/// sits alone at the top-left with its smaller card.
pub fn seed_position(seed: SeedType) -> (i32, i32) {
    if seed == SeedType::SeedImitater {
        (20, 23)
    } else {
        let v = seed as i32;
        (v % 8 * 52 + 26, v / 8 * 78 + 92)
    }
}

/// ref: SeedHitTest (533-549) -- plants page thumbnails; the Imitater hit
/// box is 34x46, everyone else the full 50x70 packet.
pub fn seed_hit_test(
    ctx: &dyn AlmanacContext,
    page: AlmanacPage,
    mouse_visible: bool,
    x: i32,
    y: i32,
) -> SeedType {
    if mouse_visible && page == AlmanacPage::AlmanacPagePlants {
        for v in 0..NUM_ALMANAC_SEEDS {
            let seed = SeedType::try_from(v).unwrap_or(SeedType::SeedNone);
            if ctx.has_seed_type(seed) {
                let (sx, sy) = seed_position(seed);
                let (w, h) = if seed == SeedType::SeedImitater {
                    (34, 46)
                } else {
                    (50, 70)
                };
                if x >= sx && x < sx + w && y >= sy && y < sy + h {
                    return seed;
                }
            }
        }
    }
    SeedType::SeedNone
}

/// ref: GetZombieType (252-255) -- the almanac's 26 windows are the raw
/// discriminants 0..=25; 26+ is invalid here.
pub fn almanac_zombie_at(index: i32) -> ZombieType {
    if index < NUM_ALMANAC_ZOMBIES {
        ZombieType::try_from(index).unwrap_or(ZombieType::ZombieInvalid)
    } else {
        ZombieType::ZombieInvalid
    }
}

/// ref: GetZombiePosition (609-618) -- the 5-column zombie grid; the boss
/// window sits alone at the bottom.
pub fn zombie_position(zombie: ZombieType) -> (i32, i32) {
    if zombie == ZombieType::ZombieBoss {
        (192, 486)
    } else {
        let v = zombie as i32;
        (v % 5 * 85 + 22, v / 5 * 80 + 86)
    }
}

/// ref: ZombieHitTest (620-637) -- only shown zombies have windows.
pub fn zombie_hit_test(
    ctx: &dyn AlmanacContext,
    page: AlmanacPage,
    mouse_visible: bool,
    x: i32,
    y: i32,
) -> ZombieType {
    if mouse_visible && page == AlmanacPage::AlmanacPageZombies {
        for i in 0..NUM_ALMANAC_ZOMBIES {
            let zombie = almanac_zombie_at(i);
            if zombie != ZombieType::ZombieInvalid && zombie_is_shown(ctx, zombie) {
                let (zx, zy) = zombie_position(zombie);
                // ref: 631 -- the 76x76 window
                if x >= zx && x < zx + 76 && y >= zy && y < zy + 76 {
                    return zombie;
                }
            }
        }
    }
    ZombieType::ZombieInvalid
}

// =====================================================================
// The dialog
// =====================================================================

/// The almanac dialog state machine.
/// // ref: class AlmanacDialog (AlmanacDialog.h:46-100)
pub struct AlmanacDialog {
    /// ref: mOpenPage
    pub open_page: AlmanacPage,
    /// ref: mSelectedSeed (init PEASHOOTER)
    pub selected_seed: SeedType,
    /// ref: mSelectedZombie (init ZOMBIE_NORMAL)
    pub selected_zombie: ZombieType,
    pub mouse_visible: bool,
    /// ref: mCloseButton (676,567) 89x26
    pub close_button: AlmanacButtonState,
    /// ref: mIndexButton (32,567) 164x26
    pub index_button: AlmanacButtonState,
    /// ref: mPlantButton (130,345) 156x42
    pub plant_button: AlmanacButtonState,
    /// ref: mZombieButton (487,345) 210x48
    pub zombie_button: AlmanacButtonState,
    /// the widget manager's last mouse position // ref: mLastMouseX/Y
    pub pointer: (i32, i32),
}

impl AlmanacDialog {
    /// ref: AlmanacDialog::AlmanacDialog (41-104)
    pub fn new() -> Self {
        let mut dialog = Self {
            open_page: AlmanacPage::AlmanacPageIndex,
            selected_seed: SeedType::SeedPeashooter,
            selected_zombie: ZombieType::ZombieNormal,
            mouse_visible: true,
            close_button: AlmanacButtonState::close(),
            index_button: AlmanacButtonState::index(),
            plant_button: AlmanacButtonState::plant(),
            zombie_button: AlmanacButtonState::zombie(),
            pointer: (0, 0),
        };
        dialog.set_page(AlmanacPage::AlmanacPageIndex);
        dialog
    }

    /// ref: SetPage (170-206) -- the button visibility matrix plus the page
    /// entity setup. The showcase entities (Plant/Zombie) are the renderer's
    /// job; the shell reads open_page + selected_* to spawn them.
    pub fn set_page(&mut self, page: AlmanacPage) {
        self.open_page = page;
        if page == AlmanacPage::AlmanacPageIndex {
            // ref: 177-192
            self.index_button.no_draw = true;
            self.plant_button.no_draw = false;
            self.zombie_button.no_draw = false;
        } else {
            // ref: 196-204 -- plants/zombies setup; unknown pages bail out
            if page != AlmanacPage::AlmanacPagePlants && page != AlmanacPage::AlmanacPageZombies {
                return;
            }
            self.index_button.no_draw = false;
            self.plant_button.no_draw = true;
            self.zombie_button.no_draw = true;
        }
    }

    /// ref: ShowPlant (208-212)
    pub fn show_plant(&mut self, seed: SeedType) {
        self.selected_seed = seed;
        self.set_page(AlmanacPage::AlmanacPagePlants);
    }

    /// ref: ShowZombie (214-218)
    pub fn show_zombie(&mut self, zombie: ZombieType) {
        self.selected_zombie = zombie;
        self.set_page(AlmanacPage::AlmanacPageZombies);
    }

    fn refresh_hover(&mut self, x: i32, y: i32) {
        self.pointer = (x, y);
        self.close_button.is_over = self.close_button.contains(x, y);
        self.index_button.is_over = self.index_button.contains(x, y);
        self.plant_button.is_over = self.plant_button.contains(x, y);
        self.zombie_button.is_over = self.zombie_button.contains(x, y);
    }

    /// ref: MouseDown (647-668)
    pub fn mouse_down(&mut self, ctx: &dyn AlmanacContext, x: i32, y: i32) -> AlmanacMouseDown {
        self.refresh_hover(x, y);
        // ref: GameButton::Update (256) -- mIsDown mirrors the held mouse
        for button in [
            &mut self.close_button,
            &mut self.index_button,
            &mut self.plant_button,
            &mut self.zombie_button,
        ] {
            button.is_down = button.is_over;
        }
        // ref: 649-652 -- button sounds
        let mut result = AlmanacMouseDown::Ignored;
        if self.plant_button.is_mouse_over()
            || self.close_button.is_mouse_over()
            || self.index_button.is_mouse_over()
        {
            result = AlmanacMouseDown::SoundTap;
        }
        if self.zombie_button.is_mouse_over() {
            result = AlmanacMouseDown::SoundGraveButton;
        }

        // ref: 654-660 -- plant thumbnails
        let seed = seed_hit_test(ctx, self.open_page, self.mouse_visible, x, y);
        if seed != SeedType::SeedNone && seed != self.selected_seed {
            self.selected_seed = seed;
            // ref: 658 -- SetupPlant() respawns the showcase entity
            return AlmanacMouseDown::PlantSelected(seed);
        }
        // ref: 661-667 -- zombie windows
        let zombie = zombie_hit_test(ctx, self.open_page, self.mouse_visible, x, y);
        if zombie != ZombieType::ZombieInvalid && zombie != self.selected_zombie {
            self.selected_zombie = zombie;
            return AlmanacMouseDown::ZombieSelected(zombie);
        }
        result
    }

    /// ref: MouseUp (639-645) -- the page switches happen on release.
    pub fn mouse_up(&mut self, x: i32, y: i32) -> AlmanacMouseUp {
        self.refresh_hover(x, y);
        for button in [
            &mut self.close_button,
            &mut self.index_button,
            &mut self.plant_button,
            &mut self.zombie_button,
        ] {
            button.is_down = false;
        }
        if self.plant_button.is_mouse_over() {
            self.set_page(AlmanacPage::AlmanacPagePlants);
        } else if self.zombie_button.is_mouse_over() {
            self.set_page(AlmanacPage::AlmanacPageZombies);
        } else if self.close_button.is_mouse_over() {
            return AlmanacMouseUp::Close;
        } else if self.index_button.is_mouse_over() {
            self.set_page(AlmanacPage::AlmanacPageIndex);
        }
        AlmanacMouseUp::None
    }

    /// ref: KeyDown (670-682) -- ESC: index closes, sub-pages go back.
    pub fn key_down(&mut self, key: u32) -> AlmanacMouseUp {
        const KEYCODE_ESCAPE: u32 = 0x1B;
        if key == KEYCODE_ESCAPE {
            if self.open_page == AlmanacPage::AlmanacPageIndex {
                return AlmanacMouseUp::Close;
            }
            self.set_page(AlmanacPage::AlmanacPageIndex);
        }
        AlmanacMouseUp::None
    }

    /// ref: Update (220-250) -- the cursor refresh half. The showcase entity
    /// ticking is the renderer's.
    pub fn update(
        &mut self,
        ctx: &dyn AlmanacContext,
        mouse: (i32, i32),
        hand: &mut dyn FnMut(bool),
    ) {
        self.refresh_hover(mouse.0, mouse.1);
        hand(self.wants_hand_cursor(ctx, mouse.0, mouse.1));
    }

    /// The hand cursor rule of Update (238-246): anything hoverable shows the
    /// hand, everything else the arrow.
    pub fn wants_hand_cursor(&self, ctx: &dyn AlmanacContext, x: i32, y: i32) -> bool {
        seed_hit_test(ctx, self.open_page, self.mouse_visible, x, y) != SeedType::SeedNone
            || zombie_hit_test(ctx, self.open_page, self.mouse_visible, x, y)
                != ZombieType::ZombieInvalid
            || (!self.close_button.no_draw && self.close_button.contains(x, y))
            || (!self.index_button.no_draw && self.index_button.contains(x, y))
            || (!self.plant_button.no_draw && self.plant_button.contains(x, y))
            || (!self.zombie_button.no_draw && self.zombie_button.contains(x, y))
    }
}

impl Default for AlmanacDialog {
    fn default() -> Self {
        Self::new()
    }
}

// =====================================================================
// Card text facts (the draw half's data)
// =====================================================================

/// The plant card's text block.
/// // ref: DrawPlants 335-353
pub struct PlantCardText {
    /// ref: Plant::GetNameString -- already-localized name
    pub name_key: String,
    /// ref: "[{PLANT_NAME}_DESCRIPTION]"
    pub description_key: String,
    /// ref: 341-344 -- the cost line (absent on the Imitater)
    pub cost: Option<i32>,
    /// ref: 346-352 -- 750 -> SHORT, 3000 -> LONG, else VERY_LONG
    pub recharge: Recharge,
}

/// ref: the recharge buckets (349)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Recharge {
    Short,
    Long,
    VeryLong,
}

/// Build the plant card text facts for the renderer/localization layer.
pub fn plant_card_text(seed: SeedType) -> Option<PlantCardText> {
    let def = plant_def(seed)?;
    let cost = if seed == SeedType::SeedImitater {
        None // ref: 341 -- the Imitater card hides the cost/recharge block
    } else {
        Some(def.seed_cost)
    };
    let recharge = match def.refresh_time {
        750 => Recharge::Short,
        3000 => Recharge::Long,
        _ => Recharge::VeryLong,
    };
    // ref: 336-337 -- the C++ wraps both in brackets before translating:
    // `Plant::GetNameString` yields "[PEASHOOTER]" and the description key is
    // `std::format("[{}_DESCRIPTION]", mPlantName)`. Without the brackets
    // `PvzpStringTranslate` returns the raw key and the card shows no text.
    Some(PlantCardText {
        name_key: format!("[{}]", def.name),
        description_key: format!("[{}_DESCRIPTION]", def.name),
        cost,
        recharge,
    })
}

/// ref: DrawPlants 303-325 -- which ground backdrop the plant page shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlantGround {
    Pool { night: bool },
    Night,
    Roof,
    Day,
}

pub fn plant_ground_for(seed: SeedType) -> PlantGround {
    match seed {
        SeedType::SeedLilypad | SeedType::SeedTanglekelp | SeedType::SeedCattail => {
            PlantGround::Pool { night: false }
        }
        SeedType::SeedSeashroom => PlantGround::Pool { night: true },
        _ => {
            if is_nocturnal(seed)
                || seed == SeedType::SeedGravebuster
                || seed == SeedType::SeedPlantern
            {
                PlantGround::Night
            } else if seed == SeedType::SeedFlowerpot {
                PlantGround::Roof
            } else {
                PlantGround::Day
            }
        }
    }
}

/// ref: DrawZombies 436-437 -- the zombie page's ground: ice for the
/// Zamboni/bobsled pair, day otherwise.
pub fn zombie_ground_for(zombie: ZombieType) -> bool {
    matches!(
        zombie,
        ZombieType::ZombieZamboni | ZombieType::ZombieBobsled
    )
}

/// ref: SetupPlant (143-149) -- the showcase plant's placement with the
/// per-seed nudges.
pub fn plant_showcase_position(seed: SeedType) -> (f32, f32) {
    let (mut x, mut y) = ALMANAC_PLANT_POSITION;
    match seed {
        SeedType::SeedTallnut => y += 18.0,
        SeedType::SeedCobcannon => x -= 40.0,
        SeedType::SeedFlowerpot => y -= 20.0,
        SeedType::SeedInstantCoffee => y += 20.0,
        SeedType::SeedGravebuster => y += 55.0,
        _ => {}
    }
    (x, y)
}

/// ref: DrawZombies (390-413) -- the type actually drawn in one thumbnail
/// window (the pole vaulter swaps to its cached-with-pole cut) and the
/// per-type nudge applied on top of the window transform.
pub fn zombie_thumbnail_draw(zombie: ZombieType) -> (ZombieType, (f32, f32)) {
    use ZombieType::*;
    match zombie {
        ZombiePolevaulter => (ZombieCachedPolevaulterWithPole, (2.0, -3.0)),
        ZombieFlag => (zombie, (2.0, 10.0)),
        ZombieTrafficCone => (zombie, (0.0, 12.0)),
        ZombiePail => (zombie, (0.0, 9.0)),
        ZombieFootball => (zombie, (-15.0, -1.0)),
        ZombieZamboni => (zombie, (0.0, 3.0)),
        ZombieDolphinRider => (zombie, (-2.0, -10.0)),
        ZombiePogo => (zombie, (0.0, -3.0)),
        ZombieGargantuar => (zombie, (15.0, 17.0)),
        ZombieImp => (zombie, (-8.0, -7.0)),
        ZombieBungee => (zombie, (-4.0, 3.0)),
        ZombieDancer => (zombie, (0.0, 15.0)),
        ZombieBackupDancer => (zombie, (-4.0, 20.0)),
        ZombieSnorkel => (zombie, (-10.0, 0.0)),
        ZombieYeti => (zombie, (0.0, 4.0)),
        ZombieCatapult => (zombie, (-24.0, -1.0)),
        ZombieBobsled => (zombie, (0.0, -8.0)),
        ZombieLadder => (zombie, (0.0, -3.0)),
        _ => (zombie, (0.0, 0.0)),
    }
}

/// ref: DrawZombies (445-451) -- the showcase zombie's per-type nudge.
pub fn zombie_showcase_offset(zombie: ZombieType) -> (f32, f32) {
    use ZombieType::*;
    match zombie {
        ZombieZamboni => (-30.0, 5.0),
        ZombieGargantuar => (0.0, 40.0),
        ZombieFootball => (-10.0, 0.0),
        ZombieBalloon => (0.0, -20.0),
        ZombieBungee => (15.0, 0.0),
        ZombieCatapult => (-10.0, 0.0),
        ZombieBoss => (-540.0, -175.0),
        _ => (0.0, 0.0),
    }
}

/// ref: DrawZombies (454-456) -- the showcase zombie's shadow is skipped for
/// the types whose art hangs over the ground.
pub fn zombie_showcase_draws_shadow(zombie: ZombieType) -> bool {
    !matches!(
        zombie,
        ZombieType::ZombieBungee
            | ZombieType::ZombieBoss
            | ZombieType::ZombieZamboni
            | ZombieType::ZombieCatapult
    )
}

/// ref: DrawZombies 462 -- the card title: "???" while silhouette.
pub fn zombie_card_title(ctx: &dyn AlmanacContext, zombie: ZombieType) -> &'static str {
    if zombie_has_silhouette(ctx, zombie) {
        "???"
    } else {
        zombie_def(zombie).map(|d| d.name).unwrap_or("ZOMBIE")
    }
}

/// ref: DrawZombies 465-476 -- the description body or the placeholder.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ZombieDescription {
    Body,
    NotEncounteredYet,
}

pub fn zombie_description_kind(ctx: &dyn AlmanacContext, zombie: ZombieType) -> ZombieDescription {
    if zombie_has_description(ctx, zombie) {
        ZombieDescription::Body
    } else {
        ZombieDescription::NotEncounteredYet
    }
}

/// ref: DrawZombies 362-434 -- which of the 26 windows draws a blank vs a
/// live zombie thumbnail.
pub fn zombie_windows(ctx: &dyn AlmanacContext) -> Vec<(ZombieType, bool)> {
    (0..NUM_ALMANAC_ZOMBIES)
        .filter_map(|i| {
            let zombie = almanac_zombie_at(i);
            (zombie != ZombieType::ZombieInvalid).then_some((zombie, zombie_is_shown(ctx, zombie)))
        })
        .collect()
}

/// ref: DrawIndex / the header strings -- test-visible constants.
pub const INDEX_HEADER: &str = "SUBURBAN_ALMANAC_INDEX";
pub const PLANTS_HEADER: &str = "SUBURBAN_ALMANAC_PLANTS";
pub const ZOMBIES_HEADER: &str = "SUBURBAN_ALMANAC_ZOMBIES";

/// ref: ZOMBIE_DEFS consumption sanity: the almanac table drives the grid.
pub fn almanac_zombie_defs() -> &'static [pvz_core::zombie_defs::ZombieDef; 33] {
    &ZOMBIE_DEFS
}
