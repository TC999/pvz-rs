//! The profile selector: which doors are open for the current save.
//!
//! Rewrite of `src/Lawn/Widget/GameSelector.{h,cpp}` (1388 lines). The C++ class
//! is mostly reanimation plumbing — twelve buttons, a cloud animation, the grass
//! hand — wrapped around a small amount of state logic. This port keeps the state
//! logic: what decides whether a player can enter Adventure, Minigames, Puzzle,
//! Survival, the Zen Garden, the Store, the Almanac, Zombatar or the achievements
//! wall. The animation plumbing belongs to the renderer.
//!
//! Unlock rules come from `GameSelector::SyncProfile` (GameSelector.cpp:476-542),
//! `SyncButtons` (373-467) and `ClickedAdventure` (1126-1143); each predicate
//! below cites its line.

use pvz_core::enums::GameMode;
use pvz_core::rect::Rect;
use pvz_core::save::player::PlayerInfo;

/// ref: the GameSelector ids (GameSelector.h:55-68), which run 100..=112
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SelectorButton {
    Adventure,
    Minigame,
    Puzzle,
    Options,
    Help,
    Quit,
    ChangeUser,
    Store,
    Almanac,
    ZenGarden,
    Survival,
    Zombatar,
    Achievements,
}

impl SelectorButton {
    pub const ALL: [SelectorButton; 13] = [
        SelectorButton::Adventure,
        SelectorButton::Minigame,
        SelectorButton::Puzzle,
        SelectorButton::Options,
        SelectorButton::Help,
        SelectorButton::Quit,
        SelectorButton::ChangeUser,
        SelectorButton::Store,
        SelectorButton::Almanac,
        SelectorButton::ZenGarden,
        SelectorButton::Survival,
        SelectorButton::Zombatar,
        SelectorButton::Achievements,
    ];

    /// ref: GameSelector_Adventure = 100, counting up
    pub fn id(self) -> i32 {
        100 + self as i32
    }

    pub fn from_id(id: i32) -> Option<Self> {
        let index = id.checked_sub(100)?;
        if (0..Self::ALL.len() as i32).contains(&index) {
            Some(Self::ALL[index as usize])
        } else {
            None
        }
    }
}

/// Whether a door is clickable and whether it is drawn at all.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DoorState {
    pub visible: bool,
    pub enabled: bool,
    /// ref: the grey background the C++ sets via `SetBkgColor(128,128,128)`
    pub dimmed: bool,
}

impl DoorState {
    pub const OPEN: DoorState = DoorState {
        visible: true,
        enabled: true,
        dimmed: false,
    };
    /// hidden and disabled — the C++ sets mVisible=false and mDisabled=true
    pub const HIDDEN: DoorState = DoorState {
        visible: false,
        enabled: false,
        dimmed: false,
    };
    /// drawn but grey: the C++ keeps it visible and refuses the mode on click
    pub const LOCKED: DoorState = DoorState {
        visible: true,
        enabled: true,
        dimmed: true,
    };
}

/// App-level facts the selector consults, so `LawnApp` does not leak in.
/// // ref: the `mApp->` reads in GameSelector.cpp:476-542 and 1126-1143
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct AppFacts {
    /// ref: `mApp->IsIceDemo()`
    pub is_ice_demo: bool,
    /// ref: `mApp->IsTrialStageLocked()`
    pub is_trial_stage_locked: bool,
    /// ref: `mApp->HasFinishedAdventure()`
    pub has_finished_adventure: bool,
    /// ref: `mUnlockSelectorCheat`
    pub unlock_selector_cheat: bool,
}

/// The selector's derived state.
/// // ref: `GameSelector::SyncProfile` (GameSelector.cpp:476-542)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SelectorState {
    /// ref: `mLevel`, 1 when there is no profile
    pub level: i32,
    /// ref: `mShowStartButton` — a brand-new profile shows "start adventure"
    pub show_start_button: bool,
    /// ref: `mMinigamesLocked`
    pub minigames_locked: bool,
    /// ref: `mPuzzleLocked`
    pub puzzle_locked: bool,
    /// ref: `mSurvivalLocked`
    pub survival_locked: bool,
    /// ref: `mHasTrophy`
    pub has_trophy: bool,
    /// ref: the gate at the top of SyncButtons
    pub almanac_available: bool,
    pub store_open: bool,
    pub zen_garden_open: bool,
}

impl Default for SelectorState {
    fn default() -> Self {
        Self {
            level: 1,
            show_start_button: true,
            minigames_locked: true,
            puzzle_locked: true,
            survival_locked: true,
            has_trophy: false,
            almanac_available: false,
            store_open: false,
            zen_garden_open: false,
        }
    }
}

impl SelectorState {
    /// Recompute the unlock flags.\n    /// // ref: SyncProfile (GameSelector.cpp:476-542)
    pub fn sync(profile: Option<&PlayerInfo>, app: &AppFacts) -> Self {
        let mut state = Self::default();

        state.level = profile.map(|info| info.level).unwrap_or(1);

        // ref: everything below needs a profile and a non-Ice-demo build
        if let Some(info) = profile.filter(|_| !app.is_ice_demo) {
            // ref: past level 1 the profile is not new, so no start button
            if state.level >= 2 {
                state.show_start_button = false;
            }

            // ref: finishing adventure unlocks every mode and clears the flag
            if app.has_finished_adventure {
                state.minigames_locked = false;
                state.survival_locked = false;
                state.puzzle_locked = false;
                state.show_start_button = false;
            }

            if info.has_unlocked_minigames != 0 {
                state.minigames_locked = false;
            }
            if info.has_unlocked_puzzle_mode != 0 {
                state.puzzle_locked = false;
            }
            if info.has_unlocked_survival_mode != 0 {
                state.survival_locked = false;
            }

            // ref: the trial build re-locks Puzzle and Survival
            if app.is_trial_stage_locked {
                state.puzzle_locked = true;
                state.survival_locked = true;
            }
        }

        // ref: the trophy marks adventure completion, but not in the trial build
        state.has_trophy = app.has_finished_adventure && !app.is_trial_stage_locked;

        // ref: SyncButtons gates these three behind app availability
        state.almanac_available = true;
        state.store_open = true;
        state.zen_garden_open = true;

        state.apply_unlock_cheat(app);
        state
    }

    /// ref: `mUnlockSelectorCheat` opens every door (GameSelector.cpp:375-377)
    pub fn apply_unlock_cheat(&mut self, app: &AppFacts) {
        if app.unlock_selector_cheat {
            self.almanac_available = true;
            self.store_open = true;
            self.zen_garden_open = true;
        }
    }

