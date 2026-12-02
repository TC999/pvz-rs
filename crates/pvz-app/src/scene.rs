//! The application scene machine: how the M5 screens chain into the
//! adventure loop.
//!
//! This is the app-assembly half of M5 (LawnApp.cpp's scene flow, rewritten):
//! TitleScreen -> GameSelector -> Board/CutScene -> SeedChooser -> play, with
//! Store/Almanac/ZenGarden as overlay destinations. The screens themselves
//! live in pvz-ui / pvz-core; this layer owns:
//!
//! - the scene enum and the legal transitions (LawnApp.cpp 2046-2300
//!   PreNewGame/StartPlaying/etc., rewritten around the trait-less shells),
//! - the per-scene tick + input dispatch to those shells,
//! - the profile session (users.dat via pvz-core save) the screens read.
//!
//! Rendering stays in main.rs (wgpu); a scene tick emits a draw-list through
//! the pvz-ui Canvas trait. Nothing here touches winit/wgpu directly.
//!
//! The main.rs wiring lands with the render batch; until then this module is
//! dead code on purpose (the scene machine is fully tested headlessly).

use pvz_core::board::Board;
use pvz_core::cutscene::{compute_durations, Cutscene, IntroFacts};
use pvz_core::enums::{GameMode, SeedType};
use pvz_core::save::player::PlayerInfo;
use pvz_ui::selector::{AppFacts, SelectorButton, SelectorState};
use pvz_ui::title::TitleScreen;

/// The top-level scenes, mirroring GameScenes (LawnApp.h) for the M5 subset.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scene {
    /// the loading/title screen (SCENE_LOADING)
    Title,
    /// the profile/game-mode selector (SCENE_MENU)
    Selector,
    /// the level intro with the cutscene running (SCENE_LEVEL_INTRO)
    LevelIntro,
    /// the seed chooser is up (part of LEVEL_INTRO in C++)
    SeedChoosing,
    /// gameplay (SCENE_PLAYING)
    Playing,
    /// an overlay is up: store/almanac/zen/options return here on close
    Overlay(OverlayKind),
}

/// The overlays the M5 flow opens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverlayKind {
    Store,
    Almanac { seed: SeedType, zombie: i32 },
    Options,
    ZenGarden,
}

/// Why the previous scene ended -- drives the transition table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SceneExit {
    None,
    /// title screen: start pressed
    TitleDone,
    /// selector: adventure clicked
    AdventureSelected,
    /// selector: quit/back
    BackToTitle,
    /// cutscene reached the end (StartPlaying)
    IntroFinished,
    /// the seed bank was committed (chooser closed)
    SeedsChosen,
    /// an overlay closed and control returns to the opener
    OverlayClosed,
}

// =====================================================================
// The session state
// =====================================================================

/// Everything the scene machine owns between frames.
pub struct AppSession {
    /// the active profile (C++ mPlayerInfo); loaded from users.dat at startup
    pub player: Option<PlayerInfo>,
    /// the title screen shell
    pub title: TitleScreen,
    /// the selector's derived state (rebuilt on profile change)
    pub selector: SelectorState,
    /// the board for the current level (None until adventure starts)
    pub board: Option<Board>,
    /// the running cutscene (None until LevelIntro)
    pub cutscene: Option<Cutscene>,
    /// the current scene
    pub scene: Scene,
    /// the game mode the next board runs
    pub game_mode: GameMode,
    /// the adventure level (1..=50)
    pub level: i32,
    /// ref: mApp->mCheatKeys
    pub cheat_keys: bool,
    /// ref: mApp->IsTrialStageLocked()
    pub trial_locked: bool,
    /// ticks since scene entry (for the title's loading progress)
    pub scene_age: i32,
}

