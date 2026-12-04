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

/// ref: TrackButton offsets (GameSelector.cpp:923-931) + the button's own
/// mButtonOffsetX/Y (204/219/223/238-239) and Resize sizes.
pub struct SelectorButtonGeom {
    pub rect: Rect,
    pub button: SelectorButton,
}

/// The static doors, positioned relative to the BG_Right track translation
/// `(tx, ty)`. The achievements pedestal is screen-fixed (ref: 177).
pub fn static_button_geoms(tx: f32, ty: f32) -> [SelectorButtonGeom; 7] {
    [
        // ref: 924 -- options, mButtonOffsetY 15
        geom(SelectorButton::Options, tx + 494.0, ty + 434.0 + 15.0, 81.0, 53.0),
        // ref: 925 -- quit, mButtonOffset (5, 5)
        geom(SelectorButton::Quit, tx + 644.0 + 5.0, ty + 469.0 + 5.0, 70.0, 47.0),
        // ref: 926 -- help, mButtonOffsetY 30
        geom(SelectorButton::Help, tx + 576.0, ty + 458.0 + 30.0, 71.0, 51.0),
        // ref: 927 -- almanac
        geom(SelectorButton::Almanac, tx + 256.0, ty + 387.0, 82.0, 99.0),
        // ref: 928 -- store
        geom(SelectorButton::Store, tx + 334.0, ty + 441.0, 83.0, 71.0),
        // ref: 923 -- zen garden
        geom(SelectorButton::ZenGarden, tx + 100.0, ty + 360.0, 130.0, 130.0),
        // ref: 931 -- achievements pedestal (20, height-83-35), screen-fixed
        geom(SelectorButton::Achievements, 20.0, 482.0, 117.0, 83.0),
    ]
}

fn geom(button: SelectorButton, x: f32, y: f32, w: f32, h: f32) -> SelectorButtonGeom {
    SelectorButtonGeom {
        rect: Rect::new(x as i32, y as i32, w as i32, h as i32),
        button,
    }
}

/// Which static door contains the point, if any.
pub fn hit_test_static_button(tx: f32, ty: f32, x: i32, y: i32) -> Option<SelectorButton> {
    static_button_geoms(tx, ty)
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