    /// The state of one door.
    /// // ref: the assignments at the top of SyncButtons
    pub fn door(&self, button: SelectorButton) -> DoorState {
        let locked = |is_locked: bool| {
            if is_locked {
                DoorState::LOCKED
            } else {
                DoorState::OPEN
            }
        };
        match button {
            SelectorButton::Minigame => locked(self.minigames_locked),
            SelectorButton::Puzzle => locked(self.puzzle_locked),
            SelectorButton::Survival => locked(self.survival_locked),
            // ref: Store / Almanac / Zen Garden are hidden AND disabled when shut
            SelectorButton::Store => {
                if self.store_open {
                    DoorState::OPEN
                } else {
                    DoorState::HIDDEN
                }
            }
            SelectorButton::Almanac => {
                if self.almanac_available {
                    DoorState::OPEN
                } else {
                    DoorState::HIDDEN
                }
            }
            SelectorButton::ZenGarden => {
                if self.zen_garden_open {
                    DoorState::OPEN
                } else {
                    DoorState::HIDDEN
                }
            }
            // ref: Zombatar is unconditionally available (GameSelector.cpp:383-384)
            SelectorButton::Zombatar => DoorState::OPEN,
            _ => DoorState::OPEN,
        }
    }

    /// Clicking a dimmed mode opens the "[MODE_LOCKED]" message box instead of
    /// entering it (GameSelector.cpp:1181-1209); `true` means the click is
    /// swallowed by that message.
    pub fn click_is_blocked(&self, button: SelectorButton) -> bool {
        let door = self.door(button);
        door.visible && door.enabled && door.dimmed
    }

    /// ref: `ShouldDoZenTuturialBeforeAdventure` (GameSelector.cpp:1171-1174)
    pub fn should_do_zen_tutorial_before_adventure(
        profile: Option<&PlayerInfo>,
        app: &AppFacts,
    ) -> bool {
        match profile {
            Some(info) => {
                !app.has_finished_adventure && info.level == 45 && info.num_potted_plants() == 0
            }
            None => false,
        }
    }

    /// ref: ClickedAdventure (GameSelector.cpp:1126-1143) — the trial build
    /// replays the last levels by rewinding to level 24 and deleting the saves.
    pub fn click_adventure_resets(profile: Option<&PlayerInfo>, app: &AppFacts) -> bool {
        let Some(info) = profile else {
            return false;
        };
        app.is_trial_stage_locked && (info.level >= 25 || app.has_finished_adventure)
    }

    /// The mode the adventure door starts.
    pub fn adventure_mode() -> GameMode {
        GameMode::GamemodeAdventure
    }
}

/// The strings the locked-mode message uses. // ref: GameSelector.cpp:1183
pub const MODE_LOCKED_HEADER: &str = "[MODE_LOCKED]";
pub const MINIGAME_LOCKED_BODY: &str = "[MINIGAME_LOCKED_MESSAGE]";
/// ref: GameSelector.cpp:1188
pub const PUZZLE_LOCKED_BODY: &str = "[PUZZLE_LOCKED_MESSAGE]";
/// ref: GameSelector.cpp:1193
pub const SURVIVAL_LOCKED_BODY: &str = "[SURVIVAL_LOCKED_MESSAGE]";

#[cfg(test)]
mod tests {
    use super::*;

    fn profile_at(level: i32) -> PlayerInfo {
        let mut info = PlayerInfo::new();
        info.level = level;
        info
    }

    #[test]
    fn button_ids_match_the_cpp_enum() {
        assert_eq!(SelectorButton::Adventure.id(), 100);
        assert_eq!(SelectorButton::Achievements.id(), 112);
        for button in SelectorButton::ALL {
            assert_eq!(SelectorButton::from_id(button.id()), Some(button));
        }
        assert_eq!(SelectorButton::from_id(99), None);
        assert_eq!(SelectorButton::from_id(113), None);
    }

    #[test]
    fn a_new_profile_shows_the_start_button() {
        let profile = profile_at(1);
        let state = SelectorState::sync(Some(&profile), &AppFacts::default());
        assert!(state.show_start_button);
        assert_eq!(state.level, 1);
    }

    #[test]
    fn a_second_level_profile_hides_the_start_button() {
        let profile = profile_at(2);
        let state = SelectorState::sync(Some(&profile), &AppFacts::default());
        assert!(!state.show_start_button);
    }

    #[test]
    fn no_profile_means_level_one() {
        let state = SelectorState::sync(None, &AppFacts::default());
        assert_eq!(state.level, 1);
        assert!(state.show_start_button);
    }

    #[test]
    fn finishing_adventure_unlocks_every_mode() {
        let profile = profile_at(50);
        let app = AppFacts {
            has_finished_adventure: true,
            ..Default::default()
        };
        let state = SelectorState::sync(Some(&profile), &app);
        assert!(!state.minigames_locked);
        assert!(!state.puzzle_locked);
        assert!(!state.survival_locked);
        assert!(!state.show_start_button);
        assert!(state.has_trophy);
    }

    #[test]
    fn individual_unlock_flags_open_their_own_door() {
        let mut profile = profile_at(10);
        profile.has_unlocked_minigames = 1;
        let state = SelectorState::sync(Some(&profile), &AppFacts::default());
        assert!(!state.minigames_locked);
        assert!(state.puzzle_locked, "puzzle stays locked");
        assert!(state.survival_locked, "survival stays locked");
    }

    #[test]
    fn the_trial_build_relocks_puzzle_and_survival() {
        let mut profile = profile_at(30);
        profile.has_unlocked_minigames = 1;
        profile.has_unlocked_puzzle_mode = 1;
        profile.has_unlocked_survival_mode = 1;
        let app = AppFacts {
            is_trial_stage_locked: true,
            ..Default::default()
        };
        let state = SelectorState::sync(Some(&profile), &app);
        assert!(
            state.puzzle_locked,
            "puzzle is re-locked by the trial build"
        );
        assert!(state.survival_locked, "survival is re-locked too");
        // ref: GameSelector.cpp:524-528 only relocks Puzzle and Survival
        assert!(!state.minigames_locked, "minigames keep their unlock");
    }

    #[test]
    fn the_trophy_needs_a_non_trial_completion() {
        let profile = profile_at(50);
        let finished = AppFacts {
            has_finished_adventure: true,
            ..Default::default()
        };
        assert!(SelectorState::sync(Some(&profile), &finished).has_trophy);

        let trial = AppFacts {
            has_finished_adventure: true,
            is_trial_stage_locked: true,
            ..Default::default()
        };
        assert!(!SelectorState::sync(Some(&profile), &trial).has_trophy);
    }