impl AppSession {
    /// Boot with an optional profile. The title screen starts immediately
    /// (the C++ shows SCENE_LOADING while resources stream; the loading
    /// progress is fed by the asset thread through `feed_loading`).
    pub fn new(player: Option<PlayerInfo>, cheat_keys: bool, trial_locked: bool) -> Self {
        let selector = SelectorState::sync(
            player.as_ref(),
            &AppFacts {
                is_ice_demo: false,
                is_trial_stage_locked: trial_locked,
                has_finished_adventure: player
                    .as_ref()
                    .map(|p| p.finished_adventure > 0)
                    .unwrap_or(false),
                unlock_selector_cheat: cheat_keys,
            },
        );
        Self {
            player,
            title: TitleScreen::new(pvz_core::rect::Rect::new(0, 0, 800, 600), false),
            selector,
            board: None,
            cutscene: None,
            scene: Scene::Title,
            game_mode: GameMode::GamemodeAdventure,
            level: 1,
            cheat_keys,
            trial_locked,
            scene_age: 0,
        }
    }

    /// ref: GameSelector::SyncProfile -- rebuild the selector after a
    /// profile-affecting change (purchase, adventure finish, user switch).
    pub fn sync_selector(&mut self) {
        self.selector = SelectorState::sync(
            self.player.as_ref(),
            &AppFacts {
                is_ice_demo: false,
                is_trial_stage_locked: self.trial_locked,
                has_finished_adventure: self
                    .player
                    .as_ref()
                    .map(|p| p.finished_adventure > 0)
                    .unwrap_or(false),
                unlock_selector_cheat: self.cheat_keys,
            },
        );
    }

    /// ref: LawnApp::PreNewGame (rewritten) -- build the board + cutscene for
    /// the pending mode/level.
    pub fn pre_new_game(&mut self) {
        // ref: the background from the level (LawnApp.cpp:2076-2155 maps
        // level -> background; the board's own copy rides in base.background)
        let background = background_for_level(self.level);
        let mut board = Board::new(background, self.game_mode);
        board.base.level = self.level;
        let finished = self
            .player
            .as_ref()
            .map(|p| p.finished_adventure > 0)
            .unwrap_or(false);
        let facts = IntroFacts {
            board: &board,
            finished_adventure: finished,
            level: self.level,
            survival_stage: 0,
            is_restart: false,
            packet_upgrade_ready: false,
            second_packet_upgrade_ready: false,
            tree_food_owned: false,
        };
        let durations = compute_durations(&facts);
        self.board = Some(board);
        self.cutscene = Some(Cutscene::new(durations));
        self.scene = Scene::LevelIntro;
        self.scene_age = 0;
    }

    /// ref: LawnApp::StartPlaying -- the cutscene finished; play begins.
    pub fn start_playing(&mut self) {
        self.scene = Scene::Playing;
        self.scene_age = 0;
    }
}

/// ref: the level -> background map (LawnApp.cpp 2076-2155, rewritten)
pub fn background_for_level(level: i32) -> BackgroundType {
    let area = (level - 1) / 10;
    match area {
        0 => BackgroundType::Background1Day,
        1 => BackgroundType::Background2Night,
        2 => BackgroundType::Background3Pool,
        3 => BackgroundType::Background4Fog,
        _ => BackgroundType::Background5Roof,
    }
}

use pvz_core::enums::BackgroundType;

// =====================================================================
// The tick + transition machine
// =====================================================================