    #[test]
    fn ice_demo_ignores_the_profile() {
        let profile = profile_at(50);
        let app = AppFacts {
            is_ice_demo: true,
            has_finished_adventure: true,
            ..Default::default()
        };
        let state = SelectorState::sync(Some(&profile), &app);
        // the whole profile block is skipped, so everything stays locked
        assert!(state.minigames_locked);
        assert!(state.puzzle_locked);
        assert!(state.survival_locked);
        assert!(state.show_start_button);
    }

    #[test]
    fn locked_modes_are_dimmed_but_still_drawn() {
        let state = SelectorState::default();
        let door = state.door(SelectorButton::Minigame);
        assert!(door.visible, "a locked mode is still drawn");
        assert!(door.dimmed);
        assert!(state.click_is_blocked(SelectorButton::Minigame));

        let door = state.door(SelectorButton::Puzzle);
        assert!(door.visible && door.dimmed);
    }

    #[test]
    fn unlocked_modes_are_clickable() {
        let mut state = SelectorState::default();
        state.minigames_locked = false;
        let door = state.door(SelectorButton::Minigame);
        assert!(door.visible);
        assert!(!door.dimmed);
        assert!(!state.click_is_blocked(SelectorButton::Minigame));
    }

    #[test]
    fn store_and_almanac_are_hidden_when_closed() {
        let state = SelectorState::default();
        for button in [
            SelectorButton::Store,
            SelectorButton::Almanac,
            SelectorButton::ZenGarden,
        ] {
            let door = state.door(button);
            assert!(!door.visible, "{button:?} should be hidden");
            assert!(!door.enabled, "{button:?} should be disabled");
        }
    }

    #[test]
    fn zombatar_and_chrome_doors_are_always_open() {
        let state = SelectorState::default();
        for button in [
            SelectorButton::Zombatar,
            SelectorButton::Options,
            SelectorButton::Quit,
            SelectorButton::Help,
            SelectorButton::ChangeUser,
            SelectorButton::Achievements,
            SelectorButton::Adventure,
        ] {
            assert_eq!(state.door(button), DoorState::OPEN, "{button:?}");
        }
    }

    #[test]
    fn zen_tutorial_runs_at_level_45_without_potted_plants() {
        // ref: GameSelector.cpp:1171-1174
        let mut profile = profile_at(45);
        let app = AppFacts::default();
        assert!(SelectorState::should_do_zen_tutorial_before_adventure(
            Some(&profile),
            &app
        ));

        // having a plant cancels it
        profile.potted_plants.push(Default::default());
        assert!(!SelectorState::should_do_zen_tutorial_before_adventure(
            Some(&profile),
            &app
        ));

        // as does already finishing adventure
        let finished = AppFacts {
            has_finished_adventure: true,
            ..Default::default()
        };
        profile.potted_plants.clear();
        assert!(!SelectorState::should_do_zen_tutorial_before_adventure(
            Some(&profile),
            &finished
        ));

        // and a missing profile is never a trigger
        assert!(!SelectorState::should_do_zen_tutorial_before_adventure(
            None, &app
        ));
    }

    #[test]
    fn trial_replay_resets_at_level_25_or_when_finished() {
        // ref: GameSelector.cpp:1128-1143
        let trial = AppFacts {
            is_trial_stage_locked: true,
            ..Default::default()
        };
        assert!(SelectorState::click_adventure_resets(
            Some(&profile_at(25)),
            &trial
        ));
        assert!(!SelectorState::click_adventure_resets(
            Some(&profile_at(24)),
            &trial
        ));

        let finished = AppFacts {
            is_trial_stage_locked: true,
            has_finished_adventure: true,
            ..Default::default()
        };
        assert!(SelectorState::click_adventure_resets(
            Some(&profile_at(20)),
            &finished
        ));

        // a non-trial build never resets
        assert!(!SelectorState::click_adventure_resets(
            Some(&profile_at(40)),
            &AppFacts::default()
        ));
    }

    #[test]
    fn adventure_starts_the_adventure_mode() {
        assert_eq!(SelectorState::adventure_mode(), GameMode::GamemodeAdventure);
    }
}

// =====================================================================
// Button geometry -- the hit-test rectangles the window routes clicks with.
// The C++ tracks each button to a reanimation track (TrackButton 919-931);
// the port takes the BG_Right track's live translation plus the same offsets.
// =====================================================================

/// One door: its click rect and, for the four mode doors, the quad the C++
/// hit-tests with (`mUsePolygonShape`, GameButton.cpp:405-411).
///
/// ref: TrackButton (919-931) + the button's own mButtonOffsetX/Y (204/219/223/
/// 238-239) and Resize sizes. TrackButton rewrites `mX`/`mY` every frame but
/// leaves `mWidth`/`mHeight` at the value the constructor's Resize set, so the
/// rect size below is the *Resize* literal, not the art's pixel size.
pub struct SelectorButtonGeom {
    /// ref: the widget rect the hit test uses -- `Rect(mX, mY, mWidth, mHeight)`,
    /// which is TrackButton's translation plus the TrackButton offset. The
    /// button's own mButtonOffsetX/Y is *not* part of it (WidgetContainer.cpp:
    /// 153 tests GetInsetRect, which has no offset).
    pub rect: Rect,
    pub button: SelectorButton,
    /// ref: `mPolygonShape` in button-local coordinates; `None` = rect hit test
    pub polygon: Option<[(f32, f32); 4]>,
    /// ref: `mButtonOffsetX/Y` -- where the art sits relative to `rect`
    /// (GameButton.cpp:113-121, 208/223/238-239)
    pub art_offset: (f32, f32),
}

/// The door art sizes the Resize calls name.
///
/// ref: GameSelector.cpp:87/106/125/144 (mode doors: width from the image, a
/// literal height), 177 (pedestal), 204/219/234/266/279 (static doors).
pub const ADVENTURE_DOOR_SIZE: (i32, i32) = (329, 125);
pub const MINIGAME_DOOR_SIZE: (i32, i32) = (313, 130);
pub const PUZZLE_DOOR_SIZE: (i32, i32) = (286, 121);
pub const SURVIVAL_DOOR_SIZE: (i32, i32) = (266, 124);
pub const PEDESTAL_SIZE: (i32, i32) = (139, 165);

/// ref: GameConstants.h BOARD_HEIGHT -- the canvas the selector fills
pub const BOARD_HEIGHT: i32 = 600;

/// ref: 91-94 -- mPolygonShape for the adventure door
pub const ADVENTURE_POLYGON: [(f32, f32); 4] =
    [(7.0, 1.0), (328.0, 30.0), (314.0, 125.0), (1.0, 78.0)];
/// ref: 110-113
pub const MINIGAME_POLYGON: [(f32, f32); 4] =
    [(4.0, 2.0), (312.0, 51.0), (296.0, 130.0), (7.0, 77.0)];
/// ref: 129-132
pub const PUZZLE_POLYGON: [(f32, f32); 4] =
    [(2.0, 0.0), (281.0, 55.0), (268.0, 121.0), (3.0, 60.0)];
/// ref: 148-151
pub const SURVIVAL_POLYGON: [(f32, f32); 4] =
    [(7.0, 1.0), (267.0, 62.0), (257.0, 124.0), (7.0, 57.0)];

/// The four big mode doors, positioned from their own reanimation tracks.
/// ref: TrackButton 919-922 (each door rides the track named after it, offset 0)
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ModeDoorTracks {
    pub adventure: (f32, f32),
    pub minigame: (f32, f32),
    pub puzzle: (f32, f32),
    pub survival: (f32, f32),
}

/// ref: 919-922 -- the track each mode door is tracked to. The adventure door
/// swaps its track with its art (SyncButtons 451-466): a fresh profile shows
/// "start adventure", a profile with a level shows "adventure".
pub fn mode_door_track(button: SelectorButton, show_start_button: bool) -> &'static str {
    match button {
        SelectorButton::Adventure => {
            if show_start_button {
                "SelectorScreen_StartAdventure_button"
            } else {
                "SelectorScreen_Adventure_button"
            }
        }
        SelectorButton::Minigame => "SelectorScreen_Survival_button",
        SelectorButton::Puzzle => "SelectorScreen_Challenges_button",
        SelectorButton::Survival => "SelectorScreen_ZenGarden_button",
        _ => "",
    }
}

impl ModeDoorTracks {
    /// Resolve the four door origins from a track-name -> translation lookup.
    pub fn from_lookup(lookup: &dyn Fn(&str) -> (f32, f32), show_start_button: bool) -> Self {
        let at = |button| lookup(mode_door_track(button, show_start_button));
        Self {
            adventure: at(SelectorButton::Adventure),
            minigame: at(SelectorButton::Minigame),
            puzzle: at(SelectorButton::Puzzle),
            survival: at(SelectorButton::Survival),
        }
    }

    /// The origin of one door, if it is one of the four.
    pub fn origin(&self, button: SelectorButton) -> Option<(f32, f32)> {
        match button {
            SelectorButton::Adventure => Some(self.adventure),
            SelectorButton::Minigame => Some(self.minigame),
            SelectorButton::Puzzle => Some(self.puzzle),
            SelectorButton::Survival => Some(self.survival),
            _ => None,
        }
    }
}

pub fn mode_button_geoms(tracks: &ModeDoorTracks) -> [SelectorButtonGeom; 4] {
    [
        geom_poly(
            SelectorButton::Adventure,
            tracks.adventure,
            ADVENTURE_DOOR_SIZE,
            Some(ADVENTURE_POLYGON),
        ),
        geom_poly(
            SelectorButton::Minigame,
            tracks.minigame,
            MINIGAME_DOOR_SIZE,
            Some(MINIGAME_POLYGON),
        ),
        geom_poly(
            SelectorButton::Puzzle,
            tracks.puzzle,
            PUZZLE_DOOR_SIZE,
            Some(PUZZLE_POLYGON),
        ),
        geom_poly(
            SelectorButton::Survival,
            tracks.survival,
            SURVIVAL_DOOR_SIZE,
            Some(SURVIVAL_POLYGON),
        ),
    ]
}

/// The static doors, positioned relative to the BG_Right track translation
/// `(tx, ty)`. The achievements pedestal is screen-fixed (ref: 177).
pub fn static_button_geoms(tx: f32, ty: f32) -> [SelectorButtonGeom; 7] {
    [
        // ref: 924 + 204-208 -- options: Resize(0, 0, 81, 31 + 23), and the
        // art is drawn 15 px lower (mButtonOffsetY)
        geom_with_art_offset(
            SelectorButton::Options,
            tx + 494.0,
            ty + 434.0,
            81.0,
            31.0 + 23.0,
            (0.0, 15.0),
        ),
        // ref: 925 + 234-239 -- quit: Resize(0, 0, 47 + 10, 27 + 10), the art
        // 5 px right and 5 px down
        geom_with_art_offset(
            SelectorButton::Quit,
            tx + 644.0,
            ty + 469.0,
            47.0 + 10.0,
            27.0 + 10.0,
            (5.0, 5.0),
        ),
        // ref: 926 + 219-223 -- help: Resize(0, 0, 48, 22 + 33), art 30 px down
        geom_with_art_offset(
            SelectorButton::Help,
            tx + 576.0,
            ty + 458.0,
            48.0,
            22.0 + 33.0,
            (0.0, 30.0),
        ),
        // ref: 927 + 279 -- almanac: Resize(327, 428, 99, 99), no offset
        geom(SelectorButton::Almanac, tx + 256.0, ty + 387.0, 99.0, 99.0),
        // ref: 928 + 266 -- store: Resize(405, 484, 130, 89), no offset
        geom(SelectorButton::Store, tx + 334.0, ty + 441.0, 130.0, 89.0),
        // ref: 923 + 191 -- zen garden: Resize(0, 0, 130, 130), no offset
        geom(
            SelectorButton::ZenGarden,
            tx + 100.0,
            ty + 360.0,
            130.0,
            130.0,
        ),
        // ref: 177 -- achievements pedestal: Resize(20, mHeight - 165 - 35,
        // 139, 165); it does not ride a track, so it is screen-fixed. The port
        // used to hit-test a 117x83 box at y=482, 84 px below the art.
        geom(
            SelectorButton::Achievements,
            20.0,
            (BOARD_HEIGHT - PEDESTAL_SIZE.1 - 35) as f32,
            PEDESTAL_SIZE.0 as f32,
            PEDESTAL_SIZE.1 as f32,
        ),
    ]
}

fn geom(button: SelectorButton, x: f32, y: f32, w: f32, h: f32) -> SelectorButtonGeom {
    geom_with_art_offset(button, x, y, w, h, (0.0, 0.0))
}

fn geom_with_art_offset(
    button: SelectorButton,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    art_offset: (f32, f32),
) -> SelectorButtonGeom {
    SelectorButtonGeom {
        rect: Rect::new(x as i32, y as i32, w as i32, h as i32),
        button,
        polygon: None,
        art_offset,
    }
}