/// One tick of the scene machine. `loading_progress` feeds the title bar
/// (the asset thread's progress, 0..1; 1 = done). Events the shell applies
/// come back in the list.
pub fn tick(session: &mut AppSession, loading_progress: f32, events: &mut Vec<SceneEvent>) {
    session.scene_age += 1;
    match session.scene {
        Scene::Title => {
            // ref: TitleScreen::Update -- the logo sequence + loading bar
            session.title.mark_drawn();
            for action in session.title.update(loading_progress) {
                let _ = action;
            }
            if loading_progress >= 1.0 {
                session.title.finish_loading();
            }
        }
        Scene::Selector => {
            // the selector is event-driven; nothing to tick
        }
        Scene::LevelIntro | Scene::SeedChoosing => {
            // ref: CutScene::Update -- the shell already owns the flags
            let Some(cutscene) = session.cutscene.as_mut() else {
                return;
            };
            let Some(board) = session.board.as_ref() else {
                return;
            };
            cutscene.board_update_counter += 1;
            let finished = session
                .player
                .as_ref()
                .map(|p| p.finished_adventure > 0)
                .unwrap_or(false);
            let in_shovel = false; // the shovel tutorial is M6
            let upsell = false;
            cutscene.update(board, finished, in_shovel, upsell, &mut Vec::new());
            if cutscene.seed_choosing {
                session.scene = Scene::SeedChoosing;
            } else if session.scene == Scene::SeedChoosing {
                session.scene = Scene::LevelIntro;
            }
            // ref: 1437-1450 -- the intro end check
            let d = &cutscene.durations;
            let intro_end = pvz_core::cutscene::TIME_INTRO_END
                + d.lawn_mower_time
                + d.sod_time
                + d.grave_stone_time
                + d.crazy_dave_time
                + d.fog_time
                + d.boss_time
                + d.ready_set_plant_time;
            if cutscene.cutscene_time >= intro_end && !cutscene.seed_choosing {
                events.push(SceneEvent::StartPlaying);
            }
        }
        Scene::Playing => {
            // the board update batch (M3) runs here once assembled
        }
        Scene::Overlay(_) => {
            // overlays tick their own shells
        }
    }
}

/// The scene machine's transitions.
pub fn apply_exit(session: &mut AppSession, exit: SceneExit, events: &mut Vec<SceneEvent>) {
    match exit {
        SceneExit::None => {}
        SceneExit::TitleDone => {
            session.scene = Scene::Selector;
            session.scene_age = 0;
            session.sync_selector();
        }
        SceneExit::AdventureSelected => {
            // ref: GameSelector::ClickedAdventure (rewritten) -- the zen
            // tutorial gate runs before the board builds
            session.game_mode = pvz_ui::selector::SelectorState::adventure_mode();
            session.pre_new_game();
        }
        SceneExit::BackToTitle => {
            session.scene = Scene::Title;
            session.scene_age = 0;
        }
        SceneExit::IntroFinished => {
            session.start_playing();
        }
        SceneExit::SeedsChosen => {
            // ref: CutScene::EndSeedChooser + StartPlaying
            if let Some(cutscene) = session.cutscene.as_mut() {
                cutscene.end_seed_chooser();
            }
            session.scene = Scene::LevelIntro;
        }
        SceneExit::OverlayClosed => {
            session.scene = Scene::Selector;
            session.scene_age = 0;
            session.sync_selector();
        }
    }
    let _ = events;
}

/// What the shell must apply.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SceneEvent {
    /// the board enters gameplay
    StartPlaying,
    /// a music change (IntroMusic / MakeSureMusicIsPlaying)
    MusicChange(&'static str),
    /// ref: mApp->WriteCurrentUserConfig()
    PersistProfile,
}

/// ref: GameSelector::ClickedAdventure (rewritten) -- the selector's
/// adventure click with the trial-reset + zen-tutorial gates.
pub fn selector_adventure_clicked(session: &mut AppSession, events: &mut Vec<SceneEvent>) -> bool {
    let finished = session
        .player
        .as_ref()
        .map(|p| p.finished_adventure > 0)
        .unwrap_or(false);
    let app = AppFacts {
        is_ice_demo: false,
        is_trial_stage_locked: session.trial_locked,
        has_finished_adventure: finished,
        unlock_selector_cheat: session.cheat_keys,
    };
    // ref: 253 -- the locked-door check
    if session.selector.click_is_blocked(SelectorButton::Adventure) {
        return false;
    }
    // ref: 273 -- the trial replay reset (level 25+ or finished)
    if pvz_ui::selector::SelectorState::click_adventure_resets(session.player.as_ref(), &app) {
        events.push(SceneEvent::PersistProfile);
    }
    // ref: 259 -- the zen tutorial gate (level 45+ with no potted plants)
    if pvz_ui::selector::SelectorState::should_do_zen_tutorial_before_adventure(
        session.player.as_ref(),
        &app,
    ) {
        session.scene = Scene::Overlay(OverlayKind::ZenGarden);
        return true;
    }
    true
}