fn geom_poly(
    button: SelectorButton,
    origin: (f32, f32),
    size: (i32, i32),
    polygon: Option<[(f32, f32); 4]>,
) -> SelectorButtonGeom {
    SelectorButtonGeom {
        rect: Rect::new(
            origin.0 as i32,
            origin.1 as i32,
            size.0 as i32,
            size.1 as i32,
        ),
        button,
        polygon,
        art_offset: (0.0, 0.0),
    }
}

/// ref: PvzpIsPointInPolygon (PvzpCommon.cpp:1229-1244) -- the point has to sit
/// on the same side of every edge, tested in the order the C++ lists them.
pub fn point_in_polygon(polygon: &[(f32, f32); 4], x: f32, y: f32) -> bool {
    for i in 0..polygon.len() {
        let cur = polygon[i];
        let nex = polygon[if i == polygon.len() - 1 { 0 } else { i + 1 }];
        // u = (nex - cur).Perp() = (-dy, dx); SexyVector2::Perp (SexyVector.h:64)
        let u = (-(nex.1 - cur.1), nex.0 - cur.0);
        let v = (x - cur.0, y - cur.1);
        if u.0 * v.0 + u.1 * v.1 < 0.0 {
            return false;
        }
    }
    true
}

/// Whether the point is inside one door. The C++ widget hit test wants
/// `GetInsetRect().Contains(x, y)` first, then `IsPointVisible(x - mX, y - mY)`
/// in button-local space (WidgetContainer.cpp:153-164, GameButton.cpp:405-411).
pub fn geom_contains(g: &SelectorButtonGeom, x: i32, y: i32) -> bool {
    if !crate::widget::rect_contains(g.rect, x, y) {
        return false;
    }
    match g.polygon {
        Some(poly) => point_in_polygon(&poly, (x - g.rect.x) as f32, (y - g.rect.y) as f32),
        None => true,
    }
}

/// Which static door contains the point, if any.
pub fn hit_test_static_button(tx: f32, ty: f32, x: i32, y: i32) -> Option<SelectorButton> {
    static_button_geoms(tx, ty)
        .iter()
        .find(|g| geom_contains(g, x, y))
        .map(|g| g.button)
}

/// Which of the four big mode doors contains the point, if any.
pub fn hit_test_mode_button(t: &ModeDoorTracks, x: i32, y: i32) -> Option<SelectorButton> {
    mode_button_geoms(t)
        .iter()
        .find(|g| geom_contains(g, x, y))
        .map(|g| g.button)
}

/// What sits under one selector point.
///
/// This is the single door probe the app layer uses for both hover and click, so
/// the two can never disagree again. The order is the z-order: the two wood
/// signs sit in front of the backdrop's static doors, and the four big mode
/// doors are drawn inside the backdrop.
/// // ref: GameSelector.cpp:919-933 TrackButton + the widget z-order 352-365
pub fn hit_test_door(
    tracks: &ModeDoorTracks,
    signs: &[(f32, f32); 2],
    right: (f32, f32),
    x: i32,
    y: i32,
) -> Option<SelectorButton> {
    if let Some(door) = hit_test_wood_sign(signs[0], signs[1], x, y) {
        return Some(door);
    }
    if let Some(door) = hit_test_mode_button(tracks, x, y) {
        return Some(door);
    }
    hit_test_static_button(right.0, right.1, x, y)
}

// =====================================================================
// The wood-sign doors (change user / zombatar)
// =====================================================================
//
// Two of the selector's doors are not painted by the backdrop reanimation's
// image set: the "change user" and "zombatar" signs have a pressed variant that
// swaps in through a track image override
// (GameSelector.cpp:929-933). The port models that as a small table instead of
// mutating the reanimation, so the draw path can ask "which image should this
// track use right now" without owning the reanimation.

/// The track a sign is drawn on.
/// // ref: 929-930 TrackButton's track names
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WoodSign {
    /// ref: "woodsign2" -- the change-user door, offset (24, 10)
    ChangeUser,
    /// ref: "woodsign3" -- the zombatar door, offset (0, 0)
    Zombatar,
}

impl WoodSign {
    pub const ALL: [WoodSign; 2] = [WoodSign::ChangeUser, WoodSign::Zombatar];

    /// ref: 929-930 — the track the sign lives on
    pub fn track(self) -> &'static str {
        match self {
            WoodSign::ChangeUser => "woodsign2",
            WoodSign::Zombatar => "woodsign3",
        }
    }

    /// ref: 929-930 — the button offset TrackButton adds
    pub fn offset(self) -> (f32, f32) {
        match self {
            WoodSign::ChangeUser => (24.0, 10.0),
            WoodSign::Zombatar => (0.0, 0.0),
        }
    }

    /// ref: 932-933 — the pressed image the hover swaps in
    pub fn press_image(self) -> &'static str {
        match self {
            WoodSign::ChangeUser => "IMAGE_REANIM_SELECTORSCREEN_WOODSIGN2_PRESS",
            WoodSign::Zombatar => "IMAGE_REANIM_SELECTORSCREEN_WOODSIGN3_PRESS",
        }
    }

    /// ref: 932-933 — the image override for the track: the pressed art while
    /// the door is hovered or held, `None` (the reanimation's own art)
    /// otherwise.
    pub fn image_override(self, is_over: bool, is_down: bool) -> Option<&'static str> {
        if is_over || is_down {
            Some(self.press_image())
        } else {
            None
        }
    }
}

/// The two wood-sign doors' click rects, positioned from their track
/// translations. The sizes are the sign art's own.
/// // ref: 929-930 TrackButton + the button Resize calls
pub fn wood_sign_geoms(t2: (f32, f32), t3: (f32, f32)) -> [SelectorButtonGeom; 2] {
    let (x2, y2) = WoodSign::ChangeUser.offset();
    let (x3, y3) = WoodSign::Zombatar.offset();
    [
        geom(
            SelectorButton::ChangeUser,
            t2.0 + x2,
            t2.1 + y2,
            WOODSIGN2_SIZE.0 as f32,
            WOODSIGN2_SIZE.1 as f32,
        ),
        geom(
            SelectorButton::Zombatar,
            t3.0 + x3,
            t3.1 + y3,
            WOODSIGN3_SIZE.0 as f32,
            WOODSIGN3_SIZE.1 as f32,
        ),
    ]
}

/// The sign art sizes, from the pak's `SelectorScreen` sheet.
///
/// ref: GameSelector.cpp:163 -- the zombatar button is resized to the pressed
/// art's size (279x83); ref: 250 -- the change-user button is a flat 250x30
/// (its sign art is 291x68, so the click rect is the C++'s own, not the art).
pub const WOODSIGN2_SIZE: (i32, i32) = (250, 30);
pub const WOODSIGN3_SIZE: (i32, i32) = (279, 83);

/// ref: 295 / 846 -- the backdrop plays `anim_open` once, then the signs slide
/// in with `anim_sign`.
pub const SELECTOR_OPEN_ANIM: &str = "anim_open";
pub const SELECTOR_SIGN_ANIM: &str = "anim_sign";

/// The reanimation tracks that paint the five big doors. Once `anim_open` has
/// landed the C++ hides them and lets the buttons draw themselves, which is
/// what gives those doors their hover and pressed art.
/// // ref: GameSelector::Update 806-816
pub const MODE_DOOR_TRACKS: [&str; 5] = [
    "SelectorScreen_Adventure_button",
    "SelectorScreen_StartAdventure_button",
    "SelectorScreen_Survival_button",
    "SelectorScreen_Challenges_button",
    "SelectorScreen_ZenGarden_button",
];

/// ref: SyncButtons 451-466 -- the adventure door shows "start adventure" for a
/// fresh profile and "adventure" once the profile has a level.
pub const ADVENTURE_BUTTON: &str = "IMAGE_REANIM_SELECTORSCREEN_ADVENTURE_BUTTON";
pub const ADVENTURE_HIGHLIGHT: &str = "IMAGE_REANIM_SELECTORSCREEN_ADVENTURE_HIGHLIGHT";
pub const START_ADVENTURE_BUTTON: &str = "IMAGE_REANIM_SELECTORSCREEN_STARTADVENTURE_BUTTON1";
pub const START_ADVENTURE_HIGHLIGHT: &str = "IMAGE_REANIM_SELECTORSCREEN_STARTADVENTURE_HIGHLIGHT";

/// The normal / hovered art of one door.
/// // ref: MakeNewButton calls (GameSelector.cpp:77-281) +
/// SyncButtons 455-457/463-465 for the adventure swap.
pub fn button_art(
    button: SelectorButton,
    show_start_button: bool,
) -> Option<(&'static str, &'static str)> {
    let pair = match button {
        SelectorButton::Adventure => {
            if show_start_button {
                (START_ADVENTURE_BUTTON, START_ADVENTURE_HIGHLIGHT)
            } else {
                (ADVENTURE_BUTTON, ADVENTURE_HIGHLIGHT)
            }
        }
        SelectorButton::Minigame => (
            "IMAGE_REANIM_SELECTORSCREEN_SURVIVAL_BUTTON",
            "IMAGE_REANIM_SELECTORSCREEN_SURVIVAL_HIGHLIGHT",
        ),
        SelectorButton::Puzzle => (
            "IMAGE_REANIM_SELECTORSCREEN_CHALLENGES_BUTTON",
            "IMAGE_REANIM_SELECTORSCREEN_CHALLENGES_HIGHLIGHT",
        ),
        SelectorButton::Survival => (
            "IMAGE_REANIM_SELECTORSCREEN_VASEBREAKER_BUTTON",
            "IMAGE_REANIM_SELECTORSCREEN_VASEBREAKER_HIGHLIGHT",
        ),
        SelectorButton::Options => (
            "IMAGE_SELECTORSCREEN_OPTIONS1",
            "IMAGE_SELECTORSCREEN_OPTIONS2",
        ),
        SelectorButton::Help => ("IMAGE_SELECTORSCREEN_HELP1", "IMAGE_SELECTORSCREEN_HELP2"),
        SelectorButton::Quit => ("IMAGE_SELECTORSCREEN_QUIT1", "IMAGE_SELECTORSCREEN_QUIT2"),
        SelectorButton::Store => (
            "IMAGE_SELECTORSCREEN_STORE",
            "IMAGE_SELECTORSCREEN_STOREHIGHLIGHT",
        ),
        SelectorButton::Almanac => (
            "IMAGE_SELECTORSCREEN_ALMANAC",
            "IMAGE_SELECTORSCREEN_ALMANACHIGHLIGHT",
        ),
        SelectorButton::ZenGarden => (
            "IMAGE_SELECTORSCREEN_ZENGARDEN",
            "IMAGE_SELECTORSCREEN_ZENGARDENHIGHLIGHT",
        ),
        SelectorButton::Achievements => (
            "IMAGE_SELECTORSCREEN_ACHIEVEMENTS_PEDESTAL",
            "IMAGE_SELECTORSCREEN_ACHIEVEMENTS_PEDESTAL_PRESS",
        ),
        // the two wood-sign doors have no button art at all: their pressed
        // look comes from a reanimation track image override (932-933)
        SelectorButton::Zombatar | SelectorButton::ChangeUser => return None,
    };
    // ref: NewLawnButton::Draw 370 -- the highlight wins while the cursor is
    // over the door (a released press leaves both false again)
    Some(pair)
}

/// The tint a locked mode door is drawn with.
/// // ref: SyncButtons 407-442 -- SetBkgColor(128,128,128) greys the door and
/// the same colour is pushed onto its reanimation track.
pub const LOCKED_TINT: [f32; 3] = [128.0 / 255.0, 128.0 / 255.0, 128.0 / 255.0];

/// ref: GameSelector.cpp:794 -- the starting-game countdown flickers the
/// adventure door between a dark grey and white every 10 ticks.
/// // ref: SetBkgColor(mStartingGameCounter % 20 < 10 ? Color(80,80,80) : White)
pub fn starting_game_flicker_tint(counter: i32) -> [f32; 3] {
    if counter % 20 < 10 {
        [80.0 / 255.0, 80.0 / 255.0, 80.0 / 255.0]
    } else {
        [1.0, 1.0, 1.0]
    }
}

/// ref: 298 -- AssignRenderGroupToTrack("SelectorScreen_BG", 1). Group 1 is
/// painted before the cloud instances, so the clouds stay behind the gravestone
/// and the signs (which live in the normal group).
pub const SELECTOR_BG_GROUP: i32 = 1;

/// Which wood-sign door contains the point, if any.
pub fn hit_test_wood_sign(
    t2: (f32, f32),
    t3: (f32, f32),
    x: i32,
    y: i32,
) -> Option<SelectorButton> {
    wood_sign_geoms(t2, t3)
        .iter()
        .find(|g| crate::widget::rect_contains(g.rect, x, y))
        .map(|g| g.button)
}

#[cfg(test)]
mod button_geom_tests {
    use super::*;

    #[test]
    fn the_static_doors_hit_test_at_their_tracked_positions() {
        // ref: TrackButton offsets with the BG_Right translation at (71, 41)
        // (the held anim_open pose) -- the almanac book lands at (327, 428)
        let (tx, ty) = (71.0, 41.0);
        // almanac: (256, 387) + size (82, 99) -> point inside
        assert_eq!(
            hit_test_static_button(tx, ty, 327 + 20, 428 + 30),
            Some(SelectorButton::Almanac)
        );
        // store: BG_Right (71,41) + (334, 441) = (405, 482), size (83, 71)
        assert_eq!(
            hit_test_static_button(tx, ty, 405 + 40, 482 + 30),
            Some(SelectorButton::Store)
        );
        // zen garden: BG_Right (71,41) + (100, 360) = (171, 401), size (130, 130)
        assert_eq!(
            hit_test_static_button(tx, ty, 171 + 65, 401 + 65),
            Some(SelectorButton::ZenGarden)
        );
        // options: BG_Right (71,41) + (494, 449) = (565, 490), size (81, 53)
        assert_eq!(
            hit_test_static_button(tx, ty, 565 + 40, 490 + 26),
            Some(SelectorButton::Options)
        );
        // a point outside every door
        assert_eq!(hit_test_static_button(tx, ty, 5, 5), None);
    }

    #[test]
    fn the_geoms_cover_seven_doors() {
        assert_eq!(static_button_geoms(0.0, 0.0).len(), 7);
    }
}

#[cfg(test)]
mod wood_sign_tests {
    use super::*;

    #[test]
    fn the_two_signs_ride_their_own_tracks() {
        // ref: 929-930
        assert_eq!(WoodSign::ChangeUser.track(), "woodsign2");
        assert_eq!(WoodSign::Zombatar.track(), "woodsign3");
        assert_eq!(WoodSign::ChangeUser.offset(), (24.0, 10.0));
        assert_eq!(WoodSign::Zombatar.offset(), (0.0, 0.0));
    }

    #[test]
    fn the_press_image_only_shows_while_hovered_or_held() {
        // ref: 932-933
        for sign in WoodSign::ALL {
            assert_eq!(sign.image_override(false, false), None);
            assert_eq!(sign.image_override(true, false), Some(sign.press_image()));
            assert_eq!(sign.image_override(false, true), Some(sign.press_image()));
            assert_eq!(sign.image_override(true, true), Some(sign.press_image()));
        }
        assert_eq!(
            WoodSign::ChangeUser.press_image(),
            "IMAGE_REANIM_SELECTORSCREEN_WOODSIGN2_PRESS"
        );
        assert_eq!(
            WoodSign::Zombatar.press_image(),
            "IMAGE_REANIM_SELECTORSCREEN_WOODSIGN3_PRESS"
        );
    }

    #[test]
    fn the_sign_hit_rects_follow_the_track_translation() {
        // the signs move with the backdrop's slide-in, so a point inside the
        // rect at one translation falls outside it at another
        let (t2, t3) = ((300.0, 200.0), (420.0, 260.0));
        let geoms = wood_sign_geoms(t2, t3);
        assert_eq!(geoms[0].button, SelectorButton::ChangeUser);
        assert_eq!(geoms[0].rect.x, 324);
        assert_eq!(geoms[0].rect.y, 210);
        assert_eq!(geoms[1].button, SelectorButton::Zombatar);
        assert_eq!(geoms[1].rect.x, 420);
        assert_eq!(geoms[1].rect.y, 260);

        assert_eq!(
            hit_test_wood_sign(t2, t3, 324 + 10, 210 + 10),
            Some(SelectorButton::ChangeUser)
        );
        assert_eq!(
            hit_test_wood_sign(t2, t3, 420 + 10, 260 + 10),
            Some(SelectorButton::Zombatar)
        );
        // a shifted translation moves both signs off the old point
        assert_eq!(
            hit_test_wood_sign((0.0, 0.0), (0.0, 0.0), 324 + 10, 210 + 10),
            None
        );
    }

    #[test]
    fn the_sign_click_rects_use_the_cpp_sizes() {
        // ref: 163 (zombatar = the pressed art size) / 250 (change user = 250x30)
        assert_eq!(WOODSIGN3_SIZE, (279, 83));
        assert_eq!(WOODSIGN2_SIZE, (250, 30));
        let geoms = wood_sign_geoms((0.0, 0.0), (0.0, 0.0));
        assert_eq!((geoms[0].rect.width, geoms[0].rect.height), WOODSIGN2_SIZE);
        assert_eq!((geoms[1].rect.width, geoms[1].rect.height), WOODSIGN3_SIZE);
    }

    #[test]
    fn the_signs_do_not_overlap_each_other() {
        // at the held anim_sign pose (ref: GameSelector.cpp:846): woodsign2 at
        // (25, 126), woodsign3 at (32, 180)
        let geoms = wood_sign_geoms((25.0, 126.0), (32.0, 180.0));
        let a = geoms[0].rect;
        let b = geoms[1].rect;
        let overlap = a.x < b.x + b.width
            && b.x < a.x + a.width
            && a.y < b.y + b.height
            && b.y < a.y + a.height;
        assert!(!overlap, "the two signs must not share a hit area");
    }

    #[test]
    fn the_signs_slide_in_after_the_backdrop_opens() {
        // ref: 295 + 846 -- anim_open first, anim_sign second
        assert_eq!(SELECTOR_OPEN_ANIM, "anim_open");
        assert_eq!(SELECTOR_SIGN_ANIM, "anim_sign");
        assert_ne!(SELECTOR_OPEN_ANIM, SELECTOR_SIGN_ANIM);
    }
}

#[cfg(test)]
mod mode_door_tests {
    use super::*;

    /// The four big mode doors are drawn by the backdrop's own tracks, so the
    /// port used to leave them out of the hit test entirely: hovering lit the
    /// door up (the hover probe already looked at them) but clicking did
    /// nothing. // ref: TrackButton 919-922
    #[test]
    fn every_mode_door_is_reachable() {
        let tracks = ModeDoorTracks {
            adventure: (405.0, 65.0),
            minigame: (406.0, 173.0),
            puzzle: (410.0, 257.0),
            survival: (413.0, 328.0),
        };
        for (door, point) in [
            (SelectorButton::Adventure, (405 + 150, 65 + 60)),
            (SelectorButton::Minigame, (406 + 150, 173 + 60)),
            (SelectorButton::Puzzle, (410 + 130, 257 + 55)),
            (SelectorButton::Survival, (413 + 120, 328 + 55)),
        ] {
            assert_eq!(
                hit_test_mode_button(&tracks, point.0, point.1),
                Some(door),
                "{door:?} must answer a click at its centre"
            );
        }
    }

    /// ref: GameButton.cpp:405-411 + PvzpCommon.cpp:1229-1244 -- the mode
    /// doors use `mPolygonShape`, which is smaller than the art's bounding box
    /// at the corners.
    #[test]
    fn the_mode_doors_hit_test_their_polygon_not_their_box() {
        // the adventure polygon's first corner is (7, 1) and its fourth is
        // (1, 78), so the top-left of the rect is outside the shape
        assert!(!point_in_polygon(&ADVENTURE_POLYGON, 0.5, 0.5));
        assert!(point_in_polygon(&ADVENTURE_POLYGON, 150.0, 60.0));
        let tracks = ModeDoorTracks {
            adventure: (100.0, 100.0),
            minigame: (0.0, 0.0),
            puzzle: (0.0, 0.0),
            survival: (0.0, 0.0),
        };
        assert_eq!(hit_test_mode_button(&tracks, 100, 100), None);
    }

    /// ref: SyncButtons 451-466 -- the adventure door rides one of two tracks
    /// depending on whether the profile is new.
    #[test]
    fn the_adventure_door_follows_its_start_button_state() {
        assert_eq!(
            mode_door_track(SelectorButton::Adventure, true),
            "SelectorScreen_StartAdventure_button"
        );
        assert_eq!(
            mode_door_track(SelectorButton::Adventure, false),
            "SelectorScreen_Adventure_button"
        );
        // the other three never change track
        for door in [
            SelectorButton::Minigame,
            SelectorButton::Puzzle,
            SelectorButton::Survival,
        ] {
            assert_eq!(
                mode_door_track(door, true),
                mode_door_track(door, false),
                "{door:?}"
            );
        }
    }

    /// A fresh profile shows "start adventure", a levelled one "adventure".
    /// // ref: SyncButtons 455-465
    #[test]
    fn the_adventure_art_follows_the_start_button() {
        assert_eq!(
            button_art(SelectorButton::Adventure, true),
            Some((START_ADVENTURE_BUTTON, START_ADVENTURE_HIGHLIGHT))
        );
        assert_eq!(
            button_art(SelectorButton::Adventure, false),
            Some((ADVENTURE_BUTTON, ADVENTURE_HIGHLIGHT))
        );
    }

    /// Every door that paints itself needs both art ids; the two wood signs are
    /// reanimation tracks and must report `None`. // ref: 77-281
    #[test]
    fn every_self_drawn_door_has_a_normal_and_a_highlight_art() {
        for door in SelectorButton::ALL {
            match button_art(door, false) {
                Some((normal, highlight)) => {
                    assert!(!normal.is_empty(), "{door:?}");
                    assert!(!highlight.is_empty(), "{door:?}");
                    assert_ne!(normal, highlight, "{door:?} needs a distinct hover art");
                }
                None => assert!(
                    matches!(door, SelectorButton::Zombatar | SelectorButton::ChangeUser),
                    "{door:?} has no art at all"
                ),
            }
        }
    }

    /// The tracked position is the *widget* rect; the art sits at
    /// mButtonOffsetX/Y from it. // ref: GameButton.cpp:113-121
    #[test]
    fn the_art_offset_is_separate_from_the_hit_rect() {
        let geoms = static_button_geoms(71.0, 41.0);
        let options = geoms
            .iter()
            .find(|g| g.button == SelectorButton::Options)
            .unwrap();
        // ref: 924 -- TrackButton's y, no offset; the art draws 15 px lower
        assert_eq!(options.rect.y, 41 + 434);
        assert_eq!(options.art_offset, (0.0, 15.0));
        // the hit rect is the Resize height, not the art's 31
        assert_eq!(options.rect.height, 31 + 23);

        let quit = geoms
            .iter()
            .find(|g| g.button == SelectorButton::Quit)
            .unwrap();
        assert_eq!(quit.art_offset, (5.0, 5.0));
        assert_eq!((quit.rect.width, quit.rect.height), (47 + 10, 27 + 10));
    }

    /// ref: 177 -- the pedestal is a 139x165 widget at
    /// `(20, mHeight - 165 - 35)`; the port used to test a 117x83 box 84 px
    /// below the art, so clicking the pedestal did nothing.
    #[test]
    fn the_pedestal_hit_rect_matches_its_art() {
        let geoms = static_button_geoms(71.0, 41.0);
        let pedestal = geoms
            .iter()
            .find(|g| g.button == SelectorButton::Achievements)
            .unwrap();
        assert_eq!(
            (pedestal.rect.width, pedestal.rect.height),
            PEDESTAL_SIZE,
            "the click box is the art's size"
        );
        assert_eq!(pedestal.rect.y, BOARD_HEIGHT - PEDESTAL_SIZE.1 - 35);
        assert_eq!(
            hit_test_static_button(71.0, 41.0, 20 + 60, pedestal.rect.y + 60),
            Some(SelectorButton::Achievements)
        );
    }

    /// One probe for hover and click, so the two can never disagree again.
    #[test]
    fn the_combined_probe_finds_signs_modes_and_static_doors() {
        let tracks = ModeDoorTracks {
            adventure: (405.0, 65.0),
            minigame: (406.0, 173.0),
            puzzle: (410.0, 257.0),
            survival: (413.0, 328.0),
        };
        // the two signs are passed as their own tracked positions
        let signs = [(25.0, 126.0), (32.0, 180.0)];
        let right = (71.0, 41.0);

        // the change-user sign sits at woodsign2 + (24, 10)
        assert_eq!(
            hit_test_door(&tracks, &signs, right, 25 + 24 + 20, 126 + 10 + 10),
            Some(SelectorButton::ChangeUser)
        );
        // a mode door
        assert_eq!(
            hit_test_door(&tracks, &signs, right, 405 + 150, 65 + 60),
            Some(SelectorButton::Adventure)
        );
        // a static door: the almanac book
        assert_eq!(
            hit_test_door(&tracks, &signs, right, 327 + 40, 428 + 40),
            Some(SelectorButton::Almanac)
        );
    }

    /// ref: GameSelector.cpp:794 -- the starting-game countdown flickers the
    /// adventure door between grey and white every 10 ticks.
    #[test]
    fn the_starting_game_flicker_tint_alternates_grey_and_white() {
        let grey = [80.0 / 255.0, 80.0 / 255.0, 80.0 / 255.0];
        let white = [1.0, 1.0, 1.0];
        // counter % 20 < 10 is grey, else white
        assert_eq!(starting_game_flicker_tint(0), grey);
        assert_eq!(starting_game_flicker_tint(9), grey);
        assert_eq!(starting_game_flicker_tint(10), white);
        assert_eq!(starting_game_flicker_tint(19), white);
        assert_eq!(starting_game_flicker_tint(20), grey);
        assert_eq!(starting_game_flicker_tint(450), white);
    }
}
